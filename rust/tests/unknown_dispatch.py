"""A lost execute acknowledgement retains live exclusions without guessing a root."""
import json,shutil,socket,tempfile,threading
from pathlib import Path
from service_mutations import Session,Handler,ThreadingHTTPServer,phrase
for size in [(80,24),(120,36)]:
 root=Path(tempfile.mkdtemp(prefix='lasso-owned-unknown-dispatch-'));directory=root/'service-lasso-tui'
 class Lost(Handler):
  def reply(self,status,value):
   if self.command=='POST' and self.path.endswith('/execute') and status==200:
    self.close_connection=True;self.connection.shutdown(socket.SHUT_RDWR);self.connection.close();return
   super().reply(status,value)
 server=ThreadingHTTPServer(('127.0.0.1',0),Lost);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
 thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();first=None;second=None;passed=False
 try:
  first=Session(server,size,config_root=root);first.text('mutator');first.send(b'\x1b[19~');first.send(b'c');first.text(phrase(server.action));first.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r');first.text('Unresolved dispatch')
  assert len(server.posts)==2 and not any('/operations/' in p for p in server.gets)
  assert sorted(p.name for p in directory.iterdir())==['operation-reconciliation.json.custody'];assert (directory/'operation-reconciliation.json.custody').read_bytes()==b''
  second=Session(server,size,config_root=root);second.text('mutator');second.send(b'\x1b[19~');second.send(b'c');second.text('Local custody unconfirmed');assert len(server.posts)==2
  second.close();second=None;first.close();first=None;passed=True
  print(json.dumps(dict(size=size,executeAckLost=True,rootInvented=False,privateRequestPersisted=False,journalUnchanged=True,liveExclusionsRetained=True,backendPosts=2,ptyRestored=True)),flush=True)
 finally:
  if second is not None:second.close()
  if first is not None:first.close()
  server.shutdown();thread.join();server.server_close()
  if passed:shutil.rmtree(root)
  else:print('Retained owned unknown-dispatch fixture',root,flush=True)
