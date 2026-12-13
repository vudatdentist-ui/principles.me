use super::*;
fn form(w: Uuid, op: &str, label: &str, content: Markup) -> Markup {
    html! {details{summary{(label)}form method="post" action="/organization"{(hidden("org",w))(hidden("op",op))(content)(button(say("Lưu","Save")))}}}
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
                "select r.id,r.name,'role',array(select statement
        from organization_responsibilities
        where workspace_id=$1
        and role_id=r.id union
        select email
        from users
        join organization_role_assignments on users.id=user_id
        where workspace_id=$1
        and role_id=r.id)
        from organization_roles r
        where r.workspace_id=$1
        union all
        select t.id,t.name,'team',array(select email
        from users
        join organization_team_members on users.id=user_id
        where workspace_id=$1
        and team_id=t.id)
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
                "select d.id,issue_id,statement,resolution,u.email
        from organization_disagreements d
        join users u on u.id=d.raised_by_user_id
        where workspace_id=$1",
                &[&w],
            )
            .await?;
        let evidence = c
            .query(
                "select u.email,s.email,context,observation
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
 @for p in &people{p{(p.get::<_,&str>(1))" · "(p.get::<_,&str>(2))}}
 @if owner{
 (form(w,"invite",say("Thêm thành viên","Add member"),field("body","Email")))
 (form(w,"role",say("Tạo vai trò","Create a role"),field("body",say("Tên vai trò","Role name"))))
 (form(w,"team",say("Tạo nhóm","Create a team"),field("body",say("Tên nhóm","Team name"))))
 }
 @for r in structure{@let role=r.get::<_,&str>(2)=="role";
 section{strong{(r.get::<_,&str>(1))}p{(r.get::<_,Vec<String>>(3).join(" · "))}
 @if owner{
 @if role{(form(w,"duty",say("Thêm trách nhiệm","Add responsibility"),html!{(record(&r))(field("body",say("Trách nhiệm","Responsibility")))}))}
 (form(w,if role{"assign"}else{"join"},say("Phân công","Assign"),html!{(record(&r))(select())}))}
 }}
 }
 (form(w,"issue",say("Nêu vấn đề","Raise an issue"),html!{(field("body",say("Vấn đề","Problem")))(field("extra",say("Thực tế","Reality")))(field("why",say("Mâu thuẫn","Tension")))}))
 @for i in issues{section{strong{(i.get::<_,&str>(1))}small{(i.get::<_,&str>(5))}p{(i.get::<_,&str>(2))" · "(i.get::<_,&str>(3))}
 @if let Some(s)=i.get::<_,Option<&str>>(4){p{(s)}}@else{
 (form(w,"disagree",say("Nêu bất đồng","Raise a disagreement"),html!{(record(&i))(field("body",say("Quan điểm","Position")))}))
 @if owner{(form(w,"resolve",say("Giải quyết vấn đề","Resolve issue"),html!{(record(&i))(field("body",say("Cách giải quyết","Resolution")))}))}
 }
 @for d in &objections{@if d.get::<_,Uuid>(1)==i.get::<_,Uuid>(0){blockquote{(d.get::<_,&str>(4))" · "(d.get::<_,&str>(2))}
 @if let Some(s)=d.get::<_,Option<&str>>(3){p{(s)}}@else if owner{(form(w,"settle",say("Giải quyết bất đồng","Resolve disagreement"),html!{(record(d))(field("body",say("Kết luận","Resolution")))}))}
 }}
 }}
 (form(w,"evidence",say("Ghi nhận theo bối cảnh","Record contextual evidence"),html!{(select())(field("body",say("Bối cảnh","Context")))(field("extra",say("Quan sát","Observation")))}))
 @for e in evidence{p{(e.get::<_,&str>(0))" → "(e.get::<_,&str>(1))" · "(e.get::<_,&str>(2))" · "(e.get::<_,&str>(3))}}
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
}

pub async fn change(State(a): State<App>, h: HeaderMap, Form(f): Form<Org>) -> Result<Redirect> {
    let u = auth::require(&a, &h).await?.user;
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let b = f.body.trim();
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
 "role"|"team"=>{let table=if f.op=="role"{"organization_roles"}else{"organization_teams"};
 tx.execute(&format!("insert into {table}(workspace_id,created_by_user_id,name) values($1,$2,$3)"),&[&w,&u,&b]).await?}
 "duty"=>tx.execute("insert into organization_responsibilities(workspace_id,created_by_user_id,role_id,statement)
        values($1,$2,$3,$4)",&[&w,&u,&id()?,&b]).await?,
 "assign"=>tx.execute("insert into organization_role_assignments(workspace_id,assigned_by_user_id,role_id,user_id)
        values($1,$2,$3,$4)",&[&w,&u,&id()?,&person()?]).await?,
 "join"=>tx.execute("insert into organization_team_members(workspace_id,assigned_by_user_id,team_id,user_id)
        values($1,$2,$3,$4)",&[&w,&u,&id()?,&person()?]).await?,
 "issue"=>tx.execute("insert into organization_issues(workspace_id,created_by_user_id,title,observed_reality,tension)
        values($1,$2,$3,$4,$5)",&[&w,&u,&b,&check(&f.extra,4000)?,&check(&f.why,4000)?]).await?,
 "disagree"=>tx.execute("insert into organization_disagreements(workspace_id,raised_by_user_id,issue_id,statement)
        select workspace_id,$2,id,$4
        from organization_issues
        where workspace_id=$1
        and id=$3
        and status='open'",&[&w,&u,&id()?,&b]).await?,
 "resolve"|"settle"=>{let table=if f.op=="resolve"{"organization_issues"}else{"organization_disagreements"};
 tx.execute(&format!("update {table}
        set status='resolved',resolution=$4,resolved_by_user_id=$2,resolved_at=now()
        where workspace_id=$1
        and id=$3
        and status='open'"),&[&w,&u,&id()?,&b]).await?}
 "evidence"=>tx.execute("insert into organization_context_evidence(workspace_id,created_by_user_id,subject_user_id,context,observation)
        values($1,$2,$3,$4,$5)",&[&w,&u,&person()?,&b,&check(&f.extra,4000)?]).await?,
 _=>return Err(BAD)};
        one(n)?;
    }
    tx.commit().await?;
    Ok(Redirect::to("/organization"))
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
