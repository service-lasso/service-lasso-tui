"""Actual native UI metadata publication/restart/retirement, on owned Linux PTYs."""
import json,os,shutil,tempfile,threading,time
from pathlib import Path
import service_mutations as fixture
from service_mutations import Session,Handler,ThreadingHTTPServer,phrase
assert os.name=='posix' and __debug__
original_operation=fixture.operation
mode='running'
def operation(action,status):
 result=original_operation(action,status)
 if status=='succeeded' and mode!='succeeded':
  result.update(status=mode,phase='executing' if mode=='running' else mode,outcome=None if mode=='running' else mode)
 return result
fixture.operation=operation
for size in [(80,24),(120,36)]:
 for final in ['succeeded','unknown_after_crash']:
  root=Path(tempfile.mkdtemp(prefix='lasso-owned-durable-ui-'));record=root/'service-lasso-tui/operation-reconciliation.json'
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
  thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
  try:
   mode='running';session=Session(server,size,config_root=root)
   session.text('mutator');session.send(b'\x1b[19~');session.text('Configure');session.send(b'c');session.text(phrase(server.action));session.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r')
   session.wait(lambda:record.exists() and server.polled);raw=record.read_bytes();value=json.loads(raw);assert value['version']==3 and value['operationId']=='mutation-op';assert fixture.TOKEN.encode() not in raw and 'planId' not in value
   session.close();session=None
   assert record.read_bytes()==raw and len(server.posts)==2
   mode=final;session=Session(server,size,config_root=root);session.text('mutator');session.send(b'\x1bOR');session.text('Saved operation retained');session.send(b'\x1b[15~');session.text('Saved root mutation-op');session.text(final);assert record.read_bytes()==raw and len(server.posts)==2
   if final=='succeeded':
    session.send(b't');session.text('retire local record mutation-op');session.send(b'\x1b[200~retire local record mutation-op\x1b[201~\r');session.wait(lambda:not record.exists());session.text('Local metadata retired');assert len(server.posts)==2
   else:
    reads=len(server.gets);session.send(b't\r');session.pump(.3);assert record.read_bytes()==raw and len(server.posts)==2 and len(server.gets)==reads
   session.close();session=None;passed=True
   print(json.dumps(dict(size=size,outcome=final,restarted=True,metadataOnly=True,backendPosts=2,recordRetired=final=='succeeded',ptyRestored=True)),flush=True)
  finally:
   if session is not None:session.close()
   server.shutdown();thread.join();server.server_close()
   if passed:shutil.rmtree(root)
   else:print('Retained owned fixture',root,flush=True)
# A different writer appears after admission and before the accepted response.
# Preserve both facts: the known backend root stays visible, foreign bytes stay exact.
mode='succeeded'
foreign=json.loads((Path(__file__).resolve().parents[2]/'.governance/project/evidence/374/retained-cases.json').read_text())[0]['raw'].encode()
for size in [(80,24),(120,36)]:
 root=Path(tempfile.mkdtemp(prefix='lasso-owned-durable-conflict-'));record=root/'service-lasso-tui/operation-reconciliation.json'
 class Conflict(Handler):
  def reply(self,status,value):
   if self.command=='POST' and self.path.endswith('/execute') and status==200:
    record.write_bytes(foreign);record.chmod(0o600)
   super().reply(status,value)
 server=ThreadingHTTPServer(('127.0.0.1',0),Conflict);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
 thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
 try:
  session=Session(server,size,config_root=root);session.text('mutator');session.send(b'\x1b[19~');session.send(b'c');session.text(phrase(server.action));session.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Local custody unconfirmed');assert record.read_bytes()==foreign and len(server.posts)==2
  session.send(b'\x1b');session.send(b'\x1b[19~');session.send(b'c');session.pump(.3);assert record.read_bytes()==foreign and len(server.posts)==2
  session.close();session=None;passed=True
  print(json.dumps(dict(size=size,acceptedRootVisible=True,foreignRecordPreserved=True,newMutationBlocked=True,backendPosts=2,ptyRestored=True)),flush=True)
 finally:
  if session is not None:session.close()
  server.shutdown();thread.join();server.server_close()
  if passed:shutil.rmtree(root)
  else:print('Retained owned conflict fixture',root,flush=True)
# Both original native exclusions stay live while execute is awaiting its reply.
mode='succeeded'
for size in [(80,24),(120,36)]:
 root=Path(tempfile.mkdtemp(prefix='lasso-owned-durable-concurrent-'));record=root/'service-lasso-tui/operation-reconciliation.json';entered=threading.Event();release=threading.Event()
 class Delayed(Handler):
  def reply(self,status,value):
   if self.command=='POST' and self.path.endswith('/execute') and status==200:
    entered.set();assert release.wait(8)
   super().reply(status,value)
 server=ThreadingHTTPServer(('127.0.0.1',0),Delayed);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
 thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();first=None;second=None;passed=False
 try:
  first=Session(server,size,config_root=root);first.text('mutator');first.send(b'\x1b[19~');first.send(b'c');first.text(phrase(server.action));first.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r');assert entered.wait(2)
  second=Session(server,size,config_root=root);second.text('mutator');second.send(b'\x1b[19~');second.send(b'c');second.text('Local custody unconfirmed');assert len(server.posts)==2 and not record.exists()
  second.close();second=None;release.set();first.text('succeeded');assert len(server.posts)==2 and not record.exists();first.close();first=None;passed=True
  print(json.dumps(dict(size=size,exclusionsAcrossExecute=True,secondClientRefused=True,backendPosts=2,guardedRetirement=True,ptyRestored=True)),flush=True)
 finally:
  release.set()
  if second is not None:second.close()
  if first is not None:first.close()
  server.shutdown();thread.join();server.server_close()
  if passed:shutil.rmtree(root)
  else:print('Retained owned concurrency fixture',root,flush=True)
