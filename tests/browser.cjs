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
 const [user,space]=sql("with u as (insert into users(email,email_normalized,password_hash,email_verified_at) values('"+email+"','"+email+"','"+hash+"',now()) returning id),w as (insert into workspaces(kind,name,created_by_user_id) select 'personal','Test',id from u returning id,created_by_user_id) insert into workspace_memberships(workspace_id,user_id,role) select id,created_by_user_id,'owner' from w returning user_id,workspace_id").split('|');
 return {email,user,space};
}
const longAnswer = 'Cách học hiệu quả. '.repeat(500)+'[1] Kết thúc.';
const stub=http.createServer(async(req,res)=>{
 let body=''; for await(const chunk of req) body+=chunk;
 res.setHeader('Content-Type','application/json');
 if(req.url==='/v1/responses'){
 const request=JSON.parse(body);
 assert.equal(request.store,false);
 assert(!body.includes('riêng tư A'));
 const text=request.instructions.startsWith('Trả lời')?longAnswer:'Bạn có thể nói rõ hơn không?';
 res.end(JSON.stringify({status:'completed',output:[{type:'message',content:[{type:'output_text',text}]}]}));
 }else if(req.url==='/api/v1/workspace/books/vector-search'){
 assert.deepEqual(JSON.parse(body),{query:'Làm sao học tốt?',topN:8});
 res.end(JSON.stringify({results:[{metadata:{title:'Sách thử',pageNumber:42},text:'Học qua thực hành.'}]}));
 }else if(req.url==='/api/v1/workspace/books'){
 res.end(JSON.stringify({workspace:[{slug:'books',documents:[{metadata:{title:'Sách thử'}}]}]}));
 }else{res.writeHead(404);res.end()}
});
async function main(){
 await new Promise(resolve=>stub.listen(0,'127.0.0.1',resolve));
 const service='http://127.0.0.1:'+stub.address().port;
 const env={...process.env,AI_DAILY_RESPONSES_CALLS:'300',APP_ORIGIN:base,PORT:'3848',AUTH_SIGNUP_MODE:'open',AUTH_ATTEMPTS_PER_15_MINUTES:'100',ANYTHINGLLM_BASE_URL:service,ANYTHINGLLM_LIBRARY_WORKSPACE:'books',ANYTHINGLLM_API_KEY:randomUUID(),LITELLM_MODEL:'test',LITELLM_BASE_URL:service+'/v1',LITELLM_API_KEY:randomUUID()};
 delete env.PMAIL_SSO_SECRET;
 delete env.BREVO_API_KEY;
 const proc=spawn(path.resolve('target/debug/principles'+(process.platform==='win32'?'.exe':'')),[],{env,stdio:'inherit'});
 let browser;
 try{
 for(let i=0;i<60;i++){if(proc.exitCode!==null)throw Error('server failed');if(await fetch(base+'/api/health').then(r=>r.ok).catch(()=>false))break;await new Promise(r=>setTimeout(r,200))}
 const a=seed(),b=seed(),c=seed();
 browser=await chromium.launch();
 const page=await browser.newPage({viewport:{width:1360,height:850}});
 page.setDefaultTimeout(4500);page.on('response',r=>{if(r.status()>=400)console.log(new URL(r.url()).pathname,r.status())});
 const errors=[];
 page.on('pageerror',e=>errors.push(e.message));
 const go=async route=>{const resp=await page.goto(base+route);assert.equal(resp.status(),200,route)};
 const shot=async name=>{assert(await page.evaluate(()=>document.documentElement.scrollWidth<=innerWidth),name);if(process.env.SCREEN_DIR)await page.screenshot({path:path.join(process.env.SCREEN_DIR,name+'.png')})};
 const click=async name=>page.getByRole('button',{name,exact:true}).first().click();
 const post=async (p,route,form,expected=303,origin=base)=>{
 const res=await p.request.post(base+route,{form,headers:{origin},maxRedirects:0});
 assert.equal(res.status(),expected,route+' '+(form.op||form.action||'')+' HTTP '+res.status());return res};
 const login=async who=>{const p=await browser.newPage();await post(p,'/api/auth/signin',{email:who.email,password});return p};
 await go('/');await shot('login');
 await page.fill('[name=email]',a.email);await page.fill('[name=password]',password);await click('Đăng nhập');await page.waitForURL(base+'/knowledge');await shot('library');
 const other=await login(b),outsider=await login(c);
 console.log('PASS Node scrypt, browser sign-in, Rust session');
 const wb='/api/workbench';
 const note={action:'note',kind:'note',body:'riêng tư A'};
 await post(page,wb,note,403,'https://other.invalid');
 await post(page,wb,{...note,body:'a'.repeat(32001)},400);
 await post(page,wb,note);
 const [id,version]=sql("select id,xmin::text from journal_entries where workspace_id='"+a.space+"'").split('|');
 await post(other,wb,{...note,action:'remove',id,version},409);
 await post(page,wb,{...note,action:'edit',id,version});
 await post(page,wb,{...note,action:'edit',id,version},409);
 assert.equal((await other.request.get(base+'/practice?from='+id)).status(),409);
 await page.fill('[name=question]','Làm sao học tốt?');await click('Hỏi thư viện');
 await page.getByText('Đưa vào Phản tư',{exact:true}).click();
 assert((await page.inputValue('[name=body]')).includes(longAnswer));
 await click('Lưu phản tư');await page.waitForURL(base+'/reflection');
 assert((await page.locator('article').first().innerText()).includes('Kết thúc.'));
 await page.setViewportSize({width:390,height:844});
 await shot('journal');
 const exact='Bắt đầu\n'+ 'ấ'.repeat(31986)+'\nHẾT!!';assert.equal(exact.length,32000);
 await page.locator('textarea[name=body]').first().fill(exact);await click('Lưu phản tư');
 await page.locator('article').first().getByText('Đưa vào Luyện tập').click();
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
 await change('goal',null,'Học tốt','Tiến bộ');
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
 await go('/me');await shot('goals');await go('/learning');await shot('learning');
 console.log('PASS decision snapshot, outcomes, pattern');
 const orgPath='/organization',play='/api/team-practice';
 await post(page,orgPath,{op:'create',body:'Học nhóm',extra:'Đọc sách'});
 const org=sql("select id from workspaces where kind='organization' and created_by_user_id='"+a.user+"'");
 await post(page,orgPath,{op:'invite',org,body:b.email});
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
 const key=randomUUID();
 sql("insert into password_reset_tokens(user_id,token_hash,expires_at) values('"+c.user+"','"+digest(key)+"',now()+interval '1 hour')");
 const reset={token:key,password:randomUUID()};
 await post(outsider,'/api/auth/reset',reset,200);
 await post(outsider,'/api/auth/reset',reset,400);
 assert.equal((await post(outsider,wb,note,303)).headers().location,'/');
 await post(outsider,'/api/auth/signin',{email:c.email,password:reset.password});
 await post(outsider,'/account',{action:'delete',password:reset.password,confirm:'DELETE'});
 assert.equal(sql("select count(*) from workspaces where id='"+c.space+"'"),'0');
 await post(page,'/api/auth/signout',{});
 assert.equal((await page.request.get(base+'/reflection',{maxRedirects:0})).status(),303);
 assert.deepEqual(errors,[]);
 console.log('PASS org roles, team practice, export, reset, revocation, delete and logout');
 }finally{if(browser)await browser.close();proc.kill()}
}
main().catch(e=>{console.error(e);process.exitCode=1}).finally(()=>stub.close());
