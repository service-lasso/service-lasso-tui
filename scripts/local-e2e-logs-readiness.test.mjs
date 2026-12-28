import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {fileURLToPath} from 'node:url';
import test from 'node:test';

test('current composed Logs action admits one Enter only after overlapping follow settles', () => {
  const forms = fileURLToPath(new URL('./local-e2e-forms.py', import.meta.url));
  const program = `import importlib.util,pathlib,sys
p=pathlib.Path(sys.argv[1]);sys.path.insert(0,str(p.parent))
spec=importlib.util.spec_from_file_location('forms',p);f=importlib.util.module_from_spec(spec);spec.loader.exec_module(f)
c=f.TerminalFrameCache(p.with_name('render-terminal-video.py'))
identity=' '.join(f.service_screen_markers('operator-logs','Logs'))
ready=identity+'\\r\\nlogs-follow-line\\r\\nEnter focus viewer'
loading=identity+'\\r\\nlogs-follow-line\\r\\nLoading logs'
stream='\\x1b[2J\\x1b[H'+ready
assert f.logs_viewer_ready(c.read(stream,(120,8)),'operator-logs')
# The follow row remains in history while the current read removes admission.
stream+='\\x1b[2J\\x1b[H'+loading
assert 'Enter focus viewer' in stream and 'logs-follow-line' in stream
keys=[]
for _ in range(4):
 if f.logs_viewer_ready(c.read(stream,(120,8)),'operator-logs'):keys.append('enter')
assert keys==[]
for invalid in [ready.replace('operator-logs','other-service'),ready.replace(f.service_section_marker('Logs'),f.service_section_marker('Overview')),loading,ready+' L3 · Logs viewer']:
 assert not f.logs_viewer_ready(invalid,'operator-logs')
stream+='\\x1b[2J\\x1b[H'+ready
if f.logs_viewer_ready(c.read(stream,(120,8)),'operator-logs'):keys.append('enter')
assert keys==['enter']
`;
  const python = process.env.TUI_E2E_TEST_PYTHON ?? (process.platform === 'win32' ? 'python' : 'python3');
  const result = spawnSync(python, ['-S', '-c', program, forms], {encoding:'utf8'});
  assert.equal(result.status, 0, result.stderr);
});
