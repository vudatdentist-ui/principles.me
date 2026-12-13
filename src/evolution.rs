use super::*;
use tokio_postgres::Transaction;
fn step(op: &str, r: &Row, label: &str, fields: Markup) -> Markup {
    html! {
     details{summary{(label)}form method="post" action="/me"{(hidden("op",op))(record(r))(fields)(button(say("Lưu","Save")))}}
    }
}

pub async fn goals(State(a): State<App>, h: HeaderMap) -> Result<Html<String>> {
    let m = auth::require(&a, &h).await?;
    let c = a.db().await?;
    let w = m.space;
    let goals = c
        .query(
            "select id,desired_state,why_it_matters,success_conditions,measures,accepted_tradeoffs,non_negotiables
        from goals
        where workspace_id=$1
        order by created_at desc",
            &[&w],
        )
        .await?;
    let timeline=c.query("select id,goal_id,kind,body,created_at
        from (
        select id,goal_id,'Thực tế' kind,statement body,created_at
        from observations
        where workspace_id=$1
        and acceptance_state in ('accepted','revised')
        union all
        select id,goal_id,'Vấn đề',statement,created_at
        from problems
        where workspace_id=$1
        union all
        select id,goal_id,'Giả thuyết nguyên nhân',root_cause_hypothesis,created_at
        from diagnoses
        where workspace_id=$1
        union all
        select id,goal_id,'Thiết kế',machine_change||' → '||expected_result||' · '||success_signal,created_at
        from designs
        where workspace_id=$1
        union all
        select a.id,d.goal_id,'Hành động',a.commitment||' · '||a.status,a.created_at
        from execution_actions a
        join designs d on a.design_id=d.id
        and a.workspace_id=d.workspace_id
        where a.workspace_id=$1
        union all
        select id,goal_id,'Kết quả',actual_result||' · '||comparison,created_at
        from outcomes
        where workspace_id=$1
        union all
        select id,goal_id,'Phản tư',happened||coalesce(' · '||learning,''),created_at
        from reflections
        where workspace_id=$1 ) t
        order by created_at,id",&[&w]).await?;
    let details = [
        (
            "success_conditions",
            say("Điều kiện thành công", "Success conditions"),
        ),
        ("measures", say("Cách đo tiến bộ", "Progress measures")),
        (
            "accepted_tradeoffs",
            say("Đánh đổi chấp nhận được", "Acceptable tradeoffs"),
        ),
        (
            "non_negotiables",
            say("Điều không thể đánh đổi", "Non-negotiables"),
        ),
    ];
    Ok(page(
        "/me",
        say("Mục tiêu", "Goals"),
        html! {
               form method="post"{(hidden("op","goal"))(field("body",say("Bạn muốn đạt được điều gì?","What do you want to achieve?")))(field("extra",say("Vì sao điều đó quan trọng?","Why does this matter?")))details{
                summary{(say("Điều kiện và giới hạn","Success and constraints"))}
                @for (key,label) in details{label{(label) input name=(key) maxlength="2000";}}
               }(button(say("Thêm mục tiêu","Add goal")))}
               @for g in goals{article{
               h2{(g.get::<_,&str>(1))}p{(g.get::<_,Option<&str>>(2).unwrap_or_default())}
               @for (key,label) in details{
                  @if let Some(v)=g.get::<_,Option<&str>>(key){p{strong{(label)}" · "(v)}}
               }
               (step("observe",&g,say("Ghi nhận thực tế","Record reality"),field("body",say("Bạn quan sát được gì?","What did you observe?"))))
               (step("problem",&g,say("Xác định vấn đề","Identify a problem"),field("body",say("Điều gì cản trở bạn?","What is getting in your way?"))))
               @for r in &timeline{@if r.get::<_,Option<Uuid>>(1)==Some(g.get(0)){
               @let k=r.get::<_,&str>(2);
               section{small{(match k{
        "Thực tế"=>say("Thực tế","Reality"),"Vấn đề"=>say("Vấn đề","Problem"),"Giả thuyết nguyên nhân"=>say("Giả thuyết nguyên nhân","Cause hypothesis"),"Thiết kế"=>say("Thiết kế","Design"),"Hành động"=>say("Hành động","Action"),"Kết quả"=>say("Kết quả","Outcome"),_=>say("Phản tư","Reflection")})} p{(r.get::<_,&str>(3))}
               @match k{
               "Vấn đề"=>{(step("diagnose",r,say("Chẩn đoán","Diagnosis"),field("body",say("Giả thuyết nguyên nhân gốc","Root cause hypothesis"))))}
               "Giả thuyết nguyên nhân"=>{(step("design",r,say("Thiết kế thay đổi","Design a change"),html!{(field("body",say("Thay đổi cách làm","Design change")))(field("extra",say("Kết quả dự kiến","Expected result")))(field("signal",say("Dấu hiệu thành công","Success signal")))(field("reason",say("Cơ sở","Rationale")))}))}
               "Thiết kế"=>{(step("act",r,say("Thêm hành động","Add action"),field("body",say("Việc cần làm","Commitment"))))
               (step("outcome",r,say("Đánh giá bằng quan sát","Review the observed result"),html!{(field("body",say("Kết quả thực tế","Actual outcome")))select name="extra"{@for (v,label) in [("improved",say("Tốt hơn","Improved")),("mixed",say("Đan xen","Mixed")),("worse",say("Kém hơn","Worse")),("unclear",say("Chưa rõ","Unclear"))]{option value=(v){(label)}}}}))}
               "Hành động"=>{(step("status",r,say("Cập nhật hành động","Update action"),html!{select name="body"{option value="completed"{(say("Hoàn thành","Complete"))}option value="cancelled"{(say("Hủy","Cancel"))}option value="pending"{(say("Mở lại","Reopen"))}}}))}
               "Kết quả"=>{(step("reflect",r,say("Phản tư về kết quả","Reflect on the outcome"),html!{(field("body",say("Điều đã xảy ra","What happened?")))(field("extra",say("Điều rút ra","Lesson")))}))}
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
    let cases = c
        .query(
            "select id,happened,learning
        from reflections
        where workspace_id=$1
        and problem_id is not null
        and goal_id is not null
        and status='completed'
        order by created_at desc",
            &[&m.space],
        )
        .await?;
    let rules = c
        .query(
            "select id,rule,xmin::text
        from principles
        where workspace_id=$1
        and acceptance_state in ('accepted','revised')
        and lifecycle_state<>'retired'
        order by updated_at desc",
            &[&m.space],
        )
        .await?;
    let patterns = c
        .query(
            "select id,statement,implication,lifecycle_state
        from learning_patterns
        where workspace_id=$1
        order by created_at desc",
            &[&m.space],
        )
        .await?;
    Ok(page(
        "/learning",
        say("Học hỏi", "Learning"),
        html! {
        a href="/me"{(say("Xem lại mục tiêu và kết quả","Review goals and outcomes"))}
        @if cases.len()>=2{form method="post"{(hidden("op","pattern"))
        @for name in ["id","second"]{label{(say("Chọn một lần phản tư","Select a reflection")) select name=(name){@for (idx,r) in cases.iter().enumerate(){option value=(r.get::<_,Uuid>(0)) selected[idx==usize::from(name=="second")]{(r.get::<_,&str>(1))}}}}}
        (field("body",say("Điều có vẻ lặp lại","What seems to repeat?")))(field("extra",say("Bạn muốn thử điều gì?","What would you like to try?")))(button(say("Lưu giả thuyết","Save hypothesis")))}
        }@else{p{(say("Cần ít nhất hai lần phản tư về kết quả để so sánh.","Compare at least two completed reflections to identify a pattern."))}}
        @for r in patterns{article{h2{(r.get::<_,&str>(1))}p{(r.get::<_,&str>(2))}small{(r.get::<_,&str>(3))}
        @if r.get::<_,&str>(3)=="active" && !rules.is_empty(){
          details{summary{(say("Điều chỉnh nguyên tắc","Revise a principle"))}
           @for rule in &rules{
            form method="post"{
             (record(&r))(hidden("op","apply"))(hidden("second",rule.get::<_,Uuid>(0)))(hidden("signal",rule.get::<_,&str>(2)))
             (area("body",say("Nguyên tắc sau khi sửa","Revised principle"),rule.get::<_,&str>(1),1500))
             (field("extra",say("Lý do điều chỉnh","Reason for revision")))(button(say("Áp dụng","Apply")))
            }
           }
          }
        }
        @if r.get::<_,&str>(3)!="applied"{form method="post"{(record(&r))(hidden("op","evaluate"))select name="body"{option value="challenged"{(say("Đặt lại vấn đề","Challenge"))}option value="retired"{(say("Ngừng áp dụng","Retire"))}option value="active"{(say("Đang kiểm chứng","Testing"))}}(button(say("Cập nhật","Update")))}}}}
        @for r in cases{article{p{(r.get::<_,&str>(1))}blockquote{(r.get::<_,Option<&str>>(2).unwrap_or_default())}}}
        },
    ))
}

#[derive(Deserialize)]
pub struct Change {
    op: String,
    id: Option<Uuid>,
    second: Option<Uuid>,
    success_conditions: Option<String>,
    measures: Option<String>,
    accepted_tradeoffs: Option<String>,
    non_negotiables: Option<String>,
    body: String,
    #[serde(default)]
    extra: String,
    #[serde(default)]
    signal: String,
    #[serde(default)]
    reason: String,
}

async fn observe(tx: &Transaction<'_>, m: Member, goal: Uuid, body: &str) -> Result<(Uuid, Uuid)> {
    let evidence:Uuid=tx.query_one("insert into evidence_records(workspace_id,created_by_user_id,source_type,provider,content)
        values($1,$2,'user_statement','user',$3)
        returning id",&[&m.space,&m.user,&body]).await?.get(0);
    let obs: Uuid = tx
        .query_one(
            "insert into observations(workspace_id,created_by_user_id,goal_id,statement)
        values($1,$2,$3,$4)
        returning id",
            &[&m.space, &m.user, &goal, &body],
        )
        .await?
        .get(0);
    tx.execute(
        "insert into observation_evidence(workspace_id,observation_id,evidence_id)
        values($1,$2,$3)",
        &[&m.space, &obs, &evidence],
    )
    .await?;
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
 "goal"=>{
 for item in [&f.success_conditions,&f.measures,&f.accepted_tradeoffs,&f.non_negotiables].into_iter().flatten(){
 if item.chars().count()>2000{return Err(BAD)}
 }
 tx.execute("insert into goals(workspace_id,created_by_user_id,desired_state,why_it_matters,
        success_conditions,measures,accepted_tradeoffs,non_negotiables)
        values($1,$2,$3,$4,nullif($5,''),nullif($6,''),nullif($7,''),nullif($8,''))",
        &[&w,&u,&b,&x()?,&f.success_conditions,&f.measures,&f.accepted_tradeoffs,&f.non_negotiables]).await?},
 "observe"=>{observe(&tx,m,id,b).await?;1}
 "problem"=>tx.execute("insert into problems(workspace_id,created_by_user_id,goal_id,statement)
        values($1,$2,$3,$4)",&[&w,&u,&id,&b]).await?,
 "diagnose"=>tx.execute("insert into diagnoses(workspace_id,created_by_user_id,goal_id,problem_id,symptom,root_cause_hypothesis,acceptance_state)
        select workspace_id,$2,goal_id,id,statement,$4,'accepted'
        from problems
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&b]).await?,
 "design"=>tx.execute("insert into designs(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,machine_change,rationale,expected_result,success_signal,acceptance_state)
        select workspace_id,$2,goal_id,problem_id,id,$4,$5,$6,$7,'accepted'
        from diagnoses
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&b,&check(&f.reason,4000)?,&x()?,&check(&f.signal,4000)?]).await?,
 "act"=>{tx.query_opt("select id
        from designs
        where workspace_id=$1
        and id=$2
        and lifecycle_state='active'
        for update",&[&w,&id]).await?.ok_or(STALE)?;
 tx.execute("insert into execution_actions(workspace_id,design_id,position,commitment)
        select $1,$2,coalesce(max(position)+1,0),$3
        from execution_actions
        where workspace_id=$1
        and design_id=$2",&[&w,&id,&b]).await?}
 "status"=>tx.execute("update execution_actions
        set status=$3,completed_at=case when $3='completed' then now() end,updated_at=now()
        where workspace_id=$1
        and id=$2",&[&w,&id,&b]).await?,
 "outcome"=>{
 let goal=tx.query_opt("update designs
        set lifecycle_state='evaluated',updated_at=now()
        where workspace_id=$1
        and id=$2
        and lifecycle_state='active'
        and exists(select
        from execution_actions
        where workspace_id=$1
        and design_id=$2
        and status='completed')
        and not exists(select
        from execution_actions
        where workspace_id=$1
        and design_id=$2
        and status='pending')
        returning goal_id",&[&w,&id]).await?.ok_or(STALE)?.get(0);
 let (e,o)=observe(&tx,m,goal,b).await?;
 tx.execute("insert into outcomes(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,design_id,evidence_id,observation_id,expected_result,actual_result,comparison)
        select workspace_id,$2,goal_id,problem_id,diagnosis_id,id,$4,$5,expected_result,$6,$7
        from designs
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&e,&o,&b,&x()?]).await?}
 "reflect"=>tx.execute("with r as (insert into reflections(workspace_id,created_by_user_id,goal_id,problem_id,happened,learning,status)
        select workspace_id,$2,goal_id,problem_id,$4,$5,'completed'
        from outcomes
        where workspace_id=$1
        and id=$3
        returning *)
        insert into outcome_reflections(workspace_id,reflection_id,outcome_id,goal_id,problem_id)
        select workspace_id,id,$3,goal_id,problem_id
        from r",&[&w,&u,&id,&b,&x()?]).await?,
 "pattern"=>{
 let p:Uuid=tx.query_one("insert into learning_patterns(workspace_id,created_by_user_id,kind,statement,implication,acceptance_state)
        values($1,$2,'recurring_pattern',$3,$4,'accepted')
        returning id",&[&w,&u,&b,&x()?]).await?.get(0);
 for (pos,r) in [id,f.second.ok_or(BAD)?].into_iter().enumerate(){one(tx.execute("insert into learning_pattern_cases(workspace_id,pattern_id,reflection_id,goal_id,problem_id,position)
        select workspace_id,$2,id,goal_id,problem_id,$4
        from reflections
        where workspace_id=$1
        and id=$3
        and status='completed'",&[&w,&p,&r,&(pos as i32)]).await?)?;}1}
 "apply"=>{
 let principle=f.second.ok_or(BAD)?;
 check(b,1500)?;
 tx.query_opt("select 1
        from learning_patterns
        where workspace_id=$1
        and id=$2
        and lifecycle_state='active'
        for update",&[&w,&id]).await?.ok_or(STALE)?;
 let prev=tx.query_opt("select trigger,rule,rationale,lifecycle_state
        from principles
        where workspace_id=$1
        and id=$2
        and xmin::text=$3
        and acceptance_state in ('accepted','revised')
        and lifecycle_state<>'retired'
        for update",&[&w,&principle,&f.signal]).await?.ok_or(STALE)?;
 let trigger=prev.get::<_,&str>(0);
 let rule=prev.get::<_,&str>(1);
 let rationale=prev.get::<_,Option<&str>>(2);
 let revised=if trigger==rule{b}else{trigger};
 tx.execute("insert into principle_learning_revisions(workspace_id,principle_id,pattern_id,created_by_user_id,previous_trigger,previous_rule,previous_rationale,revised_trigger,revised_rule,revised_rationale)
        values($1,$2,$3,$4,$5,$6,$7,$8,$9,$7)",&[&w,&principle,&id,&u,&trigger,&rule,&rationale,&revised,&b]).await?;
 tx.execute("insert into principle_versions(workspace_id,principle_id,previous_trigger,previous_rule,previous_rationale,previous_state,revised_trigger,revised_rule,revised_rationale,revised_state,reason)
        values($1,$2,$3,$4,$5,$6,$7,$8,$5,'testing',$9)",&[&w,&principle,&trigger,&rule,&rationale,&prev.get::<_,&str>(3),&revised,&b,&x()?]).await?;
 one(tx.execute("update principles
        set trigger=$3,rule=$4,acceptance_state='revised',lifecycle_state='testing',updated_at=now()
        where workspace_id=$1
        and id=$2",&[&w,&principle,&revised,&b]).await?)?;
 tx.execute("update learning_patterns
        set lifecycle_state='applied',applied_at=now(),updated_at=now()
        where workspace_id=$1
        and id=$2",&[&w,&id]).await?
 }
 "evaluate"=>tx.execute("update learning_patterns
        set lifecycle_state=$3,updated_at=now()
        where workspace_id=$1
        and id=$2
        and lifecycle_state<>'applied'",&[&w,&id,&b]).await?,
 _=>return Err(BAD)};
    one(n)?;
    tx.commit().await?;
    Ok(Redirect::to(
        if matches!(f.op.as_str(), "pattern" | "apply" | "evaluate") {
            "/learning"
        } else {
            "/me"
        },
    ))
}
