#!/usr/bin/env node
import {prepareTerminalHelper, prepareTerminalFixtures, startTerminalFixtures, stopTerminalFixtures} from './local-e2e-terminal.mjs';
import {seedOperatorFleet, stopOwnedFleet} from './local-e2e-fleet.mjs';
// Ordinary source/backend E2E. Never a native profile or publication receipt.
import {spawn,spawnSync} from 'node:child_process';
import {createHash, randomBytes, randomUUID} from 'node:crypto';
import {statSync} from 'node:fs';
import {readdir, rename, mkdtemp, mkdir, readFile, writeFile, stat, lstat, realpath, rm} from 'node:fs/promises';
import {tmpdir} from 'node:os';
import path from 'node:path';
import net from 'node:net';
import {fileURLToPath,pathToFileURL} from 'node:url';
import {createInterface} from 'node:readline';
import {seedOperatorForms, verifyOperatorForms} from './local-e2e-forms.mjs';
import {seedOperatorParity} from './local-e2e-parity.mjs';
import {startCancelFixture} from './local-e2e-cancel.mjs';
import {seedAdminService, startAdminRelay} from './local-e2e-admin.mjs';
import {runPermissionDenial} from './local-e2e-denial.mjs';

const suiteModes = {
  v2: ['v2'],
  forms: ['forms'],
  shipped: ['shipped'],
  terminal: ['terminal'],
  admin: ['admin'],
  all: ['v2', 'forms', 'shipped', 'cancel', 'parity', 'fleet', 'admin', 'terminal'],
};

// No-flag defaults: a sibling ../service-lasso checkout and its current HEAD.
// run() still requires that checkout to be clean and at exactly this revision.
export const defaultCoreSelection={
  coreDir(){const sibling=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..','..','service-lasso');try{return statSync(path.join(sibling,'package.json')).isFile()?sibling:undefined;}catch{return undefined;}},
  revision(coreDir){const observed=spawnSync('git',['-C',coreDir,'rev-parse','HEAD'],{encoding:'utf8',timeout:10000,maxBuffer:65536});return observed.status===0?observed.stdout.trim():undefined;},
};

export function parseOptions(argv, defaults=defaultCoreSelection) {
  const options={};
  const names=new Set(['core-dir','expected-core-revision','core-fixture-helper','output-dir','go','suite','python','npm-cli','tui-binary']);
  for(let i=0;i<argv.length;i+=2){const name=argv[i]?.replace(/^--/,'');if(!names.has(name)||!argv[i+1]||Object.hasOwn(options,name))throw new Error('invalid E2E arguments');options[name]=argv[i+1];}
  options.suite??='all';
  options['core-dir']??=defaults.coreDir();
  if(options['core-dir']&&options['expected-core-revision']===undefined)options['expected-core-revision']=defaults.revision(path.resolve(options['core-dir']));
  if(!options['core-dir']||!/^[a-f0-9]{40}$/.test(options['expected-core-revision']??'')||!Object.hasOwn(suiteModes,options.suite))throw new Error('Core checkout (--core-dir, default ../service-lasso), its 40-hex revision (default: its HEAD) and supported v2, forms, shipped, admin, terminal or all suite required; compat entrypoint was removed');
  if(options['tui-binary']!==undefined){
    if(!path.isAbsolute(options['tui-binary']))throw new Error('--tui-binary must be an absolute path');
    let info;try{info=statSync(options['tui-binary']);}catch{throw new Error('--tui-binary must name an existing file');}
    if(!info.isFile())throw new Error('--tui-binary must name a regular file');
    if(process.platform!=='win32'&&(info.mode&0o111)===0)throw new Error('--tui-binary must be executable');
  }
  return options;
}
export async function validateConnection(file,verifyPrivacy) {
  if(process.platform==='win32'&&!verifyPrivacy)throw new Error('Windows connection DACL verification required');
  if(verifyPrivacy){const observed=await verifyPrivacy(file);if(observed?.verified!==true)throw new Error('connection privacy unverified');}
  const info=await stat(file);if(!info.isFile()||(process.platform!=='win32'&&(info.mode&0o077)))throw new Error('connection must be private');
  const value=JSON.parse(await readFile(file,'utf8'));const url=new URL(value.url);
  if(url.protocol!=='http:'||url.hostname!=='127.0.0.1'||url.username||url.password||url.search||url.hash||url.pathname!=='/'||typeof value.token!=='string'||value.token.length<24)throw new Error('invalid isolated backend connection');
  return value;
}
const terminalModeTimeoutMs = 120_000;
const denialModeTimeoutMs = 90_000;
const terminalAdminTimeoutMs = 300_000;
const terminalFleetTimeoutMs = 120_000; // fleet covers autostart and reload
const terminalWindowsFleetTimeoutMs = 180_000; // evidenced ConPTY render/lifecycle overhead
// Phase 2 exercises separate declined and confirmed Start/Reload/Restart/Stop.
// Expanded Forms also reached the final removal operation at the Linux120s
// parent limit on exact949fc3c (job152313010214). Keep every transition bound
// and the independent Core600s hard lease; all platforms share180s for Forms.
const terminalFormsTimeoutMs = 180_000;
const backendFixtureAllowanceMs = 60_000;
const coreFixtureMaxLeaseMs = 600_000;
export function modeTimeout(mode, platform = process.platform) {
  if (mode === 'forms') return terminalFormsTimeoutMs;
  return mode === 'fleet' ? (platform === 'win32' ? terminalWindowsFleetTimeoutMs : terminalFleetTimeoutMs) : mode === 'admin' ? terminalAdminTimeoutMs : terminalModeTimeoutMs;
}
export function backendFixtureTimeout(suite, platform = process.platform) {
  // The ordinary server closes before terminal mode starts its own Core
  // generation. That mode is not part of the ordinary fixture's time budget.
  // The ordinary stages share the lease capped by Core's fixture controller.
  const requested = backendFixtureAllowanceMs + (suite === 'admin' ? 0 : denialModeTimeoutMs) + suiteModes[suite].filter(mode => mode !== 'terminal').reduce((budget, mode) =>
    budget + modeTimeout(mode, platform), 0);
  return Math.min(requested, coreFixtureMaxLeaseMs);
}
export function noResultStage(mode,failure){
  const timedOut=failure?.timedOut===true;
  const exitCode=Number.isInteger(failure?.exitCode)?failure.exitCode:(failure?null:0);
  return {mode,status:'failed',reason:'driver-produced-no-result',timedOut,...(exitCode===null?{}:{exitCode})};
}
export async function recordAdminFixtureFailure(error,output,privacyModule,stages){
  await privacyModule.writePrivateFile(path.join(output,'admin-fixture.private.log'),String(error.stack??error));
  stages.push({stage:'admin-fixture',status:'failed',reason:'private-fixture-preparation'});
}
export function suitePassed(suite,results){return Object.hasOwn(suiteModes,suite) && suiteModes[suite].every(mode=>results.some(row=>row.mode===mode&&row.status==='passed'));}
// A journey can be unsupported by the selected Core contract or fixture. It is
// reported as its own blocked stage with the driver's closed reason; it never
// upgrades the journey to passed and never fails a mode that completed its
// supported checks.
export function blockedJourneyStages(result){
 const seen=new Map();
 for(const row of Array.isArray(result?.checks)?result.checks:[]){
  if(!row||row.blocked!==true||typeof row.journey!=='string'||!row.journey||seen.has(row.journey))continue;
  seen.set(row.journey,{stage:'journey-'+row.journey,status:'blocked',reason:typeof row.reason==='string'&&row.reason?row.reason:'unsupported'});
 }
 return [...seen.values()];
}
function digest(bytes){return createHash('sha256').update(bytes).digest('hex');}
export function assertSourceReceipt(receipt,revision){
 const hex=x=>/^[a-f0-9]{64}$/.test(x??'');
 if(receipt.schemaVersion!==1||receipt.coreRevision!==revision||receipt.classification!=='source-built-ordinary-smoke'||receipt.cleanSource!==true||!/^[a-f0-9]{40}$/.test(receipt.coreTree??'')||!hex(receipt.coreArtifactSHA256)||!hex(receipt.sourceInputSHA256)||!hex(receipt.artifactInventorySHA256)||receipt.initializationAPI!==true||receipt.build?.exitCode!==0||receipt.build?.signal!==null||JSON.stringify(receipt.build?.command)!==JSON.stringify([process.execPath,receipt.tools?.npmCLI?.path,'run','build'])||!hex(receipt.tools?.npmCLI?.sha256)||!receipt.tools?.npmCLI?.packageVersion||!hex(receipt.tools?.nodeSHA256)||receipt.privacy?.verified!==true||receipt.privacy?.policy!==(process.platform==='win32'?'current-owner-and-system':'current-owner-mode')||!hex(receipt.privacy?.proofSHA256)||!receipt.tools?.node||!receipt.tools?.npm||!receipt.tools?.typescript||!hex(receipt.tools?.compilerSHA256)||!Object.keys(receipt.installedDependencies??{}).length)throw new Error('source-qualified backend receipt required');
}
export function assertSelectedTools(receipt,selected){
 if(receipt.tools?.nodeSHA256!==selected.nodeSHA256||JSON.stringify(receipt.tools?.npmCLI)!==JSON.stringify(selected.npmCLI))throw new Error('actual Node/npm tool identity mismatch');
}
async function selectedTools(npmCLI){
 const pkg=JSON.parse(await readFile(path.join(path.dirname(npmCLI),'..','package.json'),'utf8'));if(pkg.name!=='npm'||typeof pkg.version!=='string')throw new Error('actual npm package unavailable');
 return {nodeSHA256:digest(await readFile(process.execPath)),npmCLI:{path:npmCLI,sha256:digest(await readFile(npmCLI)),packageVersion:pkg.version}};
}
export async function assertReadyPaths(ready,backendRoot){
 const rootStat=await lstat(backendRoot);if(rootStat.isSymbolicLink())throw new Error('backend root link');
 const root=await realpath(backendRoot);
 for(const [key,name] of [['connectionFile','connection.json'],['receiptFile','receipt.json']]){
  const supplied=ready[key];if(typeof supplied!=='string')throw new Error('ready path escaped owned backend');
  const resolved=path.resolve(supplied);const suppliedStat=await lstat(resolved);if(suppliedStat.isSymbolicLink())throw new Error('ready path escaped owned backend');
  const canonical=await realpath(resolved);const expected=path.join(root,name);
  if(canonical!==expected)throw new Error('ready path escaped owned backend');
  const expectedStat=await lstat(expected);if(expectedStat.isSymbolicLink()||await realpath(expected)!==expected)throw new Error('ready path escaped owned backend');
 }
}
function waitBound(promise,ms){return new Promise((resolve,reject)=>{const timer=setTimeout(()=>reject(new Error('deadline')),ms);promise.then(x=>{clearTimeout(timer);resolve(x);},e=>{clearTimeout(timer);reject(e);});});}
async function stopBound(child,closed){
 try{return await waitBound(closed,20000);}catch{}
 for(const signal of ['SIGINT','SIGTERM','SIGKILL']){child.kill(signal);try{return {...await waitBound(closed,10000),forced:true};}catch{}}
 throw new Error('owned process cleanup unresolved');
}
export async function command(argv,{cwd,env,log,timeout=120000,writePrivate=(file,body)=>writeFile(file,body,{mode:0o600})}){
 const child=spawn(argv[0],argv.slice(1),{cwd,env,stdio:['ignore','pipe','pipe']});const chunks=[];let size=0,error,overflow=false;
 const capture=x=>{size+=x.length;if(size<=8*1024*1024)chunks.push(x);else overflow=true;};child.stdout.on('data',capture);child.stderr.on('data',capture);child.on('error',x=>{error=x;});
 const closed=new Promise(resolve=>child.on('close',(code,signal)=>resolve({code,signal})));let outcome,timedOut=false;
 try{outcome=await waitBound(closed,timeout);}catch{timedOut=true;child.kill('SIGINT');outcome=await stopBound(child,closed);}
 await writePrivate(log,Buffer.concat(chunks));
 if(error||overflow||timedOut||outcome.forced||outcome.signal||outcome.code!==0){
  const failure=new Error('E2E command failed');
  failure.timedOut=timedOut;failure.exitCode=Number.isInteger(outcome?.code)?outcome.code:null;failure.signal=outcome?.signal??null;failure.forced=Boolean(outcome?.forced);failure.overflow=overflow;failure.spawnError=Boolean(error);
  throw failure;
 }
 return Buffer.concat(chunks).toString();
}
async function portClosed(url){return await new Promise(resolve=>{const socket=net.connect({host:'127.0.0.1',port:Number(new URL(url).port)});socket.once('connect',()=>{socket.destroy();resolve(false);});socket.once('error',error=>resolve(error.code==='ECONNREFUSED'));socket.setTimeout(1000,()=>{socket.destroy();resolve(false);});});}
export async function resolveNpmCLI(provided){
 if(provided)return await realpath(path.resolve(provided));
 if(process.platform==='win32')throw new Error('explicit npm-cli.js required on Windows');
 for(const directory of (process.env.PATH??'').split(path.delimiter)){try{const candidate=await realpath(path.join(directory,'npm'));if(path.basename(candidate)==='npm-cli.js')return candidate;}catch{}}
 throw new Error('actual npm CLI unavailable');
}
async function startGenerationalTerminalCore(repo, coreDir, output, artifactSHA256, env, privacy) {
  const root = path.join(output, 'terminal-runtime');
  await privacy.createPrivateDirectory(root);
  const fixture = await prepareTerminalFixtures(coreDir, root, privacy);
  const child = spawn(process.execPath, [path.join(repo, 'scripts/local-e2e-terminal-core.mjs'), coreDir, root, artifactSHA256],
    {cwd: root, env, stdio: ['pipe', 'pipe', 'pipe']});
  const closed = new Promise(resolve => child.once('close', (code, signal) => resolve({code, signal})));
  child.stdin.on('error', () => {});
  const diagnostics = [];
  child.stderr.on('data', bytes => { if (diagnostics.length < 16) diagnostics.push(bytes.subarray(0, 512)); });
  const lines = createInterface({input: child.stdout});
  let connection;
  function stop() {
    child.stdin.end('stop\n');
    return stopBound(child, closed);
  }
  try {
    const ready = await waitBound(new Promise((resolve, reject) => {
      child.once('error', reject);
      child.once('close', () => reject(new Error('Generational Core closed before readiness')));
      lines.once('line', line => {
        try {
          const value = JSON.parse(line);
          if (value.ready !== true || typeof value.generation !== 'string' || !/^[A-Za-z0-9_-]{1,128}$/.test(value.generation)) {
            throw new Error('Invalid generational Core readiness');
          }
          resolve(value);
        } catch (error) { reject(error); }
      });
    }), 60_000);
    const connectionFile = path.join(root, 'connection.json');
    connection = await validateConnection(connectionFile, privacy.verifyPrivateFile);
    let launcherToken;
    if (process.platform === 'linux') {
      const { requestLocalTuiSession } =
        await import(pathToFileURL(path.join(coreDir, 'dist/runtime/auth/local-tui-session.js')).href);
      launcherToken = await requestLocalTuiSession({workspaceRoot: path.join(root, 'workspace'),
        servicesRoot: path.join(root, 'services'), generationId: ready.generation, origin: connection.url});
      const security = await fetch(new URL('/api/runtime/security', connection.url), {
        headers: {'x-service-lasso-admin-token': launcherToken}, signal: AbortSignal.timeout(5_000),
      });
      const identity = (await security.json()).auth?.actor;
      if (!security.ok || identity?.authenticated !== true || identity.kind !== 'local-token' || launcherToken === connection.token) {
        throw new Error('The distinct Core launcher credential was not admitted');
      }
    }
    return {connection, connectionFile, observations: path.join(root, 'request-observations.json'),
      echoLog: path.join(root, 'services', 'echo-tui', 'runtime', 'echo.log'),
      generation: ready.generation, launcherToken, fixture, stop: async () => {
        const outcome = await stop();
        const receipt = JSON.parse(await readFile(path.join(root, 'closed.json'), 'utf8'));
        if (outcome.code !== 0 || outcome.signal || outcome.forced || receipt.generation !== ready.generation ||
            receipt.runtimeClosed !== true || receipt.credentialRemoved !== true || !await portClosed(connection.url)) {
          throw new Error('Generational Core teardown did not complete');
        }
        try { await lstat(connectionFile); }
        catch (error) { if (error.code === 'ENOENT') return; throw error; }
        throw new Error('Generational Core credential was retained');
      }};
  } catch (error) {
    await stop();
    await privacy.writePrivateFile(path.join(root, 'startup.private.log'), Buffer.concat(diagnostics));
    throw error;
  } finally { lines.close(); }
}

// Core refuses a source build over an existing dist. Retain only the
// verified output of this suite, using the pinned builder’s inventory order.
export async function retainFirstBuild(coreDir, output, expected, privacy) {
  const dist = path.join(coreDir, 'dist');
  if (!(await lstat(dist)).isDirectory()) throw new Error('invalid Core build directory');
  const rows = [];
  async function walk(dir) {
    const entries = await readdir(dir, {withFileTypes:true});
    for (const entry of entries.sort((a,b) => a.name.localeCompare(b.name))) {
      const file = path.join(dir, entry.name);
      if (entry.isDirectory()) await walk(file);
      else if (entry.isFile()) rows.push({
        path:path.relative(coreDir,file).split(path.sep).join('/'),
        sha256:digest(await readFile(file)),
      });
      else throw new Error('unexpected Core build entry');
    }
  }
  await walk(dist);
  if (!rows.length || digest(JSON.stringify(rows)) !== expected) throw new Error('Core build inventory changed');
  // A hosted Windows checkout and its private temporary root can be on
  // different volumes. Keep the rename atomic and record the private path.
  const local = (await stat(output, {bigint:true})).dev === (await stat(dist, {bigint:true})).dev;
  const parent = local ? output : path.dirname(coreDir);
  const evidence = path.join(parent, 'first-build-' + randomUUID());
  if (!(await privacy.createPrivateDirectory(evidence))?.verified) throw new Error('unverified build archive');
  await privacy.writePrivateFile(path.join(output, 'first-build.private.txt'), evidence);
  await rename(dist, path.join(evidence, 'dist'));
}

// A single ordinary fixture has a hard 600 s lease. Never borrow the
// remaining fleet budget for the full Administration keyboard journey.
export async function restartForAdmin(stop, start, first) {
  await stop();
  const next = await start('admin', 'admin-backend');
  for (const key of ['coreRevision', 'coreTree', 'sourceInputSHA256', 'coreArtifactSHA256']) {
    if (!first[key] || first[key] !== next[key]) throw new Error('Administration Core identity mismatch');
  }
}

export async function run(options){
  const repo=path.resolve(path.dirname(fileURLToPath(import.meta.url)),'..');
  const coreDir=await realpath(path.resolve(options['core-dir']));
  const bootstrapEnv={PATH:[path.dirname(process.execPath),process.env.PATH??''].join(path.delimiter),...(process.env.SystemRoot?{SystemRoot:process.env.SystemRoot}:{}),GIT_CONFIG_GLOBAL:process.platform==='win32'?'NUL':'/dev/null'};
  for(const args of [['rev-parse','HEAD'],['status','--porcelain','--untracked-files=all']]){const observed=spawnSync('git',['-C',coreDir,...args],{env:bootstrapEnv,encoding:'utf8',timeout:10000,maxBuffer:65536});if(observed.status!==0||(args[0]==='rev-parse'?observed.stdout.trim()!==options['expected-core-revision']:observed.stdout.trim()!==''))throw new Error('selected clean Core source required before privacy bootstrap');}
  const privacyModule=await import(pathToFileURL(path.join(coreDir,'scripts/operator-e2e-fixture-private.mjs')).href);
  const requested=options['output-dir']?path.resolve(options['output-dir']):path.join(await realpath(tmpdir()),`tui-local-e2e-${randomUUID()}`);
  const output=path.join(await realpath(path.dirname(requested)),path.basename(requested));
  const privacy=await privacyModule.createPrivateDirectory(output);if(privacy?.verified!==true)throw new Error('private output root unavailable');
  await privacyModule.writePrivateJsonFile(path.join(output,'privacy-proof.private.json'),privacy);
  const publicPrivacy={verified:privacy.verified,platform:privacy.platform,policy:privacy.policy,proofSHA256:digest(await readFile(path.join(output,'privacy-proof.private.json')))};
  const runCommand=(argv,settings)=>command(argv,{...settings,writePrivate:privacyModule.writePrivateFile});
  const privateHome=path.join(output,'home'),privateTmp=path.join(output,'tmp');await mkdir(privateHome,{mode:0o700});await mkdir(privateTmp,{mode:0o700});
  const env={PATH:[path.dirname(process.execPath),process.env.PATH??''].join(path.delimiter),LANG:'C.UTF-8',...(process.env.SystemRoot?{SystemRoot:process.env.SystemRoot,WINDIR:process.env.SystemRoot}:{}),HOME:privateHome,USERPROFILE:privateHome,APPDATA:path.join(privateHome,'roaming'),LOCALAPPDATA:path.join(privateHome,'local'),XDG_CONFIG_HOME:path.join(privateHome,'config'),XDG_CACHE_HOME:path.join(privateHome,'cache'),GOCACHE:path.join(output,'go-cache'),GOMODCACHE:path.join(output,'go-mod'),GOPATH:path.join(output,'go'),TMPDIR:privateTmp,TEMP:privateTmp,TMP:privateTmp,GOWORK:'off',GOFLAGS:'',GOTOOLCHAIN:'local',PYTHONDONTWRITEBYTECODE:'1',...(process.env.TUI_E2E_NO_SHRINK?{TUI_E2E_NO_SHRINK:process.env.TUI_E2E_NO_SHRINK}:{})};
  const go=options.go??'go';const stages=[];let backend,connectionFile,connection,stopPromise,coreReceipt,readyReceipt,toolIdentity,npmCLI,terminalHelper;let stderr=[];
  const summary={schemaVersion:1,suite:options.suite,scope:'ordinary-source-real-backend',status:'failed',stages,platform:process.platform,nativeQualified:false,platformApplicability:'ordinary-required',privacy:publicPrivacy};
  let ordinaryBackendStopStarted = false;
  let backendOutput, backendName;
  const tokens = [];
  const credentials = [];
  async function stopOrdinaryBackend() {
    if (!backend || ordinaryBackendStopStarted) return;
    ordinaryBackendStopStarted = true;
    backend.stdin.end('stop\n');
    try {
      const outcome = await stopBound(backend, stopPromise);
      await privacyModule.writePrivateFile(path.join(output, backendName + '-stderr.private.log'),Buffer.concat(stderr));
      const closed = JSON.parse(await readFile(coreReceipt ?? path.join(backendOutput,'receipt.json'),'utf8'));
      assertSourceReceipt(closed, options['expected-core-revision']);
      assertSelectedTools(closed,toolIdentity);
      assertSelectedTools(closed,await selectedTools(npmCLI));
      const sourceFields=['schemaVersion','coreRevision','coreTree','coreArtifactSHA256','sourceInputSHA256','artifactInventorySHA256','classification','privacy','cleanSource','initializationAPI','build','tools','installedDependencies','url'];
      if (sourceFields.some(field=>JSON.stringify(closed[field])!==JSON.stringify(readyReceipt?.[field]))) {
        throw new Error('Core source identity changed across attempt');
      }
      const cleanup = closed.cleanup;
      const verified = outcome.code === 0 && !outcome.signal && !outcome.error && !outcome.forced &&
        closed.status === 'passed' && closed.stage === 'closed' && cleanup?.status === 'complete' &&
        cleanup.serverClosed === true && cleanup.portClosed === true && cleanup.parentPortClosed === true &&
        cleanup.credentialRemoved === true && cleanup.parentCredentialRemoved === true && cleanup.forcedTermination === false &&
        (!connection || await portClosed(connection.url));
      if (!verified) throw new Error(closed.timedOut === true ? 'fixture-deadline' : 'fixture-cleanup');
      if (connectionFile) {
        try { await lstat(connectionFile); throw new Error('ordinary credential retained'); }
        catch (error) { if (error.code !== 'ENOENT') throw error; }
      }
      stages.push({stage:'backend-stop',status:'passed',reason:null,fixture:backendName});
    } catch (error) {
      stages.push({stage:'backend-stop',status:'failed',reason:error.message === 'fixture-deadline' ? 'fixture-deadline' : null});
      throw error;
    }
  }
  try{
    const python=options.python??(process.platform==='win32'?'python':'python3');
    summary.pythonVersion=(await runCommand([python,'--version'],{cwd:repo,env,log:path.join(output,'python-version.private.log')})).trim();
    npmCLI=await resolveNpmCLI(options['npm-cli']);toolIdentity=await selectedTools(npmCLI);summary.tools={nodeSHA256:toolIdentity.nodeSHA256,npmCLISHA256:toolIdentity.npmCLI.sha256,npmVersion:toolIdentity.npmCLI.packageVersion};
    const revision=(await runCommand(['git','rev-parse','HEAD'],{cwd:repo,env,log:path.join(output,'revision.private.log')})).trim();
    if((await runCommand(['git','status','--porcelain'],{cwd:repo,env,log:path.join(output,'status.private.log')})).trim())throw new Error('clean TUI checkout required');
    let binary;
    if(options['tui-binary']!==undefined){
      binary=await realpath(path.resolve(options['tui-binary']));
      const info=await stat(binary);if(!info.isFile())throw new Error('--tui-binary must name a regular file');
      if(process.platform!=='win32'&&(info.mode&0o111)===0)throw new Error('--tui-binary must be executable');
      summary.tuiBinaryVersion=(await runCommand([binary,'--version'],{cwd:repo,env,log:path.join(output,'tui-binary-version.private.log')})).trim();
      const binaryMetadata=await runCommand([go,'version','-m',binary],{cwd:repo,env,log:path.join(output,'build-metadata.private.log')});if(!binaryMetadata.includes(`vcs.revision=${revision}`))throw new Error('release binary provenance mismatch');
      summary.tuiRevision=revision;
      summary.tuiArtifactSHA256=digest(await readFile(binary));
      stages.push({stage:'release-binary',status:'passed'});
    }else{
      const goVersion=(await readFile(path.join(repo,'go.mod'),'utf8')).match(/^go (\d+\.\d+\.\d+)\s*$/m)?.[1];if(!goVersion)throw new Error('go.mod Go version required');const version=(await runCommand([go,'version'],{cwd:repo,env,log:path.join(output,'go-version.private.log')})).trim();if(!version.startsWith(`go version go${goVersion} `))throw new Error(`Go${goVersion} (go.mod) required`);
      binary=path.join(output,process.platform==='win32'?'service-lasso-tui.exe':'service-lasso-tui');await runCommand([go,'build','-mod=readonly','-buildvcs=true','-o',binary,'./cmd/service-lasso-tui'],{cwd:repo,env,log:path.join(output,'build.private.log')});
      const metadata=await runCommand([go,'version','-m',binary],{cwd:repo,env,log:path.join(output,'build-metadata.private.log')});if(!metadata.includes(`vcs.revision=${revision}`)||!metadata.includes('vcs.modified=false'))throw new Error('source provenance mismatch');
      summary.tuiRevision=revision;summary.tuiArtifactSHA256=digest(await readFile(binary));stages.push({stage:'source-build',status:'passed'});
    }
    if (suiteModes[options.suite].includes('terminal')) {
      terminalHelper = await prepareTerminalHelper(coreDir, privacyModule);
      stages.push({stage:'terminal-helper',status:'passed',assetSHA256:terminalHelper.sha256});
    }
    const helper=path.resolve(options['core-fixture-helper']??path.join(options['core-dir'],'scripts/operator-e2e-fixture.mjs'));
    async function startOrdinaryBackend(suite, name) {
      backendName = name;
      backendOutput = path.join(output, name);
      ordinaryBackendStopStarted = false;
      backend = connectionFile = connection = coreReceipt = readyReceipt = undefined;
      backend=spawn(process.execPath,[helper,'--core-dir',path.resolve(options['core-dir']),'--expected-core-revision',options['expected-core-revision'],'--output-dir',backendOutput,'--build-core','--npm-cli',npmCLI,'--timeout-ms',String(backendFixtureTimeout(suite))],{env,stdio:['pipe','pipe','pipe']});
      stderr=[];let stderrSize=0,stderrOverflow=false;backend.stderr.on('data',x=>{stderrSize+=x.length;if(stderrSize<=8*1024*1024)stderr.push(x);else stderrOverflow=true;});let backendError;
      backend.on('error',e=>{backendError=e;});backend.stdin.on('error',e=>{backendError=e;});
      stopPromise=new Promise(resolve=>backend.on('close',(code,signal)=>resolve({code,signal,error:Boolean(backendError)||stderrOverflow})));
      let stdoutSize=0;backend.stdout.on('data',chunk=>{stdoutSize+=chunk.length;if(stdoutSize>16384){backendError=new Error('backend protocol ceiling');backend.stdin.end('stop\n');backend.stdout.destroy();}});
      const lines=createInterface({input:backend.stdout});
      const ready=await new Promise((resolve,reject)=>{
        const timer=setTimeout(()=>reject(new Error('backend readiness deadline')),180000);
        lines.on('line',line=>{try{const row=JSON.parse(line);if(row.ready===true){clearTimeout(timer);resolve(row);}}catch{}});
        backend.on('close',()=>{clearTimeout(timer);reject(new Error('backend closed before ready'));});
        backend.on('error',()=>{clearTimeout(timer);reject(new Error('backend spawn failed'));});
      });
      lines.close();
      await assertReadyPaths(ready,backendOutput);coreReceipt=ready.receiptFile;
      const receipt=JSON.parse(await readFile(coreReceipt,'utf8'));readyReceipt=receipt;assertSourceReceipt(receipt,options['expected-core-revision']);assertSelectedTools(receipt,toolIdentity);assertSelectedTools(receipt,await selectedTools(npmCLI));
      for(const [file,field] of [['source-inputs.json','sourceInputSHA256'],['artifact-inventory.json','artifactInventorySHA256']]){const bytes=await readFile(path.join(backendOutput,file),'utf8');const rows=JSON.parse(bytes);if(digest(JSON.stringify(rows))!==receipt[field]||!Array.isArray(rows)||!rows.length)throw new Error('backend inventory correspondence failed');if(file==='artifact-inventory.json'&&!rows.some(row=>row.path==='dist/server/index.js'&&row.sha256===receipt.coreArtifactSHA256))throw new Error('actual Core artifact not in inventory');}
      await privacyModule.verifyPrivateFile(path.join(backendOutput,'privacy-proof.private.json'));if(digest(await readFile(path.join(backendOutput,'privacy-proof.private.json')))!==receipt.privacy.proofSHA256)throw new Error('Core privacy proof correspondence failed');
      connectionFile=ready.connectionFile;
      credentials.push(connectionFile);
      connection=await validateConnection(connectionFile,privacyModule.verifyPrivateFile);
      tokens.push(connection.token);
      if(receipt.url!==connection.url)throw new Error('backend connection mismatch');
      const identities=[];
      for(const token of [connection.token,randomBytes(32).toString('hex')]){const response=await fetch(new URL('/api/runtime/security',connection.url),{headers:{'x-service-lasso-admin-token':token},signal:AbortSignal.timeout(5000)});const value=await response.json();identities.push({status:response.status,kind:value.auth?.actor?.kind,authenticated:value.auth?.actor?.authenticated,configured:value.auth?.policy?.localTokenConfigured});}
      if(identities[0].status!==200||identities[0].kind!=='local-token'||identities[0].authenticated!==true||identities[0].configured!==true||identities[1].kind==='local-token')throw new Error('token identity expectation failed');
      stages.push({stage:'token-identity',status:'passed',validKind:identities[0].kind,invalidKind:identities[1].kind??'denied'});
      return receipt;
    }
    const receipt = await startOrdinaryBackend(options.suite, 'backend');
    summary.coreRevision=receipt.coreRevision;summary.coreArtifactSHA256=receipt.coreArtifactSHA256;
    if (options.suite !== 'admin') stages.push(await runPermissionDenial({repo,python,binary,backendRoot:backendOutput,output,connection,privacy:privacyModule,env,run:runCommand,timeout:denialModeTimeoutMs}));
    const modes=suiteModes[options.suite];
    if(modes.includes('forms')||options.suite==='shipped') {
      try { await seedOperatorForms(backendOutput,connection,privacyModule); }
      catch(error) {
        await privacyModule.writePrivateFile(path.join(output,'form-fixture.private.log'),String(error.stack??error));
        stages.push({stage:'form-fixture',status:'failed',reason:'private-fixture-preparation'});
        throw error;
      }
      stages.push(await verifyOperatorForms(connection));
    }
    for(const mode of modes){
      if (mode === 'admin' && options.suite === 'all') {
        await restartForAdmin(async () => {
          await stopOrdinaryBackend();
          await retainFirstBuild(coreDir, output, receipt.artifactInventorySHA256, privacyModule);
        }, startOrdinaryBackend, receipt);
      }
      if (mode === 'parity') await seedOperatorParity(coreDir, backendOutput, connection, privacyModule);
      let cancelFixture, fleetFixture, adminRelay, adminIdentity, generational, modeConnection = connectionFile;
      const terminalFixtures = [];
      if (mode === 'cancel') {
        cancelFixture = await startCancelFixture(backendOutput, connection, privacyModule);
        modeConnection = path.join(output, 'cancel-connection.private.json');
      }
      try {
        if (mode === 'admin') {
          adminIdentity = path.join(output, 'admin-identity.private.txt');
          modeConnection = path.join(output, 'admin-connection.private.json');
          try {
            await privacyModule.writePrivateFile(adminIdentity, 'owner');
            await seedAdminService(backendOutput, privacyModule);
            adminRelay = await startAdminRelay(connection, adminIdentity);
            await privacyModule.writePrivateJsonFile(modeConnection, { ...connection, url: adminRelay.url });
          } catch (error) {
            await recordAdminFixtureFailure(error, output, privacyModule, stages);
            throw error;
          }
        }
        if (mode === 'fleet') {
          try { fleetFixture = await seedOperatorFleet(backendOutput, connection, privacyModule); }
          catch(error) {
            await privacyModule.writePrivateFile(path.join(output,'fleet-fixture.private.log'),String(error.stack??error));
            stages.push({stage:'fleet-fixture',status:'failed',reason:'private-fixture-preparation'});
            throw error;
          }
        }
        if (mode === 'terminal') {
          await stopOrdinaryBackend();
          try {
            generational = await startGenerationalTerminalCore(repo, coreDir, output, receipt.coreArtifactSHA256, env, privacyModule);
            modeConnection = generational.connectionFile;
            await startTerminalFixtures(generational.connection, terminalFixtures);
            stages.push({stage:'terminal-fixtures', status:'passed', generation:generational.generation, ...generational.fixture});
          } catch (error) {
            await privacyModule.writePrivateFile(path.join(output,'terminal-fixture.private.log'),String(error.stack??error));
            stages.push({stage:'terminal-fixtures',status:'failed',reason:'private-fixture-preparation'});
            throw error;
          }
        }
        const terminalFiles = ['terminal', 'admin'].includes(mode) ? ['result.json'] : ['terminal.private.ansi','result.json'];
        if (cancelFixture) await privacyModule.writePrivateJsonFile(modeConnection, { ...connection, url: cancelFixture.url });
        if(process.platform==='win32'){await privacyModule.createPrivateDirectory(path.join(output,mode));for(const name of terminalFiles)await privacyModule.writePrivateFile(path.join(output,mode,name),Buffer.alloc(0));}
        const driver = mode !== 'v2' ? 'local-e2e-forms.py' :
          process.platform === 'win32' ? 'local-e2e-conpty.py' : 'local-e2e-pty.py';
        const terminalArgs = [python, '-B', path.join(repo, 'scripts', driver), '--binary', binary,
          '--connection-file', modeConnection, '--output', path.join(output, mode), '--mode', mode,
          '--observations', generational?.observations ?? path.join(backendOutput, 'request-observations.json')];
        if (generational) terminalArgs.push('--terminal-generation', generational.generation, '--terminal-echo-log', generational.echoLog);
        if (fleetFixture) terminalArgs.push('--fleet-order', fleetFixture.orderFile, '--fleet-doctor', fleetFixture.doctorFile,
          '--fleet-executable', fleetFixture.staleExecutable);
        if (adminIdentity) terminalArgs.push('--admin-identity', adminIdentity);
        let driverFailure;
        try {
          await runCommand(terminalArgs, {cwd:repo,
            env:{...env,...(mode==='v2'?{TUI_E2E_REGISTER:'1',TUI_E2E_REGISTER_FIXTURE:path.join(backendOutput,'register-fixture.json')}:{}),...(generational?.launcherToken?{TUI_E2E_TERMINAL_LAUNCHER:generational.launcherToken}:{})},
            timeout:modeTimeout(mode),log:path.join(output,`${mode}.private.log`)});
        } catch (error) {/* Read the closed stage result; no raw output enters public summary. */driverFailure=error;}
        let verifyFailure;
        if(process.platform==='win32'){
          try{for(const name of terminalFiles)await privacyModule.verifyPrivateFile(path.join(output,mode,name));}
          catch(error){verifyFailure=error;}
        }
        let parsed;
        try { parsed=JSON.parse(await readFile(path.join(output,mode,'result.json'),'utf8')); }
        catch { stages.push(noResultStage(mode,driverFailure)); continue; }
        if(verifyFailure) throw verifyFailure;
        const {screenTail, ...result}=parsed;
        if (generational) {
          const candidateSummary = JSON.stringify({summary, result});
          const credentials = [generational.connection.token, generational.launcherToken].filter(Boolean);
          if (credentials.some(credential => candidateSummary.includes(credential))) {
            stages.push({mode,status:'failed',reason:'credential-detected-before-summary'});
            throw new Error('Terminal credential entered the result');
          }
        }
        // Failed non-admin drivers carry their already redacted screen tail so CI shows what was drawn.
        stages.push(result.status==='failed'&&mode!=='admin'&&typeof screenTail==='string'?{...result,screenTail}:result);
        stages.push(...blockedJourneyStages(result));
        if (adminRelay && result.status === 'passed') {
          try {
            stages.push({stage:'admin-core-reads',status:'passed',...adminRelay.verify()});
          } catch {
            stages.push({stage:'admin-core-reads',status:'failed',reason:'unexpected-core-traffic'});
          }
        }
        if (mode === 'fleet' && result.status === 'passed') fleetFixture = undefined;
        if(mode==='forms' && result.status==='passed') {
          if((await readFile(path.join(backendOutput,'services','operator-e2e','setup-marker.txt'),'utf8'))!=='operator-e2e') throw new Error('setup operation output missing');
          if(process.platform!=='win32' && (await readFile(path.join(backendOutput,'services','operator-e2e','reload-marker.txt'),'utf8'))!=='operator-e2e-reload\n') throw new Error('reload operation output missing');
        }
        if (cancelFixture && result.status === 'passed') cancelFixture.verify();
      } finally {
        if (generational) {
          try {
            if (terminalFixtures.length) await stopTerminalFixtures(generational.connection, terminalFixtures);
            stages.push({stage:'terminal-services-stop',status:'passed'});
          } catch (error) {
            stages.push({stage:'terminal-services-stop',status:'failed'});
            throw error;
          } finally {
            generational.launcherToken = undefined;
            await generational.stop();
            stages.push({stage:'terminal-runtime-stop',status:'passed'});
          }
        }
        if (fleetFixture) await stopOwnedFleet(connection);
        if (cancelFixture) {
          await cancelFixture.stop();
          await rm(modeConnection, {force: true});
        }
        if (adminIdentity) {
          try { await adminRelay?.stop(); }
          finally {
            await rm(modeConnection, {force: true});
            await rm(adminIdentity, {force: true});
          }
          stages.push({stage:'admin-relay-stop',status:'passed',credentialRemoved:true});
        }
      }
    }
    summary.status=stages.some(row=>row.status==='failed')?'failed':suitePassed(options.suite,stages)?'passed':'blocked';
  }catch{summary.status='failed';summary.reason='stage-failed-see-private-evidence';}
  finally{
    try { await stopOrdinaryBackend(); } catch { summary.status='failed'; }
    if (terminalHelper) {
      try { await terminalHelper.cleanup(); stages.push({stage:'terminal-helper-cleanup',status:'passed'}); }
      catch { stages.push({stage:'terminal-helper-cleanup',status:'failed'}); summary.status='failed'; }
    }
    if (credentials.length) {
      summary.credentialRemoved = true;
      for (const file of credentials) {
        try { await lstat(file); summary.credentialRemoved = false; }
        catch (error) { if (error.code !== 'ENOENT') summary.credentialRemoved = false; }
      }
      if (!summary.credentialRemoved) summary.status = 'failed';
    }
    const projection = JSON.stringify(summary);
    if (tokens.some(token => projection.includes(token))) throw new Error('private token entered summary');
    await privacyModule.writePrivateJsonFile(path.join(output,'summary.json'),summary);
  }
  return summary;
}
if(process.argv[1]&&path.resolve(process.argv[1])===fileURLToPath(import.meta.url)){
  try{const result=await run(parseOptions(process.argv.slice(2)));process.stdout.write(JSON.stringify(result)+'\n');process.exitCode=result.status==='passed'?0:2;}
  catch{process.stderr.write('Local E2E setup failed; consult private evidence.\n');process.exitCode=2;}
}
