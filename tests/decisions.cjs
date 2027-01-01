// The decision cycle for one person and for an organization, against real PostgreSQL.
const { chromium } = require('@playwright/test');
const { spawn, execFileSync } = require('node:child_process');
const { randomUUID, randomBytes, scryptSync } = require('node:crypto');
const http = require('node:http');
const assert = require('node:assert/strict');
const path = require('node:path');
const base = 'http://127.0.0.1:3849';
const db = new URL(process.env.DATABASE_URL);
assert.equal(db.hostname,'127.0.0.1');
assert(['/rebuild','/decisions'].includes(db.pathname));
const sql = query => execFileSync('psql',[db.href,'-XAtq','-v','ON_ERROR_STOP=1','-c',query],{encoding:'utf8'}).trim();
const password = randomUUID();
function seed(){
 const email=randomUUID()+'@example.invalid';
 const salt=randomBytes(16);
 const hash=['scrypt','16384',8,1,salt.toString('base64url'),scryptSync(password,salt,64).toString('base64url')].join('$');
 const [user,space]=sql("with u as (insert into users(email,email_normalized,password_hash,email_verified_at) values('"+email+"','"+email+"','"+hash+"',now()) returning id),w as (insert into workspaces(kind,name,created_by_user_id) select 'personal','Personal',id from u returning id,created_by_user_id) insert into workspace_memberships(workspace_id,user_id,role) select id,created_by_user_id,'owner' from w returning user_id,workspace_id").split('|');
 return {email,user,space};
}
const seen=[];
const reply=text=>JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text}]}]});
const stub=http.createServer(async(req,res)=>{
 let body='';for await(const chunk of req)body+=chunk;
 res.setHeader('Content-Type','application/json');
 if(req.url.endsWith('/vector-search'))return res.end(JSON.stringify({results:[{metadata:{title:'Sách thử',pageNumber:42},text:'Đau đớn cộng phản tư là tiến bộ.'}]}));
 if(req.url!=='/v1/responses'){res.writeHead(404);return res.end()}
 const request=JSON.parse(body),input=JSON.parse(request.input[0].content);
 assert.equal(request.store,false);assert.equal(request.reasoning.effort,'medium');
 assert.equal(input.language,'Vietnamese');
 assert(!body.includes('@example.invalid'),'no address reaches the model');
 seen.push(input);
 if(input.situation.includes('AI hỏng')){res.writeHead(500);return res.end('{}')}
 if(input.situation.includes('chậm'))await new Promise(r=>setTimeout(r,1200));
 if(request.instructions.startsWith('You help a person or team')){
  const first=input.dialogue.length===0;
  return res.end(reply('```json\n'+JSON.stringify({kind:input.situation.includes('trễ')?'problem':'decision',
   question:input.situation.includes('trễ')&&first?'Lần gần nhất trễ là vì sao?':null,insight:'Hỏi <b>nguyên nhân</b> trước.',domain:'Giao hàng',
   cause:first?null:'Không ai chịu trách nhiệm cuối',principle:first?null:{trigger:'Khi giao việc',rule:'Mỗi việc có đúng một người chịu trách nhiệm',rationale:'Tránh đùn đẩy'},
   principlesUsed:['P1','P99'],pastUsed:['C1'],passagesUsed:['R1','R7']})+'\n```'));
 }
 if(request.instructions.startsWith('Compare independent views'))return res.end(reply(JSON.stringify({agreement:'Cần làm sớm',disagreement:'Khác nhau về chi phí',question:'Chi phí thật là bao nhiêu?'})));
 if(request.instructions.startsWith('Compare what was expected'))return res.end(reply(JSON.stringify(input.principles.length?{verdict:'revise',note:'Nên rõ hạn chót.',principle:'P1',trigger:'Khi giao việc',rule:'Mỗi việc có một người chịu trách nhiệm và một hạn chót',rationale:'Có hạn mới xem lại được'}:{verdict:'none',note:'Một lần chưa đủ để kết luận.'})));
 throw Error('unexpected instructions');
});
async function main(){
 await new Promise(r=>stub.listen(0,'127.0.0.1',r));
 const service='http://127.0.0.1:'+stub.address().port;
 const env={...process.env,APP_ORIGIN:base,PORT:'3849',AI_DAILY_RESPONSES_CALLS:'100000',AUTH_ATTEMPTS_PER_15_MINUTES:'100000',ANYTHINGLLM_BASE_URL:service,ANYTHINGLLM_LIBRARY_WORKSPACE:'books',ANYTHINGLLM_API_KEY:randomUUID(),AI_MODEL:'test',AI_BASE_URL:service+'/v1',AI_API_KEY:randomUUID()};
 for(const k of ['PMAIL_SSO_SECRET','BREVO_API_KEY'])delete env[k];
 const proc=spawn(path.resolve('target/debug/principles'+(process.platform==='win32'?'.exe':'')),[],{env,stdio:'inherit'});
 let browser;
 try{
 for(let i=0;i<60;i++){if(proc.exitCode!==null)throw Error('server failed');if(await fetch(base+'/api/health').then(r=>r.ok).catch(()=>false))break;await new Promise(r=>setTimeout(r,200))}
 browser=await chromium.launch();
 const errors=[];
 const login=async who=>{const p=await browser.newPage({viewport:{width:390,height:844}});p.setDefaultTimeout(5000);p.on('pageerror',e=>errors.push(e.message));
  await p.goto(base+'/');await p.fill('[name=email]',who.email);await p.fill('[name=password]',password);await p.getByRole('button',{name:'Đăng nhập',exact:true}).click();await p.waitForURL(base+'/today');return p};
 const shot=async(p,name)=>{assert(await p.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),name+' overflows');if(process.env.SCREEN_DIR)await p.screenshot({path:path.join(process.env.SCREEN_DIR,name+'.png')})};
 const send=async(p,route,data,status=200)=>{const r=await p.request.post(base+'/api/decisions'+route,{headers:{origin:base},data,maxRedirects:0});assert.equal(r.status(),status,(data.op||'start')+' returned '+r.status());return r.json()};
 const get=async(p,route,status=200)=>{const r=await p.request.get(base+route,{maxRedirects:0});assert.equal(r.status(),status,route);return r};
 const read=async(p,id)=>(await get(p,'/api/decisions/'+id)).json();
 // Send one step with the current revision.
 const act=async(p,id,op,data={},status=200)=>send(p,'/'+id,{op,rev:(await read(p,id)).revision,...data},status);
 const form=async(p,route,data,status=303)=>{const r=await p.request.post(base+route,{form:data,headers:{origin:base},maxRedirects:0});assert.equal(r.status(),status,route+' '+(data.op||data.action||'')+' returned '+r.status());return r};
 const press=(p,name)=>p.getByRole('button',{name,exact:true}).first().click();
 const text=async p=>p.locator('main').innerText();
 const day=n=>sql("select to_char((now() at time zone 'Asia/Ho_Chi_Minh')::date+"+n+",'YYYY-MM-DD')");
 const a=seed(),b=seed(),c=seed();
 const page=await login(a),other=await login(b),outsider=await login(c);

 // --- one person, in the browser
 await page.getByLabel('Chuyện gì đang xảy ra?',{exact:true}).waitFor();
 sql("insert into principles(workspace_id,created_by_user_id,trigger,rule,acceptance_state,lifecycle_state) values('"+a.space+"','"+a.user+"','Khi trễ hẹn','Báo khách trước một ngày','accepted','testing')");
 await page.fill('[name=situation]','Đơn hàng trễ hẹn với khách lần thứ ba <img src=x onerror=alert(1)>');
 await press(page,'Phân tích với AI');await page.waitForURL(/today\/[0-9a-f-]{36}$/);
 const id=page.url().split('/').pop();
 assert((await page.locator('h1').innerText()).startsWith('Đơn hàng trễ hẹn'));
 let body=await text(page);
 for(const part of ['<img src=x','Lần gần nhất trễ là vì sao?','Hỏi <b>nguyên nhân</b> trước.','Báo khách trước một ngày','Chưa có kết quả','Sách thử'])assert(body.includes(part),part);
 assert.equal(await page.locator('main img, main b:text-is("nguyên nhân")').count(),0);
 assert.deepEqual((await read(page,id)).guidance.passages.length,1);
 await shot(page,'decision');
 await page.fill('[name=answer]','Mỗi người tưởng người khác lo');await press(page,'Trả lời');await page.waitForLoadState();
 body=await text(page);
 assert(body.includes('Mỗi người tưởng người khác lo')&&body.includes('AI đề xuất một nguyên tắc'));
 assert.equal(await page.locator('[name=cause]').inputValue(),'Không ai chịu trách nhiệm cuối');
 assert.equal(sql("select count(*) from principles where workspace_id='"+a.space+"'"),'1','a suggestion is not saved by itself');
 await press(page,'Lưu nguyên nhân');await page.waitForLoadState();
 await press(page,'Lưu vào nguyên tắc');await page.waitForLoadState();
 const rule=sql("select id from principles where workspace_id='"+a.space+"' and rule like 'Mỗi việc%' and acceptance_state='accepted'");
 assert(rule);
 assert.equal(await page.locator('[name=remind]').isChecked(),true);
 assert.equal(await page.locator('[name=review_on]').inputValue(),day(14));
 await page.fill('[name=choice]','Giao cho một người theo dõi đơn');await page.fill('[name=expected]','Tháng tới không trễ đơn nào');
 await page.locator('[name=principle][value="'+rule+'"]').check();
 await press(page,'Chốt quyết định');await page.waitForLoadState();
 body=await text(page);
 assert(body.includes('Giao cho một người theo dõi đơn')&&body.includes('có email nhắc'));
 const calendar=await (await get(page,'/today/'+id+'/review.ics')).text();
 assert(calendar.includes('DTSTART;VALUE=DATE:'+day(14).replaceAll('-',''))&&calendar.includes('\r\n')&&!calendar.includes('Giao cho'));
 await page.goto(base+'/today');assert.equal(await page.locator('.due').count(),0);
 sql("update decisions set review_on=current_date-2 where id='"+id+"'");
 await page.reload();body=await text(page);
 assert(body.includes('Đến ngày xem lại')&&await page.locator('.due').count()===1);await shot(page,'today');
 await page.getByRole('link',{name:/Đơn hàng trễ hẹn/}).click();await page.waitForURL(/today\//);
 await page.fill('[name=outcome]','Không đơn nào trễ');await page.fill('[name=lesson]','Cần thêm hạn chót');
 await press(page,'Lưu và rút bài học với AI');await page.waitForLoadState();
 assert((await text(page)).includes('Nên rõ hạn chót.'));
 assert.equal(sql("select count(*) from principle_versions where principle_id='"+rule+"'"),'0');
 assert.equal(await page.locator('.due').count(),0,'a finished decision is not overdue');
 await press(page,'Sửa nguyên tắc');await page.waitForLoadState();
 assert.equal(sql("select previous_rule||'|'||reason from principle_versions where principle_id='"+rule+"'"),'Mỗi việc có đúng một người chịu trách nhiệm|Cần thêm hạn chót');
 assert.equal(sql("select rule from decision_principles where decision_id='"+id+"' and principle_id='"+rule+"'"),'Mỗi việc có đúng một người chịu trách nhiệm','the decision keeps the wording it relied on');
 await page.goto(base+'/principles');
 // Text keeps one size. Order comes from weight and position, never a large title over a small note.
 const sizes=await page.locator('main :is(h2,p,span,a,b,label,summary,input,textarea,button)').evaluateAll(all=>[...new Set(all.map(e=>getComputedStyle(e).fontSize))]);
 assert.deepEqual(sizes,['16px']);
 const track=page.getByRole('link',{name:'1/1 lần đạt kỳ vọng'}).first();
 await track.click();await page.waitForURL(/used=/);
 assert.equal(await page.locator('.item').count(),1);
 console.log('PASS personal cycle: guidance, root cause, principle, decision, calendar, review, revision, track record');

 // The same five places at every width, and nothing hides behind the phone bar.
 for(const [width,height,name] of [[1280,900,'Principles'],[900,800,'P'],[390,844,'Principles']]){
  await page.setViewportSize({width,height});await page.goto(base+'/today');
  assert.equal(await page.locator('header nav a').count(),5);assert.equal(await page.locator('.logo').evaluate(e=>e.innerText),name);
  assert(await page.evaluate(()=>{const nav=document.querySelector('nav').getBoundingClientRect();return [...document.querySelectorAll('header nav a')].every(a=>{const r=a.getBoundingClientRect();return r.width>=44&&r.height>=40&&r.right<=innerWidth&&r.bottom<=innerHeight})&&nav.height>0}));
  await page.evaluate(()=>scrollTo(0,document.body.scrollHeight));
  assert(await page.evaluate(()=>{const main=document.querySelector('main'),last=main.lastElementChild.getBoundingClientRect(),nav=document.querySelector('nav').getBoundingClientRect();return innerWidth>780||last.bottom<=nav.top}),'content ends above the bar');
  await page.locator('header .menu>summary').click();await page.getByRole('link',{name:'Mục tiêu',exact:true}).click();await page.waitForURL(base+'/me');
 }
 // --- limits, conflicts and other accounts
 await get(outsider,'/today/'+id,404);await get(outsider,'/api/decisions/'+id,404);await get(outsider,'/today/'+id+'/review.ics',404);
 await send(outsider,'/'+id,{op:'remove',rev:0},404);
 await form(page,'/today',{situation:' '},400);
 const foreign=await page.request.post(base+'/today',{form:{situation:'x'},headers:{origin:'https://other.invalid'}});assert.equal(foreign.status(),403);
 const plain=(await send(page,'',{situation:'Đổi nhà cung cấp'})).id;
 const choice={choice:'Đổi',expected:'Rẻ hơn',review_on:day(7)};
 for(const review_on of [day(-1),day(1200),'2027-02-30','x',''])await act(page,plain,'decide',{...choice,review_on},400);
 const stranger=sql("insert into principles(workspace_id,created_by_user_id,trigger,rule,acceptance_state,lifecycle_state) values('"+b.space+"','"+b.user+"','B','Riêng của B','accepted','testing') returning id");
 await act(page,plain,'decide',{...choice,principle:[stranger]},409);
 await send(page,'/'+plain,{op:'decide',rev:99,...choice},409);
 for(const op of ['gather','view','review','learn','revise','summarize'])await act(page,plain,op,{proposal:'x',stance:'support',reasoning:'x',outcome:'x',result:'better'},op==='view'?403:op==='gather'?400:409);
 await act(page,plain,'nonsense',{},400);
 const both=await Promise.all([1,2,3].map(()=>page.request.post(base+'/api/decisions/'+plain,{headers:{origin:base},data:{op:'decide',rev:0,...choice}})));
 assert.deepEqual(both.map(r=>r.status()).sort(),[200,409,409]);
 await act(page,plain,'review',{outcome:'Đắt hơn',result:'worse'});await act(page,plain,'learn');
 assert.equal((await read(page,plain)).learning.verdict,'none');
 await act(page,plain,'remove');await get(page,'/today/'+plain,404);
 // The record survives a failing or exhausted model.
 const broken=await form(page,'/today',{situation:'AI hỏng rồi',ai:'1'});
 assert(broken.headers().location.endsWith('?ai=off'));
 await page.goto(base+broken.headers().location);assert((await text(page)).includes('Nội dung đã được lưu'));
 sql("insert into rate_limit_buckets(scope_key,action,window_start,count) values('"+c.space+"','ai.user.day',to_timestamp(floor(extract(epoch from now())/86400)*86400),60)");
 assert((await form(outsider,'/today',{situation:'Hết lượt',ai:'1'})).headers().location.endsWith('?ai=limit'));
 const slow=(await send(page,'',{situation:'Mạng chậm'})).id;
 const race=await Promise.all([0,1].map(()=>page.request.post(base+'/api/decisions/'+slow,{headers:{origin:base},data:{op:'ask',rev:0}})));
 assert.deepEqual(race.map(r=>r.status()).sort(),[200,409]);
 // An edit made while the model works is never overwritten.
 const late=(await send(page,'',{situation:'Trả lời chậm'})).id;
 const [asked]=await Promise.all([send(page,'/'+late,{op:'ask',rev:0}),new Promise(r=>setTimeout(r,400)).then(()=>send(page,'/'+late,{op:'cause',rev:0,cause:'Tự viết'}))]);
 assert.equal(asked.ai,'off');assert.equal((await read(page,late)).cause,'Tự viết');
 const note=sql("insert into journal_entries(workspace_id,kind,body) values('"+a.space+"','note','Ghi chú cũ') returning id");
 await page.goto(base+'/today?note='+note);assert.equal(await page.locator('[name=situation]').inputValue(),'Ghi chú cũ');
 await get(outsider,'/today?note='+note,404);await get(outsider,'/today?from='+id,404);
 console.log('PASS access, stale writes, dates, model failure, quota, single flight');

 // --- an organization: people join only when they agree
 await form(page,'/organization',{op:'create',body:'Phòng khám',extra:'Làm tốt hơn'});
 const org=sql("select id from workspaces where kind='organization' and created_by_user_id='"+a.user+"'");
 await form(page,'/organization',{op:'invite',org,body:' '+b.email.toUpperCase()+' '});
 await form(page,'/organization',{op:'invite',org,body:'not-an-address'},400);
 const invite=sql("select id from organization_invitations where workspace_id='"+org+"'");
 assert.equal(sql("select count(*) from workspace_memberships where workspace_id='"+org+"'"),'1');
 await get(other,'/today?space='+org,403);
 await form(outsider,'/organization',{op:'accept',id:invite},409);
 sql("update users set email_verified_at=null where id='"+b.user+"'");await form(other,'/organization',{op:'accept',id:invite},409);
 sql("update users set email_verified_at=now() where id='"+b.user+"'");
 await other.goto(base+'/today');assert((await text(other)).includes('Bạn được mời tham gia Phòng khám'));
 await press(other,'Tham gia');await other.waitForURL(base+'/organization');
 await form(other,'/organization',{op:'accept',id:invite},409);
 await form(page,'/organization',{op:'invite',org,body:b.email},409);
 await form(page,'/organization',{op:'invite',org,body:c.email});
 const state=await (await get(outsider,'/api/organization/state')).json();
 assert.equal(state.invitations[0].organization,'Phòng khám');
 const declined=await outsider.request.post(base+'/api/organization/invitations',{headers:{origin:base},data:{invitationId:state.invitations[0].id,accept:false}});
 assert.equal(declined.status(),201);assert.equal(sql("select count(*) from organization_invitations where workspace_id='"+org+"'"),'0');

 // Shared principles: members propose, managers approve.
 const share=(p,data,status)=>form(p,'/api/workbench',{space:org,...data},status);
 await share(other,{action:'principle',title:'Nói thẳng và kèm dữ kiện'});
 const shared=sql("select id from principles where workspace_id='"+org+"' and acceptance_state='pending'");
 await share(other,{action:'approve',id:shared},403);await share(outsider,{action:'principle',title:'Sai'},403);
 for(const action of ['note','case'])await share(page,{action,kind:'note',body:'x'},403);
 await form(page,'/organization',{op:'promote',org,person:b.user});
 await share(other,{action:'approve',id:shared});await share(other,{action:'approve',id:shared},409);
 await form(other,'/organization',{op:'promote',org,person:a.user},403);await form(other,'/organization',{op:'remove',org,person:a.user},403);
 await form(page,'/organization',{op:'demote',org,person:b.user});
 const version=sql("select xmin::text from principles where id='"+shared+"'");
 await share(other,{action:'revise',id:shared,version,title:'Khác',extra:'x',kind:'testing'},403);
 await other.goto(base+'/principles?space='+org);assert.equal(await other.locator('article').count(),1);assert.equal(await other.locator('.options').count(),0);

 // Sharing a personal principle is a deliberate copy.
 await page.goto(base+'/principles?space='+org+'&share='+rule);assert.equal(await page.locator('[name=title]').first().inputValue(),'Mỗi việc có một người chịu trách nhiệm và một hạn chót');
 await other.goto(base+'/principles?space='+org+'&share='+rule);assert.equal(await other.locator('[name=title]').first().inputValue(),'');

 // Views stay independent until each person has given one.
 await page.goto(base+'/today?space='+org+'&from='+id);
 assert((await page.locator('[name=situation]').inputValue()).startsWith('Đơn hàng trễ hẹn'));
 await page.fill('[name=situation]','Có nên mua máy scan mới');seen.length=0;
 await press(page,'Phân tích với AI');await page.waitForURL(/today\/[0-9a-f-]{36}$/);
 const deal=page.url().split('/').pop();
 assert.deepEqual(seen[0].goals,[]);assert.deepEqual(seen[0].principles.map(p=>p.rule),['Nói thẳng và kèm dữ kiện'],'personal principles stay personal');assert.deepEqual(seen[0].past,[]);
 await get(outsider,'/today/'+deal,404);
 await act(other,deal,'gather',{proposal:'x'},403);
 await page.fill('[name=proposal]','Mua máy trong quý này');await press(page,'Mời góp ý');await page.waitForLoadState();
 await other.goto(base+'/today');assert.equal(await other.locator('.tabs .count').innerText(),'1');
 await act(page,deal,'view',{stance:'support',reasoning:'Tiết kiệm mười giờ mỗi tuần'});
 await other.goto(base+'/today/'+deal);
 assert(!(await other.content()).includes('Tiết kiệm mười giờ'));assert.equal((await read(other,deal)).views,null);
 const sealed=await (await form(page,'/organization',{op:'export',org,password},200)).json();
 assert.deepEqual(sealed.decision_views,[]);
 await form(other,'/organization',{op:'export',org,password},403);await form(page,'/organization',{op:'export',org,password:'wrong'},400);
 await act(other,deal,'summarize',{},403);
 await other.locator('[name=stance]').selectOption('against');await other.fill('[name=reasoning]','Chưa có số liệu chi phí');await press(other,'Gửi ý kiến');await other.waitForLoadState();
 assert((await text(other)).includes('Tiết kiệm mười giờ'));await shot(other,'views');
 await act(other,deal,'view',{stance:'support',reasoning:'Đổi ý'},409);
 await act(other,deal,'decide',choice,403);
 await act(page,deal,'summarize');
 await other.reload();assert((await text(other)).includes('Khác nhau về chi phí'));
 await act(page,deal,'decide',{...choice,adopted:true,domain:'Thiết Bị'});
 await act(page,deal,'remove',{},409);
 await act(page,deal,'review',{outcome:'Đúng như tính',result:'expected'});
 assert.equal((await (await form(page,'/organization',{op:'export',org,password},200)).json()).decision_views.length,2);
 // Experience appears per domain and leads to its evidence.
 for(const [result,adopted] of [['better',true],['worse',true],['mixed',true],['better',false]]){
  const n=(await send(page,'',{space:org,situation:'Mua thêm '+result+adopted})).id;
  await act(page,n,'gather',{proposal:'Mua'});await act(page,n,'view',{stance:'support',reasoning:'Có'});await act(other,n,'view',{stance:'against',reasoning:'Không'});
  await act(page,n,'decide',{...choice,adopted,domain:'thiết bị'});await act(page,n,'review',{outcome:'Xong',result});
 }
 await page.goto(base+'/organization');await page.getByText('Kinh nghiệm theo lĩnh vực').click();
 const scores=Object.fromEntries((await page.locator('details[open] .item').allInnerTexts()).map(t=>[t.split('\n')[0].split(', ')[1],t.split('\n').pop().split(' ')[0]]));
 assert.deepEqual(scores,{[a.email]:'2/3',[b.email]:'1/3'});
 await page.locator('details[open] .item').first().click();await page.waitForURL(/person=/);assert.equal(await page.locator('.item').count(),3);
 console.log('PASS organization: consent, roles, shared principles, sealed views, summary, export, experience');

 // --- leaving keeps the shared record, not the person
 const open=(await send(other,'',{space:org,situation:'Việc còn dở'})).id;
 await form(other,'/organization',{op:'leave',org,body:''});
 await get(other,'/today/'+open,404);await get(other,'/today/'+deal,404);
 assert.equal((await read(page,open)).responsible,a.user);
 await page.goto(base+'/organization');assert(!(await page.content()).includes(b.email));
 await page.goto(base+'/today/'+deal);assert((await page.content()).includes('Chưa có số liệu chi phí')&&!(await page.content()).includes(b.email));
 const people="('"+b.user+"')";
 assert.equal(sql("select (select count(*) from decisions where workspace_id='"+org+"' and (created_by_user_id in "+people+" or responsible_user_id in "+people+"))+(select count(*) from decision_views where user_id in "+people+")+(select count(*) from activity_events where workspace_id='"+org+"' and (actor_user_id in "+people+" or subject_id in "+people+"))+(select count(*) from principles where workspace_id='"+org+"' and created_by_user_id in "+people+")"),'0');
 // Personal data goes with the account, shared data with the organization.
 await form(page,'/account',{action:'delete',password,confirm:'DELETE'},409);
 const mine=await (await form(page,'/account',{action:'export',password},200)).json();
 assert(mine.decisions.some(d=>d.id===id)&&!mine.decisions.some(d=>d.id===deal));
 await form(page,'/organization',{op:'dissolve',org,body:'Phòng khám'});
 assert.equal(sql("select (select count(*) from decisions where workspace_id='"+org+"')+(select count(*) from workspaces where id='"+org+"')"),'0');
 sql("delete from rate_limit_buckets where action='account'");
 await form(page,'/account',{action:'delete',password,confirm:'DELETE'});
 assert.equal(sql("select count(*) from decisions where workspace_id='"+a.space+"'"),'0');
 assert.deepEqual(errors,[]);
 console.log('PASS departure, anonymity, deletion');
 }finally{if(browser)await browser.close();proc.kill()}
}
main().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>stub.close());
