use super::*;
use tokio_postgres::Transaction;
fn step(op: &str, r: &Row, label: &str, fields: Markup) -> Markup {
    html! {
     details{summary{(label)}form method="post" action="/me"{(hidden("op",op))(record(r))(fields)(button("Lưu"))}}
    }
}
pub async fn goals(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let w = m.space;
    let goals=c.query("select id,desired_state,why_it_matters from goals where workspace_id=$1 order by created_at desc",&[&w]).await?;
    let timeline=c.query("select id,goal_id,kind,body,created_at from (
 select id,goal_id,'Thực tế' kind,statement body,created_at from observations where workspace_id=$1 and acceptance_state in ('accepted','revised')
 union all select id,goal_id,'Vấn đề',statement,created_at from problems where workspace_id=$1
 union all select id,goal_id,'Giả thuyết nguyên nhân',root_cause_hypothesis,created_at from diagnoses where workspace_id=$1
 union all select id,goal_id,'Thiết kế',machine_change||' → '||expected_result||' · '||success_signal,created_at from designs where workspace_id=$1
 union all select a.id,d.goal_id,'Hành động',a.commitment||' · '||a.status,a.created_at from execution_actions a join designs d on a.design_id=d.id and a.workspace_id=d.workspace_id where a.workspace_id=$1
 union all select id,goal_id,'Kết quả',actual_result||' · '||comparison,created_at from outcomes where workspace_id=$1
 union all select id,goal_id,'Phản tư',happened||coalesce(' · '||learning,''),created_at from reflections where workspace_id=$1
 ) t order by created_at,id",&[&w]).await?;
    Ok(page(
        "/me",
        "Mục tiêu",
        html! {
        form method="post"{(hidden("op","goal"))(field("body","Bạn muốn đạt được điều gì?"))(field("extra","Vì sao điều đó quan trọng?"))(button("Thêm mục tiêu"))}
        @for g in goals{article{
        h2{(g.get::<_,&str>(1))}p{(g.get::<_,Option<&str>>(2).unwrap_or_default())}
        (step("observe",&g,"Ghi nhận thực tế",field("body","Bạn quan sát được gì?")))
        (step("problem",&g,"Xác định vấn đề",field("body","Điều gì cản trở bạn?")))
        @for r in &timeline{@if r.get::<_,Option<Uuid>>(1)==Some(g.get(0)){
        @let k=r.get::<_,&str>(2);
        section{small{(k)} p{(r.get::<_,&str>(3))}
        @match k{
        "Vấn đề"=>{(step("diagnose",r,"Chẩn đoán",field("body","Giả thuyết nguyên nhân gốc")))}
        "Giả thuyết nguyên nhân"=>{(step("design",r,"Thiết kế thay đổi",html!{(field("body","Thay đổi cách làm"))(field("extra","Kết quả dự kiến"))(field("signal","Dấu hiệu thành công"))(field("reason","Cơ sở"))}))}
        "Thiết kế"=>{(step("act",r,"Thêm hành động",field("body","Việc cần làm")))
        (step("outcome",r,"Đánh giá bằng quan sát",html!{(field("body","Kết quả thực tế"))select name="extra"{@for (v,label) in [("improved","Tốt hơn"),("mixed","Đan xen"),("worse","Kém hơn"),("unclear","Chưa rõ")]{option value=(v){(label)}}}}))}
        "Hành động"=>{(step("status",r,"Cập nhật hành động",html!{select name="body"{option value="completed"{"Hoàn thành"}option value="cancelled"{"Hủy"}option value="pending"{"Mở lại"}}}))}
        "Kết quả"=>{(step("reflect",r,"Phản tư về kết quả",html!{(field("body","Điều đã xảy ra"))(field("extra","Điều rút ra"))}))}
        _=>{}
        }
        }
        }}
        }}
        },
    ))
}
pub async fn learning(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let cases=c.query("select id,happened,learning from reflections where workspace_id=$1 and problem_id is not null and goal_id is not null and status='completed' order by created_at desc",&[&m.space]).await?;
    let patterns=c.query("select id,statement,implication,lifecycle_state from learning_patterns where workspace_id=$1 order by created_at desc",&[&m.space]).await?;
    Ok(page(
        "/learning",
        "Học hỏi",
        html! {
        a href="/me"{"Xem lại mục tiêu và kết quả"}
        @if cases.len()>=2{form method="post"{(hidden("op","pattern"))
        @for name in ["id","second"]{label{"Chọn một lần phản tư" select name=(name){@for (idx,r) in cases.iter().enumerate(){option value=(r.get::<_,Uuid>(0)) selected[idx==usize::from(name=="second")]{(r.get::<_,&str>(1))}}}}}
        (field("body","Điều có vẻ lặp lại"))(field("extra","Bạn muốn thử điều gì?"))(button("Lưu giả thuyết"))}
        }@else{p{"Cần ít nhất hai lần phản tư về kết quả để so sánh."}}
        @for r in patterns{article{h2{(r.get::<_,&str>(1))}p{(r.get::<_,&str>(2))}small{(r.get::<_,&str>(3))}
        form method="post"{(record(&r))(hidden("op","evaluate"))select name="body"{option value="challenged"{"Đặt lại vấn đề"}option value="retired"{"Ngừng áp dụng"}option value="active"{"Đang kiểm chứng"}}(button("Cập nhật"))}}}
        @for r in cases{article{p{(r.get::<_,&str>(1))}blockquote{(r.get::<_,Option<&str>>(2).unwrap_or_default())}}}
        },
    ))
}
#[derive(Deserialize)]
pub struct Change {
    op: String,
    id: Option<Uuid>,
    second: Option<Uuid>,
    body: String,
    #[serde(default)]
    extra: String,
    #[serde(default)]
    signal: String,
    #[serde(default)]
    reason: String,
}
async fn observe(tx: &Transaction<'_>, m: Member, goal: Uuid, body: &str) -> Result<(Uuid, Uuid)> {
    let evidence:Uuid=tx.query_one("insert into evidence_records(workspace_id,created_by_user_id,source_type,provider,content) values($1,$2,'user_statement','user',$3) returning id",&[&m.space,&m.user,&body]).await?.get(0);
    let obs:Uuid=tx.query_one("insert into observations(workspace_id,created_by_user_id,goal_id,statement) values($1,$2,$3,$4) returning id",&[&m.space,&m.user,&goal,&body]).await?.get(0);
    tx.execute("insert into observation_evidence(workspace_id,observation_id,evidence_id) values($1,$2,$3)",&[&m.space,&obs,&evidence]).await?;
    Ok((evidence, obs))
}
pub async fn change(State(a): State<App>, h: HeaderMap, Form(f): Form<Change>) -> Result<Redirect> {
    let m = auth::require(&a, &h).await?;
    let (w, u) = (m.space, m.user);
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    let b = check(&f.body, 8000)?;
    let x = || check(&f.extra, 8000);
    let id = if f.op == "goal" {
        Uuid::nil()
    } else {
        f.id.ok_or(BAD)?
    };
    let n=match f.op.as_str(){
 "goal"=>tx.execute("insert into goals(workspace_id,created_by_user_id,desired_state,why_it_matters) values($1,$2,$3,$4)",&[&w,&u,&b,&x()?]).await?,
 "observe"=>{observe(&tx,m,id,b).await?;1}
 "problem"=>tx.execute("insert into problems(workspace_id,created_by_user_id,goal_id,statement) values($1,$2,$3,$4)",&[&w,&u,&id,&b]).await?,
 "diagnose"=>tx.execute("insert into diagnoses(workspace_id,created_by_user_id,goal_id,problem_id,symptom,root_cause_hypothesis,acceptance_state) select workspace_id,$2,goal_id,id,statement,$4,'accepted' from problems where workspace_id=$1 and id=$3",&[&w,&u,&id,&b]).await?,
 "design"=>tx.execute("insert into designs(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,machine_change,rationale,expected_result,success_signal,acceptance_state) select workspace_id,$2,goal_id,problem_id,id,$4,$5,$6,$7,'accepted' from diagnoses where workspace_id=$1 and id=$3",&[&w,&u,&id,&b,&check(&f.reason,4000)?,&x()?,&check(&f.signal,4000)?]).await?,
 "act"=>{tx.query_opt("select id from designs where workspace_id=$1 and id=$2 and lifecycle_state='active' for update",&[&w,&id]).await?.ok_or(STALE)?;
 tx.execute("insert into execution_actions(workspace_id,design_id,position,commitment) select $1,$2,coalesce(max(position)+1,0),$3 from execution_actions where workspace_id=$1 and design_id=$2",&[&w,&id,&b]).await?}
 "status"=>tx.execute("update execution_actions set status=$3,completed_at=case when $3='completed' then now() end,updated_at=now() where workspace_id=$1 and id=$2",&[&w,&id,&b]).await?,
 "outcome"=>{
 let goal=tx.query_opt("update designs set lifecycle_state='evaluated',updated_at=now() where workspace_id=$1 and id=$2 and lifecycle_state='active' and exists(select from execution_actions where workspace_id=$1 and design_id=$2 and status='completed') and not exists(select from execution_actions where workspace_id=$1 and design_id=$2 and status='pending') returning goal_id",&[&w,&id]).await?.ok_or(STALE)?.get(0);
 let (e,o)=observe(&tx,m,goal,b).await?;
 tx.execute("insert into outcomes(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,design_id,evidence_id,observation_id,expected_result,actual_result,comparison) select workspace_id,$2,goal_id,problem_id,diagnosis_id,id,$4,$5,expected_result,$6,$7 from designs where workspace_id=$1 and id=$3",&[&w,&u,&id,&e,&o,&b,&x()?]).await?}
 "reflect"=>tx.execute("with r as (insert into reflections(workspace_id,created_by_user_id,goal_id,problem_id,happened,learning,status) select workspace_id,$2,goal_id,problem_id,$4,$5,'completed' from outcomes where workspace_id=$1 and id=$3 returning *) insert into outcome_reflections(workspace_id,reflection_id,outcome_id,goal_id,problem_id) select workspace_id,id,$3,goal_id,problem_id from r",&[&w,&u,&id,&b,&x()?]).await?,
 "pattern"=>{
 let p:Uuid=tx.query_one("insert into learning_patterns(workspace_id,created_by_user_id,kind,statement,implication,acceptance_state) values($1,$2,'recurring_pattern',$3,$4,'accepted') returning id",&[&w,&u,&b,&x()?]).await?.get(0);
 for (pos,r) in [id,f.second.ok_or(BAD)?].into_iter().enumerate(){one(tx.execute("insert into learning_pattern_cases(workspace_id,pattern_id,reflection_id,goal_id,problem_id,position) select workspace_id,$2,id,goal_id,problem_id,$4 from reflections where workspace_id=$1 and id=$3 and status='completed'",&[&w,&p,&r,&(pos as i32)]).await?)?;}1}
 "evaluate"=>tx.execute("update learning_patterns set lifecycle_state=$3,updated_at=now() where workspace_id=$1 and id=$2 and lifecycle_state<>'applied'",&[&w,&id,&b]).await?,
 _=>return Err(BAD)};
    one(n)?;
    tx.commit().await?;
    Ok(Redirect::to(
        if matches!(f.op.as_str(), "pattern" | "evaluate") {
            "/learning"
        } else {
            "/me"
        },
    ))
}
