#![forbid(unsafe_code)]

mod auth;
mod decisions;
mod evolution;
mod learning;
mod library;
mod organization;
mod people;
mod schema;
mod views;
mod workspace;

use axum::{
    Json, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, FromRequest, Query, Request, State},
    http::{HeaderMap, HeaderValue, Method, StatusCode},
    middleware::{self, Next},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use deadpool_postgres::{Client, Manager, Pool};
use maud::{Markup, html};
use serde::Deserialize;
use serde_json::{Value, json};
use std::{env, time::Duration};
use tokio_postgres::{NoTls, Row};
use uuid::Uuid;
use views::{area, button, field, group, hidden, lead, line, page, record, say};

#[derive(Clone)]
struct App {
    pool: Pool,
    http: reqwest::Client,
    origin: String,
}

#[derive(Clone, Copy)]
struct Member {
    user: Uuid,
    space: Uuid,
}

type Result<T> = std::result::Result<T, Failure>;
#[derive(Debug)]
struct Failure(StatusCode, &'static str);
const BAD: Failure = Failure(StatusCode::BAD_REQUEST, "Kiểm tra lại thông tin đã nhập.");
const DENIED: Failure = Failure(StatusCode::FORBIDDEN, "Không thể thực hiện thao tác này.");
const STALE: Failure = Failure(
    StatusCode::CONFLICT,
    "Dữ liệu đã thay đổi. Hãy tải lại trang trước khi thử lại.",
);
const OFFLINE: Failure = Failure(
    StatusCode::SERVICE_UNAVAILABLE,
    "Dịch vụ tạm thời chưa sẵn sàng. Vui lòng thử lại sau.",
);
impl IntoResponse for Failure {
    fn into_response(self) -> Response {
        if self.0 == StatusCode::UNAUTHORIZED {
            return Redirect::to("/").into_response();
        }
        let message = match self.1 {
            msg if msg == auth::INVALID.1 => say(
                auth::INVALID.1,
                "Invalid email, password or confirmation code.",
            ),
            msg if msg == BAD.1 => say(BAD.1, "Check your input."),
            msg if msg == DENIED.1 => say(DENIED.1, "This action is not allowed."),
            msg if msg == STALE.1 => say(
                STALE.1,
                "The record has changed. Reload before trying again.",
            ),
            msg if msg == OFFLINE.1 => say(OFFLINE.1, "Service unavailable. Try again later."),
            msg => msg,
        };
        (self.0, views::notice(message)).into_response()
    }
}

impl From<tokio_postgres::Error> for Failure {
    fn from(err: tokio_postgres::Error) -> Self {
        let Some(code) = err.code() else {
            return OFFLINE;
        };
        if code.code().starts_with("23") {
            return STALE;
        }
        eprintln!("database operation failed ({})", code.code());
        OFFLINE
    }
}

impl From<reqwest::Error> for Failure {
    fn from(_: reqwest::Error) -> Self {
        OFFLINE
    }
}

impl App {
    async fn db(&self) -> Result<Client> {
        self.pool.get().await.map_err(|_| OFFLINE)
    }
}

fn setting(key: &str) -> Result<String> {
    env::var(key)
        .ok()
        .filter(|s| !s.trim().is_empty())
        .ok_or(OFFLINE)
}

fn limit(name: &str, default: i32) -> Result<i32> {
    match env::var(name) {
        Ok(s) => s.parse::<i32>().ok().filter(|n| *n >= 0).ok_or(OFFLINE),
        Err(_) => Ok(default),
    }
}

async fn quota(app: &App, scope: &str, action: &str, seconds: i32, max: i32) -> Result<()> {
    let count: i32 = app
        .db()
        .await?
        .query_one(
            "insert into rate_limit_buckets(scope_key,action,window_start,count)
        values($1,$2,to_timestamp(floor(extract(epoch
        from now())/$3::int)*$3),1)
        on conflict(scope_key,action,window_start) do
        update
        set count=rate_limit_buckets.count+1,updated_at=now()
        returning count",
            &[&scope, &action, &seconds],
        )
        .await?
        .get(0);
    if count > max {
        Err(Failure(
            StatusCode::TOO_MANY_REQUESTS,
            say(
                "Đã đạt giới hạn yêu cầu. Hãy thử lại sau.",
                "Request limit reached. Try again later.",
            ),
        ))
    } else {
        Ok(())
    }
}

/// Remove expired operational rows in small batches. Personal records are never touched.
async fn prune(app: &App) -> Result<()> {
    for (table, expired) in [
        ("rate_limit_buckets", "window_start<now()-interval '2 days'"),
        (
            "sessions",
            "expires_at<now()-interval '7 days' or revoked_at<now()-interval '7 days'",
        ),
        (
            "email_verification_tokens",
            "expires_at<now()-interval '1 day'",
        ),
        ("password_reset_tokens", "expires_at<now()-interval '1 day'"),
        ("organization_invitations", "expires_at<now()"),
    ] {
        let sql = format!(
            "delete from {table} where ctid=any(array(select ctid from {table} where {expired} limit 2000))"
        );
        while app.db().await?.execute(&sql, &[]).await? == 2000 {}
    }
    Ok(())
}

fn check(s: &str, max: usize) -> Result<&str> {
    if s.trim().is_empty() || s.contains('\0') || s.chars().count() > max {
        return Err(BAD);
    }
    Ok(s)
}

fn one(n: u64) -> Result<()> {
    if n == 1 { Ok(()) } else { Err(STALE) }
}

/// Browsers submit each textarea line break as CRLF but count it once against
/// maxlength. Restore the single newline before any length check.
struct Form<T>(T);
impl<T, S> FromRequest<S> for Form<T>
where
    T: serde::de::DeserializeOwned,
    S: Send + Sync,
{
    type Rejection = Failure;
    async fn from_request(req: Request, state: &S) -> Result<Self> {
        let (parts, body) = req.into_parts();
        let raw = Bytes::from_request(Request::from_parts(parts.clone(), body), state)
            .await
            .map_err(|_| BAD)?;
        let text = std::str::from_utf8(&raw)
            .map_err(|_| BAD)?
            .replace("%0D%0A", "%0A")
            .replace("%0d%0a", "%0A");
        axum::Form::from_request(Request::from_parts(parts, Body::from(text)), state)
            .await
            .map(|f| Self(f.0))
            .map_err(|_| BAD)
    }
}

enum Payload<F, J = F> {
    Form(F),
    Json(J),
}

fn is_json(req: &Request) -> bool {
    req.headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| {
            v.split(';')
                .next()
                .is_some_and(|s| s.trim().eq_ignore_ascii_case("application/json"))
        })
}
impl<F, J> FromRequest<App> for Payload<F, J>
where
    F: serde::de::DeserializeOwned + Send,
    J: serde::de::DeserializeOwned + Send,
{
    type Rejection = Failure;
    async fn from_request(req: Request, state: &App) -> Result<Self> {
        if is_json(&req) {
            Ok(Self::Json(
                Json::<J>::from_request(req, state)
                    .await
                    .map_err(|_| BAD)?
                    .0,
            ))
        } else {
            Ok(Self::Form(
                Form::<F>::from_request(req, state)
                    .await
                    .map_err(|_| BAD)?
                    .0,
            ))
        }
    }
}

async fn protect(State(app): State<App>, req: Request, next: Next) -> Response {
    let api = req.uri().path().starts_with("/api/")
        && !req.uri().path().starts_with("/api/auth/pmail/")
        && (req.method() == Method::GET || is_json(&req));
    let mut res = if !matches!(*req.method(), Method::GET | Method::HEAD | Method::OPTIONS)
        && req.headers().get("origin").and_then(|x| x.to_str().ok()) != Some(app.origin.as_str())
    {
        DENIED.into_response()
    } else {
        let english = auth::cookie(req.headers(), "lang") == Some("en");
        views::EN.scope(english, next.run(req)).await
    };
    if api && !res.status().is_success() {
        let status = if res.status().is_redirection() {
            StatusCode::UNAUTHORIZED
        } else {
            res.status()
        };
        res = (
            status,
            Json(json!({"error":status.canonical_reason().unwrap_or("Request failed")})),
        )
            .into_response();
    }
    res.headers_mut()
        .entry("cache-control")
        .or_insert(HeaderValue::from_static("no-store"));
    if app.origin.starts_with("https:") {
        res.headers_mut().insert(
            "strict-transport-security",
            HeaderValue::from_static("max-age=31536000"),
        );
    }
    for (key, value) in [
        ("referrer-policy", "same-origin"),
        ("x-content-type-options", "nosniff"),
        (
            "content-security-policy",
            "default-src 'none'; style-src 'self'; script-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'self'; frame-ancestors 'none'",
        ),
        (
            "permissions-policy",
            "camera=(), microphone=(), geolocation=()",
        ),
    ] {
        res.headers_mut()
            .insert(key, HeaderValue::from_static(value));
    }
    res
}

async fn health(State(app): State<App>) -> Result<axum::Json<Value>> {
    app.db()
        .await?
        .query_one(
            "select (select goal
        from practice_cases
        where false),(select lesson
        from journal_entries
        where false),(select d.revision
        from decisions d,decision_principles,decision_views,organization_invitations
        where false)",
            &[],
        )
        .await?;
    Ok(axum::Json(
        json!({"status":"ok","version":option_env!("BUILD_SHA").unwrap_or("local")}),
    ))
}

fn asset(mime: &'static str, body: &'static str) -> impl IntoResponse {
    (
        [
            ("content-type", mime),
            ("cache-control", "public, max-age=31536000, immutable"),
        ],
        body,
    )
}

fn router(app: App) -> Router {
    Router::new()
        .route("/api/health", get(health))
        .route(
            &views::STYLE_URL,
            get(|| async { asset("text/css; charset=utf-8", views::CSS) }),
        )
        .route(
            &views::SCRIPT_URL,
            get(|| async { asset("text/javascript; charset=utf-8", views::JS) }),
        )
        .route("/", get(auth::home))
        .route("/verify-email", get(auth::home))
        .route("/reset-password", get(auth::home))
        .route("/api/me", get(auth::me))
        .route("/api/auth/{action}", post(auth::submit))
        .route("/api/auth/password/{action}", post(auth::submit))
        .route("/api/auth/verify/resend", post(auth::submit))
        .route("/api/library", get(library::books).post(library::search))
        .route("/api/auth/pmail/start", get(auth::start))
        .route("/api/auth/pmail/callback", get(auth::callback))
        .route("/api/account/export", post(auth::account_api))
        .route("/api/account/delete", post(auth::account_api))
        .route("/account", get(auth::account).post(auth::manage))
        .route("/today", get(decisions::today).post(decisions::start))
        .route("/today/{id}", get(decisions::show).post(decisions::step))
        .route("/today/{id}/review.ics", get(decisions::calendar))
        .route(
            "/api/decisions",
            get(decisions::index).post(decisions::start),
        )
        .route(
            "/api/decisions/{id}",
            get(decisions::detail).post(decisions::step),
        )
        .route("/knowledge", get(library::home))
        .route("/ask", get(library::home))
        .route("/api/ask", post(library::ask))
        .route("/api/assist", post(library::assist))
        .route(
            "/api/library/import",
            post(|| async {
                (
                    StatusCode::GONE,
                    axum::Json(json!({"error":"precomputed-import-only"})),
                )
            }),
        )
        .route("/reflection", get(workspace::journal))
        .route("/principles", get(workspace::principles))
        .route("/practice", get(workspace::practice))
        .route("/api/workbench", post(workspace::write))
        .route(
            "/api/practice",
            get(workspace::cases).post(workspace::rehearse),
        )
        .route("/me", get(evolution::goals).post(evolution::change))
        .route(
            "/learning",
            get(evolution::learning).post(evolution::change),
        )
        .route(
            "/organization",
            get(organization::view).post(organization::change),
        )
        .route("/api/evolution/state", get(people::state))
        .route("/api/people/{*operation}", post(people::submit))
        .route("/api/people/state", get(people::state))
        .route("/api/people/execution/state", get(people::state))
        .route("/api/learning/state", get(learning::state))
        .route("/api/learning/patterns/propose", post(learning::propose))
        .route("/api/learning/patterns/reject", post(learning::reject))
        .route("/api/learning/patterns", post(learning::accept))
        .route("/api/learning/principles/revise", post(learning::revise))
        .route("/api/organization/state", get(organization::state))
        .route(
            "/api/organization/{resource}",
            post(organization::update).patch(organization::update),
        )
        .route("/api/team-practice", post(organization::play))
        .fallback(|| async {
            (
                StatusCode::NOT_FOUND,
                views::notice(say("Không tìm thấy trang.", "Page not found.")),
            )
        })
        .layer(DefaultBodyLimit::max(640 * 1024))
        .layer(middleware::from_fn_with_state(app.clone(), protect))
        .with_state(app)
}

#[tokio::main]
async fn main() -> std::result::Result<(), Box<dyn std::error::Error>> {
    let origin = env::var("APP_ORIGIN")?;
    let url = reqwest::Url::parse(&origin)?;
    if url.origin().ascii_serialization() != origin
        || !(url.scheme() == "https" || origin.starts_with("http://127.0.0.1:"))
    {
        return Err("invalid APP_ORIGIN".into());
    }
    let mut cfg = env::var("DATABASE_URL")?.parse::<tokio_postgres::Config>()?;
    if cfg.get_hostaddrs().iter().any(|addr| !addr.is_loopback()) {
        return Err("invalid hostaddr".into());
    }
    for host in cfg.get_hosts() {
        if let tokio_postgres::config::Host::Tcp(addr) = host
            && addr != "127.0.0.1"
            && addr != "::1"
        {
            return Err("use a local postgres socket or loopback".into());
        }
    }
    cfg.connect_timeout(Duration::from_secs(4))
        .options("-c statement_timeout=8000 -c idle_in_transaction_session_timeout=12000");
    let pool = Pool::builder(Manager::new(cfg, NoTls))
        .max_size(12)
        .build()?;
    match env::args().skip(1).collect::<Vec<_>>().as_slice() {
        [] => {
            pool.get().await?.simple_query("select 1").await?;
        }
        [cmd] if matches!(cmd.as_str(), "migrate" | "schema-check") => {
            return schema::run(pool.get().await?, cmd == "migrate").await;
        }
        _ => return Err("expected no arguments, migrate or schema-check".into()),
    }
    let builder = reqwest::Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(55))
        .connect_timeout(Duration::from_secs(5));
    #[cfg(not(windows))]
    let builder = {
        rustls::crypto::aws_lc_rs::default_provider()
            .install_default()
            .map_err(|_| "TLS provider conflict")?;
        builder
            .tls_backend_rustls()
            .tls_version_min(reqwest::tls::Version::TLS_1_3)
    };
    let app = App {
        pool,
        origin,
        http: builder.build()?,
    };
    let maintenance = app.clone();
    tokio::spawn(async move {
        let mut hourly = tokio::time::interval(Duration::from_secs(3600));
        loop {
            hourly.tick().await;
            if prune(&maintenance).await.is_err() {
                eprintln!("expired row cleanup failed");
            }
            if decisions::remind(&maintenance).await.is_err() {
                eprintln!("review reminders failed");
            }
        }
    });
    let listener = tokio::net::TcpListener::bind((
        "127.0.0.1",
        env::var("PORT").unwrap_or("3848".into()).parse::<u16>()?,
    ))
    .await?;
    axum::serve(listener, router(app))
        .with_graceful_shutdown(shutdown())
        .await?;
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut term) = signal(SignalKind::terminate()) {
            tokio::select! {_=term.recv()=>{},_=tokio::signal::ctrl_c()=>{}}
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unicode_limit() {
        assert!(check(&"📖".repeat(32000), 32000).is_ok());
        assert!(check(&"ứ".repeat(32001), 32000).is_err());
        assert!(check("  ", 2).is_err());
    }
    #[cfg(not(windows))]
    #[test]
    fn preferred_group() {
        assert_eq!(
            rustls::crypto::aws_lc_rs::default_provider().kx_groups[0].name(),
            rustls::NamedGroup::X25519MLKEM768
        );
    }
}
