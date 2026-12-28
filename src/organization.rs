use super::*;
use tokio_postgres::Transaction;
fn optional(name: &str, label: &str, max: usize) -> Markup {
    html! {label{(label) input name=(name) maxlength=(max);}}
}
fn form(w: Uuid, op: &str, label: &str, content: Markup) -> Markup {
    html! {details{summary{(label)}form method="post" action="/organization"{(hidden("org",w))(hidden("op",op))(content)(button(say("Lưu","Save")))}}}
}

fn departure() -> &'static str {
    say(
        "Quyết định, ý kiến và ghi chép chung đã viết được giữ lại dưới danh tính ẩn. Quyết định đang mở chuyển cho chủ sở hữu. Phân công, buổi luyện tập chung và ghi nhận về người này sẽ bị xóa.",
        "Decisions, views and shared records they wrote stay under an anonymous identity. Open decisions move to the owner. Their assignments, shared practice and evidence about them are deleted.",
    )
}
fn role_text(role: &str) -> &'static str {
    match role {
        "owner" => say("Chủ sở hữu", "Owner"),
        "admin" => say("Quản trị viên", "Administrator"),
        _ => say("Thành viên", "Member"),
    }
}
fn event_text(event: &str) -> &'static str {
    match event {
        "decision.started" => say("nêu một việc", "raised an item"),
        "decision.gathering" => say("mời góp ý", "asked for views"),
        "decision.assigned" => say("đổi người chịu trách nhiệm", "changed who is responsible"),
        "decision.decided" => say("chốt quyết định", "made a decision"),
        "decision.reviewed" => say("ghi kết quả", "recorded a result"),
        "decision.closed" => say("đóng một việc", "closed an item"),
        "decision.removed" => say("xóa một việc", "deleted an item"),
        "principle.added" => say("thêm nguyên tắc", "added a principle"),
        "principle.proposed" => say("đề xuất nguyên tắc", "proposed a principle"),
        "principle.approved" => say("duyệt nguyên tắc", "approved a principle"),
        "principle.rejected" => say("từ chối nguyên tắc", "rejected a principle"),
        "principle.revised" => say("sửa nguyên tắc", "revised a principle"),
        "member.invited" => say("mời thành viên", "invited someone"),
        "member.uninvited" => say("thu hồi lời mời", "withdrew an invitation"),
        "member.joined" => say("tham gia tổ chức", "joined"),
        "member.left" => say("rời tổ chức", "left"),
        "member.removed" => say("xóa thành viên", "removed a member"),
        "member.promoted" => say("thêm quản trị viên", "added an administrator"),
        "member.demoted" => say("gỡ quyền quản trị", "removed an administrator"),
        "owner.transferred" => say("chuyển quyền sở hữu", "transferred ownership"),
        "organization.exported" => say("xuất dữ liệu", "exported data"),
        _ => say("thay đổi", "made a change"),
    }
}

/// Pending invitations addressed to this person's verified email.
pub async fn invitations(
    c: &impl tokio_postgres::GenericClient,
    m: Member,
) -> Result<Vec<(Uuid, String)>> {
    Ok(c.query(
        "select i.id,w.name from organization_invitations i
        join workspaces w on w.id=i.workspace_id
        join users u on u.email_normalized=i.email_normalized
        where u.id=$1 and u.email_verified_at is not null and i.expires_at>now()
        and not exists(select from workspace_memberships mm where mm.workspace_id=i.workspace_id and mm.user_id=u.id)
        order by i.created_at",
        &[&m.user],
    )
    .await?
    .iter()
    .map(|r| (r.get(0), r.get(1)))
    .collect())
}

pub fn invitation_cards(items: &[(Uuid, String)]) -> Markup {
    html! {@for (id,name) in items{section.notice{
        p{(say("Bạn được mời tham gia ","You are invited to join "))strong{(name)}". "(say("Thành viên thấy email của nhau và mọi quyết định chung. Ghi chép cá nhân của bạn không được chia sẻ.","Members see each other's email and all shared decisions. Your personal records are not shared."))}
        form method="post" action="/organization"{(hidden("id",id))div.row{
            button name="op" value="accept"{(say("Tham gia","Join"))}
            button.secondary name="op" value="decline"{(say("Từ chối","Decline"))}
        }}
    }}}
}
fn confirm(w: Uuid, op: &str, label: &str, note: &str, content: Markup) -> Markup {
    html! {details{summary{(label)}form method="post" action="/organization"{(hidden("org",w))(hidden("op",op))small{(note)}(content)button.danger{(label)}}}}
}

fn turn(rev: i16, first: bool) -> bool {
    matches!((rev, first), (0 | 3, true) | (1 | 4, false))
}

pub async fn view(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let u = m.user;
    let c = a.db().await?;
    let invited = invitations(&**c, m).await?;
    let orgs = c
        .query(
            "select w.id,w.name,p.purpose,m.role
        from workspace_memberships m
        join workspaces w on w.id=m.workspace_id
        join organization_profiles p on p.workspace_id=w.id
        where m.user_id=$1
        order by w.name",
            &[&u],
        )
        .await?;
    let mut sections = vec![];
    for org in orgs {
        let w = org.get::<_, Uuid>(0);
        let owner = org.get::<_, &str>(3) == "owner";
        let manager = owner || org.get::<_, &str>(3) == "admin";
        let people = c
            .query(
                "select u.id,u.email,m.role
        from users u
        join workspace_memberships m on u.id=m.user_id
        where m.workspace_id=$1
        and u.status='active'
        order by u.email",
                &[&w],
            )
            .await?;
        let select = || html! {label{(say("Thành viên","Member")) select name="person"{@for p in &people{option value=(p.get::<_,Uuid>(0)){(p.get::<_,&str>(1))}}}}};
        let structure = c
            .query(
                "select r.id,r.name,'role',array(select concat_ws(' → ',statement,expected_outcome)
        from organization_responsibilities
        where workspace_id=$1
        and role_id=r.id union
        select email
        from users
        join organization_role_assignments on users.id=user_id
        where workspace_id=$1
        and role_id=r.id),concat_ws(' · ',r.purpose,r.decision_scope)
        from organization_roles r
        where r.workspace_id=$1
        union all
        select t.id,t.name,'team',array(select email
        from users
        join organization_team_members on users.id=user_id
        where workspace_id=$1
        and team_id=t.id),coalesce(t.purpose,'')
        from organization_teams t
        where t.workspace_id=$1",
                &[&w],
            )
            .await?;
        let issues = c
            .query(
                "select i.id,title,observed_reality,tension,resolution,u.email
        from organization_issues i
        join users u on u.id=i.created_by_user_id
        where workspace_id=$1
        order by i.created_at desc",
                &[&w],
            )
            .await?;
        let objections = c
            .query(
                "select d.id,issue_id,statement,resolution,u.email,d.reasoning
        from organization_disagreements d
        join users u on u.id=d.raised_by_user_id
        where workspace_id=$1",
                &[&w],
            )
            .await?;
        let evidence = c
            .query(
                "select u.email,s.email,context,observation,evidence_for,evidence_against
        from organization_context_evidence e
        join users u on u.id=e.created_by_user_id
        join users s on s.id=e.subject_user_id
        where workspace_id=$1",
                &[&w],
            )
            .await?;
        let rooms = c
            .query(
                "select id,scenario,replies,revision,initiator=$2
        from team_practice_sessions
        where workspace_id=$1
        and $2 in (initiator,partner)
        order by created_at desc",
                &[&w, &u],
            )
            .await?;
        let pending = if manager {
            c.query("select id,email_normalized from organization_invitations where workspace_id=$1 and expires_at>now() order by created_at",&[&w]).await?
        } else {
            vec![]
        };
        let events = if manager {
            c.query("select to_char(e.happened_at at time zone 'Asia/Ho_Chi_Minh','DD/MM/YYYY HH24:MI'),e.event_type,u.email,u.status
        from activity_events e left join users u on u.id=e.actor_user_id
        where e.workspace_id=$1 order by e.happened_at desc,e.id limit 50",&[&w]).await?
        } else {
            vec![]
        };
        let experience = c
            .query(
                &format!(
                    "select e.user_id,u.email,e.domain,e.matched,e.counted from ({}) e
        join users u on u.id=e.user_id and u.status='active'
        join workspace_memberships mm on mm.workspace_id=$1 and mm.user_id=u.id
        order by e.domain,e.counted desc,u.email",
                    decisions::EXPERIENCE
                ),
                &[&w],
            )
            .await?;
        let earlier = !structure.is_empty() || !issues.is_empty() || !evidence.is_empty();
        sections.push(html!{article{h2{(org.get::<_,&str>(1))}p{(org.get::<_,Option<&str>>(2).unwrap_or_default())}
 div.row{a href=(format!("/today?space={w}")){(say("Quyết định chung","Shared decisions"))}a href=(format!("/principles?space={w}")){(say("Nguyên tắc chung","Shared principles"))}}
 details{summary{(people.len())" "(say("thành viên",if people.len()==1{"member"}else{"members"}))}
 @for p in &people{@let person=p.get::<_,Uuid>(0);@let role=p.get::<_,&str>(2);p{(p.get::<_,&str>(1))" · "(role_text(role))}
 @if owner && person!=u{
 @if role=="admin"{(confirm(w,"demote",say("Gỡ quyền quản trị","Remove administrator"),say("Người này trở lại làm thành viên.","This person becomes a member again."),hidden("person",person)))}
 @else{(confirm(w,"promote",say("Đặt làm quản trị viên","Make administrator"),say("Quản trị viên mời người, duyệt nguyên tắc chung và có thể quyết định thay người chịu trách nhiệm.","Administrators invite people, approve shared principles and can decide for the responsible person."),hidden("person",person)))}
 (confirm(w,"transfer",say("Chuyển quyền sở hữu","Transfer ownership"),say("Người này trở thành chủ sở hữu, còn bạn trở thành thành viên.","This person becomes the owner and you become a member."),hidden("person",person)))
 }
 @if person!=u && (owner || manager && role=="member"){
 (confirm(w,"remove",say("Xóa khỏi tổ chức","Remove from organization"),departure(),hidden("person",person)))
 }}
 @if !owner{(confirm(w,"leave",say("Rời tổ chức","Leave organization"),departure(),html!{}))}
 @else if people.len()==1{(confirm(w,"dissolve",say("Xóa tổ chức","Delete organization"),say("Mọi dữ liệu của tổ chức sẽ mất vĩnh viễn. Nhập đúng tên tổ chức để xác nhận.","All organization data will be erased permanently. Type the organization name to confirm."),field("body",say("Tên tổ chức","Organization name"))))}
 }
 @if manager{
 (form(w,"invite",say("Mời thành viên","Invite someone"),html!{label{"Email" input type="email" name="body" required maxlength="254";}small{(say("Họ chỉ tham gia khi tự chấp nhận. Lời mời hết hạn sau 14 ngày.","They join only after accepting. An invitation expires after 14 days."))}}))
 @for i in &pending{form method="post" action="/organization"{(hidden("org",w))(hidden("op","revoke"))(record(i))div.row{span{(i.get::<_,&str>(1))" · "(say("chờ chấp nhận","pending"))}button.secondary{(say("Thu hồi","Withdraw"))}}}}
 }
 @if !experience.is_empty(){details{summary{(say("Kinh nghiệm theo lĩnh vực","Experience by domain"))}
 small{(say("Tính từ ý kiến nêu trước khi biết ý kiến người khác, trên các phương án đã được chọn và có kết quả rõ. Mỗi con số chỉ nói về một lĩnh vực và dẫn tới bằng chứng.","Based on views given before seeing others, on proposals that were chosen and had a clear result. Each number covers one domain and links to its evidence."))}
 div.list{@for e in &experience{a.item href=(format!("/today?space={w}&person={}&domain={}",e.get::<_,Uuid>(0),decisions::query_value(e.get(2)))){span{(e.get::<_,&str>(2))" · "(e.get::<_,&str>(1))}small{(e.get::<_,i64>(3))"/"(e.get::<_,i64>(4))(say(" ý kiến khớp kết quả"," views matched the result"))}}}}}}
 @if manager{details{summary{(say("Nhật ký thay đổi","Change log"))}@for e in &events{small.event{(e.get::<_,&str>(0))" · "
 (match (e.get::<_,Option<&str>>(2),e.get::<_,Option<&str>>(3)){(Some(email),Some("active"))=>email,_=>say("Người đã rời đi","Someone who left")})" "(event_text(e.get(1)))}}}}
 @if owner{(form(w,"export",say("Xuất dữ liệu tổ chức","Export organization data"),html!{small{(say("Tệp JSON gồm nguyên tắc, quyết định và nhật ký. Ý kiến đang được lấy không nằm trong tệp.","A JSON file with principles, decisions and the log. Views still being gathered are left out."))}label{(say("Mật khẩu của bạn","Your password")) input type="password" autocomplete="current-password" name="password" required;}}))}
 details{summary{(say("Vai trò, nhóm và ghi chép khác","Roles, teams and other records"))}
 @if !earlier{small{(say("Chỉ dùng khi tổ chức cần mô tả vai trò. Quyết định chung là nơi làm việc chính.","Use only when you need to describe roles. Shared decisions are the main workspace."))}}
 @if owner{
 (form(w,"role",say("Tạo vai trò","Create a role"),html!{(field("body",say("Tên vai trò","Role name")))(optional("extra",say("Mục đích","Purpose"),1200))(optional("why",say("Phạm vi quyết định","Decision scope"),1200))}))
 (form(w,"team",say("Tạo nhóm","Create a team"),html!{(field("body",say("Tên nhóm","Team name")))(optional("extra",say("Mục đích","Purpose"),1200))}))
 }
 @for r in structure{@let role=r.get::<_,&str>(2)=="role";
 section{strong{(r.get::<_,&str>(1))}p{(r.get::<_,&str>(4))}p{(r.get::<_,Vec<String>>(3).join(" · "))}
 @if owner{
 @if role{(form(w,"duty",say("Thêm trách nhiệm","Add responsibility"),html!{(record(&r))(field("body",say("Trách nhiệm","Responsibility")))(optional("extra",say("Kết quả mong đợi","Expected outcome"),1200))}))}
 (form(w,if role{"assign"}else{"join"},say("Phân công","Assign"),html!{(record(&r))(select())}))}
 }}
 (form(w,"issue",say("Nêu vấn đề","Raise an issue"),html!{(field("body",say("Vấn đề","Problem")))(field("extra",say("Thực tế","Reality")))(field("why",say("Mâu thuẫn","Tension")))}))
 @for i in issues{section{strong{(i.get::<_,&str>(1))}small{(i.get::<_,&str>(5))}p{(i.get::<_,&str>(2))" · "(i.get::<_,&str>(3))}
 @if let Some(s)=i.get::<_,Option<&str>>(4){p{(s)}}@else{
 (form(w,"disagree",say("Nêu bất đồng","Raise a disagreement"),html!{(record(&i))(field("body",say("Quan điểm","Position")))(optional("extra",say("Lập luận","Reasoning"),2400))}))
 @if owner{(form(w,"resolve",say("Giải quyết vấn đề","Resolve issue"),html!{(record(&i))(field("body",say("Cách giải quyết","Resolution")))}))}
 }
 @for d in &objections{@if d.get::<_,Uuid>(1)==i.get::<_,Uuid>(0){blockquote{(d.get::<_,&str>(4))" · "(d.get::<_,&str>(2)) @if let Some(s)=d.get::<_,Option<&str>>(5){p{(s)}}}
 @if let Some(s)=d.get::<_,Option<&str>>(3){p{(s)}}@else if owner{(form(w,"settle",say("Giải quyết bất đồng","Resolve disagreement"),html!{(record(d))(field("body",say("Kết luận","Resolution")))}))}
 }}
 }}
 (form(w,"evidence",say("Ghi nhận theo bối cảnh","Record contextual evidence"),html!{(select())(field("body",say("Bối cảnh","Context")))(field("extra",say("Quan sát","Observation")))small{(say("Ghi ít nhất một trong hai loại bằng chứng.","Provide supporting evidence, counterevidence, or both."))}(optional("why",say("Bằng chứng ủng hộ","Supporting evidence"),2400))(optional("against",say("Bằng chứng ngược lại","Counterevidence"),2400))}))
 @for e in evidence{p{(e.get::<_,&str>(0))" → "(e.get::<_,&str>(1))" · "(e.get::<_,&str>(2))" · "(e.get::<_,&str>(3))}
 @if let Some(s)=e.get::<_,Option<&str>>(4){p{strong{(say("Ủng hộ","For"))}" · "(s)}}
 @if let Some(s)=e.get::<_,Option<&str>>(5){p{strong{(say("Phản biện","Against"))}" · "(s)}}}
 }
 details{summary{(say("Luyện tập hai người","Practice with a partner"))}
 form method="post" action="/api/team-practice"{(hidden("org",w))label{(say("Bạn tập","Partner")) select name="partner" required{@for p in &people{@if p.get::<_,Uuid>(0)!=u{option value=(p.get::<_,Uuid>(0)){(p.get::<_,&str>(1))}}}}}(area("body",say("Tình huống","Scenario"),"",1200))(button(say("Bắt đầu","Start")))}}
 @for r in rooms{@let rev=r.get::<_,i16>(3);
 section{p{(r.get::<_,&str>(1))}@for s in r.get::<_,Vec<String>>(2){blockquote{(s)}}
 @if rev==2||turn(rev,r.get(4)){form method="post" action="/api/team-practice"{(hidden("org",w))(record(&r))(hidden("rev",rev))
 @if rev==2{(button(say("Đổi vai","Switch roles")))}@else{(area("body",say("Câu trả lời","Reply"),"",2000))(button(say("Gửi","Send")))}}}
 @else if rev<5{small{(say("Đợi bạn tập trả lời","Waiting for your partner"))}}@else{small{(say("Đã hoàn thành","Completed"))}}}}
 }});
    }
    Ok(page(
        "/organization",
        say("Tổ chức", "Organization"),
        html! {(invitation_cards(&invited))
        details{summary{(say("Tạo tổ chức","Create an organization"))}form method="post"{(hidden("op","create"))(field("body",say("Tên tổ chức","Organization name")))(field("extra",say("Mục đích","Purpose")))(button(say("Tạo","Create")))}}
        div id="practice"{@for section in sections{(section)}}},
    ))
}

#[derive(Deserialize)]
pub struct Org {
    org: Option<Uuid>,
    op: String,
    id: Option<Uuid>,
    person: Option<Uuid>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    extra: String,
    #[serde(default)]
    why: String,
    #[serde(default)]
    against: String,
    #[serde(default)]
    password: String,
}

pub async fn state(State(a): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let m = auth::require(&a, &h).await?;
    read_state(&a, m).await
}

async fn read_state(a: &App, m: Member) -> Result<Json<Value>> {
    let c = a.db().await?;
    let invited = invitations(&**c, m).await?;
    let organizations = c
        .query(include_str!("organization.sql"), &[&m.user])
        .await?
        .iter()
        .map(|r| r.get::<_, Value>(0))
        .collect::<Vec<_>>();
    Ok(Json(
        json!({"organizations":organizations,"invitations":invited.iter().map(|(id,name)|json!({"id":id,"organization":name})).collect::<Vec<_>>()}),
    ))
}

#[derive(Deserialize, Default)]
#[serde(default, rename_all = "camelCase", deny_unknown_fields)]
pub struct Input {
    organization_handle: String,
    email: String,
    name: String,
    purpose: String,
    decision_scope: String,
    role_id: Option<Uuid>,
    team_id: Option<Uuid>,
    issue_id: Option<Uuid>,
    disagreement_id: Option<Uuid>,
    statement: String,
    expected_outcome: String,
    title: String,
    observed_reality: String,
    tension: String,
    reasoning: String,
    resolution: String,
    context: String,
    observation: String,
    evidence_for: String,
    evidence_against: String,
    invitation_id: Option<Uuid>,
    accept: bool,
}

pub async fn update(
    State(a): State<App>,
    h: HeaderMap,
    method: Method,
    axum::extract::Path(resource): axum::extract::Path<String>,
    Json(q): Json<Input>,
) -> Result<(StatusCode, Json<Value>)> {
    let m = auth::require(&a, &h).await?;
    let u = m.user;
    let patch = method == Method::PATCH;
    let mut org = None;
    let mut person = None;
    if !matches!(resource.as_str(), "workspaces" | "invitations") {
        let c = a.db().await?;
        let w:Uuid=c.query_opt("select p.workspace_id from organization_profiles p join workspace_memberships m using(workspace_id) where p.handle=$1 and m.user_id=$2",&[&q.organization_handle,&u]).await?.ok_or(DENIED)?.get(0);
        org = Some(w);
        if matches!(
            resource.as_str(),
            "role-assignments" | "team-members" | "context-evidence"
        ) {
            person=Some(c.query_opt("select u.id from users u join workspace_memberships m on m.user_id=u.id where m.workspace_id=$1 and u.email_normalized=$2 and u.status='active'",&[&w,&q.email.trim().to_lowercase()]).await?.ok_or(DENIED)?.get(0));
        }
    }
    let mut f = Org {
        org,
        person,
        op: String::new(),
        id: None,
        body: String::new(),
        extra: String::new(),
        why: String::new(),
        against: String::new(),
        password: String::new(),
    };
    let valid = |s: String, min: usize, max: usize| -> Result<String> {
        if s.trim().chars().count() < min {
            return Err(BAD);
        }
        Ok(check(&s, max)?.trim().to_owned())
    };
    f.op = match (resource.as_str(), patch) {
        ("workspaces" | "roles" | "teams", false) => {
            f.body = valid(q.name, 2, 120)?;
            f.extra = q.purpose;
            match resource.as_str() {
                "roles" => {
                    f.why = q.decision_scope;
                    "role"
                }
                "teams" => "team",
                _ => "create",
            }
        }
        ("members", false) => {
            f.body = valid(q.email, 3, 320)?;
            "invite"
        }
        ("invitations", false) => {
            f.id = q.invitation_id;
            if q.accept { "accept" } else { "decline" }
        }
        ("responsibilities", false) => {
            f.id = q.role_id;
            f.body = valid(q.statement, 3, 1200)?;
            f.extra = q.expected_outcome;
            "duty"
        }
        ("role-assignments", false) => {
            f.id = q.role_id;
            "assign"
        }
        ("team-members", false) => {
            f.id = q.team_id;
            "join"
        }
        ("issues", false) => {
            f.body = valid(q.title, 2, 180)?;
            f.extra = valid(q.observed_reality, 3, 2400)?;
            f.why = valid(q.tension, 3, 2400)?;
            "issue"
        }
        ("issues", true) => {
            f.id = q.issue_id;
            f.body = valid(q.resolution, 3, 2400)?;
            "resolve"
        }
        ("disagreements", false) => {
            f.id = q.issue_id;
            f.body = valid(q.statement, 3, 2400)?;
            f.extra = q.reasoning;
            "disagree"
        }
        ("disagreements", true) => {
            f.id = q.disagreement_id;
            f.body = valid(q.resolution, 3, 2400)?;
            "settle"
        }
        ("context-evidence", false) => {
            f.body = valid(q.context, 2, 600)?;
            f.extra = valid(q.observation, 3, 2400)?;
            f.why = q.evidence_for;
            f.against = q.evidence_against;
            "evidence"
        }
        _ => return Err(BAD),
    }
    .into();
    save(&a, u, f).await?;
    Ok((
        if patch {
            StatusCode::OK
        } else {
            StatusCode::CREATED
        },
        read_state(&a, m).await?,
    ))
}

pub async fn change(State(a): State<App>, h: HeaderMap, Form(f): Form<Org>) -> Result<Response> {
    let u = auth::require(&a, &h).await?.user;
    if f.op == "export" {
        return export(&a, u, f).await;
    }
    save(&a, u, f).await?;
    Ok(Redirect::to("/organization").into_response())
}

/// Everything members share. Views on open proposals and practice between two
/// people stay out because the owner cannot read them in the app either.
async fn export(a: &App, u: Uuid, f: Org) -> Result<Response> {
    quota(a, &u.to_string(), "account", 900, 5).await?;
    let w = f.org.ok_or(DENIED)?;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let r = tx
        .query_opt(
            "select u.password_hash,w.name from workspace_memberships m
        join users u on u.id=m.user_id join workspaces w on w.id=m.workspace_id
        where m.workspace_id=$1 and m.user_id=$2 and m.role='owner' and w.kind='organization' and u.status='active'",
            &[&w, &u],
        )
        .await?
        .ok_or(DENIED)?;
    auth::password(f.password, Some(r.get(0))).await?;
    let mut data = json!({"organization":r.get::<_,&str>(1)});
    data["members"] = tx
        .query_one(
            "select coalesce(jsonb_agg(jsonb_build_object('id',u.id,'email',u.email,'role',m.role,'active',u.status='active')),'[]')
        from workspace_memberships m join users u on u.id=m.user_id where m.workspace_id=$1",
            &[&w],
        )
        .await?
        .get(0);
    for (table, only) in [
        ("principles", ""),
        ("principle_versions", ""),
        ("decisions", ""),
        ("decision_principles", ""),
        (
            "decision_views",
            "and exists(select from decisions d where d.id=t.decision_id and d.stage<>'gathering')",
        ),
        ("organization_roles", ""),
        ("organization_responsibilities", ""),
        ("organization_role_assignments", ""),
        ("organization_teams", ""),
        ("organization_team_members", ""),
        ("organization_issues", ""),
        ("organization_disagreements", ""),
        ("organization_context_evidence", ""),
        ("activity_events", ""),
    ] {
        data[table] = tx
            .query_one(
                &format!(
                    "select coalesce(jsonb_agg(t),'[]') from {table} t where t.workspace_id=$1 {only}"
                ),
                &[&w],
            )
            .await?
            .get(0);
    }
    // A summary of hidden views would reveal them.
    for d in data["decisions"].as_array_mut().into_iter().flatten() {
        if d["stage"] == "gathering"
            && let Some(g) = d["guidance"].as_object_mut()
        {
            g.remove("summary");
        }
    }
    decisions::log(&*tx, w, u, "organization.exported", None).await?;
    tx.commit().await?;
    Ok((
        [(
            "content-disposition",
            "attachment; filename=organization.json",
        )],
        Json(data),
    )
        .into_response())
}

/// The invited person answers. The email must be theirs and verified.
async fn answer(tx: &Transaction<'_>, u: Uuid, f: &Org) -> Result<()> {
    let w: Uuid = tx
        .query_opt(
            "delete from organization_invitations i using users p
        where i.id=$1 and p.id=$2 and p.status='active' and p.email_verified_at is not null
        and p.email_normalized=i.email_normalized and i.expires_at>now() returning i.workspace_id",
            &[&f.id.ok_or(BAD)?, &u],
        )
        .await?
        .ok_or(STALE)?
        .get(0);
    if f.op == "accept" {
        one(tx
            .execute(
                "insert into workspace_memberships(workspace_id,user_id,role) values($1,$2,'member')",
                &[&w, &u],
            )
            .await?)?;
        decisions::log(tx, w, u, "member.joined", None).await?;
    }
    Ok(())
}

/// Membership changes run one at a time per organization. Lock the workspace,
/// then the actor, then the other person.
async fn govern(tx: &Transaction<'_>, u: Uuid, f: &Org) -> Result<()> {
    let w = f.org.ok_or(DENIED)?;
    let name: String = tx
        .query_opt(
            "select name from workspaces where id=$1 and kind='organization' for no key update",
            &[&w],
        )
        .await?
        .ok_or(DENIED)?
        .get(0);
    let role: String = tx
        .query_opt(
            "select role from workspace_memberships where workspace_id=$1 and user_id=$2 for update",
            &[&w, &u],
        )
        .await?
        .ok_or(DENIED)?
        .get(0);
    let owner = role == "owner";
    if f.op == "leave" {
        if owner {
            return Err(Failure(
                StatusCode::CONFLICT,
                say(
                    "Hãy chuyển quyền sở hữu trước khi rời tổ chức.",
                    "Transfer ownership before leaving.",
                ),
            ));
        }
        decisions::log(tx, w, u, "member.left", None).await?;
        return depart(tx, w, u).await;
    }
    if !owner && !(role == "admin" && f.op == "remove") {
        return Err(DENIED);
    }
    if f.op == "dissolve" {
        if f.body.trim() != name.trim() {
            return Err(BAD);
        }
        if tx
            .query_opt(
                "select 1 from workspace_memberships m join users p on p.id=m.user_id
        where m.workspace_id=$1 and m.user_id<>$2 and p.status='active' limit 1",
                &[&w, &u],
            )
            .await?
            .is_some()
        {
            return Err(Failure(
                StatusCode::CONFLICT,
                say(
                    "Tổ chức vẫn còn thành viên khác.",
                    "The organization still has other members.",
                ),
            ));
        }
        // Records reference memberships, so remove them before the memberships.
        tx.execute(
            "delete from organization_profiles where workspace_id=$1",
            &[&w],
        )
        .await?;
        return one(tx
            .execute("delete from workspaces where id=$1", &[&w])
            .await?);
    }
    let person = f.person.filter(|p| *p != u).ok_or(BAD)?;
    // The share lock keeps a concurrent account deletion from leaving no active owner.
    let target: String = tx
        .query_opt(
            "select m.role from workspace_memberships m join users p on p.id=m.user_id
        where m.workspace_id=$1 and m.user_id=$2 and p.status='active' for update of m for share of p",
            &[&w, &person],
        )
        .await?
        .ok_or(STALE)?
        .get(0);
    if f.op == "remove" {
        if !owner && target != "member" {
            return Err(DENIED);
        }
        decisions::log(tx, w, u, "member.removed", None).await?;
        return depart(tx, w, person).await;
    }
    if f.op != "transfer" {
        let (from, to, event) = if f.op == "promote" {
            ("member", "admin", "member.promoted")
        } else {
            ("admin", "member", "member.demoted")
        };
        one(tx
            .execute(
                "update workspace_memberships set role=$4 where workspace_id=$1 and user_id=$2 and role=$3",
                &[&w, &person, &from, &to],
            )
            .await?)?;
        return decisions::log(tx, w, u, event, Some(person)).await;
    }
    decisions::log(tx, w, u, "owner.transferred", Some(person)).await?;
    one(tx
        .execute(
            "update workspace_memberships set role='owner' where workspace_id=$1 and user_id=$2",
            &[&w, &person],
        )
        .await?)?;
    one(tx
        .execute(
            "update workspace_memberships set role='member' where workspace_id=$1 and user_id=$2",
            &[&w, &u],
        )
        .await?)
}

/// Shared records require a member as author. Hand them to a disabled anonymous
/// identity, as account deletion does, then drop the membership.
async fn depart(tx: &Transaction<'_>, w: Uuid, person: Uuid) -> Result<()> {
    let columns = [
        ("organization_issues", "created_by_user_id"),
        ("organization_issues", "resolved_by_user_id"),
        ("organization_disagreements", "raised_by_user_id"),
        ("organization_disagreements", "resolved_by_user_id"),
        ("organization_context_evidence", "created_by_user_id"),
        ("decisions", "created_by_user_id"),
        ("decisions", "responsible_user_id"),
        ("decision_views", "user_id"),
        ("principles", "created_by_user_id"),
        ("activity_events", "actor_user_id"),
        ("organization_invitations", "invited_by_user_id"),
    ];
    // Someone present must be able to finish what is still open.
    tx.execute(
        "update decisions set responsible_user_id=o.user_id,revision=revision+1
        from workspace_memberships o
        where decisions.workspace_id=$1 and responsible_user_id=$2 and stage in ('open','gathering','decided')
        and o.workspace_id=$1 and o.role='owner'",
        &[&w, &person],
    )
    .await?;
    // The log must not point back to the person through its subject.
    tx.execute(
        "update activity_events set subject_id=null where workspace_id=$1 and subject_id=$2",
        &[&w, &person],
    )
    .await?;
    let mut authored = false;
    for (table, column) in columns {
        authored |= tx
            .query_opt(
                &format!("select 1 from {table} where workspace_id=$1 and {column}=$2 limit 1"),
                &[&w, &person],
            )
            .await?
            .is_some();
    }
    if authored {
        let ghost: Uuid = tx
            .query_one(
                "insert into users(email,email_normalized,password_hash,status)
        values($1,$1,'disabled','disabled') returning id",
                &[&format!("{}@deleted.invalid", Uuid::new_v4())],
            )
            .await?
            .get(0);
        tx.execute(
            "insert into workspace_memberships(workspace_id,user_id,role) values($1,$2,'member')",
            &[&w, &ghost],
        )
        .await?;
        for (table, column) in columns {
            tx.execute(
                &format!("update {table} set {column}=$3 where workspace_id=$1 and {column}=$2"),
                &[&w, &person, &ghost],
            )
            .await?;
        }
    }
    one(tx
        .execute(
            "delete from workspace_memberships where workspace_id=$1 and user_id=$2",
            &[&w, &person],
        )
        .await?)
}

async fn save(a: &App, u: Uuid, f: Org) -> Result<()> {
    let max = if matches!(f.op.as_str(), "role" | "team" | "create" | "duty") {
        1200
    } else {
        2400
    };
    if [&f.extra, &f.why, &f.against]
        .iter()
        .any(|v| v.chars().count() > max)
        || (f.op == "evidence" && f.why.trim().is_empty() && f.against.trim().is_empty())
    {
        return Err(BAD);
    }
    let address = f.body.trim().to_lowercase();
    if f.op == "invite" {
        if !auth::plausible(&address) {
            return Err(BAD);
        }
        quota(a, &u.to_string(), "organization.invite", 86400, 30).await?;
    }
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let b = f.body.trim();
    if matches!(
        f.op.as_str(),
        "transfer" | "leave" | "remove" | "dissolve" | "promote" | "demote" | "accept" | "decline"
    ) {
        if matches!(f.op.as_str(), "accept" | "decline") {
            answer(&tx, u, &f).await?;
        } else {
            govern(&tx, u, &f).await?;
        }
        tx.commit().await?;
        return Ok(());
    }
    if !matches!(f.op.as_str(), "join" | "assign" | "revoke") {
        check(b, 4000)?;
    }
    if f.op == "create" {
        let w: Uuid = tx
            .query_one(
                "insert into workspaces(kind,name,created_by_user_id)
        values('organization',$1,$2)
        returning id",
                &[&b, &u],
            )
            .await?
            .get(0);
        tx.execute(
            "insert into organization_profiles(workspace_id,handle,purpose) values($1,$2,$3)",
            &[&w, &format!("org_{}", w.simple()), &f.extra],
        )
        .await?;
        tx.execute(
            "insert into workspace_memberships(workspace_id,user_id,role) values($1,$2,'owner')",
            &[&w, &u],
        )
        .await?;
    } else {
        let w = f.org.ok_or(DENIED)?;
        let role: String = tx
            .query_opt(
                "select role
        from workspace_memberships
        join organization_profiles using(workspace_id)
        where workspace_id=$1
        and user_id=$2 for share",
                &[&w, &u],
            )
            .await?
            .ok_or(DENIED)?
            .get(0);
        let allowed = match f.op.as_str() {
            "issue" | "disagree" | "evidence" => true,
            "invite" | "revoke" => role != "member",
            _ => role == "owner",
        };
        if !allowed {
            return Err(DENIED);
        }
        if f.op == "invite"
            && tx
                .query_opt(
                    "select 1 from workspace_memberships m join users p on p.id=m.user_id where m.workspace_id=$1 and p.email_normalized=$2",
                    &[&w, &address],
                )
                .await?
                .is_some()
        {
            return Err(Failure(
                StatusCode::CONFLICT,
                say(
                    "Người này đã là thành viên.",
                    "This person is already a member.",
                ),
            ));
        }
        let id = || f.id.ok_or(BAD);
        let person = || f.person.ok_or(BAD);
        let n=match f.op.as_str(){
 "invite"=>{
        decisions::log(&*tx,w,u,"member.invited",None).await?;
        tx.execute("insert into organization_invitations(workspace_id,email_normalized,invited_by_user_id) values($1,$2,$3)
        on conflict(workspace_id,email_normalized) do update set invited_by_user_id=$3,created_at=now(),expires_at=now()+interval '14 days'",&[&w,&address,&u]).await?},
 "revoke"=>{
        decisions::log(&*tx,w,u,"member.uninvited",None).await?;
        tx.execute("delete from organization_invitations where workspace_id=$1 and id=$2",&[&w,&id()?]).await?},
 "role"=>tx.execute("insert into organization_roles(workspace_id,created_by_user_id,name,purpose,decision_scope) values($1,$2,$3,nullif($4,''),nullif($5,''))",&[&w,&u,&b,&f.extra,&f.why]).await?,
 "team"=>tx.execute("insert into organization_teams(workspace_id,created_by_user_id,name,purpose) values($1,$2,$3,nullif($4,''))",&[&w,&u,&b,&f.extra]).await?,
 "duty"=>tx.execute("insert into organization_responsibilities(workspace_id,created_by_user_id,role_id,statement,expected_outcome)
        values($1,$2,$3,$4,nullif($5,''))",&[&w,&u,&id()?,&b,&f.extra]).await?,
 "assign"=>tx.execute("insert into organization_role_assignments(workspace_id,assigned_by_user_id,role_id,user_id)
        values($1,$2,$3,$4)",&[&w,&u,&id()?,&person()?]).await?,
 "join"=>tx.execute("insert into organization_team_members(workspace_id,assigned_by_user_id,team_id,user_id)
        values($1,$2,$3,$4)",&[&w,&u,&id()?,&person()?]).await?,
 "issue"=>tx.execute("insert into organization_issues(workspace_id,created_by_user_id,title,observed_reality,tension)
        values($1,$2,$3,$4,$5)",&[&w,&u,&b,&check(&f.extra,4000)?,&check(&f.why,4000)?]).await?,
 "disagree"=>tx.execute("insert into organization_disagreements(workspace_id,raised_by_user_id,issue_id,statement,reasoning)
        select workspace_id,$2,id,$4,nullif($5,'')
        from organization_issues
        where workspace_id=$1
        and id=$3
        and status='open'",&[&w,&u,&id()?,&b,&f.extra]).await?,
 "resolve"|"settle"=>{let table=if f.op=="resolve"{"organization_issues"}else{"organization_disagreements"};
 tx.execute(&format!("update {table}
        set status='resolved',resolution=$4,resolved_by_user_id=$2,resolved_at=now(),updated_at=now()
        where workspace_id=$1
        and id=$3
        and status='open'"),&[&w,&u,&id()?,&b]).await?}
 "evidence"=>tx.execute("insert into organization_context_evidence(workspace_id,created_by_user_id,subject_user_id,context,observation,evidence_for,evidence_against)
        values($1,$2,$3,$4,$5,nullif($6,''),nullif($7,''))",&[&w,&u,&person()?,&b,&check(&f.extra,2400)?,&f.why.trim(),&f.against.trim()]).await?,
 _=>return Err(BAD)};
        one(n)?;
    }
    tx.commit().await?;
    drop(c);
    // The invitation is already saved and visible in the app. Email is a courtesy
    // with fixed text, so an organization name cannot carry a message to strangers.
    if f.op == "invite"
        && quota(a, &auth::digest(&address), "organization.mail", 86400, 3)
            .await
            .is_ok()
    {
        let text = format!(
            "Bạn được mời tham gia một tổ chức trên Principles. Đăng nhập hoặc tạo tài khoản bằng địa chỉ email này để xem và trả lời lời mời.\n{o}/today\n\nYou are invited to join an organization on Principles. Sign in or sign up with this email address to see and answer the invitation.\n{o}/today",
            o = a.origin
        );
        let _ = tokio::time::timeout(
            Duration::from_secs(8),
            auth::mail(
                a,
                &address,
                "Lời mời tham gia tổ chức · Organization invitation",
                &text,
            ),
        )
        .await;
    }
    Ok(())
}

#[derive(Deserialize)]
pub struct Play {
    org: Uuid,
    id: Option<Uuid>,
    partner: Option<Uuid>,
    rev: Option<i16>,
    #[serde(default)]
    body: String,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Command {
    Create {
        handle: String,
        partner: String,
        scenario: String,
    },
    Switch {
        id: Uuid,
        revision: i16,
    },
    Reply {
        id: Uuid,
        revision: i16,
        text: String,
    },
}
pub async fn play(
    State(a): State<App>,
    h: HeaderMap,
    input: Payload<Play, Command>,
) -> Result<Response> {
    let u = auth::require(&a, &h).await?.user;
    let c = a.db().await?;
    let api = matches!(input, Payload::Json(_));
    let f = match input {
        Payload::Form(f) => f,
        Payload::Json(Command::Create {
            handle,
            partner,
            scenario,
        }) => {
            let row=c.query_opt("select o.workspace_id,p.id from organization_profiles o join workspace_memberships me on me.workspace_id=o.workspace_id and me.user_id=$1 join workspace_memberships other on other.workspace_id=o.workspace_id join users p on p.id=other.user_id where o.handle=$2 and p.email_normalized=$3 and p.status='active'",&[&u,&handle,&partner.trim().to_lowercase()]).await?.ok_or(DENIED)?;
            Play {
                org: row.get(0),
                partner: Some(row.get(1)),
                body: scenario,
                id: None,
                rev: None,
            }
        }
        Payload::Json(cmd) => {
            let (id, rev, body) = match cmd {
                Command::Reply { id, revision, text } if matches!(revision, 0 | 1 | 3 | 4) => {
                    (id, revision, text)
                }
                Command::Switch { id, revision: 2 } => (id, 2, String::new()),
                _ => return Err(BAD),
            };
            let org=c.query_opt("select workspace_id from team_practice_sessions where id=$1 and $2 in (initiator,partner)",&[&id,&u]).await?.ok_or(DENIED)?.get(0);
            Play {
                org,
                id: Some(id),
                rev: Some(rev),
                partner: None,
                body,
            }
        }
    };
    let saved = f.id.unwrap_or_else(Uuid::new_v4);
    if let Some(id) = f.id {
        let rev = f.rev.ok_or(BAD)?;
        if rev != 2 {
            check(&f.body, 2000)?;
        }
        one(c.execute("update team_practice_sessions
        set replies=case when revision=2 then replies else array_append(replies,$5::text) end, revision=revision+1
        where workspace_id=$1
        and id=$2
        and revision=$3
        and ($4=initiator
        and revision in (0,2,3) or $4=partner
        and revision in (1,2,4))",&[&f.org,&id,&rev,&u,&f.body]).await?)?;
    } else {
        one(c
            .execute(
                "insert into team_practice_sessions(workspace_id,initiator,partner,scenario,id)
        values($1,$2,$3,$4,$5)",
                &[
                    &f.org,
                    &u,
                    &f.partner.ok_or(BAD)?,
                    &check(&f.body, 1200)?,
                    &saved,
                ],
            )
            .await?)?;
    }
    if api {
        return Ok((
            if f.id.is_none() {
                StatusCode::CREATED
            } else {
                StatusCode::OK
            },
            Json(json!({"id":saved})),
        )
            .into_response());
    }
    Ok(Redirect::to("/organization#practice").into_response())
}
