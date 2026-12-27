"""Native private preparation/no-apply settlement; generated fixtures only."""
import hashlib,json,os,queue,shutil,struct,subprocess,sys,tempfile,threading
from pathlib import Path
assert __debug__ and len(sys.argv)==4
probe=Path(sys.argv[1]).resolve(strict=True);expected=sys.argv[2];go=Path(sys.argv[3]).resolve(strict=True)
assert hashlib.sha256(probe.read_bytes()).hexdigest()==expected
repo=Path(__file__).resolve().parents[2]
results=[]
for mode in ['present','absent','kill','drop','target-replaced','target-aliased','target-special','absent-appeared','marker-replaced','custody-aliased','custody-special','write-refused','partial-write']:
 root=Path(tempfile.mkdtemp(prefix='tui374-native-prepare-'+mode+'-')).resolve();root.chmod(0o700)
 (root/'.owned-custody-fixture').write_bytes(b'generated-tui374-native-owner-v1')
 record=root/'operation-reconciliation.json';raw=json.dumps(dict(version=2,operationId='legacy-owned-root',connectionName='local',reconciliationContext='slrc1_'+'a'*64)).encode()
 initially_absent=mode in ['absent','absent-appeared']
 if not initially_absent:record.write_bytes(raw);record.chmod(0o600)
 overlay=root/'overlay.json';overlay.write_text(json.dumps(dict(Replace={str(repo/'internal/app/rust374_native_owner_reference_test.go'):str(repo/'.governance/project/evidence/374/native-owner-reference.go.txt')})))
 def reference(busy):
  env=dict(os.environ,PATH='',CGO_ENABLED='0',SL_TUI374_NATIVE_OWNER_DIR=str(root),SL_TUI374_NATIVE_OWNER_BUSY='1' if busy else '0')
  run=subprocess.run([str(go),'test','-overlay',str(overlay),'./internal/app','-run','^TestRust374NativeOwnerInterop$','-count=1'],cwd=repo,env=env,capture_output=True,timeout=120)
  assert run.returncode==0,run.stderr.decode()
 def selected():
  data=(root/'operation-reconciliation.json.custody').read_bytes();assert len(data)==131072
  values=[]
  for offset in [0,65536]:
   slot=data[offset:offset+65536]
   if slot==bytes(65536):continue
   assert slot[:8]==b'SLARC001' and slot[12:16]==bytes(4)
   length=struct.unpack('<I',slot[8:12])[0];body=slot[48:48+length]
   assert hashlib.sha256(body).digest()==slot[16:48] and slot[48+length:]==bytes(65536-48-length)
   values.append(json.loads(body))
  return max(values,key=lambda v:v['generation'])
 process=None;passed=False
 try:
  reference(False)
  if mode in ['write-refused','partial-write']:
   import resource,signal
   def limit_write():
    signal.signal(signal.SIGXFSZ,signal.SIG_IGN);limit=65535 if mode=='write-refused' else 66560;resource.setrlimit(resource.RLIMIT_FSIZE,(limit,limit))
   before=(root/'operation-reconciliation.json.custody').read_bytes()
   run=subprocess.run([str(probe),str(root),'prepare'],env=dict(os.environ,PATH=''),input=b'x',capture_output=True,timeout=15,preexec_fn=limit_write)
   assert run.returncode!=0 and not run.stdout
   assert record.read_bytes()==raw
   after=(root/'operation-reconciliation.json.custody').read_bytes()
   if mode=='write-refused':assert after==before
   else:assert after!=before and after[:65536]==before[:65536] and after[66560:]==before[66560:]
   assert (root/'operation-reconciliation.json.publication').exists();reference(True)
   results.append(dict(case=mode,prepared=False,actualKernelWriteRefused=True,partialPrefix=1024 if mode=='partial-write' else 0,noProductRecordWrite=True,interruptedEvidencePreserved=True))
   passed=True;continue
  process=subprocess.Popen([str(probe),str(root),'prepare'],env=dict(os.environ,PATH=''),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
  ready=queue.Queue();threading.Thread(target=lambda:ready.put(process.stdout.readline(4096)),daemon=True).start()
  assert json.loads(ready.get(timeout=15))==dict(prepared=True,recordApplied=False)
  prepared=(root/'operation-reconciliation.json.custody').read_bytes();state=selected();assert state['phase']=='prepared' and state['effect']=='unchanged' and state['cleanup']=='released'
  assert not record.exists() if initially_absent else record.read_bytes()==raw
  reference(True);assert (root/'operation-reconciliation.json.custody').read_bytes()==prepared
  if mode=='target-replaced':record.rename(root/'retained-original');record.write_bytes(b'foreign-sentinel');record.chmod(0o600)
  if mode=='target-aliased':os.link(record,root/'target-alias')
  if mode=='target-special':record.chmod(0o4600)
  if mode=='absent-appeared':record.write_bytes(b'foreign-sentinel');record.chmod(0o600)
  if mode=='marker-replaced':
   (root/'operation-reconciliation.json.publication').rename(root/'retained-marker');(root/'operation-reconciliation.json.publication').mkdir(mode=0o700);(root/'operation-reconciliation.json.publication'/'foreign').write_bytes(b'foreign-sentinel')
  if mode=='custody-aliased':os.link(root/'operation-reconciliation.json.custody',root/'custody-alias')
  if mode=='custody-special':(root/'operation-reconciliation.json.custody').chmod(0o4600)
  if mode=='kill':process.kill();assert process.wait(timeout=15)!=0
  else:
   process.stdin.write(b'q' if mode=='drop' else b'x');process.stdin.close();code=process.wait(timeout=15)
   assert (code==0)==(mode in ['present','absent']),process.stderr.read().decode()
  if mode in ['present','absent']:
   assert json.loads(process.stdout.readline())==dict(released=True)
   assert selected()['phase']=='ready_to_release' and selected()['effect']=='unchanged'
   assert not (root/'operation-reconciliation.json.publication').exists()
   reference(False)
   assert not record.exists() if initially_absent else record.read_bytes()==raw
  else:
   assert (root/'operation-reconciliation.json.custody').read_bytes()==prepared
   assert (root/'operation-reconciliation.json.publication').exists()
   reference(True)
   assert (root/'operation-reconciliation.json.custody').read_bytes()==prepared
   if mode=='kill':
    # Preserve, relocate and restore the generated marker to isolate the private
    # prepared-phase refusal after actual process death; never reclaim it.
    (root/'operation-reconciliation.json.publication').rename(root/'isolated-publication')
    reference(True);assert not (root/'operation-reconciliation.json.publication').exists()
    (root/'isolated-publication').rename(root/'operation-reconciliation.json.publication')
   if mode in ['target-replaced','absent-appeared']:assert record.read_bytes()==b'foreign-sentinel'
   elif not initially_absent:assert record.read_bytes()==raw
   if mode=='marker-replaced':assert (root/'operation-reconciliation.json.publication'/'foreign').read_bytes()==b'foreign-sentinel'
  results.append(dict(case=mode,prepared=True,noProductRecordWrite=True,goReadAfterRelease=mode in ['present','absent'],interruptedEvidencePreserved=mode not in ['present','absent']))
  passed=True
 finally:
  if process is not None and process.poll() is None:process.kill();process.wait(timeout=10)
  if passed:shutil.rmtree(root)
  else:print('Retained owned preparation fixture',root,file=sys.stderr)
print(json.dumps(dict(nativePreparation=True,cases=results,publicationQualified=False,windowsQualified=False)))
