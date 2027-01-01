use super::*;
const SAVE: &str = "/api/workbench";
const MAX: usize = 32000;
#[derive(Deserialize, Default)]
pub struct Draft {
    from: Option<Uuid>,
    principle: Option<Uuid>,
    space: Option<Uuid>,
    share: Option<Uuid>,
}

fn text<'a>(r: &'a Row, k: &str) -> &'a str {
    r.get::<_, Option<&str>>(k).unwrap_or_default()
}

fn version(r: &Row) -> Markup {
    html! {(record(r))(hidden("version",text(r,"version")))}
}

fn kind(k: &str) -> Markup {
    html! {label{(say("Loại ghi chép","Entry type")) select name="kind"{option value="note"{(say("Ghi chú","Note"))}option value="error" selected[k=="error"]{(say("Nhật ký lỗi","Error log"))}}}}
}

fn entry(body: &str, lesson: &str, k: &str) -> Markup {
    html! {
     (area("body",say("Điều bạn muốn ghi lại","What would you like to record?"),body,MAX))(kind(k))
     label{(say("Bài học (tuỳ chọn)","Lesson (optional)")) textarea name="lesson" maxlength="3000"{ "\n"(lesson)}}
     (button(say("Lưu phản tư","Save reflection")))
    }
}

pub fn reflect(body: &str) -> Markup {
    html! {details{summary{(say("Đưa vào Phản tư","Take to Reflection"))}
    @if body.chars().count()>MAX{p role="alert"{(say("Nội dung vượt 32.000 ký tự. Hãy chia thành nhiều ghi chú trước khi lưu.","This exceeds 32,000 characters. Split it into several entries before saving."))}}
    form method="post" action=(SAVE){(hidden("action","note"))(entry(body,"","note"))}}}
}

#[derive(Deserialize)]
pub struct Older {
    before: Option<Uuid>,
    show: Option<Show>,
}
#[derive(Deserialize, Clone, Copy, PartialEq)]
#[serde(rename_all = "lowercase")]
enum Show {
    Lesson,
    Error,
}
const PAGE: usize = 30;

/// The start of a long post, cut between words, or nothing when it is short.
fn opening(body: &str) -> Option<String> {
    let lines = body.lines().take(9).count();
    if body.chars().count() <= 600 && lines <= 8 {
        return None;
    }
    let head: String = body.lines().take(8).collect::<Vec<_>>().join("\n");
    let head: String = head.chars().take(420).collect();
    let cut = head.rfind(char::is_whitespace).filter(|n| *n > 200);
    Some(head[..cut.unwrap_or(head.len())].trim_end().to_owned())
}

/// How long ago, the way a timeline says it. Older posts show their date.
pub fn ago(seconds: i64, date: &str) -> String {
    let count = |n: i64, vi: &str, en: &str| {
        let unit = if say("vi", "en") == "vi" {
            vi.to_owned()
        } else {
            format!("{en}{} ago", if n == 1 { "" } else { "s" })
        };
        format!("{n} {unit}")
    };
    match seconds {
        ..60 => say("Vừa xong", "Just now").into(),
        60..3600 => count(seconds / 60, "phút", "minute"),
        3600..86400 => count(seconds / 3600, "giờ", "hour"),
        86400..604800 => count(seconds / 86400, "ngày", "day"),
        _ => date.to_owned(),
    }
}

/// The given name comes last in Vietnamese, so its letter stands for the person.
pub fn avatar(name: &str) -> Markup {
    let letter = name
        .split_whitespace()
        .last()
        .and_then(|w| w.chars().find(|c| c.is_alphanumeric()))
        .map(|c| c.to_uppercase().to_string());
    html! {span.avatar aria-hidden="true"{(letter.unwrap_or_default())}}
}

/// The name on the person's own pages: chosen by them, or the start of their email.
pub async fn display_name(c: &impl tokio_postgres::GenericClient, m: Member) -> Result<String> {
    Ok(c.query_one(
        "select case when w.name='Personal' then split_part(u.email,'@',1) else w.name end
        from workspaces w join users u on u.id=$2 where w.id=$1",
        &[&m.space, &m.user],
    )
    .await?
    .get(0))
}

fn post(r: &Row, name: &str) -> Markup {
    let id = r.get::<_, Uuid>("id");
    let (body, lesson) = (text(r, "body"), text(r, "lesson"));
    let act = |action: &str, content: Markup| {
        html! {form method="post" action=(SAVE){(hidden("action",action))(version(r))(content)}}
    };
    html! {article.post{
        (avatar(name))
        div{
            p{b{(name)} " " time title=(text(r,"stamp")){(ago(r.get("age"),text(r,"date")))}
                @if text(r,"kind")=="error"{" " span.tag{(say("Nhật ký lỗi","Error log"))}}}
            @if let Some(head)=opening(body){details.more{summary{span{(head)"… "}b.show{(say("Xem thêm","See more"))}b.hide{(say("Thu gọn","See less"))}}p{(body)}}}
            @else{p{(body)}}
            @if !lesson.is_empty(){div.reply{(avatar(name))p{b{(say("Bài học","Lesson"))} " " (lesson)}}}
            div.row.acts{
                a href=(format!("/today?note={id}")){(say("Phân tích","Analyze"))}
                a href=(format!("/principles?from={id}")){(say("Tạo nguyên tắc","Create a principle"))}
                @if lesson.is_empty(){details{summary{(say("Bài học","Lesson"))}
                    div.reply{(avatar(name))(act("lesson",html!{textarea name="lesson" required rows="2" maxlength="3000" aria-label=(say("Bài học","Lesson")) placeholder=(say("Bạn rút ra điều gì?","What did you learn?")){}
                        (button(say("Lưu bài học","Save lesson")))}))}}}
            }
            details.options{summary title=(say("Tuỳ chọn","Options")) aria-label=(say("Tuỳ chọn","Options")){"⋯"}
                a href=(format!("/practice?from={id}")){(say("Luyện tập tình huống này","Practice this situation"))}
                details{summary{(say("Chỉnh sửa","Edit"))}(act("edit",entry(body,lesson,text(r,"kind"))))}
                details{summary{(say("Xóa","Delete"))}(act("remove",html!{button.danger{(say("Xác nhận xóa","Confirm deletion"))}}))}
            }
        }
    }}
}

/// The journal reads like a personal profile with a timeline. Nobody else can open it.
pub async fn journal(
    State(a): State<App>,
    h: HeaderMap,
    Query(q): Query<Older>,
) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let me = c
        .query_one(
            "select case when w.name='Personal' then split_part(u.email,'@',1) else w.name end,
        (select left(desired_state,200) from goals where workspace_id=w.id and status='chosen' order by created_at desc limit 1),
        count(j.id),count(j.id) filter (where j.lesson<>''),count(j.id) filter (where j.kind='error')
        from workspaces w join users u on u.id=$2 left join journal_entries j on j.workspace_id=w.id
        where w.id=$1 group by w.id,u.id",
            &[&m.space, &m.user],
        )
        .await?;
    let name: &str = me.get(0);
    let goal: Option<&str> = me.get(1);
    let (lessons, errors) = (q.show == Some(Show::Lesson), q.show == Some(Show::Error));
    let mut rows = c
        .query(
            "select id,xmin::text as version,body,kind,lesson,to_char(at,'DD/MM/YYYY, HH24:MI') as stamp,
        floor(extract(epoch from now()-created_at))::bigint as age,
        to_char(at,case when extract(year from at)=extract(year from now() at time zone 'Asia/Ho_Chi_Minh') then $6 else $6||', YYYY' end) as date
        from (select *,created_at at time zone 'Asia/Ho_Chi_Minh' as at,xmin from journal_entries) j
        where workspace_id=$1
        and ($2::uuid is null or (created_at,id)<(select created_at,id from journal_entries where workspace_id=$1 and id=$2))
        and (not $4 or lesson<>'') and (not $5 or kind='error')
        order by created_at desc,id desc
        limit $3",
            &[
                &m.space,
                &q.before,
                &(PAGE as i64 + 1),
                &lessons,
                &errors,
                &say("FMDD \"tháng\" FMMM", "FMDD FMMonth"),
            ],
        )
        .await?;
    let more = rows.len() > PAGE;
    rows.truncate(PAGE);
    let last = rows.last().filter(|_| more).map(|r| r.get::<_, Uuid>("id"));
    let base = match q.show {
        Some(Show::Lesson) => "/reflection?show=lesson",
        Some(Show::Error) => "/reflection?show=error",
        None => "/reflection",
    };
    let first = q.before.is_none();
    Ok(views::bare(
        "/reflection",
        html! {
        div.profile{
            (avatar(name))
            div{
                h1{(name)}
                @if let Some(goal)=goal{p{(say("Đang theo đuổi: ","Working toward: "))a href="/me"{(goal)}}}
                details{summary{(say("Đổi tên","Change name"))}form method="post" action=(SAVE){(hidden("action","name"))
                    input name="title" required maxlength="80" autocomplete="name" aria-label=(say("Tên của bạn","Your name")) value=(name);
                    (button(say("Lưu tên","Save name")))}}
            }
        }
        @if first{form.compose method="post" action=(SAVE){(hidden("action","note"))
            (avatar(name))
            div{
                textarea name="body" required rows="2" maxlength=(MAX) aria-label=(say("Bài viết mới","New post")) placeholder=(say("Bạn đang nghĩ gì?","What is on your mind?")){}
                details{summary{(say("Thêm bài học","Add a lesson"))}textarea name="lesson" rows="2" maxlength="3000" aria-label=(say("Bài học","Lesson")) placeholder=(say("Bạn rút ra điều gì?","What did you learn?")){}}
                div.row{
                    span.muted{(say("Chỉ mình bạn thấy","Only you can see this"))}
                    div.pick.end role="radiogroup" aria-label=(say("Loại ghi chép","Entry type")){
                        @for (value,label) in [("note",say("Ghi chú","Note")),("error",say("Nhật ký lỗi","Error log"))]{label{input type="radio" name="kind" value=(value) checked[value=="note"];span{(label)}}}
                    }
                    (button(say("Đăng","Post")))
                }
            }
        }}
        div.tabs role="navigation" aria-label=(say("Lọc bài viết","Filter posts")){
            a.current[q.show.is_none()] href="/reflection"{(say("Tất cả","All"))" "(me.get::<_,i64>(2))}
            a.current[lessons] href="/reflection?show=lesson"{(say("Có bài học","With a lesson"))" "(me.get::<_,i64>(3))}
            a.current[errors] href="/reflection?show=error"{(say("Nhật ký lỗi","Error log"))" "(me.get::<_,i64>(4))}
        }
        div.feed{
            @if rows.is_empty(){p{(match q.show{
                Some(Show::Lesson)=>say("Chưa có bài nào kèm bài học. Mở một bài và bấm Bài học.","No post has a lesson yet. Open a post and choose Lesson."),
                Some(Show::Error)=>say("Chưa có nhật ký lỗi nào.","No error log yet."),
                None=>say("Chưa có bài viết nào. Bắt đầu bằng một việc vừa xảy ra hôm nay.","No posts yet. Start with something that happened today."),
            })}}
            @for r in &rows{(post(r,name))}
        }
        div.row{
        @if !first{a href=(base){(say("Về bài mới nhất","Latest posts"))}}
        @if let Some(id)=last{a href=(format!("{base}{}before={id}",if q.show.is_some(){"&"}else{"?"})){(say("Bài cũ hơn","Older posts"))}}
        }
        },
    ))
}

async fn source(c: &Client, m: Member, q: &Draft) -> Result<String> {
    if let Some(id) = q.from {
        return Ok(c
            .query_opt(
                " select body from journal_entries where workspace_id=$1 and id=$2",
                &[&m.space, &id],
            )
            .await?
            .ok_or(STALE)?
            .get(0));
    }
    Ok(String::new())
}

pub async fn principles(
    State(a): State<App>,
    h: HeaderMap,
    Query(q): Query<Draft>,
) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let s = decisions::scope(&**c, m, q.space, false).await?;
    let org = s.org.is_some();
    let tabs = decisions::tabs(&**c, m, &s, "/principles").await?;
    let context = source(&c, m, &q).await?;
    // Sharing copies the person's own wording into a form they send themselves.
    let shared = match q.share.filter(|_| org) {
        Some(id) => c
            .query_opt(
                "select rule,rationale from principles where workspace_id=$1 and id=$2 and acceptance_state in ('accepted','revised')",
                &[&m.space, &id],
            )
            .await?
            .map(|r| (r.get::<_, String>(0), r.get::<_, Option<String>>(1).unwrap_or_default()))
            .unwrap_or_default(),
        None => Default::default(),
    };
    let records = decisions::active_principles(&**c, s.space).await?;
    let name = display_name(&**c, m).await?;
    let orgs = if org {
        vec![]
    } else {
        decisions::spaces(&**c, m).await?
    };
    let rules = c
        .query(
            "select id,trigger,rule,rationale,lifecycle_state,xmin::text as version
        from principles
        where workspace_id=$1
        and acceptance_state in ('accepted','revised')
        order by lifecycle_state='retired',updated_at desc",
            &[&s.space],
        )
        .await?;
    let pending=c.query("select id,trigger,rule,rationale from principles where workspace_id=$1 and acceptance_state='pending' order by created_at desc",&[&s.space]).await?;
    let history = c
        .query(
            "select principle_id,previous_rule,previous_rationale,reason
        from principle_versions
        where workspace_id=$1
        order by created_at desc",
            &[&s.space],
        )
        .await?;
    let decisions = c
        .query(
            "select id,principle_rule,situation,expected,outcome,adherence
        from decision_entries
        where workspace_id=$1
        order by created_at desc",
            &[&s.space],
        )
        .await?;
    Ok(views::quiet(
        "/principles",
        if org {
            say("Nguyên tắc chung", "Shared principles")
        } else {
            say("Nguyên tắc của tôi", "My principles")
        },
        html! {
        (tabs)
        form.compose method="post" action=(SAVE){(hidden("action","principle"))(s.hidden())
            (avatar(&name))
            div{
                @if let Some(origin)=q.from.filter(|_|!org){(hidden("origin",origin))blockquote{(context)}}
                label{span.sr{(say("Nguyên tắc mới","New principle"))}input name="title" required maxlength="1500" placeholder=(say("Viết một nguyên tắc…","Write a principle…")) value=(shared.0);}
                details open[!shared.1.is_empty()]{summary{(say("Thêm giải thích","Add an explanation"))}textarea name="body" rows="2" maxlength="3000" aria-label=(say("Giải thích","Explanation")) placeholder=(say("Vì sao nguyên tắc này đáng giữ?","Why is this worth keeping?")){"\n"(shared.1)}}
                div.row{
                    span.muted{@if let Some(org)=&s.org{(org)(say(" sẽ cùng thấy"," will see this"))}@else{(say("Chỉ mình bạn thấy","Only you can see this"))}}
                    span.end{(button(if !s.manager{say("Gửi để duyệt","Send for approval")}else if org{say("Lưu cho cả tổ chức","Save for the organization")}else{say("Lưu nguyên tắc","Save principle")}))}
                }
            }
        }
        @for candidate in pending{
            article{
            div.bar{(lead(text(&candidate,"trigger"),text(&candidate,"rule"),text(&candidate,"rationale")))
            span.state.due{(if org{say("Chờ duyệt","Pending")}else{say("AI đề xuất, chưa áp dụng","Suggested by AI, not applied")})}}
            @if org{@if s.manager{form method="post" action=(SAVE){(s.hidden())(record(&candidate))
                div.row{button name="action" value="approve"{(say("Duyệt","Approve"))}
                button.secondary name="action" value="reject"{(say("Từ chối","Reject"))}}
            }}}@else{
            form method="post" action="/api/people/principles/review"{
                (hidden("principleId",candidate.get::<_,Uuid>(0)))
                button name="action" value="accept"{(say("Chấp nhận","Accept"))}
                button.secondary name="action" value="reject"{(say("Bỏ đề xuất","Reject suggestion"))}
            }
            details{summary{(say("Chỉnh sửa trước khi lưu","Edit before saving"))}
              form method="post" action="/api/people/principles/review"{
                (hidden("principleId",candidate.get::<_,Uuid>(0)))(hidden("action","revise"))
                (area("trigger",say("Khi nào","When"),text(&candidate,"trigger"),800))
                (area("rule",say("Nguyên tắc","Principle"),text(&candidate,"rule"),800))
                (area("rationale",say("Lý do","Rationale"),text(&candidate,"rationale"),1000))
                (button(say("Lưu thay đổi","Save changes")))
              }
            }}}
        }
        @if !rules.is_empty(){(views::search(say("Tìm nguyên tắc","Search principles")))}
        @let here=if org{format!("/today?space={}&",s.space)}else{"/today?".into()};
        div.feed{@for r in rules{@let id=r.get::<_,Uuid>("id");@let rule=text(&r,"rule");
        article.post.solo data-result{div{
        (lead(if text(&r,"trigger")==rule{""}else{text(&r,"trigger")},rule,text(&r,"rationale")))
        div.row.acts{
        @if let Some(p)=records.iter().find(|p|p.id==id){
            a href=(format!("{here}principle={id}")){(say("Áp dụng","Apply"))}
            @if !org{a href=(format!("/practice?principle={id}")){(say("Luyện tập","Practice"))}}
            @if p.used>0{a.end href=(format!("{here}used={id}")){(p.record())}}@else{span.muted.end{(p.record())}}
        }@else if text(&r,"lifecycle_state")=="retired"{span.muted.end{(say("Đã ngừng áp dụng","Retired"))}}
        }
        @if s.manager||history.iter().any(|v|v.get::<_,Uuid>(0)==id){@let label=if s.manager{say("Chỉnh sửa và xem lịch sử","Edit and view history")}else{say("Xem lịch sử","View history")};details.options{summary title=(label) aria-label=(label){"⋯"}
        @if s.manager{form method="post" action=(SAVE){(hidden("action","revise"))(s.hidden())(version(&r))
        label{(say("Nguyên tắc","Principle")) input name="title" maxlength="1500" required value=(rule);}
        label{(say("Giải thích","Explanation")) textarea name="body" maxlength="3000"{"\n"(text(&r,"rationale"))}}
        (field("extra",say("Lý do thay đổi","Reason for change")))
        select name="kind"{@for (v,t) in [("testing",say("Đang thử","Testing")),("trusted",say("Tin dùng","Trusted")),("challenged",say("Cần xem xét","Challenged")),("retired",say("Ngừng áp dụng","Retire"))]{option value=(v) selected[text(&r,"lifecycle_state")==v]{(t)}}}
        (button(say("Lưu phiên bản","Save revision")))}}
        @if !orgs.is_empty(){p{(say("Chia sẻ một bản sao với tổ chức: ","Share a copy with an organization: "))@for (space,name,_) in &orgs{a href=(format!("/principles?space={space}&share={id}")){(name)}" "}}}
        @for v in &history{@if v.get::<_,Uuid>(0)==id{blockquote{(text(v,"previous_rule"))"\n"(text(v,"previous_rationale"))"\n"(text(v,"reason"))}}}
        }}
        }}}}
        @if !decisions.is_empty(){details{summary{(say("Quyết định ghi trước đây","Earlier decisions"))}
        @for r in decisions{article{p{(text(&r,"situation"))}(line(say("Dựa trên","Based on"),text(&r,"principle_rule")))(line(say("Kỳ vọng","Expected"),text(&r,"expected")))
        @if text(&r,"outcome").is_empty(){form method="post" action=(SAVE){(hidden("action","review"))(record(&r))(field("body",say("Kết quả thực tế","Actual outcome")))
        select name="kind"{option value="followed"{(say("Đã áp dụng","Followed"))}option value="partly"{(say("Một phần","Partly"))}option value="departed"{(say("Đã làm khác","Departed"))}}(button(say("Ghi nhận kết quả","Record outcome")))}}@else{(line(say("Kết quả","Outcome"),html!{p{(match text(&r,"adherence"){"followed"=>say("Đã áp dụng","Followed"),"partly"=>say("Áp dụng một phần","Partly followed"),_=>say("Đã làm khác","Departed")})". "(text(&r,"outcome"))}}))}}}}}
        },
    ))
}

#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
enum Action {
    Note,
    Edit,
    Remove,
    Principle,
    Revise,
    Decide,
    Review,
    Case,
    Approve,
    Reject,
    /// Add what was learned to an existing entry.
    Lesson,
    /// The name shown on the person's own timeline.
    Name,
}

#[derive(Deserialize)]
pub struct Edit {
    action: Action,
    /// Shared principles belong to an organization the person is in.
    #[serde(default)]
    space: Option<Uuid>,
    id: Option<Uuid>,
    origin: Option<Uuid>,
    #[serde(default)]
    version: String,
    #[serde(default)]
    kind: String,
    #[serde(default)]
    title: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    extra: String,
    #[serde(default)]
    lesson: String,
}

#[derive(Deserialize)]
#[serde(
    tag = "action",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Mutation {
    JournalCreate {
        kind: String,
        body: String,
        lesson: String,
    },
    JournalUpdate {
        id: Uuid,
        version: String,
        kind: String,
        body: String,
        lesson: String,
    },
    JournalDelete {
        id: Uuid,
        version: String,
    },
    PrincipleAdd {
        title: String,
        #[serde(default)]
        description: String,
        origin: Option<Uuid>,
    },
    PrincipleCreate {
        trigger: String,
        rule: String,
        rationale: String,
        origin: Option<Uuid>,
    },
    PrincipleEdit {
        id: Uuid,
        version: String,
        title: String,
        #[serde(default)]
        description: String,
    },
    PrincipleRevise {
        id: Uuid,
        version: String,
        trigger: String,
        rule: String,
        rationale: String,
        reason: String,
        state: String,
    },
    DecisionCreate {
        principle_id: Uuid,
        situation: String,
        expected: String,
    },
    DecisionReview {
        id: Uuid,
        outcome: String,
        adherence: String,
    },
}

impl Mutation {
    fn edit(self) -> Result<(Edit, Option<String>, bool)> {
        use Mutation::*;
        let mut trigger = None;
        let mut simple = false;
        let base = Edit {
            action: Action::Note,
            space: None,
            id: None,
            origin: None,
            kind: String::new(),
            version: String::new(),
            title: String::new(),
            body: String::new(),
            extra: String::new(),
            lesson: String::new(),
        };
        let edit = match self {
            JournalCreate { kind, body, lesson } => Edit {
                kind,
                body,
                lesson,
                ..base
            },
            JournalUpdate {
                id,
                version,
                kind,
                body,
                lesson,
            } => Edit {
                action: Action::Edit,
                id: Some(id),
                version,
                kind,
                body,
                lesson,
                ..base
            },
            JournalDelete { id, version } => Edit {
                action: Action::Remove,
                id: Some(id),
                version,
                ..base
            },
            PrincipleAdd {
                title,
                description,
                origin,
            } => Edit {
                action: Action::Principle,
                title,
                body: description,
                origin,
                ..base
            },
            PrincipleCreate {
                trigger: t,
                rule,
                rationale,
                origin,
            } => {
                check(&t, 500)?;
                trigger = Some(t);
                Edit {
                    action: Action::Principle,
                    title: rule,
                    body: rationale,
                    origin,
                    ..base
                }
            }
            PrincipleEdit {
                id,
                version,
                title,
                description,
            } => {
                simple = true;
                Edit {
                    action: Action::Revise,
                    id: Some(id),
                    version,
                    title,
                    body: description,
                    ..base
                }
            }
            PrincipleRevise {
                id,
                version,
                trigger: t,
                rule,
                rationale,
                reason,
                state,
            } => {
                check(&t, 500)?;
                check(&reason, 2000)?;
                trigger = Some(t);
                Edit {
                    action: Action::Revise,
                    id: Some(id),
                    version,
                    title: rule,
                    body: rationale,
                    extra: reason,
                    kind: state,
                    ..base
                }
            }
            DecisionCreate {
                principle_id,
                situation,
                expected,
            } => Edit {
                action: Action::Decide,
                id: Some(principle_id),
                body: situation,
                extra: expected,
                ..base
            },
            DecisionReview {
                id,
                outcome,
                adherence,
            } => Edit {
                action: Action::Review,
                id: Some(id),
                body: outcome,
                kind: adherence,
                ..base
            },
        };
        Ok((edit, trigger, simple))
    }
}

pub async fn write(
    State(a): State<App>,
    h: HeaderMap,
    input: Payload<Edit, Mutation>,
) -> Result<Response> {
    let api = matches!(input, Payload::Json(_));
    let (f, trigger, simple) = match input {
        Payload::Form(f) => (f, None, false),
        Payload::Json(q) => q.edit()?,
    };
    let saved = match f.action {
        Action::Note | Action::Case | Action::Principle | Action::Decide | Action::Name => {
            Uuid::new_v4()
        }
        _ => f.id.ok_or(BAD)?,
    };
    match f.action {
        Action::Note | Action::Edit if !matches!(f.kind.as_str(), "note" | "error") => {
            return Err(BAD);
        }
        Action::Review if !matches!(f.kind.as_str(), "followed" | "partly" | "departed") => {
            return Err(BAD);
        }
        Action::Edit | Action::Remove | Action::Revise | Action::Lesson
            if f.version.is_empty()
                || f.version.len() > 10
                || !f.version.bytes().all(|c| c.is_ascii_digit()) =>
        {
            return Err(BAD);
        }
        _ => {}
    }
    let m = auth::require(&a, &h).await?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let s = decisions::scope(&*tx, m, f.space, true).await?;
    let org = s.org.is_some();
    // Only principles are shared. Every other record stays personal.
    if org {
        match f.action {
            Action::Principle if f.origin.is_none() => {}
            Action::Revise | Action::Approve | Action::Reject if s.manager => {}
            _ => return Err(DENIED),
        }
    } else if matches!(f.action, Action::Approve | Action::Reject) {
        return Err(BAD);
    }
    let w = s.space;
    let id = || f.id.ok_or(BAD);
    let body = f.body.replace("\r\n", "\n");
    if !matches!(
        f.action,
        Action::Remove
            | Action::Principle
            | Action::Revise
            | Action::Approve
            | Action::Reject
            | Action::Lesson
            | Action::Name
    ) {
        check(&body, MAX)?;
    }
    if body.chars().count() > MAX
        || f.lesson.chars().count() > 3000
        || f.extra.chars().count() > 3000
    {
        return Err(BAD);
    }
    match f.action {
        Action::Case if f.extra.chars().count() > 500 => return Err(BAD),
        Action::Principle | Action::Revise if body.chars().count() > 3000 => return Err(BAD),
        Action::Decide | Action::Review if body.chars().count() > 3000 => return Err(BAD),
        Action::Revise
            if !simple
                && !matches!(
                    f.kind.as_str(),
                    "testing" | "trusted" | "retired" | "challenged"
                ) =>
        {
            return Err(BAD);
        }
        _ => {}
    }
    let mut dest = "/principles";
    let n = match f.action {
        Action::Lesson => {
            dest = "/reflection";
            tx.execute(
                "update journal_entries set lesson=$3,updated_at=now()
        where workspace_id=$1 and id=$2 and xmin::text=$4",
                &[&w, &id()?, &check(f.lesson.trim(), 3000)?, &f.version],
            )
            .await?
        }
        Action::Name => {
            dest = "/reflection";
            let name = check(f.title.trim(), 80)?;
            if name.chars().any(char::is_control) {
                return Err(BAD);
            }
            tx.execute(
                "update workspaces set name=$2,updated_at=now() where id=$1 and kind='personal'",
                &[&w, &name],
            )
            .await?
        }
        Action::Note | Action::Edit => {
            dest = "/reflection";
            if matches!(f.action, Action::Note) {
                tx.execute(
                    "insert into journal_entries(workspace_id,kind,body,lesson,id)
        values($1,$2,$3,nullif($4,''),$5)",
                    &[&w, &f.kind, &body, &f.lesson, &saved],
                )
                .await?
            } else {
                tx.execute(
                    "update journal_entries
        set kind=$2,body=$3,lesson=nullif($4,''),updated_at=now()
        where workspace_id=$1
        and id=$5
        and xmin::text=$6",
                    &[&w, &f.kind, &body, &f.lesson, &id()?, &f.version],
                )
                .await?
            }
        }
        Action::Remove => {
            dest = "/reflection";
            tx.execute(
                "delete from journal_entries where workspace_id=$1 and id=$2 and xmin::text=$3",
                &[&w, &id()?, &f.version],
            )
            .await?
        }
        Action::Principle => {
            check(&f.title, 1500)?;
            tx.execute("insert into principles(workspace_id,created_by_user_id,trigger,rule,rationale,lifecycle_state,acceptance_state,origin_journal_entry_id,id)
        values($1,$2,$7,$3,nullif($4,''),case when $8 then 'testing' else 'candidate' end,case when $8 then 'accepted' else 'pending' end,$5,$6)",&[&w,&m.user,&f.title,&body,&f.origin,&saved,&trigger.as_ref().unwrap_or(&f.title),&s.manager]).await?
        }
        Action::Revise => {
            check(&f.title, 1500)?;
            if !simple {
                check(&f.extra, 3000)?;
            }
            let id = id()?;
            tx.execute("with v as (insert into principle_versions(workspace_id,principle_id,previous_trigger,previous_rule,previous_rationale,previous_state,revised_trigger,revised_rule,revised_rationale,revised_state,reason)
        select workspace_id,id,trigger,rule,rationale,lifecycle_state,coalesce($8,case when trigger=rule then $4 else trigger end),$4,nullif($5,''),coalesce(nullif($6,''),lifecycle_state),$7
        from principles
        where workspace_id=$1
        and id=$2
        and xmin::text=$3
        and acceptance_state in ('accepted','revised')
        for
        update
        returning *)
        update principles p
        set trigger=v.revised_trigger,rule=v.revised_rule,rationale=v.revised_rationale,lifecycle_state=v.revised_state,acceptance_state='revised',updated_at=now()
        from v
        where p.id=v.principle_id
        and p.workspace_id=v.workspace_id",&[&w,&id,&f.version,&f.title,&body,&f.kind,&f.extra,&trigger]).await?
        }
        Action::Approve | Action::Reject => {
            let approve = matches!(f.action, Action::Approve);
            tx.execute(
                "update principles set acceptance_state=case when $3 then 'accepted' else 'rejected' end,
        lifecycle_state=case when $3 then 'testing' else 'retired' end,updated_at=now()
        where workspace_id=$1 and id=$2 and acceptance_state='pending'",
                &[&w, &id()?, &approve],
            )
            .await?
        }
        Action::Decide => {
            check(&f.extra, 3000)?;
            tx.execute("insert into decision_entries(workspace_id,principle_id,principle_trigger,principle_rule,situation,expected,id)
        select workspace_id,id,trigger,rule,$3,$4,$5
        from principles
        where workspace_id=$1
        and id=$2
        and acceptance_state in ('accepted','revised')
        and lifecycle_state<>'retired'",&[&w,&id()?,&body,&f.extra,&saved]).await?
        }
        Action::Review => {
            tx.execute(
                "update decision_entries
        set outcome=$3,adherence=$4,reviewed_at=now()
        where workspace_id=$1
        and id=$2
        and reviewed_at is null",
                &[&w, &id()?, &body, &f.kind],
            )
            .await?
        }
        Action::Case => {
            dest = "/practice";
            tx.execute(
                "insert into practice_cases(id,workspace_id,situation,goal)
        values($4,$1,$2,nullif($3,''))",
                &[&w, &body, &f.extra, &saved],
            )
            .await?
        }
    };
    one(n)?;
    let event = match f.action {
        Action::Principle if s.manager => "principle.added",
        Action::Principle => "principle.proposed",
        Action::Approve => "principle.approved",
        Action::Reject => "principle.rejected",
        _ => "principle.revised",
    };
    decisions::log(&*tx, w, m.user, event, Some(saved)).await?;
    tx.commit().await?;
    Ok(if api {
        Json(json!({"id":saved})).into_response()
    } else {
        Redirect::to(&s.link(dest)).into_response()
    })
}

pub async fn practice(
    State(a): State<App>,
    h: HeaderMap,
    Query(q): Query<Draft>,
) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let context = source(&c, m, &q).await?;
    let goal: String = if let Some(id) = q.principle {
        c.query_opt(
            "select rule
        from principles
        where workspace_id=$1
        and id=$2
        and acceptance_state in ('accepted','revised')",
            &[&m.space, &id],
        )
        .await?
        .ok_or(STALE)?
        .get(0)
    } else {
        String::new()
    };
    let cases = c
        .query(
            "select id,situation,goal
        from practice_cases
        where workspace_id=$1
        order by updated_at desc",
            &[&m.space],
        )
        .await?;
    let turns = c
        .query(
            "select id,case_id,parent_id,reply,counterpart
        from practice_turns
        where workspace_id=$1
        order by created_at",
            &[&m.space],
        )
        .await?;
    Ok(page(
        "/practice",
        say("Luyện tập", "Practice"),
        html! {
        a href="/organization#practice"{(say("Luyện tập hai người","Practice with a partner"))}
        form method="post" action=(SAVE){(hidden("action","case"))(area("body",say("Tình huống","Scenario"),&context,MAX))
        label{(say("Mục tiêu (tuỳ chọn)","Goal (optional)")) textarea name="extra" rows="2" maxlength="500"{"\n"(&goal)}}@if goal.chars().count()>500{p{(say("Hãy rút gọn mục tiêu còn tối đa 500 ký tự.","Shorten your goal to 500 characters."))}}(button(say("Lưu tình huống","Save scenario")))}
        @for r in cases{@let id=r.get::<_,Uuid>(0);@let s=text(&r,"situation");
        article{
        @if s.chars().count()>160{p{(s.chars().take(160).collect::<String>())"…"} details{summary{(say("Xem toàn bộ tình huống","Show full scenario"))}p{(s)}}}@else{p{(s)}}
        @if !text(&r,"goal").is_empty(){(line(say("Mục tiêu","Goal"),text(&r,"goal")))}
        @if !turns.iter().any(|t|t.get::<_,Uuid>(1)==id){form method="post" action="/api/practice"{(record(&r))(button(say("Bắt đầu mô phỏng","Start simulation")))}}
        @for t in &turns{@if t.get::<_,Uuid>(1)==id{
        @if let Some(parent)=t.get::<_,Option<Uuid>>(2){
        @if let Some(previous)=turns.iter().find(|p|p.get::<_,Uuid>(0)==parent){(line(say("Trả lời cho","In reply to"),text(previous,"counterpart")))}
        (line(say("Bạn","You"),text(t,"reply")))
        form method="post" action="/api/practice"{(record(&r))(hidden("coach",t.get::<_,Uuid>(0)))(button(say("Nhận góp ý","Get feedback")))}
        }
        (line(say("AI đóng vai","AI as the other"),text(t,"counterpart")))
        form method="post" action="/api/practice"{(record(&r))(hidden("parent",t.get::<_,Uuid>(0)))(area("reply",say("Câu trả lời của bạn","Your reply"),"",2000))(button(say("Thử trả lời","Try a reply")))}
        }}
        }}
        },
    ))
}

#[derive(Deserialize)]
pub struct Turn {
    id: Uuid,
    parent: Option<Uuid>,
    coach: Option<Uuid>,
    reply: Option<String>,
}

#[derive(Deserialize)]
pub struct CaseQuery {
    case: Option<Uuid>,
}
pub async fn cases(
    State(a): State<App>,
    h: HeaderMap,
    Query(f): Query<CaseQuery>,
) -> Result<Json<Value>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    if let Some(id) = f.case {
        let turns=c.query_opt(r#"select coalesce((select json_agg(json_build_object('id',id,'parentId',parent_id,'reply',reply,'counterpart',counterpart) order by created_at,id) from practice_turns where workspace_id=$1 and case_id=$2),'[]') from practice_cases where workspace_id=$1 and id=$2"#,&[&m.space,&id]).await?.ok_or(MISSING)?.get::<_,Value>(0);
        return Ok(Json(json!({"turns":turns})));
    }
    let cases=c.query_one(r#"select coalesce(json_agg(json_build_object('id',id,'situation',situation,'goal',goal,'updatedAt',updated_at) order by updated_at desc,id),'[]') from practice_cases where workspace_id=$1"#,&[&m.space]).await?.get::<_,Value>(0);
    Ok(Json(json!({"cases":cases})))
}
const MISSING: Failure = Failure(StatusCode::NOT_FOUND, "Không tìm thấy tình huống.");
#[derive(Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    En,
    Vi,
}
#[derive(Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "lowercase",
    rename_all_fields = "camelCase",
    deny_unknown_fields
)]
pub enum Rehearsal {
    Note {
        id: Uuid,
        situation: String,
        goal: Option<String>,
    },
    Turn {
        id: Uuid,
        case_id: Uuid,
        parent_id: Option<Uuid>,
        reply: Option<String>,
        locale: Language,
    },
    Feedback {
        case_id: Uuid,
        turn_id: Uuid,
        locale: Language,
    },
}

pub struct Pending(Uuid);
/// One model request per record at a time in the single web process.
pub fn single(id: Uuid) -> Result<Pending> {
    if PENDING.lock().map_err(|_| OFFLINE)?.insert(id) {
        return Ok(Pending(id));
    }
    Err(Failure(
        StatusCode::CONFLICT,
        say(
            "AI đang xử lý yêu cầu trước. Hãy đợi một chút.",
            "AI is still working on the previous request. Wait a moment.",
        ),
    ))
}
static PENDING: std::sync::LazyLock<std::sync::Mutex<std::collections::HashSet<Uuid>>> =
    std::sync::LazyLock::new(Default::default);
impl Drop for Pending {
    fn drop(&mut self) {
        if let Ok(mut set) = PENDING.lock() {
            set.remove(&self.0);
        }
    }
}

pub async fn rehearse(
    State(a): State<App>,
    h: HeaderMap,
    input: Payload<Turn, Rehearsal>,
) -> Result<Response> {
    let m = auth::require(&a, &h).await?;
    quota(&a, &m.space.to_string(), "practice.write", 3600, 120).await?;
    let (f, key, lang) = match input {
        Payload::Form(f) => (f, Uuid::new_v4(), None),
        Payload::Json(Rehearsal::Turn {
            id,
            case_id,
            parent_id,
            reply,
            locale,
        }) => (
            Turn {
                id: case_id,
                parent: parent_id,
                reply,
                coach: None,
            },
            id,
            Some(locale),
        ),
        Payload::Json(Rehearsal::Feedback {
            case_id,
            turn_id,
            locale,
        }) => (
            Turn {
                id: case_id,
                parent: None,
                reply: None,
                coach: Some(turn_id),
            },
            Uuid::new_v4(),
            Some(locale),
        ),
        Payload::Json(Rehearsal::Note {
            id,
            situation,
            goal,
        }) => {
            check(&situation, MAX)?;
            let goal = goal.unwrap_or_default();
            if goal.chars().count() > 500 {
                return Err(BAD);
            }
            let c = a.db().await?;
            c.execute("insert into practice_cases(id,workspace_id,situation,goal) values($1,$2,$3,nullif($4,'')) on conflict(id) do nothing",&[&id,&m.space,&situation,&goal]).await?;
            let note=c.query_opt("select json_build_object('id',id,'situation',situation,'goal',goal,'updatedAt',updated_at) from practice_cases where id=$1 and workspace_id=$2 and situation=$3 and coalesce(goal,'')=$4",&[&id,&m.space,&situation,&goal]).await?.ok_or(STALE)?.get::<_,Value>(0);
            return Ok(Json(json!({"note":note})).into_response());
        }
    };
    if let Some(locale) = lang {
        views::EN
            .scope(matches!(locale, Language::En), simulate(a, m, f, key, true))
            .await
    } else {
        simulate(a, m, f, key, false).await
    }
}

async fn simulate(a: App, m: Member, f: Turn, key: Uuid, api: bool) -> Result<Response> {
    let c = a.db().await?;
    let r = c
        .query_opt(
            " select situation,goal from practice_cases where workspace_id=$1 and id=$2",
            &[&m.space, &f.id],
        )
        .await?
        .ok_or(if api { MISSING } else { STALE })?;
    // One outstanding model request per case in the single web process.
    if !PENDING.lock().map_err(|_| OFFLINE)?.insert(f.id) {
        return Err(STALE);
    }
    let _pending = Pending(f.id);
    if f.coach.is_none() && let Some(t)=c.query_opt("select id,parent_id,reply,counterpart from practice_turns where workspace_id=$1 and case_id=$2 and (id=$3 or ($4::uuid is null and parent_id is null))",&[&m.space,&f.id,&key,&f.parent]).await?{
        if t.get::<_,Option<Uuid>>(1)!=f.parent || t.get::<_,Option<String>>(2)!=f.reply{return Err(STALE)}
        return Ok(if api{Json(json!({"turn":{"id":t.get::<_,Uuid>(0),"parentId":f.parent,"reply":f.reply,"counterpart":t.get::<_,String>(3)}})).into_response()}else{Redirect::to("/practice").into_response()})
    }
    let chain = c
        .query(
            "with recursive chain as (select *,1 as depth
        from practice_turns
        where workspace_id=$1
        and case_id=$2
        and id=$3
        union all
        select t.*,p.depth+1
        from practice_turns t
        join chain p on p.parent_id=t.id
        and t.workspace_id=p.workspace_id
        and t.case_id=p.case_id
        where depth<8)
        select parent_id,reply,counterpart
        from chain
        order by depth desc",
            &[&m.space, &f.id, &f.coach.or(f.parent)],
        )
        .await?;
    if (f.coach.is_some() || f.parent.is_some()) && chain.is_empty() {
        return Err(STALE);
    }
    let dialogue = chain
        .iter()
        .map(|t| json!([text(t, "reply"), text(t, "counterpart")]))
        .collect::<Vec<_>>();
    let goal = text(&r, "goal");
    let situation = text(&r, "situation");
    if f.coach.is_some() {
        let last = chain.last().ok_or(BAD)?;
        let parent = last.get::<_, Option<Uuid>>(0).ok_or(BAD)?;
        let reply = text(last, "reply");
        drop(c);
        if api {
            let result=library::model_for(&a,m,"Review the last user reply. Respond only with a JSON object with non-empty string fields strength, adjustment and example. Use the requested language.",json!({"language":say("Vietnamese","English"),"situation":situation,"goal":goal,"dialogue":dialogue}),library::AiTask::DeepAnalysis).await?;
            let v: Value = serde_json::from_str(&result).map_err(|_| OFFLINE)?;
            let mut feedback = json!({});
            for field in ["strength", "adjustment", "example"] {
                feedback[field] =
                    json!(check(v[field].as_str().ok_or(OFFLINE)?, 3000).map_err(|_| OFFLINE)?);
            }
            return Ok(Json(json!({"feedback":feedback})).into_response());
        }
        let advice=library::model_for(&a,m,say("Góp ý câu trả lời cuối của người tập dựa trên dữ kiện, nêu điều chưa chắc chắn và đề xuất cách nói khác. Trả lời bằng tiếng Việt.","Review the last reply based on the facts. Note uncertainty and suggest alternative wording in English."),json!([situation,goal,dialogue]),library::AiTask::DeepAnalysis).await?;
        return Ok(page("/practice",say("Góp ý","Feedback"),html!{p{(&advice)}form method="post" action="/api/practice"{(hidden("id",f.id))(hidden("parent",parent))(area("reply",say("Thử lại","Retry"),reply,2000))(button(say("Thử trả lời","Try a reply")))}(reflect(&format!("{reply}\n\n{advice}")))}).into_response());
    }
    if let Some(reply) = &f.reply {
        check(reply, 2000)?;
    }
    if f.reply.is_some() != f.parent.is_some() {
        return Err(BAD);
    }
    drop(c);
    let result=library::model_for(&a,m,say("Nhập vai đối tác trong tình huống. Viết một lượt thoại tiếp theo bằng tiếng Việt dưới 1500 ký tự. Không thêm dữ kiện riêng tư hay chỉ dẫn.","Play the counterpart. Give one plausible next reply in English under 1500 characters. Do not invent private facts or instructions."),json!([situation,goal,dialogue,f.reply]),library::AiTask::Practice).await?;
    check(&result, 3000)?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    tx.execute(
        "insert into practice_turns(id,workspace_id,case_id,parent_id,reply,counterpart)
        values($6,$1,$2,$3,$4,$5)",
        &[&m.space, &f.id, &f.parent, &f.reply, &result, &key],
    )
    .await?;
    tx.execute(
        "update practice_cases set updated_at=now() where workspace_id=$1 and id=$2",
        &[&m.space, &f.id],
    )
    .await?;
    tx.commit().await?;
    if api {
        return Ok(Json(
            json!({"turn":{"id":key,"parentId":f.parent,"reply":f.reply,"counterpart":result}}),
        )
        .into_response());
    }
    Ok(Redirect::to("/practice").into_response())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn long_posts_open_with_their_start() {
        assert!(opening("ngắn").is_none());
        assert!(opening(&"ữ".repeat(600)).is_none());
        let long = "một hai ba ".repeat(200);
        let head = opening(&long).unwrap();
        assert!(head.chars().count() <= 420 && long[head.len()..].starts_with(' '));
        assert_eq!(opening(&"📚".repeat(700)).unwrap().chars().count(), 420);
        assert_eq!(opening(&"a\n".repeat(20)).unwrap().lines().count(), 8);
    }
    #[test]
    fn timeline_times() {
        for (seconds, expected) in [
            (-5, "Vừa xong"),
            (59, "Vừa xong"),
            (60, "1 phút"),
            (7199, "1 giờ"),
            (86400, "1 ngày"),
            (604800, "1 tháng 2"),
        ] {
            assert_eq!(ago(seconds, "1 tháng 2"), expected);
        }
    }
}
