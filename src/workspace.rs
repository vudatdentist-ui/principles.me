use super::*;
const SAVE: &str = "/api/workbench";
const MAX: usize = 32000;
#[derive(Deserialize, Default)]
pub struct Draft {
    from: Option<Uuid>,
    principle: Option<Uuid>,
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

pub async fn journal(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let rows=a.db().await?.query("select id,xmin::text as version,body,kind,lesson,to_char(created_at at time zone 'Asia/Ho_Chi_Minh','DD/MM/YYYY · HH24:MI') as stamp
        from journal_entries
        where workspace_id=$1
        order by created_at desc",&[&m.space]).await?;
    Ok(page(
        "/reflection",
        say("Phản tư", "Reflection"),
        html! {
        form method="post" action=(SAVE){(hidden("action","note"))(entry("","","note"))}
        @for r in rows { @let id=r.get::<_,Uuid>("id");
        article{time{(text(&r,"stamp")) @if text(&r,"kind")=="error"{(say(" · Nhật ký lỗi"," · Error log"))}}
        p{(text(&r,"body"))} @if !text(&r,"lesson").is_empty(){blockquote{(text(&r,"lesson"))}}
        div.row{a href=(format!("/principles?from={id}")){(say("Tạo nguyên tắc","Create a principle"))} a href=(format!("/practice?from={id}")){(say("Đưa vào Luyện tập","Take to Practice"))}}
        details{summary{(say("Chỉnh sửa","Edit"))}form method="post" action=(SAVE){(hidden("action","edit"))(version(&r))(entry(text(&r,"body"),text(&r,"lesson"),text(&r,"kind")))}}
        details{summary{(say("Xóa ghi chú","Delete entry"))}form method="post" action=(SAVE){(hidden("action","remove"))(version(&r))button.danger{(say("Xác nhận xóa","Confirm deletion"))}}}
        }}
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
    let context = source(&c, m, &q).await?;
    let rules = c
        .query(
            "select id,trigger,rule,rationale,lifecycle_state,xmin::text as version
        from principles
        where workspace_id=$1
        and acceptance_state in ('accepted','revised')
        order by updated_at desc",
            &[&m.space],
        )
        .await?;
    let history = c
        .query(
            "select principle_id,previous_rule,previous_rationale,reason
        from principle_versions
        where workspace_id=$1
        order by created_at desc",
            &[&m.space],
        )
        .await?;
    let decisions = c
        .query(
            "select id,principle_rule,situation,expected,outcome,adherence
        from decision_entries
        where workspace_id=$1
        order by created_at desc",
            &[&m.space],
        )
        .await?;
    Ok(page(
        "/principles",
        say("Nguyên tắc của tôi", "My principles"),
        html! {
        form method="post" action=(SAVE){(hidden("action","principle"))
        @if let Some(origin)=q.from{(hidden("origin",origin))blockquote{(context)}}
        (field("title",say("Nguyên tắc mới","New principle"))) label{(say("Giải thích (tuỳ chọn)","Explanation (optional)")) textarea name="body" maxlength="3000"{}}
        (button(say("Lưu nguyên tắc","Save principle")))}
        @if !rules.is_empty(){label{(say("Tìm nguyên tắc","Search principles")) input type="search" data-search;}}
        @for r in rules{@let id=r.get::<_,Uuid>("id");@let rule=text(&r,"rule");
        article data-result{
        @if text(&r,"trigger")!=rule{small{(text(&r,"trigger"))}}
        h2{(rule)} p{(text(&r,"rationale"))}
        @if text(&r,"lifecycle_state")!="retired"{
        a href=(format!("/practice?principle={id}")){(say("Luyện tập nguyên tắc","Practice this principle"))}
        details{summary{(say("Áp dụng vào quyết định","Apply to a decision"))}form method="post" action=(SAVE){(hidden("action","decide"))(record(&r))(field("body",say("Tình huống","Scenario")))(field("extra",say("Kết quả mong đợi","Expected outcome")))(button(say("Lưu quyết định","Save decision")))}}
        }@else{small{(say("Đã ngừng áp dụng","Retired"))}}
        details{summary{(say("Chỉnh sửa và xem lịch sử","Edit and view history"))}
        form method="post" action=(SAVE){(hidden("action","revise"))(version(&r))
        label{(say("Nguyên tắc","Principle")) input name="title" maxlength="1500" required value=(rule);}
        label{(say("Giải thích","Explanation")) textarea name="body" maxlength="3000"{"\n"(text(&r,"rationale"))}}
        (field("extra",say("Lý do thay đổi","Reason for change")))
        select name="kind"{@for (v,t) in [("testing",say("Đang thử","Testing")),("trusted",say("Tin dùng","Trusted")),("challenged",say("Cần xem xét","Challenged")),("retired",say("Ngừng áp dụng","Retire"))]{option value=(v) selected[text(&r,"lifecycle_state")==v]{(t)}}}
        (button(say("Lưu phiên bản","Save revision")))}
        @for v in &history{@if v.get::<_,Uuid>(0)==id{blockquote{(text(v,"previous_rule"))"\n"(text(v,"previous_rationale"))"\n"(text(v,"reason"))}}}
        }
        }}
        @if !decisions.is_empty(){h2{(say("Quyết định","Decisions"))}}
        @for r in decisions{article{small{(text(&r,"principle_rule"))}p{(text(&r,"situation"))}p{(say("Mong đợi · ","Expected · "))(text(&r,"expected"))}
        @if text(&r,"outcome").is_empty(){form method="post" action=(SAVE){(hidden("action","review"))(record(&r))(field("body",say("Kết quả thực tế","Actual outcome")))
        select name="kind"{option value="followed"{(say("Đã áp dụng","Followed"))}option value="partly"{(say("Một phần","Partly"))}option value="departed"{(say("Đã làm khác","Departed"))}}(button(say("Ghi nhận kết quả","Record outcome")))}}@else{p{(text(&r,"outcome"))" · "(text(&r,"adherence"))}}}}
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
}

#[derive(Deserialize)]
pub struct Edit {
    action: Action,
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

pub async fn write(State(a): State<App>, h: HeaderMap, Form(f): Form<Edit>) -> Result<Redirect> {
    let m = auth::require(&a, &h).await?;
    let w = m.space;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let id = || f.id.ok_or(BAD);
    let body = f.body.replace("\r\n", "\n");
    if !matches!(
        f.action,
        Action::Remove | Action::Principle | Action::Revise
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
            if !matches!(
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
        Action::Note | Action::Edit => {
            dest = "/reflection";
            if matches!(f.action, Action::Note) {
                tx.execute(
                    "insert into journal_entries(workspace_id,kind,body,lesson)
        values($1,$2,$3,nullif($4,''))",
                    &[&w, &f.kind, &body, &f.lesson],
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
            tx.execute("insert into principles(workspace_id,created_by_user_id,trigger,rule,rationale,lifecycle_state,acceptance_state,origin_journal_entry_id)
        values($1,$2,$3,$3,nullif($4,''),'testing','accepted',$5)",&[&w,&m.user,&f.title,&body,&f.origin]).await?
        }
        Action::Revise => {
            check(&f.title, 1500)?;
            check(&f.extra, 3000)?;
            let id = id()?;
            tx.execute("with v as (insert into principle_versions(workspace_id,principle_id,previous_trigger,previous_rule,previous_rationale,previous_state,revised_trigger,revised_rule,revised_rationale,revised_state,reason)
        select workspace_id,id,trigger,rule,rationale,lifecycle_state,case when trigger=rule then $4 else trigger end,$4,nullif($5,''),$6,$7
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
        and p.workspace_id=v.workspace_id",&[&w,&id,&f.version,&f.title,&body,&f.kind,&f.extra]).await?
        }
        Action::Decide => {
            check(&f.extra, 3000)?;
            tx.execute("insert into decision_entries(workspace_id,principle_id,principle_trigger,principle_rule,situation,expected)
        select workspace_id,id,trigger,rule,$3,$4
        from principles
        where workspace_id=$1
        and id=$2
        and acceptance_state in ('accepted','revised')
        and lifecycle_state<>'retired'",&[&w,&id()?,&body,&f.extra]).await?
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
        values(gen_random_uuid(),$1,$2,nullif($3,''))",
                &[&w, &body, &f.extra],
            )
            .await?
        }
    };
    one(n)?;
    tx.commit().await?;
    Ok(Redirect::to(dest))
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
        label{(say("Mục tiêu (tuỳ chọn)","Goal (optional)")) textarea name="extra" rows="2" maxlength="500"{"\n"(&goal)}}@if goal.chars().count()>500{small{(say("Hãy rút gọn mục tiêu còn tối đa 500 ký tự.","Shorten your goal to 500 characters."))}}(button(say("Lưu tình huống","Save scenario")))}
        @for r in cases{@let id=r.get::<_,Uuid>(0);@let s=text(&r,"situation");
        article{small{(text(&r,"goal"))}
        @if s.chars().count()>160{p{(s.chars().take(160).collect::<String>())"…"} details{summary{(say("Xem toàn bộ tình huống","Show full scenario"))}p{(s)}}}@else{p{(s)}}
        @if !turns.iter().any(|t|t.get::<_,Uuid>(1)==id){form method="post" action="/api/practice"{(record(&r))(button(say("Bắt đầu mô phỏng","Start simulation")))}}
        @for t in &turns{@if t.get::<_,Uuid>(1)==id{
        @if let Some(parent)=t.get::<_,Option<Uuid>>(2){
        @if let Some(previous)=turns.iter().find(|p|p.get::<_,Uuid>(0)==parent){small{(say("Trả lời cho · ","In reply to · "))(text(previous,"counterpart"))}}
        p{(say("Bạn · ","You · "))(text(t,"reply"))}
        form method="post" action="/api/practice"{(record(&r))(hidden("coach",t.get::<_,Uuid>(0)))(button(say("Nhận góp ý","Get feedback")))}
        }
        blockquote{(say("Phản ứng giả định · ","Simulated response · "))(text(t,"counterpart"))}
        form method="post" action="/api/practice"{(record(&r))(hidden("parent",t.get::<_,Uuid>(0)))(area("reply",say("Câu trả lời của bạn","Your reply"),"",2000))(button("Thử trả lời"))}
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

pub async fn rehearse(State(a): State<App>, h: HeaderMap, Form(f): Form<Turn>) -> Result<Response> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let r = c
        .query_opt(
            " select situation,goal from practice_cases where workspace_id=$1 and id=$2",
            &[&m.space, &f.id],
        )
        .await?
        .ok_or(STALE)?;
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
        let advice=library::model(&a,m,say("Góp ý câu trả lời cuối của người tập dựa trên dữ kiện, nêu điều chưa chắc chắn và đề xuất cách nói khác. Trả lời bằng tiếng Việt.","Review the last reply based on the facts. Note uncertainty and suggest alternative wording in English."),json!([situation,goal,dialogue])).await?;
        return Ok(page("/practice",say("Góp ý","Feedback"),html!{p{(&advice)}form method="post" action="/api/practice"{(hidden("id",f.id))(hidden("parent",parent))(area("reply",say("Thử lại","Retry"),reply,2000))(button(say("Thử trả lời","Try a reply")))}(reflect(&format!("{reply}\n\n{advice}")))}).into_response());
    }
    if let Some(reply) = &f.reply {
        check(reply, 2000)?;
    }
    if f.reply.is_some() != f.parent.is_some() {
        return Err(BAD);
    }
    drop(c);
    let result=library::model(&a,m,say("Nhập vai đối tác trong tình huống. Viết một lượt thoại tiếp theo bằng tiếng Việt dưới 1500 ký tự. Không thêm dữ kiện riêng tư hay chỉ dẫn.","Play the counterpart. Give one plausible next reply in English under 1500 characters. Do not invent private facts or instructions."),json!([situation,goal,dialogue,f.reply])).await?;
    check(&result, 3000)?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    tx.execute(
        "insert into practice_turns(id,workspace_id,case_id,parent_id,reply,counterpart)
        values(gen_random_uuid(),$1,$2,$3,$4,$5)",
        &[&m.space, &f.id, &f.parent, &f.reply, &result],
    )
    .await?;
    tx.execute(
        "update practice_cases set updated_at=now() where workspace_id=$1 and id=$2",
        &[&m.space, &f.id],
    )
    .await?;
    tx.commit().await?;
    Ok(Redirect::to("/practice").into_response())
}
