"""Actual Rust/unchanged-Go original parent + same-file exclusion in an owned fixture."""
import hashlib,json,os,queue,subprocess,sys,tempfile,threading
from pathlib import Path
assert __debug__ and len(sys.argv) in (4,5)
probe=Path(sys.argv[1]).resolve(strict=True);expected=sys.argv[2];go=Path(sys.argv[3]).resolve(strict=True)
assert hashlib.sha256(probe.read_bytes()).hexdigest()==expected
read_record=len(sys.argv)==5 and sys.argv[4]=='record-read'
assert len(sys.argv)==4 or read_record
repo=Path(__file__).resolve().parents[2]
root=Path(tempfile.mkdtemp(prefix='tui374-native-interop-')).resolve();root.chmod(0o700)
(root/'.owned-custody-fixture').write_bytes(b'generated-tui374-native-owner-v1')
record=root/'operation-reconciliation.json';raw=json.dumps(dict(version=2,operationId='legacy-owned-root',connectionName='local',reconciliationContext='slrc1_'+'a'*64)).encode();record.write_bytes(raw);record.chmod(0o600)
overlay=root/'overlay.json';overlay.write_text(json.dumps(dict(Replace={str(repo/'internal/app/rust374_native_owner_reference_test.go'):str(repo/'.governance/project/evidence/374/native-owner-reference.go.txt')})))
process=None;passed=False
try:
 def reference(busy):
  env=dict(os.environ,PATH='',CGO_ENABLED='0',SL_TUI374_NATIVE_OWNER_DIR=str(root),SL_TUI374_NATIVE_OWNER_BUSY='1' if busy else '0')
  result=subprocess.run([str(go),'test','-overlay',str(overlay),'./internal/app','-run','^TestRust374NativeOwnerInterop$','-count=1'],cwd=repo,env=env,stdout=subprocess.PIPE,stderr=subprocess.PIPE,timeout=120)
  assert result.returncode==0,result.stderr.decode();assert record.read_bytes()==raw
 reference(False)
 custody=root/'operation-reconciliation.json.custody';before=custody.read_bytes();assert len(before)==131072
 process=subprocess.Popen([str(probe),str(root)]+(['record-read'] if read_record else []),env=dict(os.environ,PATH=''),stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.PIPE)
 ready=queue.Queue();threading.Thread(target=lambda:ready.put(process.stdout.readline(4096)),daemon=True).start();state=json.loads(ready.get(timeout=15));assert state==(dict(recordPresent=True,publicationQualified=False) if read_record else dict(nativeOwner=True,generation=1,preimageMatches=True))
 reference(True);assert custody.read_bytes()==before
 process.stdin.write(b'x');process.stdin.close();assert process.wait(timeout=15)==0;assert json.loads(process.stdout.readline())==dict(released=True)
 reference(False);assert record.read_bytes()==raw
 passed=True;print(json.dumps(dict(nativeKernelExclusion=True,unchangedGoBlockedWhileRustOwns=True,positiveLastRelease=True,actualGoNativeFactsMatched=True,legacyV2BytesUnchanged=True,nativeRecordRead=read_record,recordPublicationQualified=False,windowsQualified=False)))
finally:
 if process is not None and process.poll() is None:
  process.kill();process.wait(timeout=10)
 if passed:
  import shutil
  shutil.rmtree(root)
 else:print('Retained owned native fixture',root,file=sys.stderr)
