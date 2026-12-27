import test from 'node:test';
import {createServer} from 'node:http';
import assert from 'node:assert/strict';
import {mkdtemp,mkdir,writeFile,chmod,readFile,rm,realpath,symlink,utimes} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import path from 'node:path';
import {spawn,spawnSync} from 'node:child_process';
import {retainFirstBuild,restartForAdmin,parseOptions,validateConnection,suitePassed,backendFixtureTimeout,modeTimeout,noResultStage,assertSourceReceipt,assertSelectedTools,assertReadyPaths,command,recordAdminFixtureFailure,blockedJourneyStages} from './run-local-e2e.mjs';
import {seedAdminService,startAdminRelay} from './local-e2e-admin.mjs';

test('all requires v2, forms, cancellation, live parity, fleet, Admin and managed terminal journeys',()=>{
 assert.equal(suitePassed('all',[{mode:'compat',status:'passed'},{mode:'v2',status:'blocked'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'passed'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'passed'},{mode:'parity',status:'passed'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'passed'},{mode:'cancel',status:'passed'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'passed'},{mode:'cancel',status:'passed'},{mode:'parity',status:'passed'}]),false);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'passed'},{mode:'cancel',status:'passed'},{mode:'parity',status:'passed'},{mode:'fleet',status:'passed'}]),false);
 const all = ['v2','forms','shipped','cancel','parity','fleet','admin','terminal'].map(mode=>({mode,status:'passed'}));
 assert.equal(suitePassed('all',all.filter(row=>row.mode!=='admin')),false);
 assert.equal(suitePassed('all',all),true);
 assert.equal(suitePassed('shipped',[{mode:'shipped',status:'passed'}]),true);
 assert.equal(suitePassed('shipped',[{mode:'shipped',status:'blocked'}]),false);
 assert.equal(suitePassed('admin',[{mode:'admin',status:'passed'}]),true);
 assert.equal(suitePassed('admin',[{mode:'admin',status:'failed'}]),false);
 assert.equal(suitePassed('terminal',[{mode:'terminal',status:'passed'}]),true);
 assert.equal(suitePassed('all',[{mode:'v2',status:'passed'},{mode:'forms',status:'failed'}]),false);
 assert.equal(suitePassed('v2',[{mode:'v2',status:'blocked'}]),false);
});
test('the bounded ordinary Core fixture lease excludes the separate generational terminal mode',()=>{
 // Non-admin suites also run the guarded permission-denial proof on the ordinary lease.
 assert.equal(backendFixtureTimeout('v2'),270_000);
 assert.equal(backendFixtureTimeout('admin'),360_000);
 assert.equal(backendFixtureTimeout('all'),600_000);
 assert.equal(backendFixtureTimeout('terminal'),150_000);
});
test('Admin gets its own per-mode budget without changing other modes',()=>{
 assert.equal(modeTimeout('admin'),300_000);
 assert.equal(modeTimeout('terminal'),120_000);
 assert.equal(modeTimeout('fleet','linux'),120_000);
 assert.equal(modeTimeout('forms','linux'),180_000);
});
test('shared Forms and Windows Fleet allowances preserve other budgets and the Core lease cap',()=>{
 assert.equal(modeTimeout('fleet','win32'),180_000);
 assert.equal(modeTimeout('fleet','darwin'),120_000);
 assert.equal(modeTimeout('forms','win32'),180_000);
 assert.equal(modeTimeout('forms','darwin'),180_000);
 assert.equal(modeTimeout('forms','linux'),180_000);
 assert.equal(modeTimeout('shipped','darwin'),120_000);
 assert.equal(backendFixtureTimeout('all','darwin'),600_000);
 assert.equal(modeTimeout('shipped','win32'),120_000);
 assert.equal(backendFixtureTimeout('shipped','win32'),270_000);
 assert.equal(backendFixtureTimeout('all','win32'),600_000);
 assert.equal(backendFixtureTimeout('all','linux'),600_000);
});
test('a missing or unparseable driver result is a closed failed stage',()=>{
 assert.deepEqual(noResultStage('admin',{timedOut:true,exitCode:null}),
  {mode:'admin',status:'failed',reason:'driver-produced-no-result',timedOut:true});
 assert.deepEqual(noResultStage('admin',{timedOut:false,exitCode:2}),
  {mode:'admin',status:'failed',reason:'driver-produced-no-result',timedOut:false,exitCode:2});
 assert.deepEqual(noResultStage('admin',{timedOut:false}),
  {mode:'admin',status:'failed',reason:'driver-produced-no-result',timedOut:false});
 assert.deepEqual(noResultStage('admin'),
  {mode:'admin',status:'failed',reason:'driver-produced-no-result',timedOut:false,exitCode:0});
});
test('only explicit blocked journey checks become blocked summary stages',()=>{
 assert.deepEqual(blockedJourneyStages({checks:[
  {journey:'config',typedRead:true},
  {journey:'declared-action-run',blocked:true,reason:'no runnable action'},
  {journey:'declared-action-run',blocked:true,reason:'duplicate ignored'},
  {journey:'catalog-install',blocked:false},
  {blocked:true,reason:'missing journey'},
 ]}),[{stage:'journey-declared-action-run',status:'blocked',reason:'no runnable action'}]);
 assert.deepEqual(blockedJourneyStages({}),[]);
 assert.deepEqual(blockedJourneyStages(),[]);
 assert.deepEqual(blockedJourneyStages({checks:[{journey:'x',blocked:true}]}),[{stage:'journey-x',status:'blocked',reason:'unsupported'}]);
});

test('Admin fixture treats the Core services directory as owned, not private',async()=>{
  // Canonical root: Windows tmpdir() can be an 8.3 short path that realpath expands.
  const root=await realpath(await mkdtemp(path.join(tmpdir(),'tui-e2e-admin-')));
  try{
    const services=path.join(root,'services');await mkdir(services,{mode:0o700});
    const created=[];
    const privacy={
      verifyPrivateDirectory:()=>assert.fail('Core services directory must not be verified as private'),
      createPrivateDirectory:async directory=>{created.push(directory);await mkdir(directory,{mode:0o700});},
      writePrivateJsonFile:async(file,value)=>writeFile(file,JSON.stringify(value),{mode:0o600}),
    };
    await seedAdminService(root,privacy);
    assert.deepEqual(created,[path.join(services,'admin-e2e')]);
    assert.equal(JSON.parse(await readFile(path.join(services,'admin-e2e','service.json'),'utf8')).id,'admin-e2e');
  }finally{await rm(root,{recursive:true,force:true});}
});
test('Admin fixture rejects a symlinked Core services directory',{skip:process.platform==='win32'},async()=>{
  const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-admin-link-'));
  try{
    await mkdir(path.join(root,'target'));
    await symlink(path.join(root,'target'),path.join(root,'services'));
    await assert.rejects(seedAdminService(root,{
      verifyPrivateDirectory:()=>assert.fail('verify before path admission'),
      createPrivateDirectory:()=>assert.fail('create before path admission'),
      writePrivateJsonFile:()=>assert.fail('write before path admission'),
    }),/Owned fleet fixture directory required/);
  }finally{await rm(root,{recursive:true,force:true});}
});
test('Admin fixture preparation failure writes private evidence and a closed stage',async()=>{
  const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-admin-failure-'));
  try{
    const writes=[],stages=[],error=new Error('admin preparation failed');
    await recordAdminFixtureFailure(error,root,{writePrivateFile:async(file,body)=>{writes.push({file,body:String(body)});}},stages);
    assert.deepEqual(writes,[{file:path.join(root,'admin-fixture.private.log'),body:error.stack}]);
    assert.deepEqual(stages,[{stage:'admin-fixture',status:'failed',reason:'private-fixture-preparation'}]);
  }finally{await rm(root,{recursive:true,force:true});}
});
test('explicit source revision and supported suites are mandatory',()=>{
 const none={coreDir:()=>undefined,revision:()=>undefined};
 assert.throws(()=>parseOptions([],none));
 const sibling={coreDir:()=>'/tmp/sibling-core',revision:dir=>dir===path.resolve('/tmp/sibling-core')?'b'.repeat(40):undefined};
 assert.deepEqual([parseOptions([],sibling)['core-dir'],parseOptions([],sibling)['expected-core-revision'],parseOptions([],sibling).suite],['/tmp/sibling-core','b'.repeat(40),'all']);
 assert.equal(parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40)],sibling)['expected-core-revision'],'a'.repeat(40));
 assert.throws(()=>parseOptions(['--core-dir','/tmp/core'],none));assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','develop']));
 assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','compat']),/compat entrypoint was removed/);
 assert.equal(parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','all']).suite,'all');
 assert.equal(parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','forms']).suite,'forms');
 assert.equal(parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','admin']).suite,'admin');
 assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','compat','--suite','all']));
});
test('an optional release binary must be an absolute existing executable file',async()=>{
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-binary-'));try{
  const binary=path.join(root,'service-lasso-tui');await writeFile(binary,'#!/bin/sh\n',{mode:0o700});
  assert.equal(parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','all','--tui-binary',binary])['tui-binary'],binary);
  assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','all','--tui-binary','relative/service-lasso-tui']),/absolute/);
  assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','all','--tui-binary',path.join(root,'missing')]),/existing/);
  if(process.platform!=='win32'){const nonExecutable=path.join(root,'not-executable');await writeFile(nonExecutable,'x');assert.throws(()=>parseOptions(['--core-dir','/tmp/core','--expected-core-revision','a'.repeat(40),'--suite','all','--tui-binary',nonExecutable]),/executable/);}
 }finally{await rm(root,{recursive:true,force:true});}
});
test('private connection rejects broad permissions and remote token destinations',async()=>{
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-input-'));try{
  const file=path.join(root,'connection.json');await writeFile(file,JSON.stringify({url:'http://127.0.0.1:12345',token:'x'.repeat(32)}),{mode:0o600});assert.equal((await validateConnection(file,async()=>({verified:true}))).token.length,32);
  if(process.platform!=='win32'){await chmod(file,0o644);await assert.rejects(validateConnection(file,async()=>({verified:true})));await chmod(file,0o600);}
  await writeFile(file,JSON.stringify({url:'http://remote.invalid',token:'x'.repeat(32)}));await assert.rejects(validateConnection(file,async()=>({verified:true})));
 }finally{await rm(root,{recursive:true});}
});
test('conditional fleet inbox projection rejects malformed evidence',{skip:process.platform==='win32'},()=>{
 const result=spawnSync(process.env.TUI_E2E_TEST_PYTHON??(process.platform==='win32'?'python':'python3'),['-B','scripts/local-e2e-pty.test.py'],{encoding:'utf8'});
 assert.equal(result.status,0,result.stderr);
});

for (const fixture of [{name:'positive',count:1,badge:'   1 unread',truncated:false},{name:'empty',count:0,badge:'',truncated:false},{name:'partial',count:1,badge:'   1+ unread',truncated:true}]) {
test('actual synthetic terminal waits readiness and reaps after stream EOF before exit: '+fixture.name,{skip:process.platform==='win32'},async()=>{
 const server=createServer((request,response)=>{assert.equal(request.url,'/api/operator/v2/inbox?limit=25&filter=unread');response.setHeader('content-type','application/json');response.end(JSON.stringify({contractVersion:'service-lasso-operator.v2',data:{snapshotId:'synthetic-inbox',rows:Array.from({length:fixture.count},()=>({status:'unread',visibility:'visible'})),nextCursor:null,truncated:fixture.truncated}}));});
 await new Promise(resolve=>server.listen(0,'127.0.0.1',resolve));
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-terminal-'));try{
  const executable=path.join(root,'terminal.py');
  const observations=path.join(root,'observations.json');
  await writeFile(executable,`#!/usr/bin/env python3
import os,sys,time,tty,json
assert os.path.isdir(os.environ["HOME"]) and os.path.isdir(os.environ["TMPDIR"])
assert os.get_terminal_size(0).columns==120 and os.get_terminal_size(0).lines==32
if sys.platform=="darwin":assert os.path.isdir(os.path.join(os.environ["HOME"],"Library","Application Support"))
observations=${JSON.stringify(observations)}
help_open=False
palette_open=False
tty.setraw(0)
time.sleep(.25)
print(' SL  Service\\x1b[32m Lasso\\x1b[0m   Stack › Services        ● live · 127.0.0.1:12345${fixture.badge}\\n╭─ Views ─┬─ Services ─╮\\n│▌ 1 Stack │ ${fixture.count===0?'0 services':'2 services · 1 running · 1 stopped'}\\n│  › Services │ NAME  STATE  UPTIME  PORT\\n│          │ @traefik  ● running  30m  19084\\n│          │ Ports 19084',flush=True)
while True:
 b=os.read(0,1)
 if b==b':':
  palette_open=True
  palette_query=b''
  print('Command palette',flush=True)
  continue
 if palette_open:
  if b==bytes([22]):continue
  if b!=bytes([13]):
   palette_query+=b
   labels={'graph':'L1 · Stack > Graph','gph':'L1 · Stack > Graph','inbox':'L1 · Activity','queue':'L1 · Activity > Queue','audit':'L1 · Activity > Audit'}
   query=palette_query.decode('ascii')
   if query.lower() in labels:print('> '+query+'▏'+chr(10)+'> '+labels[query.lower()],flush=True)
   continue
  palette_open=False
  route='/graph' if palette_query.lower()==b'gph' else '/'+palette_query.decode('ascii').lower()
  assert route in ['/graph','/inbox','/queue','/audit']
  with open(observations) as source:rows=json.load(source)
  rows.append({'method':'GET','pathname':'/api/operator/v2'+route,'statusCode':200})
  with open(observations,'w') as target:json.dump(rows,target)
  print({'/graph':'Stack › Graph\\n▌ 1 Stack\\n› Graph','/inbox':'Activity › Inbox\\n▌ 3 Activity\\n› Inbox','/queue':'Activity › Queue\\n▌ 3 Activity\\n› Queue','/audit':'Activity › Audit\\n▌ 3 Activity\\n› Audit'}[route],flush=True)
  continue
 if b==b'?':
  help_open=True
  print('Keyboard help - Esc / ?',flush=True)
 if b==bytes([27]):
  if help_open:
   help_open=False
   print('Service Lasso  operator/v2',flush=True)
   continue
  if os.read(0,1)+os.read(0,1) not in (b'[C', b'[D'):raise RuntimeError('unexpected synthetic key')
 if b==b'q':
  for fd in [0,1,2]:os.close(fd)
  time.sleep(.25)
  os._exit(0)
`,{mode:0o700});
  const connection=path.join(root,'connection.json');await writeFile(connection,JSON.stringify({url:'http://127.0.0.1:'+server.address().port,token:'synthetic-terminal-fixture-only'}),{mode:0o600});
  const output=path.join(root,'proof');await writeFile(observations,JSON.stringify([{method:'GET',pathname:'/api/operator/v2/discovery',statusCode:200},{method:'GET',pathname:'/api/operator/v2/services',statusCode:200},...['network','routes','secrets-broker','inbox'].map(suffix=>({method:'GET',pathname:'/api/operator/v2/'+suffix,statusCode:200}))]));const driver=path.resolve('scripts/local-e2e-pty.py');
  const exit=await new Promise((resolve,reject)=>{const child=spawn(process.env.TUI_E2E_TEST_PYTHON??(process.platform==='win32'?'python':'python3'),['-B',driver,'--binary',executable,'--connection-file',connection,'--output',output,'--mode','v2','--observations',observations],{stdio:['ignore','pipe','pipe']});child.on('error',reject);child.on('close',resolve);});
  assert.equal(exit,0);assert.deepEqual(JSON.parse(await readFile(observations)).map(row=>row.pathname),['/api/operator/v2/discovery','/api/operator/v2/services','/api/operator/v2/network','/api/operator/v2/routes','/api/operator/v2/secrets-broker','/api/operator/v2/inbox','/api/operator/v2/graph','/api/operator/v2/inbox','/api/operator/v2/queue','/api/operator/v2/audit','/api/operator/v2/graph']);const result=JSON.parse(await readFile(path.join(output,'result.json')));
  assert.equal(result.status,'passed');assert.equal(result.reason,null);assert.equal(result.exitCode,0);assert.equal(result.events.filter(event=>event.key==='Queue').length,1);assert.equal(result.actualWaitpid,true);assert.equal(result.interruptedForCleanup,false);
  assert.equal(result.failedExpectation,null);assert.ok(result.capturedBytes>0);assert.deepEqual(result.operatorReadStatusCounts,{discovery:{'200':1},services:{'200':1}});assert.equal(result.paletteOpened,true);assert.equal(result.paletteNavigationReadObserved,true);assert.equal(result.helpStateObserved,true);assert.equal(result.dashboardRestored,true);assert.equal(result.readyBeforeKeys,true);assert.equal(result.tokenLeaked,false);assert.ok(result.qToReapSeconds>=.2);assert.ok(result.qToReapSeconds<2);
  const ready=result.events.find(row=>Object.hasOwn(row,'readyAtSeconds'));const key=result.events.findLast(row=>row.key==='q');assert.ok(key.atSeconds>=ready.readyAtSeconds);
 }finally{await new Promise(resolve=>server.close(resolve));await rm(root,{recursive:true});}
});

}

test('stale or unqualified Core receipts fail before private connection use',()=>{
 const receipt={schemaVersion:1,coreRevision:'a'.repeat(40),coreTree:'b'.repeat(40),classification:'source-built-ordinary-smoke',cleanSource:true,coreArtifactSHA256:'c'.repeat(64),sourceInputSHA256:'d'.repeat(64),artifactInventorySHA256:'e'.repeat(64),initializationAPI:true,privacy:{verified:true,policy:process.platform==='win32'?'current-owner-and-system':'current-owner-mode',protected:true,proofSHA256:'3'.repeat(64)},build:{command:[process.execPath,'/tools/npm-cli.js','run','build'],exitCode:0,signal:null},tools:{node:'v22.23.2',nodeSHA256:'1'.repeat(64),npmCLI:{path:'/tools/npm-cli.js',sha256:'2'.repeat(64),packageVersion:'10'},npm:'10',typescript:'5',compilerSHA256:'f'.repeat(64)},installedDependencies:{dependency:{}}};
 assert.doesNotThrow(()=>assertSourceReceipt(receipt,'a'.repeat(40)));
 for(const mutation of [row=>row.classification='unqualified-artifact',row=>row.cleanSource=false,row=>row.initializationAPI=false,row=>row.build.exitCode=1,row=>delete row.artifactInventorySHA256,row=>delete row.tools.compilerSHA256,row=>row.privacy.verified=false,row=>delete row.tools.nodeSHA256,row=>delete row.tools.npmCLI.sha256]){const changed=structuredClone(receipt);mutation(changed);assert.throws(()=>assertSourceReceipt(changed,'a'.repeat(40)));}
});
test('foreign ready paths deny before any private credential read',async()=>{
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-path-'));try{
 const connectionFile=path.join(root,'connection.json'),receiptFile=path.join(root,'receipt.json');await writeFile(connectionFile,'{}');await writeFile(receiptFile,'{}');
 await assertReadyPaths({connectionFile,receiptFile},root);
 const canonical=await realpath(root);await assertReadyPaths({connectionFile,receiptFile},canonical);
 await assert.rejects(assertReadyPaths({connectionFile:path.join(root,'foreign.json'),receiptFile},root));
 await assert.rejects(assertReadyPaths({connectionFile,receiptFile:path.join(canonical,'foreign.json')},canonical));
 }finally{await rm(root,{recursive:true});}
});
test('bounded command rejects timeout and waits actual child close',async()=>{
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-timeout-'));try{
 await assert.rejects(command([process.execPath,'-e','setInterval(()=>{},1000)'],{cwd:root,env:process.env,log:path.join(root,'private.log'),timeout:100}),
  error=>error.timedOut===true);
 await assert.rejects(command([process.execPath,'-e','process.exit(4)'],{cwd:root,env:process.env,log:path.join(root,'nonzero.log'),timeout:5000}),
  error=>error.timedOut===false&&error.exitCode===4);
 assert.ok((await readFile(path.join(root,'private.log'))).length<1024);
 }finally{await rm(root,{recursive:true});}
});

test('actual command capture uses supplied private writer and retains default capture behavior',async()=>{
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-writer-'));try{
  const log=path.join(root,'injected.log'),observed=[];
  const output=await command([process.execPath,'-e',"process.stdout.write('controlled-out');process.stderr.write('controlled-err')"],{cwd:root,env:process.env,log,writePrivate:async(file,bytes)=>observed.push({file,bytes:Buffer.from(bytes)})});
  assert.equal(observed.length,1);assert.equal(observed[0].file,log);assert.equal(observed[0].bytes.toString(),output);assert.ok(output.includes('controlled-out'));assert.ok(output.includes('controlled-err'));await assert.rejects(readFile(log),{code:'ENOENT'});
  const fallback=path.join(root,'default.log');await command([process.execPath,'-e',"process.stdout.write('default-capture')"],{cwd:root,env:process.env,log:fallback});assert.equal(await readFile(fallback,'utf8'),'default-capture');
 }finally{await rm(root,{recursive:true});}
});

test('Core receipts bind actual selected Node and npm path bytes and package version',()=>{
 const selected={nodeSHA256:'a'.repeat(64),npmCLI:{path:'/actual/npm/bin/npm-cli.js',sha256:'b'.repeat(64),packageVersion:'11.0.0'}};
 const receipt={tools:structuredClone(selected)};assert.doesNotThrow(()=>assertSelectedTools(receipt,selected));
 for(const mutate of [row=>row.tools.nodeSHA256='c'.repeat(64),row=>row.tools.npmCLI.path='/foreign/npm-cli.js',row=>row.tools.npmCLI.sha256='d'.repeat(64),row=>row.tools.npmCLI.packageVersion='10.0.0']){const changed=structuredClone(receipt);mutate(changed);assert.throws(()=>assertSelectedTools(changed,selected));}
});

test('checkout-scoped canonical LF bytes stay clean with isolated Git config',async()=>{
 // Synthetic scratch Git history only; never an authored project commit.
 const root=await mkdtemp(path.join(tmpdir(),'tui-e2e-checkout-bytes-'));try{
  const env={...process.env,GIT_CONFIG_NOSYSTEM:'1',GIT_CONFIG_GLOBAL:process.platform==='win32'?'NUL':'/dev/null'};
  const git=(autocrlf,...args)=>{const row=spawnSync('git',['-c',`core.autocrlf=${autocrlf}`,'-c','commit.gpgsign=false',...args],{cwd:root,env,encoding:'utf8',timeout:5000,maxBuffer:65536});assert.equal(row.status,0,row.stderr);return row.stdout;};
  git('false','init','--initial-branch=develop','--quiet');await writeFile(path.join(root,'file.txt'),'line\n');git('false','add','file.txt');git('false','-c','user.name=source-fixture','-c','user.email=fixture@example.invalid','commit','--quiet','-m','synthetic LF original');
  const file = path.join(root, 'file.txt');
  await writeFile(file, 'changed\n');
  git('true', 'reset', '--hard', 'HEAD');
  assert.equal(await readFile(file, 'utf8'), 'line\r\n');
  assert.equal(git('true', 'status', '--porcelain'), '');
  // Force Git to recheck the bytes after switching conversion policy. A recent
  // checkout's stat sample can otherwise report clean under either policy.
  const previousStamp = new Date('2000-01-01T00:00:00Z');
  await utimes(file, previousStamp, previousStamp);
  assert.match(git('false', 'status', '--porcelain'), / M file.txt/);

  await writeFile(file, 'changed\n');
  git('false', 'reset', '--hard', 'HEAD');
  assert.equal(await readFile(file, 'utf8'), 'line\n');
  assert.equal(git('false', 'status', '--porcelain'), '');
 }finally{await rm(root,{recursive:true});}
});


test('Admin relay admits repeated read-only observation responses without weakening actor or cursor witnesses', async () => {
 const {createServer}=await import('node:http');const {writeFile}=await import('node:fs/promises');
 const root=await realpath(await mkdtemp(path.join(tmpdir(),'tui-267-admin-retry-')));const mode=path.join(root,'identity');await writeFile(mode,'owner');const seen=[];
 const backend=createServer((req,res)=>{
  seen.push({method:req.method,path:req.url,role:req.headers['x-service-lasso-zitadel-roles'],local:req.headers['x-service-lasso-admin-token']});
  res.setHeader('content-type','application/json');
  const security=new URL(req.url,'http://local').pathname==='/api/operator/v2/security';const role=req.headers['x-service-lasso-zitadel-roles'];
  if(security && role==='viewer' && req.url.includes('cursor=')){res.writeHead(409);res.end(JSON.stringify({error:{code:'binding_stale'}}));return}
  if(security && role==='service-identity'){res.writeHead(403);res.end(JSON.stringify({error:{code:'permission_denied'}}));return}
  res.end('{}');
 });await new Promise(resolve=>backend.listen(0,'127.0.0.1',resolve));let relay;
 try {
  relay=await startAdminRelay({url:`http://127.0.0.1:${backend.address().port}`,token:'fixture-read-token'},mode);
  const read=async path=>fetch(relay.url+path,{headers:{'x-service-lasso-admin-token':'fixture-read-token'}});
  for(const name of ['security','security','mcp','network','installed','routes','telemetry','secrets-broker','catalog','instances'])assert.equal((await read('/api/operator/v2/'+name)).status,200);
  assert.equal((await read('/api/operator/v2/security?cursor=owned-continuation')).status,200);
  await writeFile(mode,'viewer');assert.equal((await read('/api/operator/v2/security?cursor=owned-continuation')).status,409);
  for(let i=0;i<3;i++)assert.equal((await read('/api/operator/v2/security')).status,200);
  await writeFile(mode,'denied');for(let i=0;i<3;i++)assert.equal((await read('/api/operator/v2/security')).status,403);
  assert.deepEqual(relay.verify(),{readOnly:true,coreCursorBindingStale:true,corePermissionDenied:true});
  const viewers=seen.filter(r=>r.role==='viewer');assert.equal(viewers.length,4);assert.ok(viewers.every(r=>r.local===undefined));
  assert.ok(seen.every(r=>r.method==='GET'));
  const before=seen.length;assert.equal((await read('/outside-allowed-api')).status,404);assert.equal(seen.length,before);
  assert.equal((await fetch(relay.url+'/api/operator/v2/security',{method:'POST',headers:{'x-service-lasso-admin-token':'fixture-read-token'}})).status,405);
  assert.equal(seen.length,before);assert.throws(()=>relay.verify(),/expected read-only/);
 } finally {await relay?.stop();await new Promise(resolve=>backend.close(resolve));await rm(root,{recursive:true,force:true})}
});

test('full suite closes the old fixture before an identity-bound standalone admin lease', async () => {
  const first = {coreRevision:'revision',coreTree:'tree',sourceInputSHA256:'inputs',coreArtifactSHA256:'artifact'};
  const order = [];
  const stop = async () => { order.push('closed'); };
  const start = async (suite, name) => { order.push([suite,name,backendFixtureTimeout(suite)]); return {...first}; };
  await restartForAdmin(stop, start, first);
  assert.deepEqual(order, ['closed',['admin','admin-backend',360_000]]);
  await assert.rejects(restartForAdmin(async () => {throw Error('teardown');},start,first), /teardown/);
  assert.equal(order.length,2);
  for (const key of Object.keys(first)) {
    await assert.rejects(restartForAdmin(stop,async () => ({...first,[key]:'changed'}),first), /identity mismatch/);
  }
});

test('retain only the bound first build and refuse unrelated files', async t => {
  const {createHash} = await import('node:crypto');
  const hash = data => createHash('sha256').update(data).digest('hex');
  const root = await mkdtemp(path.join(tmpdir(),'first-build-'));
  t.after(() => rm(root,{recursive:true,force:true}));
  const privacy = {
    async createPrivateDirectory(file) { await mkdir(file,{mode:0o700}); return {verified:true}; },
    writePrivateFile: (file,value) => writeFile(file,value,{mode:0o600,flag:'wx'}),
  };
  const dir = path.join(root,'dist');
  await mkdir(dir);
  await writeFile(path.join(dir,'index.js'),'original');
  const expected = hash(JSON.stringify([{path:'dist/index.js',sha256:hash('original')}]));
  await writeFile(path.join(dir,'unrelated'),'keep');
  await assert.rejects(retainFirstBuild(root,root,expected,privacy), /inventory changed/);
  assert.equal(await readFile(path.join(dir,'unrelated'),'utf8'),'keep');
  await rm(path.join(dir,'unrelated'));
  if (process.platform !== 'win32') {
    await symlink('index.js',path.join(dir,'link'));
    await assert.rejects(retainFirstBuild(root,root,expected,privacy), /unexpected Core build entry/);
    await rm(path.join(dir,'link'));
  }
  await retainFirstBuild(root,root,expected,privacy);
  const archive = path.basename(await readFile(path.join(root,'first-build.private.txt'),'utf8'));
  assert.match(archive,/^first-build-/);
  assert.equal(await readFile(path.join(root,archive,'dist','index.js'),'utf8'),'original');
});

test('cross-volume evidence keeps the verified build beside the Core checkout', async t => {
  const {stat} = await import('node:fs/promises');
  const {createHash} = await import('node:crypto');
  const shm = await stat('/dev/shm').catch(() => null);
  if (!shm || shm.dev === (await stat(tmpdir())).dev) return t.skip('requires a second temporary volume');
  const base = await mkdtemp(path.join(tmpdir(),'ordinary-core-'));
  t.after(() => rm(base,{recursive:true,force:true}));
  const output = await mkdtemp('/dev/shm/ordinary-output-');
  t.after(() => rm(output,{recursive:true,force:true}));
  const root = path.join(base,'checkout');
  await mkdir(path.join(root,'dist'),{recursive:true});
  await writeFile(path.join(root,'dist','index.js'),'original');
  const hash = data => createHash('sha256').update(data).digest('hex');
  await retainFirstBuild(root,output,hash(JSON.stringify([{path:'dist/index.js',sha256:hash('original')}])),{
    async createPrivateDirectory(file) { await mkdir(file,{mode:0o700}); return {verified:true}; },
    writePrivateFile: (file,value) => writeFile(file,value,{mode:0o600,flag:'wx'}),
  });
  const archive = await readFile(path.join(output,'first-build.private.txt'),'utf8');
  assert.equal(path.dirname(archive),base);
  assert.equal(await readFile(path.join(archive,'dist','index.js'),'utf8'),'original');
  await assert.rejects(stat(path.join(root,'dist')),{code:'ENOENT'});
});
