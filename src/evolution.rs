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
        select id,goal_id,'Thiết kế',concat_ws(E'\\n',machine_change,expected_result,success_signal),created_at
        from designs
        where workspace_id=$1
        union all
        select a.id,d.goal_id,'Hành động',a.commitment||' ('||case a.status when 'completed' then $2 when 'cancelled' then $3 else $4 end||')',a.created_at
        from execution_actions a
        join designs d on a.design_id=d.id
        and a.workspace_id=d.workspace_id
        where a.workspace_id=$1
        union all
        select id,goal_id,'Kết quả',actual_result||' ('||case comparison when 'improved' then $5 when 'mixed' then $6 when 'worse' then $7 else $8 end||')',created_at
        from outcomes
        where workspace_id=$1
        union all
        select id,goal_id,'Phản tư',concat_ws(E'\\n',happened,learning),created_at
        from reflections
        where workspace_id=$1 ) t
        order by created_at,id",&[&w,
            &say("xong","done"),&say("đã hủy","cancelled"),&say("chưa làm","to do"),
            &say("tốt hơn","improved"),&say("đan xen","mixed"),&say("kém hơn","worse"),&say("chưa rõ","unclear")]).await?;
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
               (lead("",g.get(1),g.get::<_,Option<&str>>(2).unwrap_or_default()))
               @for (key,label) in details{
                  @if let Some(v)=g.get::<_,Option<&str>>(key){(line(label,v))}
               }
               (step("observe",&g,say("Ghi nhận thực tế","Record reality"),field("body",say("Bạn quan sát được gì?","What did you observe?"))))
               (step("problem",&g,say("Xác định vấn đề","Identify a problem"),field("body",say("Điều gì cản trở bạn?","What is getting in your way?"))))
               @for r in &timeline{@if r.get::<_,Option<Uuid>>(1)==Some(g.get(0)){
               @let k=r.get::<_,&str>(2);
               section{(line(match k{
        "Thực tế"=>say("Thực tế","Reality"),"Vấn đề"=>say("Vấn đề","Problem"),"Giả thuyết nguyên nhân"=>say("Giả thuyết nguyên nhân","Cause hypothesis"),"Thiết kế"=>say("Thiết kế","Design"),"Hành động"=>say("Hành động","Action"),"Kết quả"=>say("Kết quả","Outcome"),_=>say("Phản tư","Reflection")},r.get::<_,&str>(3)))
               @match k{
               "Vấn đề"=>{(step("diagnose",r,say("Chẩn đoán","Diagnosis"),field("body",say("Giả thuyết nguyên nhân gốc","Root cause hypothesis"))))}
               "Giả thuyết nguyên nhân"=>{(step("design",r,say("Thiết kế thay đổi","Design a change"),html!{(field("body",say("Thay đổi cách làm","Design change")))(field("extra",say("Kết quả dự kiến","Expected result")))(field("signal",say("Dấu hiệu thành công","Success signal")))(field("reason",say("Cơ sở","Rationale")))}))}
               "Thiết kế"=>{(step("act",r,say("Thêm hành động","Add action"),field("body",say("Việc cần làm","Commitment"))))
               (step("outcome",r,say("Đánh giá bằng quan sát","Review the observed result"),html!{(field("body",say("Kết quả thực tế","Actual outcome")))select name="extra"{@for (v,label) in [("improved",say("Tốt hơn","Improved")),("mixed",say("Đan xen","Mixed")),("worse",say("Kém hơn","Worse")),("unclear",say("Chưa rõ","Unclear"))]{option value=(v){(label)}}}}))}
               "Hành động"=>{(step("status",r,say("Cập nhật hành động","Update action"),html!{select name="body"{option value="completed"{(say("Hoàn thành","Complete"))}option value="cancelled"{(say("Hủy","Cancel"))}option value="pending"{(say("Mở lại","Reopen"))}}}))}
               "Kết quả"=>{(step("reflect",r,say("Phản tư về kết quả","Reflect on the outcome"),html!{(field("body",say("Điều đã xảy ra","What happened?")))(field("extra",say("Điều rút ra","Lesson")))}))}
               "Phản tư"=>{form method="post" action="/api/people/principles/propose"{(hidden("reflectionId",r.get::<_,Uuid>(0)))(button(say("Đề xuất nguyên tắc từ phản tư","Propose a principle from this reflection")))}}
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
            "select id,happened,learning,problem_id
        from reflections
        where workspace_id=$1
        and problem_id is not null
        and goal_id is not null
        and status='completed'
        order by created_at desc",
            &[&m.space],
        )
        .await?;
    // A recurring pattern needs two different problems. Preselect such a pair.
    let other = cases
        .iter()
        .position(|r| r.get::<_, Uuid>(3) != cases[0].get::<_, Uuid>(3));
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
            "select id,statement,implication,lifecycle_state,supporting_evidence,contradicting_evidence,uncertainty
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
        @if cases.len()>=2{
        form method="post" action="/api/learning/patterns/propose"{
        (button(say("Nhờ AI so hai phản tư gần nhất với một nguyên tắc","Ask AI to compare your last two reflections and a principle")))}
        @if let Some(other)=other{form method="post"{(hidden("op","pattern"))
        @for name in ["id","second"]{label{(say("Chọn một lần phản tư","Select a reflection")) select name=(name){@for (idx,r) in cases.iter().enumerate(){option value=(r.get::<_,Uuid>(0)) selected[idx==if name=="second"{other}else{0}]{(r.get::<_,&str>(1))}}}}}
        (field("body",say("Điều có vẻ lặp lại","What seems to repeat?")))(field("extra",say("Bạn muốn thử điều gì?","What would you like to try?")))(button(say("Lưu giả thuyết","Save hypothesis")))}}@else{p{(learning::same_problem().1)}}
        }@else{p{(say("Cần ít nhất hai lần phản tư về kết quả để so sánh.","Compare at least two completed reflections to identify a pattern."))}}
        @for r in patterns{article{(lead("",r.get(1),r.get(2)))
        (line(say("Trạng thái","Status"),match r.get::<_,&str>(3){"active"=>say("Đang kiểm chứng","Testing"),"applied"=>say("Đã áp dụng","Applied"),"challenged"=>say("Đang xem lại","Challenged"),_=>say("Ngừng áp dụng","Retired")}))
        @for (idx,label) in [(4,say("Bằng chứng","Supporting evidence")),(5,say("Phản biện","Counterevidence")),(6,say("Điều chưa rõ","Uncertainty"))]{
            @if let Some(s)=r.get::<_,Option<&str>>(idx){(line(label,s))}
        }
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
        @for r in cases{article{(line(say("Đã xảy ra","Happened"),r.get::<_,&str>(1)))(line(say("Bài học","Lesson"),r.get::<_,Option<&str>>(2).unwrap_or_default()))}}
        },
    ))
}

#[derive(Deserialize, Default)]
pub struct Change {
    pub op: String,
    pub id: Option<Uuid>,
    pub second: Option<Uuid>,
    pub success_conditions: Option<String>,
    pub measures: Option<String>,
    pub accepted_tradeoffs: Option<String>,
    pub non_negotiables: Option<String>,
    pub body: String,
    #[serde(default)]
    pub extra: String,
    #[serde(default)]
    pub signal: String,
    #[serde(default)]
    pub reason: String,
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
    let mut c = a.db().await?;
    let tx = c.transaction().await?;
    commit(&tx, m, &f).await?;
    tx.commit().await?;
    Ok(Redirect::to(
        if matches!(f.op.as_str(), "pattern" | "apply" | "evaluate") {
            "/learning"
        } else {
            "/me"
        },
    ))
}

pub async fn commit(tx: &Transaction<'_>, m: Member, f: &Change) -> Result<Uuid> {
    let (w, u) = (m.space, m.user);
    let mut saved = Uuid::new_v4();
    let b = if f.op == "reflect" && f.body.is_empty() {
        ""
    } else {
        check(&f.body, 8000)?
    };
    if (f.op == "status" && !matches!(b, "completed" | "pending" | "cancelled"))
        || (f.op == "outcome"
            && !matches!(f.extra.as_str(), "improved" | "mixed" | "worse" | "unclear"))
        || (f.op == "evaluate" && !matches!(b, "challenged" | "active" | "retired"))
    {
        return Err(BAD);
    }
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
        success_conditions,measures,accepted_tradeoffs,non_negotiables,id,status)
        values($1,$2,$3,$4,nullif($5,''),nullif($6,''),nullif($7,''),nullif($8,''),$9,'chosen')",
        &[&w,&u,&b,&x()?,&f.success_conditions,&f.measures,&f.accepted_tradeoffs,&f.non_negotiables,&saved]).await?},
 "observe"=>{saved=observe(tx,m,id,b).await?.1;1}
 "problem"=>tx.execute("insert into problems(workspace_id,created_by_user_id,goal_id,statement,id,gap)
        values($1,$2,$3,$4,$5,nullif($6,''))",&[&w,&u,&id,&b,&saved,&f.extra]).await?,
 "diagnose"=>tx.execute("insert into diagnoses(workspace_id,created_by_user_id,goal_id,problem_id,symptom,root_cause_hypothesis,acceptance_state,id)
        select workspace_id,$2,goal_id,id,statement,$4,'accepted',$5
        from problems
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&b,&saved]).await?,
 "design"=>tx.execute("insert into designs(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,machine_change,rationale,expected_result,success_signal,acceptance_state,id)
        select workspace_id,$2,goal_id,problem_id,id,$4,$5,$6,$7,'accepted',$8
        from diagnoses
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&b,&check(&f.reason,4000)?,&x()?,&check(&f.signal,4000)?,&saved]).await?,
 "act"=>{tx.query_opt("select id
        from designs
        where workspace_id=$1
        and id=$2
        and lifecycle_state='active'
        for update",&[&w,&id]).await?.ok_or(STALE)?;
 tx.execute("insert into execution_actions(workspace_id,design_id,position,commitment,id)
        select $1,$2,coalesce(max(position)+1,0),$3,$4
        from execution_actions
        where workspace_id=$1
        and design_id=$2",&[&w,&id,&b,&saved]).await?}
 "status"=>{saved=id;tx.execute("update execution_actions
        set status=$3,completed_at=case when $3='completed' then now() end,updated_at=now()
        where workspace_id=$1
        and id=$2",&[&w,&id,&b]).await?},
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
        returning goal_id",&[&w,&id]).await?;
 let Some(goal)=goal else{
   let active=tx.query_opt("select lifecycle_state='active' from designs where workspace_id=$1 and id=$2",&[&w,&id]).await?.ok_or(STALE)?.get(0);
   return Err(Failure(StatusCode::CONFLICT,if active{
     say("Hãy hoàn thành ít nhất một hành động và không để hành động nào còn dang dở trước khi ghi kết quả.","Complete at least one action and leave none pending before recording the outcome.")
   }else{
     say("Kết quả của thiết kế này đã được ghi nhận.","The outcome of this design is already recorded.")
   }));
 };
 let goal=goal.get(0);
 let (e,o)=observe(tx,m,goal,b).await?;
 tx.execute("insert into outcomes(workspace_id,created_by_user_id,goal_id,problem_id,diagnosis_id,design_id,evidence_id,observation_id,expected_result,actual_result,comparison,id)
        select workspace_id,$2,goal_id,problem_id,diagnosis_id,id,$4,$5,expected_result,$6,$7,$8
        from designs
        where workspace_id=$1
        and id=$3",&[&w,&u,&id,&e,&o,&b,&x()?,&saved]).await?}
 "reflect"=>tx.execute("with r as (insert into reflections(workspace_id,created_by_user_id,goal_id,problem_id,happened,learning,status,id,expected,surprise)
        select workspace_id,$2,goal_id,problem_id,coalesce(nullif($4,''),actual_result),$5,'completed',$6,expected_result,nullif($7,'')
        from outcomes
        where workspace_id=$1
        and id=$3
        returning *)
        insert into outcome_reflections(workspace_id,reflection_id,outcome_id,goal_id,problem_id)
        select workspace_id,id,$3,goal_id,problem_id
        from r",&[&w,&u,&id,&b,&x()?,&saved,&f.reason]).await?,
 "pattern"=>{
 let ids=[id,f.second.ok_or(BAD)?];
 if !learning::distinct(tx,w,&ids).await?{return Err(learning::same_problem())}
 let p:Uuid=tx.query_one("insert into learning_patterns(workspace_id,created_by_user_id,kind,statement,implication,acceptance_state)
        values($1,$2,'recurring_pattern',$3,$4,'accepted')
        returning id",&[&w,&u,&b,&x()?]).await?.get(0);
 saved=p;
 learning::attach(tx,w,p,&ids).await?;1}
 "apply"=>{
 saved=id;
 let principle=f.second.ok_or(BAD)?;
 check(b,1500)?;
 learning::apply(tx,m,learning::Revision{pattern_id:id,principle_id:principle,trigger:None,rule:b.into(),rationale:None},Some(&f.signal),x()?).await?;
 1}
 "evaluate"=>{saved=id;tx.execute("update learning_patterns
        set lifecycle_state=$3,updated_at=now()
        where workspace_id=$1
        and id=$2
        and lifecycle_state<>'applied'",&[&w,&id,&b]).await?},
 _=>return Err(BAD)};
    one(n)?;
    Ok(saved)
}
