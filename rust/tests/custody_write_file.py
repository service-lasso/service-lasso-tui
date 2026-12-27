"""Owned native write-file admission comparison. No operation record write/clear."""
import hashlib,json,os,subprocess,sys,tempfile
from pathlib import Path
assert __debug__ and len(sys.argv)==4
probe=Path(sys.argv[1]).resolve(strict=True);assert hashlib.sha256(probe.read_bytes()).hexdigest()==sys.argv[2]
go=Path(sys.argv[3]).resolve(strict=True);repo=Path(__file__).resolve().parents[2];root=Path(tempfile.mkdtemp(prefix='tui374-write-file-policy-')).resolve();root.chmod(0o700);passed=False;results=[]
try:
 for mode,special,linked in [('normal',0,False),('hardlink',0,True),('setuid',0o4000,False),('setgid',0o2000,False),('sticky',0o1000,False)]:
  directory=root/mode;directory.mkdir(mode=0o700);(directory/'.owned-custody-fixture').write_bytes(b'generated-tui374-native-owner-v1')
  record=directory/'operation-reconciliation.json';data=json.dumps(dict(version=2,operationId='old-root',connectionName='local',reconciliationContext='slrc1_'+'a'*64)).encode();record.write_bytes(data);record.chmod(0o600)
  custody=directory/'operation-reconciliation.json.custody';custody.write_bytes(b'');custody.chmod(0o600|special)
  alias=directory/'alias'
  if linked:os.link(custody,alias)
  before=custody.read_bytes();permissions=custody.stat().st_mode&0o7777
  result=subprocess.run([str(probe),str(directory),'write-check'],env=dict(os.environ,PATH=''),capture_output=True,timeout=15)
  assert result.returncode==0,result.stderr.decode();proof=json.loads(result.stdout);assert proof==dict(writeFileEligible=mode=='normal',publicationQualified=False)
  assert custody.read_bytes()==before and custody.stat().st_mode&0o7777==permissions and record.read_bytes()==data
  if linked:assert alias.read_bytes()==before
  overlay=directory/'overlay.json';overlay.write_text(json.dumps(dict(Replace={str(repo/'internal/app/rust374_native_owner_reference_test.go'):str(repo/'.governance/project/evidence/374/native-owner-reference.go.txt')})))
  result=subprocess.run([str(go),'test','-overlay',str(overlay),'./internal/app','-run','^TestRust374NativeOwnerInterop$','-count=1'],cwd=repo,env=dict(os.environ,PATH='',CGO_ENABLED='0',SL_TUI374_NATIVE_OWNER_DIR=str(directory),SL_TUI374_NATIVE_OWNER_ELIGIBILITY='1'),capture_output=True,timeout=120)
  assert result.returncode==0,result.stderr.decode();native=json.loads((directory/'go-eligibility.json').read_text());assert native['admitted'] is True and record.read_bytes()==data
  results.append(dict(case=mode,rustEligible=proof['writeFileEligible'],goAdmitted=native['admitted'],goCleanupConfirmed=native['cleanupConfirmed'],rustBytesAndModePreserved=True,aliasChangedByGo=linked and alias.read_bytes()!=before))
  if linked:assert alias.read_bytes()!=before
 passed=True;print(json.dumps(dict(nativeWriteFilePolicy=True,cases=results,publicationQualified=False,retainedFixture=str(root))))
finally:
 # Retain actual reference outcomes, including aliased bytes and special-bit cleanup observations.
 if not passed:print('Retained failed owned policy fixture',root,file=sys.stderr)
