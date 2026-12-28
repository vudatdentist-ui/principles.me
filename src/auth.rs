use super::*;

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD as B64};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use tokio_postgres::Transaction;
const LOGIN: &str = "principles_session";
const FLOW: &str = "__Host-principles-pmail";
pub const INVALID: Failure = Failure(
    StatusCode::BAD_REQUEST,
    "Email, mật khẩu hoặc mã xác nhận không hợp lệ.",
);
pub fn digest(s: &str) -> String {
    format!("{:x}", Sha256::digest(s.as_bytes()))
}

fn random<const N: usize>() -> Result<[u8; N]> {
    let mut b = [0; N];
    getrandom::fill(&mut b).map_err(|_| OFFLINE)?;
    Ok(b)
}

fn token() -> Result<String> {
    Ok(B64.encode(random::<32>()?))
}

pub fn cookie<'a>(h: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut parts = h
        .get_all("cookie")
        .iter()
        .filter_map(|s| s.to_str().ok())
        .flat_map(|s| s.split(';'))
        .filter_map(|s| s.trim().split_once('='))
        .filter(|(k, _)| *k == name);
    let value = parts.next()?.1;
    (parts.next().is_none() && !value.is_empty()).then_some(value)
}

fn set(r: &mut Response, a: &App, k: &str, v: &str, age: u32) -> Result<()> {
    let secure = if a.origin.starts_with("https:") {
        "; Secure"
    } else {
        ""
    };
    r.headers_mut().append(
        "set-cookie",
        format!("{k}={v}; Path=/; HttpOnly; SameSite=Lax; Max-Age={age}{secure}")
            .parse()
            .map_err(|_| OFFLINE)?,
    );
    Ok(())
}

fn encode(raw: &str, salt: &[u8]) -> Result<String> {
    let mut key = [0; 64];
    scrypt::scrypt(
        raw.as_bytes(),
        salt,
        &scrypt::Params::new(14, 8, 1, 64).map_err(|_| OFFLINE)?,
        &mut key,
    )
    .map_err(|_| OFFLINE)?;
    Ok([
        "scrypt",
        "16384",
        "8",
        "1",
        &B64.encode(salt),
        &B64.encode(key),
    ]
    .join("$"))
}

/// Client address from the trusted ingress. One IPv6 subscriber holds a whole /64.
fn client(h: &HeaderMap) -> String {
    let addr = h
        .get("x-forwarded-for")
        .and_then(|v| v.to_str().ok())
        .and_then(|s| s.rsplit(',').next())
        .unwrap_or("local")
        .trim();
    match addr.parse::<std::net::IpAddr>().map(|ip| ip.to_canonical()) {
        Ok(std::net::IpAddr::V6(ip)) => {
            let [a, b, c, d, ..] = ip.segments();
            format!("{a:x}:{b:x}:{c:x}:{d:x}::/64")
        }
        Ok(ip) => ip.to_string(),
        Err(_) => addr.to_owned(),
    }
}

pub async fn password(raw: String, previous: Option<String>) -> Result<String> {
    static SLOTS: tokio::sync::Semaphore = tokio::sync::Semaphore::const_new(3);
    if raw.is_empty() || raw.len() > 1024 {
        return Err(INVALID);
    }
    let slot = SLOTS.try_acquire().map_err(|_| OFFLINE)?;
    tokio::task::spawn_blocking(move || {
        let _slot = slot;
        if let Some(hash) = previous {
            let salt = B64
                .decode(hash.split('$').nth(4).unwrap_or_default())
                .map_err(|_| INVALID)?;
            if salt.len() != 16
                || !bool::from(encode(&raw, &salt)?.as_bytes().ct_eq(hash.as_bytes()))
            {
                return Err(INVALID);
            }
            return Ok(hash);
        }
        if raw.chars().count() < 12 {
            return Err(BAD);
        }
        encode(&raw, &random::<16>()?)
    })
    .await
    .map_err(|_| OFFLINE)?
}

async fn current(a: &App, h: &HeaderMap) -> Result<Option<Member>> {
    let Some(raw) = cookie(h, LOGIN) else {
        return Ok(None);
    };
    Ok(a.db()
        .await?
        .query_opt(
            "select u.id,w.id
        from sessions s
        join users u on u.id=s.user_id
        join workspaces w on w.created_by_user_id=u.id
        and w.kind='personal'
        join workspace_memberships m on m.workspace_id=w.id
        and m.user_id=u.id
        and m.role='owner'
        where s.token_hash=$1
        and u.status='active'
        and s.revoked_at is null
        and s.expires_at>now()",
            &[&digest(raw)],
        )
        .await?
        .map(|r| Member {
            user: r.get(0),
            space: r.get(1),
        }))
}

pub async fn require(a: &App, h: &HeaderMap) -> Result<Member> {
    current(a, h).await?.ok_or(Failure(
        StatusCode::UNAUTHORIZED,
        say("Đăng nhập", "Sign in"),
    ))
}

async fn session(tx: &Transaction<'_>, a: &App, user: Uuid, age: u32) -> Result<Response> {
    let raw = token()?;
    one(tx
        .execute(
            "insert into sessions(user_id,token_hash,expires_at)
        select id,$2,now()+make_interval(secs=>$3::int)
        from users
        where id=$1
        and status='active'",
            &[&user, &digest(&raw), &(age as i32)],
        )
        .await?)?;
    let mut r = Redirect::to("/today").into_response();
    set(&mut r, a, LOGIN, &raw, age)?;
    Ok(r)
}

async fn create(
    tx: &Transaction<'_>,
    email: &str,
    hash: &str,
    subject: Option<&str>,
) -> Result<Option<Uuid>> {
    let Some(row)=tx.query_opt("insert into users(email,email_normalized,password_hash,pmail_subject,email_verified_at)
        values($1,$1,$2,$3,case when $3::text is not null then now() end)
        on conflict(email_normalized) do nothing
        returning id",&[&email,&hash,&subject]).await? else{return Ok(None)};
    let id: Uuid = row.get(0);
    tx.execute(
        "with w as (insert into workspaces(kind,name,created_by_user_id)
        values('personal','Personal',$1)
        returning id)
        insert into workspace_memberships(workspace_id,user_id,role)
        select id,$1,'owner'
        from w",
        &[&id],
    )
    .await?;
    Ok(Some(id))
}

fn optional(a: &App) -> bool {
    a.origin.starts_with("http://127.0.0.1:")
        && env::var("AUTH_EMAIL_VERIFICATION_MODE").as_deref() == Ok("optional")
}

pub async fn me(State(a): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let m = require(&a, &h).await?;
    let r=a.db().await?.query_one("select u.email,w.name from users u join workspace_memberships wm on wm.user_id=u.id join workspaces w on wm.workspace_id=w.id where u.id=$1 and w.id=$2",&[&m.user,&m.space]).await?;
    Ok(Json(
        json!({"user":{"id":m.user,"email":r.get::<_,String>(0)},"workspace":{"id":m.space,"name":r.get::<_,String>(1),"kind":"personal"}}),
    ))
}

fn open() -> bool {
    matches!(
        env::var("AUTH_SIGNUP_MODE").as_deref(),
        Ok("open" | "bootstrap")
    )
}

fn sso() -> bool {
    setting("PMAIL_SSO_SECRET").is_ok_and(|key| {
        key.len() == 64
            && key
                .bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    })
}

fn opaque(value: &str) -> bool {
    value.len() == 43
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'))
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Login {
    mode: String,
    token: String,
    email: String,
    password: String,
}

pub async fn home(
    State(a): State<App>,
    h: HeaderMap,
    Query(mut q): Query<Login>,
    uri: axum::http::Uri,
) -> Result<Response> {
    match uri.path() {
        "/verify-email" => q.mode = "verify".into(),
        "/reset-password" => q.mode = "reset".into(),
        _ => {}
    }
    if q.token.is_empty() && current(&a, &h).await?.is_some() {
        return Ok(Redirect::to("/today").into_response());
    }
    let (action, title) = match q.mode.as_str() {
        "signup" if open() => ("signup", say("Tạo tài khoản", "Create account")),
        "forgot" => ("forgot", say("Lấy lại mật khẩu", "Recover password")),
        "resend" => (
            "resend",
            say("Gửi lại email xác nhận", "Resend verification email"),
        ),
        "verify" => ("verify", say("Xác nhận email", "Verify email")),
        "reset" => ("reset", say("Đặt lại mật khẩu", "Reset password")),
        _ => ("signin", say("Đăng nhập", "Sign in")),
    };
    Ok(views::shell("",html!{
 main.login { a.logo href="/" {"Principles"} h1{(title)}
 form method="post" action=(format!("/api/auth/{action}")){
 @if action=="verify"||action=="reset"{(hidden("token",&q.token))} @else{label{"Email" input type="email" autocomplete="email" name="email" required;}}
 @if matches!(action,"signin"|"signup"|"reset"){label{(say("Mật khẩu","Password")) input type="password" name="password" required autocomplete=(if action=="signin"{"current-password"}else{"new-password"}) minlength=(if action=="signin"{1}else{12});}}
 (button(title))}
 @if action=="signin"{
 @if sso(){a.secondary href="/api/auth/pmail/start"{(say("Đăng nhập với Pmail","Sign in with Pmail"))}}
 div.links{a href="/?mode=forgot"{(say("Quên mật khẩu?","Forgot password?"))} @if open(){a href="/?mode=signup"{(say("Tạo tài khoản","Create account"))}}}
 a href="/?mode=resend"{(say("Gửi lại email xác nhận","Resend verification email"))}
 } @else{a href="/"{(say("Trở lại đăng nhập","Back to sign in"))}}
 }
 }).into_response())
}

pub async fn mail(a: &App, to: &str, subject: &str, text: &str) -> Result<()> {
    a.http
        .post("https://api.brevo.com/v3/smtp/email")
        .header("api-key", setting("BREVO_API_KEY")?)
        .json(&json!({"sender":{"email":setting("BREVO_SENDER_EMAIL")?,"name":"Principles"},"to":[{"email":to}],"subject":subject,"textContent":text}))
        .send()
        .await?
        .error_for_status()?;
    Ok(())
}

async fn send(a: &App, email: &str, reset: bool) -> Result<Response> {
    let raw = token()?;
    let (table, mode, title) = if reset {
        (
            "password_reset_tokens",
            "reset",
            say("Đặt lại mật khẩu", "Reset password"),
        )
    } else {
        (
            "email_verification_tokens",
            "verify",
            say("Xác nhận email", "Verify email"),
        )
    };
    let sql = format!(
        "insert into {table}(user_id,token_hash,expires_at)
        select id,$2,now()+interval '30 minutes'
        from users
        where email_normalized=$1
        and status='active'
        and ($3 or email_verified_at is null)
        returning user_id"
    );
    if a.db()
        .await?
        .query_opt(&sql, &[&email, &digest(&raw), &reset])
        .await?
        .is_some()
    {
        let link = format!("{}/?mode={mode}&token={raw}", a.origin);
        let (subject, body) = if a.origin.starts_with("http://127.0.0.1:") {
            (
                format!("[TEST] {title}"),
                format!(
                    "Thư thử nghiệm của Principles. Bạn không cần mở liên kết này. Mã chỉ dùng cho tài khoản thử nghiệm và không có hiệu lực trên principles.me.\n{link}"
                ),
            )
        } else {
            (
                title.to_owned(),
                format!(
                    "{title}\n{link}\n{}",
                    say(
                        "Liên kết có hiệu lực 30 phút. Nếu bạn không yêu cầu, hãy bỏ qua thư này.",
                        "The link expires in 30 minutes. Ignore this message if you did not request it."
                    )
                ),
            )
        };
        mail(a, email, &subject, &body).await?;
    }
    Ok(views::notice(say(
        "Nếu tài khoản phù hợp, bạn sẽ nhận được email hướng dẫn.",
        "If the account is eligible, you will receive an email.",
    ))
    .into_response())
}

pub async fn submit(
    State(a): State<App>,
    h: HeaderMap,
    uri: axum::http::Uri,
    req: Request,
) -> Result<Response> {
    let action = uri
        .path()
        .strip_prefix("/api/auth/")
        .ok_or(BAD)?
        .to_string();
    let action = match action.as_str() {
        "password/forgot" => "forgot".into(),
        "password/reset" => "reset".into(),
        "verify/resend" => "resend".into(),
        _ => action,
    };
    let q = if action == "signout" && !h.contains_key("content-type") {
        Login::default()
    } else {
        match Payload::<Login>::from_request(req, &a).await? {
            Payload::Form(q) => return authenticate(a, h, action, q).await,
            Payload::Json(q) => q,
        }
    };
    let signup = action == "signup";
    let verification = signup && !optional(&a);
    let mut response = authenticate(a, h, action, q).await?;
    let mut result = (
        if signup {
            StatusCode::CREATED
        } else {
            StatusCode::OK
        },
        Json(json!({"ok":true,"verificationRequired":verification})),
    )
        .into_response();
    if let Some(cookie) = response.headers_mut().remove("set-cookie") {
        result.headers_mut().insert("set-cookie", cookie);
    }
    Ok(result)
}

pub fn plausible(email: &str) -> bool {
    email.len() <= 254
        && email.split('@').count() == 2
        && !email.split('@').any(str::is_empty)
        && !email.chars().any(|c| c.is_whitespace() || c.is_control())
}

async fn authenticate(a: App, h: HeaderMap, action: String, q: Login) -> Result<Response> {
    if action == "signout" {
        a.db()
            .await?
            .execute(
                "update sessions set revoked_at=now() where token_hash=$1",
                &[&digest(cookie(&h, LOGIN).unwrap_or_default())],
            )
            .await?;
        let mut r = Redirect::to("/").into_response();
        set(&mut r, &a, LOGIN, "", 0)?;
        return Ok(r);
    }
    let email = q.email.trim().to_lowercase();
    let addr = client(&h);
    quota(
        &a,
        &digest(&addr),
        "auth.ip",
        900,
        limit("AUTH_ATTEMPTS_PER_15_MINUTES", 10)?,
    )
    .await?;
    if matches!(action.as_str(), "reset" | "verify") {
        let reset = action == "reset";
        let table = if reset {
            "password_reset_tokens"
        } else {
            "email_verification_tokens"
        };
        let key = digest(check(&q.token, 128)?);
        let mut c = a.db().await?;
        let tx = c.transaction().await?;
        let id: Uuid = tx
            .query_opt(
                &format!(
                    "select u.id
        from users u
        join {table} t on t.user_id=u.id
        where t.token_hash=$1
        and u.status='active'
        for
        update of u"
                ),
                &[&key],
            )
            .await?
            .ok_or(INVALID)?
            .get(0);
        if tx.query_opt(&format!("select 1 from {table} where token_hash=$1 and expires_at>now() and used_at is null"),&[&key]).await?.is_none(){return Err(INVALID)}
        tx.execute(
            &format!("update {table} set used_at=now() where user_id=$1 and used_at is null"),
            &[&id],
        )
        .await?;
        if reset {
            let hash = password(q.password, None).await?;
            tx.execute(
                "update users set password_hash=$2,email_verified_at=coalesce(email_verified_at,now()),updated_at=now() where id=$1",
                &[&id, &hash],
            )
            .await?;
            tx.execute(
                "update sessions set revoked_at=now() where user_id=$1",
                &[&id],
            )
            .await?;
        } else {
            tx.execute(
                "update users set email_verified_at=now() where id=$1",
                &[&id],
            )
            .await?;
        }
        tx.commit().await?;
        return Ok(views::notice(say(
            "Đã cập nhật. Bạn có thể đăng nhập.",
            "Updated. You can sign in now.",
        ))
        .into_response());
    }
    if !plausible(&email) {
        return Err(BAD);
    }
    if action == "signin" {
        // A stranger's failed attempts must not lock the owner out. The high
        // shared ceiling only slows guessing spread over many addresses.
        let pair = digest(&format!("{email} {addr}"));
        quota(&a, &pair, "auth.signin", 900, 8).await?;
        quota(&a, &digest(&email), "auth.signin.all", 900, 100).await?;
    } else {
        quota(&a, &digest(&email), "auth.mail", 900, 8).await?;
    }
    match action.as_str() {
        "forgot" | "resend" => send(&a, &email, action == "forgot").await,
        "signup" if open() => {
            let hash = password(q.password, None).await?;
            let mut c = a.db().await?;
            let tx = c.transaction().await?;
            let Some(id) = create(&tx, &email, &hash, None).await? else {
                if optional(&a) {
                    return Err(Failure(
                        StatusCode::CONFLICT,
                        say(
                            "Email này đã có tài khoản. Hãy đăng nhập hoặc lấy lại mật khẩu.",
                            "This email already has an account. Sign in or recover your password.",
                        ),
                    ));
                }
                drop(tx);
                drop(c);
                // Same response as a new account. Only the mailbox owner learns
                // that it exists and sets the password, whoever registered first.
                return send(&a, &email, true).await;
            };
            if optional(&a) {
                let r = session(&tx, &a, id, 2592000).await?;
                tx.commit().await?;
                return Ok(r);
            }
            tx.commit().await?;
            drop(c);
            send(&a, &email, false).await
        }
        "signin" => {
            let mut c = a.db().await?;
            let row = c
                .query_opt(
                    "select id,password_hash,email_verified_at is not null
        from users
        where email_normalized=$1
        and status='active'",
                    &[&email],
                )
                .await?;
            let hash = row.as_ref().map(|r| r.get(1)).unwrap_or_else(|| {
                [
                    "scrypt",
                    "16384",
                    "8",
                    "1",
                    &B64.encode([0; 16]),
                    &B64.encode([0; 64]),
                ]
                .join("$")
            });
            password(q.password, Some(hash.clone())).await?;
            let r = row.ok_or(INVALID)?;
            let id: Uuid = r.get(0);
            if !r.get::<_, bool>(2) && !optional(&a) {
                return Err(Failure(
                    StatusCode::FORBIDDEN,
                    say(
                        "Hãy xác nhận email trước khi đăng nhập.",
                        "Verify your email before signing in.",
                    ),
                ));
            }
            let tx = c.transaction().await?;
            tx.query_opt(
                "select 1 from users where id=$1 and password_hash=$2 for update",
                &[&id, &hash],
            )
            .await?
            .ok_or(INVALID)?;
            let res = session(&tx, &a, id, 2592000).await?;
            tx.commit().await?;
            Ok(res)
        }
        _ => Err(DENIED),
    }
}

pub async fn start(State(a): State<App>) -> Result<Response> {
    if !sso() || !a.origin.starts_with("https:") {
        return Err(DENIED);
    }
    let state = token()?;
    let verifier = token()?;
    let challenge = B64.encode(Sha256::digest(verifier.as_bytes()));
    let mut r = Redirect::to(&format!(
        "https://mail.principles.me/principles/authorize?state={state}&challenge={challenge}"
    ))
    .into_response();
    set(&mut r, &a, FLOW, &format!("{state}.{verifier}"), 600)?;
    Ok(r)
}

#[derive(Deserialize)]
pub struct Callback {
    #[serde(default)]
    state: String,
    #[serde(default)]
    code: String,
    #[serde(default)]
    error: String,
}

#[derive(Deserialize)]
struct Identity {
    subject: String,
    email: String,
}

pub async fn callback(
    State(a): State<App>,
    h: HeaderMap,
    Query(q): Query<Callback>,
) -> Result<Response> {
    let (state, verifier) = cookie(&h, FLOW)
        .and_then(|v| v.split_once('.'))
        .ok_or(DENIED)?;
    if !sso()
        || !a.origin.starts_with("https:")
        || !opaque(state)
        || !opaque(verifier)
        || !opaque(&q.state)
        || !bool::from(state.as_bytes().ct_eq(q.state.as_bytes()))
    {
        return Err(DENIED);
    }
    if !q.error.is_empty() {
        return Err(Failure(
            StatusCode::FORBIDDEN,
            say(
                "Pmail không cho phép tài khoản này đăng nhập Principles. Hãy dùng hộp thư @principles.me đang hoạt động hoặc đăng nhập bằng mật khẩu.",
                "Pmail did not allow this account to sign in to Principles. Use an active @principles.me mailbox or sign in with a password.",
            ),
        ));
    }
    if !opaque(&q.code) {
        return Err(DENIED);
    }
    let Identity { subject, email } = a
        .http
        .post("https://mail.principles.me/login/principles/exchange")
        .bearer_auth(setting("PMAIL_SSO_SECRET")?)
        .timeout(Duration::from_secs(7))
        .json(&json!({"code":q.code,"verifier":verifier}))
        .send()
        .await?
        .error_for_status()?
        .json()
        .await?;
    if !email.ends_with("@principles.me")
        || email.matches('@').count() != 1
        || email.len() <= 14
        || email.len() > 78
        || email.chars().any(|c| c.is_control() || c.is_whitespace())
        || subject.len() > 10
        || !subject
            .parse::<u64>()
            .is_ok_and(|n| n > 0 && n.to_string() == subject)
    {
        return Err(DENIED);
    }
    let me = current(&a, &h).await?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let rows = tx
        .query(
            "select id,pmail_subject,email_normalized,status
        from users
        where pmail_subject=$1 or email_normalized=$2
        for update",
            &[&subject, &email],
        )
        .await?;
    let id = match rows.as_slice() {
        [r] if r.get::<_, &str>(2) == email && r.get::<_, &str>(3) == "active" => {
            let id: Uuid = r.get(0);
            if me.is_some_and(|m| m.user != id) {
                return Err(DENIED);
            }
            if r.get::<_, Option<&str>>(1).is_none() && me.is_some() {
                tx.execute(
                    "update users set pmail_subject=$1,email_verified_at=now() where id=$2",
                    &[&subject, &id],
                )
                .await?;
            } else if r.get::<_, Option<&str>>(1) != Some(&subject) {
                return Err(DENIED);
            }
            id
        }
        [] if me.is_none() && open() => create(
            &tx,
            &email,
            &password(token()?, None).await?,
            Some(&subject),
        )
        .await?
        .ok_or(STALE)?,
        _ => return Err(DENIED),
    };
    let mut res = session(&tx, &a, id, 43200).await?;
    tx.commit().await?;
    set(&mut res, &a, FLOW, "", 0)?;
    Ok(res)
}

pub async fn account(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = require(&a, &h).await?;
    let email: String = a
        .db()
        .await?
        .query_one("select email from users where id=$1", &[&m.user])
        .await?
        .get(0);
    Ok(page(
        "/account",
        say("Tài khoản", "Account"),
        html! {
        p{(email)} @if sso(){a href="/api/auth/pmail/start"{(say("Liên kết Pmail","Link Pmail"))}}
        form method="post"{label{(say("Xác thực lại bằng mật khẩu","Confirm your password")) input type="password" autocomplete="current-password" name="password" required;}
        button name="action" value="export"{(say("Tải dữ liệu cá nhân","Download personal data"))}
        details {summary{(say("Xóa tài khoản","Delete account"))} p{(say("Dữ liệu cá nhân sẽ mất vĩnh viễn. Các bản ghi chung sẽ được giữ lại dưới danh tính ẩn.","Your private data will be erased. Shared records retain an anonymous identity."))}
        label{(say("Nhập DELETE để xác nhận","Type DELETE to confirm")) input name="confirm";} button.danger name="action" value="delete"{(say("Xóa vĩnh viễn","Delete permanently"))}}}
        form method="post" action="/api/auth/signout"{(button(say("Đăng xuất","Sign out")))}
        },
    ))
}

#[derive(Deserialize)]
pub struct Manage {
    action: String,
    password: String,
    confirm: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct AccountRequest {
    password: String,
    confirmation: Option<String>,
    delete_owned_organizations: Option<bool>,
}

pub async fn account_api(
    state: State<App>,
    h: HeaderMap,
    uri: axum::http::Uri,
    Json(q): Json<AccountRequest>,
) -> Result<Response> {
    let action = uri.path().strip_prefix("/api/account/").ok_or(BAD)?;
    if action == "delete" && q.confirmation.as_deref() != Some("DELETE MY ACCOUNT") {
        return Err(BAD);
    }
    if q.delete_owned_organizations == Some(true) {
        return Err(STALE);
    }
    let mut r = manage(
        state,
        h,
        Form(Manage {
            action: action.into(),
            password: q.password,
            confirm: Some("DELETE".into()),
        }),
    )
    .await?;
    if action == "delete" {
        let mut ok = Json(json!({"ok":true})).into_response();
        if let Some(cookie) = r.headers_mut().remove("set-cookie") {
            ok.headers_mut().insert("set-cookie", cookie);
        }
        return Ok(ok);
    }
    Ok(r)
}

pub async fn manage(State(a): State<App>, h: HeaderMap, Form(q): Form<Manage>) -> Result<Response> {
    let m = require(&a, &h).await?;
    quota(&a, &m.user.to_string(), "account", 900, 5).await?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_one(
            "select password_hash,email from users where id=$1 and status='active' for update",
            &[&m.user],
        )
        .await?;
    password(q.password, Some(r.get(0))).await?;
    if q.action == "export" {
        let mut data = json!({"email":r.get::<_,&str>(1)});
        for table in [
            "goals",
            "observations",
            "observation_evidence",
            "evidence_records",
            "problems",
            "problem_evidence",
            "diagnoses",
            "diagnosis_evidence",
            "designs",
            "execution_actions",
            "outcomes",
            "outcome_reflections",
            "reflections",
            "journal_entries",
            "practice_cases",
            "practice_turns",
            "decision_entries",
            "decisions",
            "decision_principles",
            "principles",
            "principle_versions",
            "principle_evidence",
            "principle_learning_revisions",
            "learning_patterns",
            "learning_pattern_cases",
            "ai_suggestions",
            "ai_suggestion_evidence",
            "activity_events",
        ] {
            data[table] = tx
                .query_one(
                    &format!(
                        "select coalesce(jsonb_agg(t),'[]') from {table} t where workspace_id=$1"
                    ),
                    &[&m.space],
                )
                .await?
                .get(0);
        }
        return Ok((
            [(
                "content-disposition",
                "attachment; filename=principles.json",
            )],
            axum::Json(data),
        )
            .into_response());
    }
    if q.action != "delete" || q.confirm.as_deref() != Some("DELETE") {
        return Err(DENIED);
    }
    if tx
        .query_opt(
            "select 1
        from workspace_memberships m
        join workspaces w on w.id=m.workspace_id
        where m.user_id=$1
        and m.role='owner'
        and w.kind='organization'
        limit 1",
            &[&m.user],
        )
        .await?
        .is_some()
    {
        return Err(Failure(
            StatusCode::CONFLICT,
            say(
                "Hãy chuyển quyền sở hữu hoặc xóa tổ chức của bạn trong trang Tổ chức trước.",
                "Transfer or delete your organizations on the Organization page first.",
            ),
        ));
    }
    one(tx
        .execute(
            "delete from workspaces where id=$1 and created_by_user_id=$2 and kind='personal'",
            &[&m.space, &m.user],
        )
        .await?)?;
    for table in [
        "sessions",
        "email_verification_tokens",
        "password_reset_tokens",
    ] {
        tx.execute(&format!("delete from {table} where user_id=$1"), &[&m.user])
            .await?;
    }
    tx.execute(
        "delete from organization_invitations where email_normalized=(select email_normalized from users where id=$1)",
        &[&m.user],
    )
    .await?;
    tx.execute("update users
        set email=$2,email_normalized=$2,password_hash='disabled',status='disabled',pmail_subject=null,email_verified_at=null
        where id=$1",&[&m.user,&format!("{}@deleted.invalid",Uuid::new_v4())]).await?;
    tx.commit().await?;
    let mut res = Redirect::to("/").into_response();
    set(&mut res, &a, LOGIN, "", 0)?;
    Ok(res)
}
