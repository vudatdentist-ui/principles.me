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
        "Vấn đề, bất đồng và ghi nhận đã viết được giữ lại dưới danh tính ẩn. Phân công, buổi luyện tập chung và ghi nhận về người này sẽ bị xóa.",
        "Issues, disagreements and evidence they wrote stay under an anonymous identity. Their assignments, shared practice and evidence about them are deleted.",
    )
}
fn confirm(w: Uuid, op: &str, label: &str, note: &str, content: Markup) -> Markup {
    html! {details{summary{(label)}form method="post" action="/organization"{(hidden("org",w))(hidden("op",op))small{(note)}(content)button.danger{(label)}}}}
}

fn turn(rev: i16, first: bool) -> bool {
    matches!((rev, first), (0 | 3, true) | (1 | 4, false))
}

pub async fn view(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let u = auth::require(&a, &h).await?.user;
    let c = a.db().await?;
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
        sections.push(html!{article{h2{(org.get::<_,&str>(1))}p{(org.get::<_,Option<&str>>(2).unwrap_or_default())}
 details{summary{(say("Thành viên và phân công","Members and assignments"))}
 @for p in &people{@let person=p.get::<_,Uuid>(0);p{(p.get::<_,&str>(1))" · "(p.get::<_,&str>(2))}
 @if owner && person!=u{
 (confirm(w,"transfer",say("Chuyển quyền sở hữu","Transfer ownership"),say("Người này trở thành chủ sở hữu, còn bạn trở thành thành viên.","This person becomes the owner and you become a member."),hidden("person",person)))
 (confirm(w,"remove",say("Xóa khỏi tổ chức","Remove from organization"),departure(),hidden("person",person)))
 }}
 @if !owner{(confirm(w,"leave",say("Rời tổ chức","Leave organization"),departure(),html!{}))}
 @else if people.len()==1{(confirm(w,"dissolve",say("Xóa tổ chức","Delete organization"),say("Mọi dữ liệu của tổ chức sẽ mất vĩnh viễn. Nhập đúng tên tổ chức để xác nhận.","All organization data will be erased permanently. Type the organization name to confirm."),field("body",say("Tên tổ chức","Organization name"))))}
 @if owner{
 (form(w,"invite",say("Thêm thành viên","Add member"),field("body","Email")))
 (form(w,"role",say("Tạo vai trò","Create a role"),html!{(field("body",say("Tên vai trò","Role name")))(optional("extra",say("Mục đích","Purpose"),1200))(optional("why",say("Phạm vi quyết định","Decision scope"),1200))}))
 (form(w,"team",say("Tạo nhóm","Create a team"),html!{(field("body",say("Tên nhóm","Team name")))(optional("extra",say("Mục đích","Purpose"),1200))}))
 }
 @for r in structure{@let role=r.get::<_,&str>(2)=="role";
 section{strong{(r.get::<_,&str>(1))}p{(r.get::<_,&str>(4))}p{(r.get::<_,Vec<String>>(3).join(" · "))}
 @if owner{
 @if role{(form(w,"duty",say("Thêm trách nhiệm","Add responsibility"),html!{(record(&r))(field("body",say("Trách nhiệm","Responsibility")))(optional("extra",say("Kết quả mong đợi","Expected outcome"),1200))}))}
 (form(w,if role{"assign"}else{"join"},say("Phân công","Assign"),html!{(record(&r))(select())}))}
 }}
 }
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
        html! {details{summary{(say("Tạo tổ chức","Create an organization"))}form method="post"{(hidden("op","create"))(field("body",say("Tên tổ chức","Organization name")))(field("extra",say("Mục đích","Purpose")))(button(say("Tạo","Create")))}}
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
}

pub async fn state(State(a): State<App>, h: HeaderMap) -> Result<Json<Value>> {
    let m = auth::require(&a, &h).await?;
    read_state(&a, m.user).await
}

async fn read_state(a: &App, user: Uuid) -> Result<Json<Value>> {
    let organizations = a
        .db()
        .await?
        .query(include_str!("organization.sql"), &[&user])
        .await?
        .iter()
        .map(|r| r.get::<_, Value>(0))
        .collect::<Vec<_>>();
    Ok(Json(json!({"organizations":organizations})))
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
}

pub async fn update(
    State(a): State<App>,
    h: HeaderMap,
    method: Method,
    axum::extract::Path(resource): axum::extract::Path<String>,
    Json(q): Json<Input>,
) -> Result<(StatusCode, Json<Value>)> {
    let u = auth::require(&a, &h).await?.user;
    let patch = method == Method::PATCH;
    let mut org = None;
    let mut person = None;
    if resource != "workspaces" {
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
        read_state(&a, u).await?,
    ))
}

pub async fn change(State(a): State<App>, h: HeaderMap, Form(f): Form<Org>) -> Result<Redirect> {
    let u = auth::require(&a, &h).await?.user;
    save(&a, u, f).await?;
    Ok(Redirect::to("/organization"))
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
    let owner: bool = tx
        .query_opt(
            "select role='owner' from workspace_memberships where workspace_id=$1 and user_id=$2 for update",
            &[&w, &u],
        )
        .await?
        .ok_or(DENIED)?
        .get(0);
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
        return depart(tx, w, u).await;
    }
    if !owner {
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
    tx.query_opt(
        "select 1 from workspace_memberships m join users p on p.id=m.user_id
        where m.workspace_id=$1 and m.user_id=$2 and p.status='active' for update of m for share of p",
        &[&w, &person],
    )
    .await?
    .ok_or(STALE)?;
    if f.op == "remove" {
        return depart(tx, w, person).await;
    }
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
    ];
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
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let b = f.body.trim();
    if matches!(f.op.as_str(), "transfer" | "leave" | "remove" | "dissolve") {
        govern(&tx, u, &f).await?;
        tx.commit().await?;
        return Ok(());
    }
    if !matches!(f.op.as_str(), "join" | "assign") {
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
        let owner: bool = tx
            .query_opt(
                "select role='owner'
        from workspace_memberships
        join organization_profiles using(workspace_id)
        where workspace_id=$1
        and user_id=$2 for share",
                &[&w, &u],
            )
            .await?
            .ok_or(DENIED)?
            .get(0);
        if !owner && !matches!(f.op.as_str(), "issue" | "disagree" | "evidence") {
            return Err(DENIED);
        }
        let id = || f.id.ok_or(BAD);
        let person = || f.person.ok_or(BAD);
        let n=match f.op.as_str(){
 "invite"=>tx.execute("insert into workspace_memberships(workspace_id,user_id,role)
        select $1,id,'member'
        from users
        where email_normalized=lower($2)
        and status='active'
        and email_verified_at is not null",&[&w,&b]).await?,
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
