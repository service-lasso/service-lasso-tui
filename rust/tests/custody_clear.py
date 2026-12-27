"""Explicit exact-byte native clear; no semantic or UI cleanup authority."""
import base64,hashlib,json,os,queue,shutil,struct,subprocess,sys,tempfile,threading
from pathlib import Path
assert __debug__ and len(sys.argv)==4
probe=Path(sys.argv[1]).resolve(strict=True);expected=sys.argv[2];go=Path(sys.argv[3]).resolve(strict=True)
assert hashlib.sha256(probe.read_bytes()).hexdigest()==expected
repo=Path(__file__).resolve().parents[2];results=[]
v3=json.loads((repo/'.governance/project/evidence/374/retained-cases.json').read_text())[0]['raw'].encode()
for mode in ['legacy','v3','replaced','aliased','special','custody-aliased']:
 root=Path(tempfile.mkdtemp(prefix='tui374-native-clear-'+mode+'-')).resolve();root.chmod(0o700);(root/'.owned-custody-fixture').write_bytes(b'generated-tui374-native-owner-v1')
 record=root/'operation-reconciliation.json';raw=v3 if mode=='v3' else json.dumps(dict(version=2,operationId='legacy-owned-root',connectionName='local',reconciliationContext='slrc1_'+'a'*64)).encode();record.write_bytes(raw);record.chmod(0o600)
 overlay=root/'overlay.json';overlay.write_text(json.dumps(dict(Replace={str(repo/'internal/app/rust374_native_owner_reference_test.go'):str(repo/'.governance/project/evidence/374/native-owner-reference.go.txt')})))
 def reference(busy,published=False):
  env=dict(os.environ,PATH='',CGO_ENABLED='0',SL_TUI374_NATIVE_OWNER_DIR=str(root),SL_TUI374_NATIVE_OWNER_BUSY='1' if busy else '0',SL_TUI374_NATIVE_OWNER_PUBLISHED='1' if published else '0')
  run=subprocess.run([str(go),'test','-overlay',str(overlay),'./internal/app','-run','^TestRust374NativeOwnerInterop$','-count=1'],cwd=repo,env=env,capture_output=True,timeout=120);assert run.returncode==0,run.stderr.decode()
 process=None;passed=False
 try:
  reference(False,mode=='v3')
  process=subprocess.Popen([str(probe),str(root),'clear'],env=dict(os.environ,PATH=''),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  ready=queue.Queue();threading.Thread(target=lambda:ready.put(process.stdout.readline(4096)),daemon=True).start();assert json.loads(ready.get(timeout=15))==dict(prepared=True,recordApplied=False);reference(True)
  before=(root/'operation-reconciliation.json.custody').read_bytes()
  if mode=='replaced':record.rename(root/'retained-original');record.write_bytes(b'foreign-sentinel');record.chmod(0o600)
  if mode=='aliased':os.link(record,root/'alias')
  if mode=='special':record.chmod(0o4600)
  if mode=='custody-aliased':os.link(root/'operation-reconciliation.json.custody',root/'custody-alias')
  process.stdin.write(b'x');process.stdin.close();code=process.wait(timeout=15)
  if mode in ['legacy','v3']:
   assert code==0,process.stderr.read().decode();assert json.loads(process.stdout.readline())==dict(released=True)
   assert not record.exists() and not (root/'operation-reconciliation.json.publication').exists() and not (root/'operation-reconciliation.json.publication-recovery.json').exists() and not list(root.glob('.operation-reconciliation-*'))
   data=(root/'operation-reconciliation.json.custody').read_bytes();slots=[]
   for offset in [0,65536]:
    slot=data[offset:offset+65536];length=struct.unpack('<I',slot[8:12])[0];slots.append(json.loads(slot[48:48+length]))
   selected=max(slots,key=lambda v:v['generation']);assert selected['phase']=='ready_to_release' and selected['effect']=='clear_applied' and selected['replacement'] is None and base64.b64decode(selected['original'])==raw
   reference(False);assert not record.exists();results.append(dict(case=mode,clearedExactlyOnce=True,previousGoReaderAcceptsAbsence=True,positiveFinalRelease=True,noPrivateOrphans=True,originalPreimagePreserved=True))
  else:
   assert code!=0;assert (root/'operation-reconciliation.json.custody').read_bytes()==before;assert record.read_bytes()==(b'foreign-sentinel' if mode=='replaced' else raw);assert (root/'operation-reconciliation.json.publication').exists();reference(True);results.append(dict(case=mode,clearRefused=True,unexpectedBytesPreserved=True,goRefusesUnsettled=True))
  passed=True
 finally:
  if process is not None and process.poll() is None:process.kill();process.wait(timeout=10)
  if passed:shutil.rmtree(root)
  else:print('Retained owned clear fixture',root,file=sys.stderr)
print(json.dumps(dict(nativeExactByteClear=True,cases=results,semanticPostconditionsQualified=False,uiAdoption=False,windowsQualified=False)))
