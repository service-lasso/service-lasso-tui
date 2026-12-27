"""Native V2 restore through the actual default connection identity; no replay."""
import json,os,shutil,tempfile,threading
from pathlib import Path
import service_mutations as fixture
from service_mutations import Session,Handler,ThreadingHTTPServer
assert __debug__
repo=Path(__file__).resolve().parents[2]
case=json.loads((repo/'.governance/project/evidence/374/legacy-context-cases.json').read_text())[0]
assert case['context']==fixture.context()['context']
for size in [(80,24),(120,36)]:
 for scenario in ['current','named-profile','interactive','wrong-name','wrong-context','changed-original']:
  root=Path(tempfile.mkdtemp(prefix='lasso-owned-legacy-ui-'));directory=root/'service-lasso-tui';directory.mkdir(mode=0o700);record=directory/'operation-reconciliation.json'
  raw=json.dumps(dict(version=2,operationId='mutation-op',connectionName='another-profile' if scenario=='wrong-name' else ('named-fixture' if scenario=='named-profile' else ('interactive' if scenario=='interactive' else 'default')),reconciliationContext='slrc1_'+'a'*64 if scenario=='wrong-context' else case['digest']),indent=3).encode()+b'\n';record.write_bytes(raw);record.chmod(0o600)
  foreign=raw.replace(b'mutation-op',b'foreign-root')
  class Legacy(Handler):
   def reply(self,status,value):
    if scenario=='changed-original' and self.path.endswith('/operations/mutation-op') and status==200:
     record.write_bytes(foreign);record.chmod(0o600)
    super().reply(status,value)
  server=ThreadingHTTPServer(('127.0.0.1',0),Legacy);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=True
  thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
  try:
   extra_args=[]
   if scenario=='named-profile':
    profiles=root/'connections.json';profiles.write_text(json.dumps(dict(defaultProfile='named-fixture',profiles={'named-fixture':dict(url=f'http://127.0.0.1:{server.server_port}',tokenEnv='SERVICE_LASSO_API_TOKEN')})));profiles.chmod(0o600);extra_args=['--connections',str(profiles),'--profile','named-fixture']
   if scenario=='interactive':extra_args=['--connect']
   session=Session(server,size,config_root=root,extra_args=extra_args)
   if scenario=='interactive':session.text('Connect to Service Lasso');session.send(b'\t');session.send(b'\x1b[200~'+fixture.TOKEN.encode()+b'\x1b[201~\r')
   session.text('mutator');session.send(b'\x1bOR');session.text('Saved operation retained');session.send(b'\x1b[15~')
   if scenario in ['current','named-profile','interactive']:
    session.text('Saved root mutation-op');value=json.loads(record.read_bytes());assert value['version']==3 and value['operationId']=='mutation-op' and value['actionId']=='service_configure'
    assert not server.posts and record.exists(),'migration inferred cleanup'
    session.send(b't');session.text('retire local record mutation-op');session.send(b'\x1b[200~retire local record mutation-op\x1b[201~\r');session.wait(lambda:not record.exists());session.text('Local metadata retired');assert not server.posts
   elif scenario=='changed-original':
    session.text('Context changed or plan expired');assert record.read_bytes()==foreign and not server.posts
   else:
    session.text('Incomplete or expired Core snapshot');assert record.read_bytes()==raw and not server.posts
    assert not any(path.endswith('/operations/mutation-op') for path in server.gets),'name/context denial leaked root read'
   session.close();session=None;passed=True
   print(json.dumps(dict(size=size,case=scenario,backendPosts=0,originalPreserved=scenario in ['wrong-name','wrong-context'],changedOriginalPreserved=scenario=='changed-original',migrated=scenario in ['current','named-profile','interactive'],retirementSeparate=True,ptyRestored=True)),flush=True)
  finally:
   if session is not None:session.close()
   server.shutdown();thread.join();server.server_close()
   if passed:shutil.rmtree(root)
   else:print('Retained owned legacy fixture',root,flush=True)
