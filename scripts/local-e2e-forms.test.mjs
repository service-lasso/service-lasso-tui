import assert from 'node:assert/strict';
import {mkdtemp, mkdir, readFile, realpath, rm, symlink} from 'node:fs/promises';
import http from 'node:http';
import os from 'node:os';
import path from 'node:path';
import test from 'node:test';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import {seedOperatorForms} from './local-e2e-forms.mjs';

test('form fixture is declared only in an owned root and prepared by canonical Core APIs', async () => {
  // Canonical root: Windows tmpdir() can be an 8.3 short path that realpath expands.
  const root = await realpath(await mkdtemp(path.join(os.tmpdir(), 'tui-form-seed-')));
  const requests = [];
  const server = http.createServer((request, response) => {
    requests.push({method: request.method, path: request.url, token: request.headers['x-service-lasso-admin-token']});
    response.setHeader('content-type', 'application/json');
    response.end(JSON.stringify({ok: true}));
  });
  await new Promise(resolve => server.listen(0, '127.0.0.1', resolve));
  const writePrivate = async (file, bytes) => (await import('node:fs/promises')).writeFile(file, bytes, {mode: 0o600});
  const created = [];
  const privacy = {writePrivateFile:writePrivate, createPrivateDirectory:async directory => {created.push(directory);await mkdir(directory,{mode:0o700});}};
  try {
    await mkdir(path.join(root, 'services'), {mode: 0o700});
    const result = await seedOperatorForms(root, {url: `http://127.0.0.1:${server.address().port}`, token: 'controlled-fixture'}, privacy);
    const manifest = JSON.parse(await readFile(path.join(root, 'services', result.serviceId, 'service.json')));
    assert.equal(manifest.id, 'operator-e2e');
    assert.deepEqual(created,[path.join(root,'services','operator-e2e'),path.join(root,'services','operator-empty'),path.join(root,'services','operator-removal'),path.join(root,'services','operator-logs')]);
    assert.equal(manifest.setup.steps['write-marker'].executable, process.execPath);
    assert.equal(manifest.actions.reload.requiredState, 'running');
    assert.equal(manifest.actions.reload.requiresConfirmation, true);
    assert.equal(manifest.updates.enabled, false);
    const removal = JSON.parse(await readFile(path.join(root, 'services', 'operator-removal', 'service.json')));
    assert.equal(removal.id, 'operator-removal');
    const logs = JSON.parse(await readFile(path.join(root, 'services', 'operator-logs', 'service.json')));
    assert.equal(logs.id, 'operator-logs');
    assert.equal(logs.executable, process.execPath);
    assert.ok(logs.args[0] === '-e' && logs.args[1].includes('logs-search-target'));
    assert.deepEqual(requests.map(row => [row.method, row.path]), [
      ['POST', '/api/services/operator-e2e/install'], ['POST', '/api/services/operator-e2e/config'],
      ['POST', '/api/services/operator-removal/install'], ['POST', '/api/services/operator-removal/config'],
      ['POST', '/api/services/operator-removal/start'], ['POST', '/api/services/operator-removal/stop'],
      ['POST', '/api/services/operator-logs/install'], ['POST', '/api/services/operator-logs/config'],
    ]);
    assert.ok(requests.every(row => row.token === 'controlled-fixture'));
    await assert.rejects(readFile(result.marker), {code: 'ENOENT'});
    await assert.rejects(seedOperatorForms(root, {url: 'http://127.0.0.1:1', token: ''}, privacy), {code: 'EEXIST'});
  } finally {
    await new Promise(resolve => server.close(resolve));
    await rm(root, {recursive: true, force: true});
  }
});

test('a symlink services root is rejected before fixture writes', {skip: process.platform === 'win32'}, async () => {
  const root = await mkdtemp(path.join(os.tmpdir(), 'tui-form-symlink-'));
  try {
    await mkdir(path.join(root, 'target'));
    await symlink(path.join(root, 'target'), path.join(root, 'services'));
    await assert.rejects(seedOperatorForms(root, {}, {createPrivateDirectory:()=>assert.fail('create before path admission'),writePrivateFile:()=>assert.fail('write before path admission')}), /owned services root/);
  } finally {
    await rm(root, {recursive: true, force: true});
  }
});


test('ordinary lifecycle witness composes incremental status cells without image dependencies', () => {
  const renderer = fileURLToPath(new URL('./render-terminal-video.py', import.meta.url));
  const program = `import importlib.util, sys
spec=importlib.util.spec_from_file_location('terminal_frame',sys.argv[1])
r=importlib.util.module_from_spec(spec);spec.loader.exec_module(r)
r.COLS=100;r.ROWS=5;screen=r.blank()
row,col,fg,bg=r.apply_chunk(screen,0,0,b'\\x1b[2JOperation original service_start running/executing')
column=len('Operation original service_start ')+1
r.apply_chunk(screen,row,col,('\\x1b[1;'+str(column)+'Hsucceeded/completed\\x1b[K').encode(),fg,bg)
view='\\n'.join(''.join(cell[0] for cell in line) for line in screen)
assert 'Operation original service_start succeeded/completed' in view
assert 'running/executing' not in view
assert 'PIL' not in sys.modules
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, renderer], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('composed witness caches unchanged input and preserves update and viewport parity', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = `import importlib.util, pathlib, sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p)
f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
c=f.TerminalFrameCache(p.with_name('render-terminal-video.py'))
stream='\\x1b[2JOperation original service_start running/executing'
first=c.read(stream,(100,5));r=c.renderer;original=r.apply_chunk;calls=[]
def counted(*args,**kwargs):
 calls.append(1);return original(*args,**kwargs)
r.apply_chunk=counted
for _ in range(30):assert c.read(stream,(100,5)) == first
assert calls == []
column=len('Operation original service_start ')+1
stream+='\\x1b[1;'+str(column)+'Hsucceeded/completed\\x1b[K'
for viewport in [(100,5),(80,4),(100,5)]:
 before=len(calls);actual=c.read(stream,viewport)
 assert len(calls)==before+1
 r.COLS,r.ROWS=viewport;screen=r.blank();original(screen,0,0,stream.encode())
 expected='\\n'.join(''.join(cell[0] for cell in row) for row in screen)
 assert actual==expected and 'succeeded/completed' in actual and 'running/executing' not in actual
 assert c.renderer is r
# A replaced same-length stream must also invalidate the cache.
changed=stream.replace('original','replaced');before=len(calls)
assert 'replaced' in c.read(changed,(100,5)) and len(calls)==before+1
assert 'PIL' not in sys.modules
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});


test('Stack selection waits for composed admitted table and exact target row', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
c=f.TerminalFrameCache(p.with_name('render-terminal-video.py'))
def frame(selected='operator-empty', live=True, kpi=True, header=True, rows=('operator-empty','operator-other'), extra=''):
    status='● live' if live else '◌ Connecting…'
    lines=[' SL  Service Lasso   Stack › Services          '+status,
           '╭─ Views ─┬─ Services ─╮']
    lines.append('│▌ 1 Stack │ 2 services · 1 running · 1 stopped' if kpi else '│▌ 1 Stack │')
    if header:
        lines.append('│  › Services │ NAME  STATE  UPTIME  PORT')
    for row in rows:
        lines.append('│          │ '+row+'  ■ stopped')
    if selected:
        lines.append('├─ Inspector · '+selected+' ──┤')
    if extra:
        lines.append(extra)
    return '\x1b[2J\x1b[H'+'\r\n'.join(lines)
stream=frame(live=False)
assert not f.current_stack_frame(c.read(stream,(100,10)),'operator-empty')
frame_text=c.read(frame(),(100,10))
assert f.current_stack_frame(frame_text) and f.current_stack_frame(frame_text,'operator-empty') and not f.current_stack_frame(frame_text,'operator-other')
assert not f.current_stack_frame(c.read(frame(selected='operator-empty-extra'),(100,10)),'operator-empty')
assert f.current_stack_frame(c.read(frame(selected='operator-empty'),(100,10)),'operator-empty')
ready=c.read(frame(),(100,10))
for broken in [ready.replace('● live','× offline'), ready.replace('● live','◌ Connecting…'),
               ready.replace('2 services','no count'), ready.replace('NAME',''), ready.replace('UPTIME',''),
               'Command palette\n'+ready, ready.replace('Stack › Services','Loading Stack')]:
 assert not f.current_stack_frame(broken,'operator-empty')
assert not f.current_stack_frame(c.read(frame(selected='',rows=()), (100,10)),'operator-empty')
stream=frame(selected='operator-removal',rows=('operator-remov…',))
assert f.current_stack_frame(c.read(stream,(100,10)),'operator-removal')
assert not f.current_stack_frame(c.read(frame(selected='operator-removal-extra',rows=('operator-remov…',)),(100,10)),'operator-removal')
assert not f.current_stack_frame(c.read(frame(selected='operator-removal-extra',rows=('operator-removal-extra',)),(100,10)),'operator-removal')
assert not f.current_stack_frame(c.read(frame(selected='operator-elsewhere',rows=('operator-removal',)),(100,10)),'operator-removal')
# A retained old row must not hide the matching current target token.
stream=frame(selected='operator-removal',rows=('operator-old','operator-remov…'))
assert f.current_stack_frame(c.read(stream,(100,10)),'operator-removal')
assert not f.current_stack_frame(c.read(stream,(100,10)),'operator-old')
assert 'PIL' not in sys.modules
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('preview observation diagnostics expose only finite completed route status and time', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,sys,json
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
secret='private-request-and-credential-canary'
rows=[{'sequence':1,'method':'POST','pathname':'/api/operator/v2/services/target/preview','statusCode':200},
 {'sequence':2,'method':'GET','pathname':'/api/operator/v2/reconciliation-context','statusCode':200,'authorization':secret},
 {'sequence':3,'method':'POST','pathname':'/api/operator/v2/services/target/preview','statusCode':200,'body':secret},
 {'sequence':4,'method':'POST','pathname':'/api/operator/v2/services/peer/preview','statusCode':500,'body':secret},
 {'sequence':5,'method':'GET','pathname':secret,'statusCode':200},
 {'sequence':6,'method':'POST','pathname':'/api/operator/v2/services/target/preview','statusCode':secret}]
x=f.preview_read_observation(rows,1,'target','service_start',100,5001)
assert x['completedResponses']=={'context':{'200':1},'preview':{'200':1,'unknown':1}}
assert x['startedAtMS']==100 and x['elapsedMS']==5001 and x['snapshotAvailable']
assert x['lastCompleted']==[{'route':'context','sequence':2,'status':200},{'route':'preview','sequence':3,'status':200},{'route':'preview','sequence':6,'status':None}]
assert secret not in json.dumps(x) and '/api/' not in json.dumps(x)
x=f.preview_read_observation(None,1,'target',secret,100,5001)
assert not x['snapshotAvailable'] and x['action']=='unknown' and secret not in json.dumps(x)
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('Graph witness requires exact rendered dependency direction', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
correct='Dependency order\n>   ○ parity-dependency · stopped\n  ○ operator-parity · stopped'
assert f.graph_dependency_rendered(correct,'parity-dependency','operator-parity')
framed='│▌ 1 Stack        │>   ○ parity-dependency · stopped                         │\n│                 │  ○ operator-parity · stopped                            │'
assert f.graph_dependency_rendered(framed,'parity-dependency','operator-parity')
for wrong in ['Dependency order', correct.replace('parity-dependency','parity-dependency-extra'), framed.replace('parity-dependency','parity-dependency-extra'), correct.replace('>   ○','> ○'), framed.replace('>   ○','> ○'), '  ○ operator-parity · stopped\n    ○ parity-dependency · stopped', 'parity-dependency -> operator-parity']:
 assert not f.graph_dependency_rendered(wrong,'parity-dependency','operator-parity'),repr(wrong)
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('Operation witnesses accept wrapped narrow-pane rows with exact id action and status', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,re,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
pattern=f.operation_pattern('service_recovery_doctor','succeeded')
operation='mcp-operation-6be1d18c-2a5a-4a4c-b75c-802cb14dcc2c'
same='│ a Actions │ Operation '+operation+' service_recovery_doctor succeeded/completed │'
wrapped='│ a Actions    │  Operation '+operation+' service_recovery_doctor                 │\n│ l Logs       │  succeeded/completed                                                                                  │'
id_wrapped='│ o Overview   │  Operation '+operation+'                │\n│ a Actions    │    service_recovery_doctor succeeded/completed │'
single_border='│  Operation '+operation+'                │\n│    service_recovery_doctor succeeded/completed                                      │'
plain='Operation '+operation+' service_recovery_doctor\n  succeeded/completed'
for view in (same,wrapped,id_wrapped,single_border,plain):
 match=re.search(pattern,view)
 assert match and match.groups()==(operation,'succeeded'),repr(view)
assert re.search(pattern,same.replace('service_recovery_doctor','runtime_reload')) is None
assert re.search(pattern,same.replace('succeeded','cancelled')) is None
assert re.search(f.operation_pattern('runtime_start_all','queued|running'),'│ o Overview │ Operation '+operation+' runtime_start_all\n│ a Actions │ queued/preflight │')
assert 'PIL' not in sys.modules
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('Revision row witness still requires the exact identifier when the label column wraps it', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,re,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
revision='2026-12-17T09-26-31-273Z-07a2aa180a03'
wrapped='│ s Setup      │    2026-12-17T09-26-31-    2s ago · seed config history · valid │\n│ u Updates    │                            273Z-07a2aa180a03                     │'
pattern=f.wrapped_text_pattern(revision)
assert pattern.search(wrapped)
assert not pattern.search(wrapped.replace('273Z-07a2aa180a03','273Z-07a2aa180a04'))
assert not pattern.search(wrapped.replace('2026-12-17T09-26-31-','2026-12-17T09-26-32-'))
assert pattern.search('│ x │ '+revision+' │')
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('incremental terminal reads match full replay at every split, resize and replacement', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p)
f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
c=f.TerminalFrameCache(p.with_name('render-terminal-video.py'))
seq='abc\x1b[31;42mλ●\x1b[2;4Hhello\x1b[K\r\nscroll'*3+'\x1b[2Jreset\x1b[?25l☆\x1b7!'
for i in range(len(seq)+1):
 part=seq[:i]
 actual=c.read(part,(12,3))
 r=c.renderer
 screen=r.blank()
 cursor=r.apply_chunk(screen,0,0,part.encode())
 assert c.cursor==cursor and c.screen==screen
 assert actual=='\n'.join(''.join(cell[0] for cell in row) for row in screen)
assert c.consumed==len(seq)
original=r.apply_chunk
lengths=[]
def counted(*args,**kwargs):
 lengths.append(len(args[3]));return original(*args,**kwargs)
r.apply_chunk=counted
c.read(seq+'z',(12,3))
c.read(seq+'z',(13,3))
c.read('q',(13,3))
assert lengths==[1,len((seq+'z').encode()),1], lengths
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('lifecycle confirmation waits for the complete current action across split frames', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = String.raw`import importlib.util,pathlib,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('ordinary_forms',p)
f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
for action in ('service_start','service_stop','service_restart','service_reload'):
 phrase='confirm '+action.replace('_','-')+' '+'ab12'*8
 for sep in (' ', '   │\n│   '):
  frame='Confirmation phrase:'+sep+phrase
  for end in range(len(frame)):
   assert not f.lifecycle_phrase(frame[:end],action),end
  assert f.lifecycle_phrase(frame,action)==phrase
  assert not f.lifecycle_phrase(frame,'other')
  assert not f.lifecycle_phrase(frame+'9',action)
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});

test('paused composed-frame admission retains strict selection and read refusal controls', () => {
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const driver = fileURLToPath(new URL('./local-e2e-logs-pause.test.py', import.meta.url));
  const result = spawnSync(python, ['-B', '-S', driver], {encoding: 'utf8'});
  assert.equal(result.status, 0, result.stderr);
});
