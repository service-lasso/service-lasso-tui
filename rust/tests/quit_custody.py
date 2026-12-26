"""Quit distinguishes inactive local custody from active session ownership."""
import json,shutil,tempfile,threading
from pathlib import Path
import service_mutations as fixture
from service_mutations import Session,Handler,ThreadingHTTPServer,context,phrase
original_operation=fixture.operation
active=False
def operation(action,status):
 result=original_operation(action,status)
 if active and status=='succeeded':result.update(status='running',phase='executing',outcome=None)
 return result
fixture.operation=operation
for size in [(80,24),(120,36)]:
 for scenario in ['unavailable','pending','foreign','active']:
  root=Path(tempfile.mkdtemp(prefix='lasso-owned-quit-custody-'));directory=root/'service-lasso-tui';record=directory/'operation-reconciliation.json';raw=None
  active=scenario=='active'
  if scenario=='pending':
   directory.mkdir(mode=0o700);raw=json.dumps(dict(version=3,operationId='mutation-op',serviceId='mutator',actionId='service_configure',context=context()['context'])).encode();record.write_bytes(raw);record.chmod(0o600)
  if scenario=='foreign':directory.write_bytes(b'foreign-directory-sentinel')
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
  thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
  try:
   session=Session(server,size,config_root=root,storage_unavailable=scenario=='unavailable');session.text('mutator')
   if active:
    session.send(b'\x1b[19~');session.send(b'c');session.text(phrase(server.action));session.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r');session.wait(lambda:record.exists() and server.polled);session.text('Phase  executing');raw=record.read_bytes();session.send(b'\x1b');session.send(b'q');session.text('Operations');assert session.proc.poll() is None and record.read_bytes()==raw and len(server.posts)==2
    session.close();session=None
   else:
    session.send(b'\x1b[19~');session.send(b'c');session.pump(.2);assert not server.posts # Storage still refuses mutations.
    session.send(b'\x1b');session.close(b'q');session=None
   if scenario=='pending':assert record.read_bytes()==raw
   if scenario=='foreign':assert directory.read_bytes()==b'foreign-directory-sentinel'
   if scenario=='unavailable':assert list(root.iterdir())==[]
   passed=True;print(json.dumps(dict(size=size,case=scenario,qExits=not active,activeTrackingRetained=active,privateStatePreserved=True,backendPosts=len(server.posts),ptyRestored=True)),flush=True)
  finally:
   if session is not None:session.close()
   server.shutdown();thread.join();server.server_close()
   if passed:shutil.rmtree(root)
   else:print('Retained owned quit fixture',root,flush=True)
