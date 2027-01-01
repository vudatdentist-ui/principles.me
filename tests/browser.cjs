const { chromium } = require('@playwright/test');
const { spawn, execFileSync } = require('node:child_process');
const { randomUUID, randomBytes, scryptSync, createHash } = require('node:crypto');
const http = require('node:http');
const assert = require('node:assert/strict');
const path = require('node:path');
const base = 'http://127.0.0.1:3848';
const db = new URL(process.env.DATABASE_URL);
assert.equal(db.hostname,'127.0.0.1');
assert.equal(db.pathname,'/rebuild');
const sql = query => execFileSync('psql',[db.href,'-XAtq','-v','ON_ERROR_STOP=1','-c',query],{encoding:'utf8'}).trim();
const password = randomUUID();
const digest = value=>createHash('sha256').update(value).digest('hex');
function seed(){
 const email=randomUUID()+'@example.invalid';
 const salt=randomBytes(16);
 const hash=['scrypt','16384',8,1,salt.toString('base64url'),scryptSync(password,salt,64).toString('base64url')].join('$');
 const [user,space]=sql("with u as (insert into users(email,email_normalized,password_hash,email_verified_at) values('"+email+"','"+email+"','"+hash+"',now()) returning id),w as (insert into workspaces(kind,name,created_by_user_id) select 'personal','Personal',id from u returning id,created_by_user_id) insert into workspace_memberships(workspace_id,user_id,role) select id,created_by_user_id,'owner' from w returning user_id,workspace_id").split('|');
 return {email,user,space};
}
const longAnswer = 'Cách học hiệu quả. '.repeat(500)+'[1] Kết thúc.';
let finishAnswer;
const releaseAnswer=new Promise(resolve=>{finishAnswer=resolve});
const expectedEffort=new Map([
 ['Làm sao học tốt?','low'],['So sánh hai cách học','medium'],
 ['Phân tích sâu cách học','high'],['dừng','low']
]);
const stub=http.createServer(async(req,res)=>{
 let body=''; for await(const chunk of req) body+=chunk;
 res.setHeader('Content-Type','application/json');
 if(req.url==='/v1/responses'){
 const request=JSON.parse(body);
 assert.equal(request.store,false);
 if(request.stream){
   const {question}=JSON.parse(request.input[0].content);
   const expected=expectedEffort.get(question);
   assert.equal(request.reasoning.effort,expected);
   assert.equal(request.instructions.includes('60-100'),expected==='low');
 }else if(request.instructions.startsWith('Evidence synthesis')){
   assert.equal(request.reasoning.effort,'medium');
 }else if(/^(Compare these two reflections|Coaching draft for |Review the last user)/.test(request.instructions)){
   assert.equal(request.reasoning.effort,'high');
 }
 assert(Array.isArray(request.input));
 assert.equal(request.input[0].role,'user');
 assert.equal(typeof request.input[0].content,'string');
 assert(!body.includes('riêng tư A'));
 if(request.instructions.startsWith('Compare these two reflections')){
   const data={kind:'recurring_pattern',statement:'Try again',implication:'Read aloud',supportingEvidence:'Two cases',contradictingEvidence:'Small sample',uncertainty:'Few observations',confidence:0.45,principleRevision:{proposedTrigger:'When learning',proposedRule:'Read carefully',proposedRationale:'Allows reflection'}};
   return res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(data)}]}]}));
 }
 if(request.instructions.startsWith('Coaching draft for ')){
   const drafts={
    problems:{statement:'Lack of practice',gap:'Needs more repetition'},
    diagnoses:{symptom:'Slow reading',proximateCause:'Interruptions',rootCauseHypothesis:'Distraction',supportingEvidence:'Short sessions',contradictingEvidence:'Good focus',alternativeHypotheses:'Fatigue',uncertainty:'Short sample',confidence:0.55},
    designs:{machineChange:'Study slowly',expectedResult:'Improved retention',successSignal:'Two sessions',rationale:'Focus more',actions:['Read ten pages','Write summary']},
    principles:{trigger:'When working',rule:'Read slowly',rationale:'Remember details',confidence:0.45}
   };
   const data=drafts[request.instructions.split(' ')[3].split('.')[0]];
   return res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(data)}]}]}));
 }
 if(request.stream){
   res.setHeader('Content-Type','text/event-stream');
   if(request.instructions.startsWith('Answer the library question')){
     const delta=text=>res.write('data: '+JSON.stringify({type:'response.output_text.delta',delta:text})+'\n\n');
     delta('Đang viết <b>ở đây</b> 📚. ');
     if(request.input[0].content.includes('dừng'))return res.end();
     await releaseAnswer;
     const {sources}=JSON.parse(request.input[0].content);
     assert.deepEqual(sources.map(s=>s.key),['[1]','[2]']);
     delta(longAnswer);
     delta(' [2');
     delta(']');
     return res.end('data: {"type":"response.completed","response":{"status":"completed"}}\n\n');
   }
   const frame=Buffer.from('data: '+JSON.stringify({type:'response.output_text.delta',delta:'học 📚'})+'\r\n\r\n');
   const split=frame.indexOf('📚')+1;
   res.write(frame.subarray(0,split));
   res.write(frame.subarray(split));
   if(request.input[0].content.includes('dừng'))return res.end();
   return res.end('data: {"type":"response.completed","response":{"status":"completed"}}\n\n');
 }
 if(request.instructions.startsWith('Evidence synthesis')||request.instructions.startsWith('Review the last user')){
   const data=request.instructions.startsWith('Evidence')?{summary:'Kết quả',limits:'',points:[{title:'Học',text:'Thực hành',sources:['R1']}]}:{strength:'good',adjustment:'shorter',example:'hello'};
   return res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text:JSON.stringify(data)}]}]}));
 }
 const text=request.instructions.startsWith('Answer the library question')?longAnswer:'Bạn có thể nói rõ hơn không?';
 res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text}]}]}));
 }else if(req.url==='/api/v1/workspace/books/vector-search'){
 const search=JSON.parse(body);
 assert.equal(search.topN,8);
 assert(expectedEffort.has(search.query));
 res.end(JSON.stringify({results:[{metadata:{title:'Sách thử',pageNumber:42},text:'Học qua thực hành.'},{metadata:{title:'Sách thử',chunkSource:'Chapter 69 > Polytopia > OEBPS/part0138.xhtml'},text:'Bằng chứng thứ hai.'}]}));
 }else if(req.url==='/api/v1/workspace/books'){
 res.end(JSON.stringify({workspace:[{slug:'books',documents:[{metadata:{title:'Sách thử'}}]}]}));
 }else{res.writeHead(404);res.end()}
});
async function main(){
 await new Promise(resolve=>stub.listen(0,'127.0.0.1',resolve));
 const service='http://127.0.0.1:'+stub.address().port;
 const env={...process.env,AI_DAILY_RESPONSES_CALLS:'300',APP_ORIGIN:base,PORT:'3848',AUTH_SIGNUP_MODE:'open',AUTH_ATTEMPTS_PER_15_MINUTES:'100',ANYTHINGLLM_BASE_URL:service,ANYTHINGLLM_LIBRARY_WORKSPACE:'books',ANYTHINGLLM_API_KEY:randomUUID(),AI_MODEL:'test',AI_BASE_URL:service+'/v1',AI_API_KEY:randomUUID(),AI_MAX_TOKENS:'2200'};
 delete env.PMAIL_SSO_SECRET;
 delete env.BREVO_API_KEY;
 sql("insert into rate_limit_buckets(scope_key,action,window_start,count) values('expired','test',now()-interval '3 days',1),('recent','test',now()-interval '1 day',1)");
 const proc=spawn(path.resolve('target/debug/principles'+(process.platform==='win32'?'.exe':'')),[],{env,stdio:'inherit'});
 let browser;
 try{
 for(let i=0;i<60;i++){if(proc.exitCode!==null)throw Error('server failed');if(await fetch(base+'/api/health').then(r=>r.ok).catch(()=>false))break;await new Promise(r=>setTimeout(r,200))}
 const a=seed(),b=seed(),c=seed();
 browser=await chromium.launch();
 const page=await browser.newPage({viewport:{width:1360,height:850}});
 page.setDefaultTimeout(4500);page.on('response',r=>{if(r.status()>=400)console.log(new URL(r.url()).pathname,r.status())});
 const errors=[];
 page.on('pageerror',e=>{errors.push(e.message);console.log(e.message)});
 const go=async route=>{const resp=await page.goto(base+route);assert.equal(resp.status(),200,route)};
 const shot=async(name,p=page)=>{assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),name);if(process.env.SCREEN_DIR)await p.screenshot({path:path.join(process.env.SCREEN_DIR,name+'.png')})};
 const click=async name=>page.getByRole('button',{name,exact:true}).first().click();
 const post=async (p,route,form,expected=303,origin=base)=>{
 const res=await p.request.post(base+route,{form,headers:{origin},maxRedirects:0});
 assert.equal(res.status(),expected,route+' '+(form.op||form.action||'')+' HTTP '+res.status());return res};
 const login=async who=>{const p=await browser.newPage();await post(p,'/api/auth/signin',{email:who.email,password});return p};
 await go('/');await shot('login');
 await click('English');
 await page.getByRole('heading',{name:'Sign in'}).waitFor();
 await go('/');assert.equal(await page.locator('html').getAttribute('lang'),'en');
 await click('Tiếng Việt');
 await page.getByRole('heading',{name:'Đăng nhập'}).waitFor();
 await page.fill('[name=email]',a.email);await page.fill('[name=password]',password);await click('Đăng nhập');await page.waitForURL(base+'/today');await go('/knowledge');await shot('library');
 const join=async(p,org)=>post(p,'/organization',{op:'accept',id:sql("select id from organization_invitations where workspace_id='"+org+"'")});
 const other=await login(b),outsider=await login(c);
 console.log('PASS Node scrypt, browser sign-in, Rust session');
 const wb='/api/workbench';
 const note={action:'note',kind:'note',body:'riêng tư A'};
 await post(page,wb,note,403,'https://other.invalid');
 await post(page,wb,{...note,body:'a'.repeat(32001)},400);
 await post(page,wb,note);
 const [id,version]=sql("select id,xmin::text from journal_entries where workspace_id='"+a.space+"'").split('|');
 await post(other,wb,{...note,action:'remove',id,version},409);
 const race=await Promise.all(Array.from({length:6},()=>page.request.post(base+wb,{form:{...note,action:'edit',id,version},headers:{origin:base},maxRedirects:0})));
 assert.equal(race.filter(r=>r.status()===303).length,1);
 assert.equal(race.filter(r=>r.status()===409).length,5);
 await post(page,wb,{...note,action:'edit',id,version},409);
 assert.equal((await other.request.get(base+'/practice?from='+id)).status(),409);
 for(const url of await page.locator('link[rel=stylesheet],script[src]').evaluateAll(nodes=>nodes.map(n=>n.href||n.src))){
   assert.match(new URL(url).pathname,/^\/(app|style)-[0-9a-f]{64}\.(css|js)$/);
   assert.match((await page.request.get(url)).headers()['cache-control'],/immutable/);
 }
 assert.equal((await page.request.get(base+'/reflection')).headers()['cache-control'],'no-store');
 const interrupted=await page.request.post(base+'/api/ask',{form:{question:'dừng'},headers:{origin:base}});
 const partial=await interrupted.text();
 assert(partial.includes('bị gián đoạn')&&!partial.includes('Đưa vào Phản tư'));
 await page.fill('[name=question]','Làm sao học tốt?');
 await page.getByRole('button',{name:'Hỏi thư viện'}).click({noWaitAfter:true});
 try{
   await page.waitForFunction(()=>document.querySelector('p.answer')?.textContent.includes('📚'));
   assert.equal(await page.locator('.answer b').count(),0);
   assert.equal(await page.getByText('Đưa vào Phản tư',{exact:true}).count(),0);
   assert(await page.locator('.answer-progress').isVisible());
 }finally{finishAnswer()}
 console.log('PASS early HTML text, escaped model output, partial stream rejection and asset cache boundaries');
  const citation=page.locator('p.answer button').filter({hasText:'[2]'});
 await citation.click();
 const opened=page.locator('.sources details[open]');
 assert.match(await opened.locator('summary').innerText(),/Chapter 69, Polytopia/);
 assert.equal(await opened.locator('blockquote').innerText(),'Bằng chứng thứ hai.');
 assert.equal(await opened.locator('.muted').innerText(),'OEBPS/part0138.xhtml');
 assert.equal(await page.locator('.answer b').count(),0);
 await page.getByText('Đưa vào Phản tư',{exact:true}).click();
 assert((await page.inputValue('[name=body]')).includes('[2] Sách thử · Chapter 69 · Polytopia'));
 assert((await page.inputValue('[name=body]')).includes(longAnswer));
 await click('Lưu phản tư');await page.waitForURL(base+'/reflection');
 const newest=page.locator('article').first();
 assert(!(await newest.innerText()).includes('Kết thúc.'));
 await newest.getByText('Xem thêm',{exact:true}).click();
 assert((await newest.innerText()).includes('Kết thúc.'));
 await page.setViewportSize({width:390,height:844});
 await shot('journal');
 const exact='Bắt đầu\n'+ 'ấ'.repeat(31986)+'\nHẾT!!';assert.equal(exact.length,32000);
 await page.locator('textarea[name=body]').first().fill(exact);await click('Đăng');await page.waitForLoadState();
 await page.locator('article').first().locator('.options>summary').click();
 await page.locator('article').first().getByRole('link',{name:'Luyện tập tình huống này'}).click();
 assert.equal(await page.inputValue('[name=body]'),exact);
 await click('Lưu tình huống');await page.waitForURL(base+'/practice');await page.reload();
 await page.getByText('Xem toàn bộ tình huống').click();
 assert.equal(await page.locator('article details p').first().textContent(),exact);
 await shot('practice');
 const item=sql("select id from practice_cases where workspace_id='"+a.space+"'");
 await post(page,'/api/practice',{id:item});
 const parent=sql("select id from practice_turns where case_id='"+item+"'");
 await post(page,'/api/practice',{id:item,parent,reply:'Tôi cần thêm thời gian.'});
 await post(other,'/api/practice',{id:item,parent,reply:'no'},409);
 console.log('PASS journal, limits, conflicts, cross-account checks, retrieval contract, conversation');
 await post(page,wb,{action:'principle',title:'Quan sát',origin:id});
 const [rule,v]=sql("select id,xmin::text from principles where workspace_id='"+a.space+"'").split('|');
 await post(page,wb,{action:'decide',id:rule,body:'Khi khó',extra:'Đợi'});
 await post(page,wb,{action:'revise',id:rule,version:v,title:'Quan sát kỹ',extra:'Cần dữ kiện',kind:'trusted'});
 assert.equal(sql("select principle_rule from decision_entries where principle_id='"+rule+"'"),'Quan sát');
 await go('/principles');await shot('principles');
 const change=(op,id,body,extra='',fields={})=>post(page,'/me',{op,...(id?{id}:{}),body,extra,...fields});
 const last=table=>sql("select id from "+table+" where workspace_id='"+a.space+"' order by created_at desc limit 1");
 const cases=[];
 for(let i=0;i<2;i++){
 await change('goal',null,'Học tốt','Tiến bộ',{measures:'Số bài đã đọc',success_conditions:'Mỗi ngày',non_negotiables:'Thời gian ngủ',accepted_tradeoffs:'Ít xem TV hơn'});
 const goal=last('goals');await change('observe',goal,'Học mỗi tối');await change('problem',goal,'Chưa hiểu');
 await change('diagnose',last('problems'),'Thiếu tập trung');
 await change('design',last('diagnoses'),'Đọc sâu','Hiểu bài',{reason:'Thực hành',signal:'Làm bài'});
 const design=last('designs');
 await change('act',design,'Đọc');await change('status',last('execution_actions'),'completed');
 assert.equal(sql("select count(*) from outcomes where design_id='"+design+"'"),'0');
 await change('outcome',design,'Hiểu bài','improved');await change('reflect',last('outcomes'),'Đọc xong','Rút kinh nghiệm');
 cases.push(last('reflections'));
 }
 await change('pattern',cases[0],'Đọc sâu','Thử lại',{second:cases[1]});
 await go('/me');assert((await page.locator('main').innerText()).includes('Số bài đã đọc'));await shot('goals');
 const before=sql("select count(*) from goals");
 await page.locator('input[name=body]').first().fill('Tập luyện');
 await click('Nhờ AI góp ý bản nháp');
 await click('Dùng gợi ý');
 assert.equal(await page.locator('input[name=body]').first().inputValue(),'Bạn có thể nói rõ hơn không?');
 const suggest=await post(page,'/api/assist',{intent:'goal',context:'Muốn học tốt hơn.'},200);
 assert((await suggest.json()).proposal);
 assert.equal(sql("select count(*) from goals"),before);await go('/learning');await shot('learning');
 const apply={op:'apply',id:last('learning_patterns'),second:rule,signal:sql("select xmin::text from principles where id='"+rule+"'"),body:'Quan sát bằng chứng',extra:'Học hỏi'};
 await post(page,'/learning',apply);
 await post(page,'/learning',apply,409);
 assert.equal(sql("select count(*) from principle_versions where principle_id='"+rule+"'"),'2');
 console.log('PASS decision snapshot, outcomes, pattern');
 const orgPath='/organization',play='/api/team-practice';
 await post(page,orgPath,{op:'create',body:'Học nhóm',extra:'Đọc sách'});
 const org=sql("select id from workspaces where kind='organization' and created_by_user_id='"+a.user+"'");
 await post(page,orgPath,{op:'invite',org,body:b.email});await join(other,org);
 await post(other,orgPath,{op:'role',org,body:'Quản lý'},403);
 await post(outsider,orgPath,{op:'issue',org,body:'Sai'},403);
 await post(page,orgPath,{op:'role',org,body:'Điều phối'});
 const role=sql("select id from organization_roles where workspace_id='"+org+"'");
 await post(page,orgPath,{op:'assign',org,id:role,person:b.user});
 await post(other,orgPath,{op:'issue',org,body:'Họp quá dài',extra:'90 phút',why:'Khó tập trung'});
 await post(page,play,{org,partner:b.user,body:'Luyện tập'});
 const room=sql("select id from team_practice_sessions where workspace_id='"+org+"'");
 await post(other,play,{org,id:room,rev:0,body:'Sai lượt'},409);
 for(const [rev,p] of [page,other,page,page,other].entries())await post(p,play,{org,id:room,rev,body:'Lượt '+rev});
 await go('/organization');await shot('organization');
 const response=await post(page,'/account',{action:'export',password},200);
 assert.equal((await response.json()).practice_cases[0].situation,exact);
 const api=async(p,route,data,status=200)=>{
    const res=await p.request.post(base+'/api/'+route,{headers:{origin:base},data,maxRedirects:0});
    assert.equal(res.status(),status,route+' '+(data.action||data.kind||'')+' returned '+res.status());
    return res.json();
 };
 const get=async(p,route,status=200)=>{
    const res=await p.request.get(base+'/api/'+route,{maxRedirects:0});
    assert.equal(res.status(),status,route);
    return res.json();
 };
 const client=await browser.newPage();
 await get(client,'me',401);
 await api(client,'auth/signin',{email:b.email,password});
 assert.equal((await get(client,'me')).user.id,b.user);
 assert.equal((await api(client,'account/export',{password})).email,b.email);
 await api(client,'account/delete',{password,confirmation:'invalid'},400);
 assert.deepEqual((await get(client,'library')).books,['Sách thử']);
 const question='Làm sao học tốt?';
 const evidence=await api(client,'library',{query:question,locale:'vi',includeExternal:true});
 assert.equal(evidence.references[0].key,'R1');
 assert.equal(evidence.externalSearch.web,'skipped');
 for(const q of expectedEffort.keys()){
    const r=await client.request.post(base+'/api/ask',{headers:{origin:base},data:{question:q}});
    assert.match(r.headers()['content-type'],/ndjson/);
    const events=(await r.text()).trim().split('\n').map(s=>JSON.parse(s));
    assert.deepEqual(events.map(e=>e.type),['status','sources','status','token',q==='dừng'?'error':'done']);
    assert.equal(events[3].token,'học 📚');
 }
 const j={action:'journal-create',kind:'note',body:exact,lesson:''};
 const entry=(await api(client,'workbench',j)).id;
 const ver=(table,id)=>sql('select xmin::text from '+table+" where id='"+id+"'");
 const update={...j,id:entry,version:ver('journal_entries',entry),action:'journal-update',lesson:'ok'};
 await api(page,'workbench',update,409);
 await api(client,'workbench',update);
 await api(client,'workbench',update,409);
 const principleId=(await api(client,'workbench',{action:'principle-create',trigger:'When',rule:'Write',rationale:'Why',origin:entry})).id;
 await api(client,'workbench',{action:'principle-revise',id:principleId,trigger:'If',rule:'Read',rationale:'Think',state:'trusted',reason:'Better',version:ver('principles',principleId)});
 await api(client,'workbench',{action:'principle-edit',id:principleId,title:'Test',version:ver('principles',principleId)});
 const decision=(await api(client,'workbench',{action:'decision-create',principleId,situation:'X',expected:'Y'})).id;
 assert.equal(sql("select principle_trigger||principle_rule from decision_entries where id='"+decision+"'"),'IfTest');
 await api(client,'workbench',{action:'decision-review',id:decision,outcome:'Done',adherence:'followed'});
 await api(client,'workbench',{action:'journal-delete',id:entry,version:ver('journal_entries',entry)});
 const caseId=randomUUID(),scenario={kind:'note',situation:exact,id:caseId};
 const saved=await api(client,'practice',scenario);
 assert.deepEqual(saved,await api(client,'practice',scenario));
 await api(client,'practice',{...scenario,situation:'changed'},409);
 await get(page,'practice?case='+caseId,404);
 assert.equal((await get(client,'practice')).cases[0].situation,exact);
 const opening={kind:'turn',caseId,id:randomUUID(),parentId:null,reply:null,locale:'en'};
 const turn=await api(client,'practice',opening);
 assert.deepEqual(await api(client,'practice',opening),turn);
 const next={...opening,id:randomUUID(),parentId:opening.id,reply:'Hi'};
 await api(client,'practice',next);
 assert.equal((await get(client,'practice?case='+caseId)).turns.length,2);
 assert.equal((await api(client,'practice',{kind:'feedback',caseId,turnId:next.id,locale:'en'})).feedback.example,'hello');
 const handle=sql("select handle from organization_profiles where workspace_id='"+org+"'");
 const patterns='learning/patterns';
 const proposal=await api(page,patterns+'/propose',{});
 const {proposalId,cases:links,principleRevision,...fields}=proposal;
 assert.equal(links.length,2);
 assert.equal(principleRevision.principleId,rule);
 await api(page,patterns+'/reject',{proposalId});
 await api(page,patterns,{proposalId,...fields},409);
 const secondDraft=await api(page,patterns+'/propose',{});
 await api(page,patterns,{proposalId,...fields},409);
 await api(client,patterns,{proposalId:secondDraft.proposalId,...fields},409);
 const accepted=await api(page,patterns,{proposalId:secondDraft.proposalId,...fields,statement:'Edited pattern'});
 assert.equal(accepted.patterns[0].acceptanceState,'revised');
 assert.equal(accepted.patterns[0].cases.length,2);
 assert.equal(accepted.historyCount,2);
 const revision={patternId:accepted.patterns[0].id,principleId:rule,trigger:'When learning',rule:'Read carefully',rationale:'Allows reflection'};
 await api(client,'learning/principles/revise',revision,409);
 const revised=await api(page,'learning/principles/revise',revision);
 assert.equal(revised.patterns[0].appliedRevision.revisedTrigger,'When learning');
 await api(page,'learning/principles/revise',revision,409);
 assert.deepEqual((await get(client,'learning/state')).patterns,[]);
 await go('/learning');
 await click('Nhờ AI so hai phản tư gần nhất với một nguyên tắc');
 await page.waitForURL(base+'/api/learning/patterns/propose');
 await click('Lưu giả thuyết');
 await page.waitForURL(base+'/learning');
 assert.equal((await get(page,'learning/state')).patterns.length,3);
 console.log('PASS AI learning review, stale proposal, no cross-account revision, browser acceptance');
 const people=(name,data,status=201,p=client)=>api(p,'people/'+name,data,status);
 assert.equal((await get(client,'evolution/state')).stage,'dream');
 assert.equal((await people('goal-discovery',{},200)).kind,'question');
 const dream={desiredState:'Learning more',whyItMatters:'Retention',successConditions:'Better grade',measures:'Scores',nonNegotiables:'Sleep',acceptedTradeoffs:'Games'};
 assert.equal((await people('goal-discovery',dream,200)).kind,'ready');
 await people('goal-discovery',{...dream,desiredState:{value:'nested'}},400);
 await people('goals',{...dream,unknown:'extra'},400);
 await people('goals',{...dream,desiredState:'x'.repeat(1601)},400);
 const goalId=(await people('goals',dream)).goal.id;
 const progress=()=>get(client,'evolution/state?goalId='+goalId);
 assert.equal((await progress()).stage,'reality');
 assert.equal((await get(client,'evolution/state?new=1')).stage,'dream');
 const observationId=(await people('reality',{goalId,statement:'Reading daily'})).reality.observationId;
 const source={goalId,observationId};
 await people('problems/propose',source,409,page);
 const problemDraft=await people('problems/propose',source,200);
 const problemId=(await people('problems',{...source,...problemDraft})).problem.id;
 await people('problems',{...source,...problemDraft},409);
 assert.equal((await progress()).stage,'diagnosis');
 const hypothesis=await people('diagnoses/propose',{problemId},200);
 const diagnosisId=(await people('diagnoses',{problemId,...hypothesis})).diagnosis.id;
 assert.equal((await progress()).stage,'design');
 const plan=await people('designs/propose',{diagnosisId},200);
 await people('designs',{diagnosisId,...plan,actions:[['nested']]},400);
 await people('designs',{diagnosisId,...plan,actions:Array(6).fill('task')},400);
 const execution=await people('designs',{diagnosisId,...plan});
 assert.equal(execution.actions.length,2);
 assert.equal((await progress()).stage,'do');
 const outcomeInput={designId:execution.design.id,actualResult:'Read a book',comparison:'improved'};
 await people('outcomes',outcomeInput,409);
 for(const action of execution.actions)await people('actions',{actionId:action.id,status:'completed'},200);
 assert.equal((await progress()).stage,'outcome');
 const outcomeId=(await people('outcomes',outcomeInput)).outcome.id;
 assert.equal((await progress()).stage,'reflection');
 const review=await people('outcome-reviews',{outcomeId,learning:'More practice matters',surprise:'Quick results'});
 assert.equal(review.review.happened,outcomeInput.actualResult);
 assert.equal((await progress()).stage,'principle');
 const reflectionId=review.review.id;
 const candidate=(await people('principles/propose',{reflectionId})).principle;
 assert.equal(candidate.acceptanceState,'pending');
 assert.equal((await progress()).nextAction.kind,'review_principle');
 const keep={principleId:candidate.id,action:'accept'};
 await people('principles/review',keep,409,page);
 assert.equal((await people('principles/review',keep,200)).principle.lifecycleState,'testing');
 await people('principles/review',keep,409);
 assert.equal((await progress()).nextAction.kind,'continue_cycle');
 await people('reflections',{goalId,problemId,learning:'Active practice',happened:'Second review',recurring:true});
 await people('principles',{trigger:'Reading',rule:'Slow down'});
 const personal=await get(client,'people/state');
 assert.equal(personal.problems.length,1);
 assert.equal(personal.reflections.length,2);
 assert(!JSON.stringify(personal).includes('workspaceId'));
 assert.equal((await get(client,'people/execution/state')).outcomes.length,1);
 console.log('PASS goal, reality, evidence, diagnosis, design, actions, outcome, reflection and principle review');
 await go('/me');
 await click('Đề xuất nguyên tắc từ phản tư');
 await page.waitForURL(base+'/principles');
 await click('Bỏ đề xuất');
 await page.getByText('AI đề xuất, chưa áp dụng',{exact:true}).waitFor({state:'detached'});
 assert.equal(sql("select count(*) from principles where workspace_id='"+a.space+"' and acceptance_state='rejected'"),'1');
 const organization=(name,data,p=page,status=201)=>api(p,'organization/'+name,{organizationHandle:handle,...data},status);
 await organization('roles',{name:'Other'},client,403);
 await organization('roles',{name:'Leader',purpose:'Mentor',decisionScope:'Review'});
 const roles=(await get(client,'organization/state')).organizations[0].roles;
 const leader=roles.find(r=>r.name==='Leader');
 assert.equal(leader.decisionScope,'Review');
 await organization('responsibilities',{roleId:leader.id,statement:'Teach',expectedOutcome:'Learn'});
 await organization('role-assignments',{roleId:leader.id,email:b.email});
 const team=(await organization('teams',{name:'Blue',purpose:'Read'})).organizations[0].teams[0];
 await organization('team-members',{teamId:team.id,email:b.email});
 const issue=(await organization('issues',{title:'Budget',observedReality:'High',tension:'Limit'},client)).organizations[0].issues[0];
 const objection=(await organization('disagreements',{issueId:issue.id,statement:'Revise',reasoning:'Limits'})).organizations[0].issues[0].disagreements[0];
 const resolve=async(p,what,id,origin,status)=>{
   const r=await p.request.patch(base+'/api/organization/'+what,{data:{...id,organizationHandle:handle,resolution:'Resolved'},headers:{origin}});
   assert.equal(r.status(),status);
 };
 await resolve(page,'issues',{issueId:issue.id},'https://other.invalid',403);
 await resolve(client,'issues',{issueId:issue.id},base,403);
 await resolve(page,'disagreements',{disagreementId:objection.id},base,200);
 await resolve(page,'issues',{issueId:issue.id},base,200);
 await resolve(page,'issues',{issueId:issue.id},base,409);
 const observation={email:b.email,context:'Review',observation:'First week'};
 await organization('context-evidence',observation,client,400);
 await organization('context-evidence',{...observation,evidenceFor:'Shared results',evidenceAgainst:'Single example'},client);
 const current=(await get(page,'organization/state')).organizations[0];
 assert.deepEqual(current.teams[0].memberEmails,[b.email]);
 assert.equal(current.issues[0].disagreements[0].status,'resolved');
 assert.equal(current.contextEvidence[0].evidenceAgainst,'Single example');
 assert.equal(current.roles.find(r=>r.id===leader.id).responsibilities[0].expectedOutcome,'Learn');
 assert.deepEqual((await get(outsider,'organization/state')).organizations,[]);
 await go('/organization');
 for (const detail of ['Single example','Shared results','Limits','Mentor','Learn'])assert((await page.content()).includes(detail));
 console.log('PASS organization permissions, assignments, evidence, discussion, resolution and origin checks');
 const session=await api(page,'team-practice' ,{kind:'create',partner:b.email,scenario:'Meeting',handle},201);
 await api(outsider,'team-practice',{kind:'reply',id:session.id,revision:0,text:'bad'},403);
 for(const [revision,p] of [page,client,page,page,client].entries())await api(p,'team-practice',revision===2?{kind:'switch',id:session.id,revision}:{kind:'reply',id:session.id,revision,text:'yes'});
 await api(client,'auth/signout',{});
 await get(client,'me',401);
 await api(client,'auth/signin',{email:b.email,password});
 const noBody=await client.request.post(base+'/api/auth/signout',{headers:{origin:base},maxRedirects:0});
 assert.equal(noBody.status(),200);
 assert.equal((await noBody.json()).ok,true);
 await get(client,'me',401);
 console.log('PASS JSON auth, export, library, stream success/interruption, workbench, practice replay and team turns');
 const verify=randomUUID();
 sql("insert into email_verification_tokens(user_id,token_hash,expires_at) values('"+c.user+"','"+digest(verify)+"',now()+interval '1 hour')");
 await outsider.goto(base+'/verify-email?token='+verify);
 await post(outsider,'/api/auth/verify',{token:verify},200);
 await post(outsider,'/api/auth/verify',{token:verify},400);
 const key=randomUUID();
 sql("insert into password_reset_tokens(user_id,token_hash,expires_at) values('"+c.user+"','"+digest(key)+"',now()+interval '1 hour')");
 const reset={token:key,password:randomUUID()};
 await post(outsider,'/api/auth/reset',reset,200);
 await post(outsider,'/api/auth/reset',reset,400);
 assert.equal((await post(outsider,wb,note,303)).headers().location,'/');
 await post(outsider,'/api/auth/signin',{email:c.email,password:reset.password});
 await post(outsider,'/account',{action:'delete',password:reset.password,confirm:'DELETE'});
 assert.equal(sql("select count(*) from workspaces where id='"+c.space+"'"),'0');
 // Operational rows expire. Recent windows stay.
 for(let i=0;i<20&&sql("select count(*) from rate_limit_buckets where scope_key='expired'")!=='0';i++)await new Promise(r=>setTimeout(r,200));
 assert.equal(sql("select string_agg(scope_key,',') from rate_limit_buckets where action='test'"),'recent');
 const d=seed(),e=seed();
 // Failed attempts from one network must not lock out the owner elsewhere.
 const attempt=async(who,secret,address)=>(await fetch(base+'/api/auth/signin',{method:'POST',redirect:'manual',headers:{origin:base,'x-forwarded-for':address},body:new URLSearchParams({email:who.email,password:secret})})).status;
 for(let i=0;i<8;i++)assert.equal(await attempt(d,'wrong','2001:db8:1:2::'+(i+1)),400);
 assert.equal(await attempt(d,password,'2001:db8:1:2:ffff::9'),429);
 assert.equal(await attempt(d,password,'198.51.100.7'),303);
 // Known and unknown addresses get the same sign-up answer.
 const known=await post(outsider,'/api/auth/signup',{email:d.email,password:randomUUID()},503);
 const unknown=await post(outsider,'/api/auth/signup',{email:randomUUID()+'@example.invalid',password:randomUUID()},503);
 assert.equal(await known.text(),await unknown.text());
 // A reset link proves control of the mailbox.
 sql("update users set email_verified_at=null where id='"+e.user+"'");
 assert.equal(await attempt(e,password,'198.51.100.8'),403);
 const proof=randomUUID();
 sql("insert into password_reset_tokens(user_id,token_hash,expires_at) values('"+e.user+"','"+digest(proof)+"',now()+interval '1 hour')");
 await post(outsider,'/api/auth/reset',{token:proof,password},200);
 const owner=await login(d),member=await login(e);
 // Browsers send CRLF but count one character per line break.
 const lines=('a'.repeat(99)+'\r\n').repeat(40);
 await post(owner,wb,{action:'note',kind:'note',body:'x',lesson:('b'.repeat(99)+'\r\n').repeat(30)});
 assert.equal(sql("select length(lesson) from journal_entries where workspace_id='"+d.space+"'"),'3000');
 await post(owner,'/me',{op:'goal',body:lines,extra:'why'});
 assert.equal(sql("select length(desired_state) from goals where workspace_id='"+d.space+"'"),'4000');
 // Older entries page without gaps, repeats or access to other accounts.
 sql("insert into journal_entries(workspace_id,kind,body,created_at) select '"+d.space+"','note','entry-'||i||'.',now()-interval '1 day' from generate_series(1,64) i");
 const seen=[];
 await owner.goto(base+'/reflection');
 for(let i=0;i<3;i++){
  seen.push(...(await owner.locator('main').innerText()).match(/entry-\d+\./g));
  const older=owner.getByRole('link',{name:'Bài cũ hơn'});
  if(i<2)await Promise.all([owner.waitForURL(/before=/),older.click()]);else assert.equal(await older.count(),0);
  if(i===0)await owner.waitForLoadState();
 }
 assert.equal(seen.length,64);assert.equal(new Set(seen).size,64);
 // The journal is a private profile: a name, a lesson added later, filters.
 await owner.goto(base+'/reflection');
 assert.equal(await owner.locator('h1').innerText(),d.email.split('@')[0]);
 await owner.getByText('Đổi tên',{exact:true}).click();await owner.fill('.profile [name=title]',' Nguyễn <b>Ánh</b> ');
 await owner.getByRole('button',{name:'Lưu tên'}).click();await owner.waitForLoadState();
 assert.equal(await owner.locator('h1').innerText(),'Nguyễn <b>Ánh</b>');assert.equal(await owner.locator('.profile .avatar').innerText(),'B');
 await post(owner,wb,{action:'name',title:'Ánh'});
 for(const title of ['',' ','x'.repeat(81),'a\nb'])await post(owner,wb,{action:'name',title},400);
 await owner.goto(base+'/reflection');
 await owner.fill('.compose [name=body]','Giao nhầm hàng cho khách');await owner.locator('.pick').getByText('Nhật ký lỗi').click();
 await owner.getByRole('button',{name:'Đăng',exact:true}).click();await owner.waitForLoadState();
 const mistake=owner.locator('article').first();
 assert.match(await mistake.innerText(),/^Á\s+Ánh\s+Vừa xong\s+Nhật ký lỗi\s+Giao nhầm hàng cho khách/);
 const stale={action:'lesson',id:await mistake.locator('[name=id]').first().getAttribute('value'),version:await mistake.locator('[name=version]').first().getAttribute('value'),lesson:'Muộn'};
 await mistake.getByText('Bài học',{exact:true}).click();await mistake.locator('.acts [name=lesson]').fill('Đọc lại đơn trước khi gửi');
 await mistake.getByRole('button',{name:'Lưu bài học'}).click();await owner.waitForLoadState();
 assert((await owner.locator('article').first().locator('.reply').innerText()).includes('Đọc lại đơn trước khi gửi'));
 await post(owner,wb,stale,409);await post(other,wb,{...stale,version:'1'},409);await post(owner,wb,{...stale,lesson:' '},400);
 assert.equal(sql("select body||'|'||kind||'|'||lesson from journal_entries where id='"+stale.id+"'"),'Giao nhầm hàng cho khách|error|Đọc lại đơn trước khi gửi');
 await owner.getByRole('link',{name:'Nhật ký lỗi 1'}).click();await owner.waitForURL(/show=error/);assert.equal(await owner.locator('article').count(),1);
 await owner.getByRole('link',{name:'Có bài học 2'}).click();await owner.waitForURL(/show=lesson/);assert.equal(await owner.locator('article').count(),2);
 assert.equal((await owner.request.get(base+'/reflection?show=all')).status(),400);
 await owner.setViewportSize({width:1200,height:900});await owner.goto(base+'/reflection');await shot('profile',owner);
 const foreign=sql("select id from journal_entries where workspace_id='"+a.space+"' limit 1");
 assert(!(await (await owner.request.get(base+'/reflection?before='+foreign)).text()).includes('entry-'));
 // Conflicts explain the missing step.
 const own=table=>sql("select id from "+table+" where workspace_id='"+d.space+"' order by created_at desc limit 1");
 const act=(op,target,body,fields={},status=303)=>post(owner,'/me',{op,id:target,body,...fields},status);
 const goal=own('goals');await act('problem',goal,'Same');
 const problem=own('problems'),pair=[];
 for(let i=0;i<2;i++){
  await act('diagnose',problem,'Cause');await act('design',own('diagnoses'),'Change',{extra:'Result',signal:'Signal',reason:'Reason'});
  const design=own('designs');
  assert((await (await act('outcome',design,'Early',{extra:'mixed'},409)).text()).includes('ít nhất một hành động'));
  await act('act',design,'Do');await act('status',own('execution_actions'),'completed');
  await act('outcome',design,'Done',{extra:'mixed'});
  assert((await (await act('outcome',design,'Again',{extra:'mixed'},409)).text()).includes('đã được ghi nhận'));
  await act('reflect',own('outcomes'),'Happened',{extra:'Lesson'});pair.push(own('reflections'));
 }
 const repeated=await post(owner,'/learning',{op:'pattern',id:pair[0],second:pair[1],body:'Pattern',extra:'Try'},409);
 assert((await repeated.text()).includes('hai vấn đề khác nhau'));
 await owner.goto(base+'/learning');assert.equal(await owner.locator('select[name=second]').count(),0);
 // One account cannot use the shared AI allowance.
 sql("insert into rate_limit_buckets(scope_key,action,window_start,count) values('"+d.space+"','ai.user.day',to_timestamp(floor(extract(epoch from now())/86400)*86400),60)");
 const shared=()=>sql("select coalesce(sum(count),0) from rate_limit_buckets where action='ai.upstream.responses'");
 const spent=shared();
 await post(owner,'/api/assist',{intent:'goal',context:'Test'},429);
 assert.equal(shared(),spent);
 // Leaving keeps shared records without the person. Ownership can move.
 await post(owner,orgPath,{op:'create',body:'Tạm thời',extra:'Thử'});
 const temp=sql("select id from workspaces where kind='organization' and created_by_user_id='"+d.user+"'");
 const role2=who=>sql("select coalesce(max(role),'none') from workspace_memberships where workspace_id='"+temp+"' and user_id='"+who.user+"'");
 await post(owner,orgPath,{op:'invite',org:temp,body:e.email});await join(member,temp);
 await post(member,orgPath,{op:'issue',org:temp,body:'Vấn đề chung',extra:'Thực tế',why:'Mâu thuẫn'});
 await post(owner,orgPath,{op:'evidence',org:temp,person:e.user,body:'Bối cảnh',extra:'Quan sát',why:'Có'});
 for(const op of ['remove','transfer','dissolve'])await post(member,orgPath,{op,org:temp,person:d.user,body:'Tạm thời'},403);
 for(const op of ['remove','transfer','dissolve','leave'])await post(page,orgPath,{op,org:temp,person:e.user,body:'Tạm thời'},403);
 await post(owner,orgPath,{op:'leave',org:temp,body:''},409);
 await post(owner,orgPath,{op:'dissolve',org:temp,body:'Tạm thời'},409);
 await owner.goto(base+'/organization');
 await owner.getByText('Chuyển quyền sở hữu',{exact:true}).first().evaluate(x=>{for(let p=x.closest('details');p;p=p.parentElement.closest('details'))p.open=true});
 await Promise.all([owner.waitForResponse(r=>r.request().method()==='POST'),owner.getByRole('button',{name:'Chuyển quyền sở hữu'}).click()]);
 assert.equal(role2(e),'owner');assert.equal(role2(d),'member');
 await post(member,orgPath,{op:'transfer',org:temp,person:d.user,body:''});
 await post(member,orgPath,{op:'leave',org:temp,body:''});
 assert.equal(role2(e),'none');
 assert.equal(sql("select u.status from organization_issues i join users u on u.id=i.created_by_user_id where i.workspace_id='"+temp+"'"),'disabled');
 assert.equal(sql("select count(*) from organization_context_evidence where workspace_id='"+temp+"'"),'0');
 assert(!(await (await member.request.get(base+orgPath)).text()).includes('Vấn đề chung'));
 const page2=await (await owner.request.get(base+orgPath)).text();
 assert(page2.includes('Vấn đề chung')&&!page2.includes(e.email));
 await post(owner,orgPath,{op:'invite',org:temp,body:e.email});await join(member,temp);
 await post(owner,orgPath,{op:'remove',org:temp,person:e.user,body:''});
 assert.equal(role2(e),'none');
 await post(owner,'/account',{action:'delete',password,confirm:'DELETE'},409);
 await post(owner,orgPath,{op:'dissolve',org:temp,body:'Sai tên'},400);
 await post(owner,orgPath,{op:'dissolve',org:temp,body:'Tạm thời'});
 assert.equal(sql("select count(*) from workspaces where id='"+temp+"'"),'0');
 await post(owner,'/account',{action:'delete',password,confirm:'DELETE'});
 console.log('PASS sign-in isolation, cleanup, line breaks, paging, guidance, AI allowance and organization exit');
 await post(page,'/api/auth/signout',{});
 assert.equal((await page.request.get(base+'/reflection',{maxRedirects:0})).status(),303);
 assert.deepEqual(errors,[]);
 console.log('PASS org roles, team practice, export, reset, revocation, delete and logout');
 }finally{if(browser)await browser.close();proc.kill()}
}
main().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>stub.close());
