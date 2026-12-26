"""A retained resolved live root can be reviewed without restarting the UI."""
import json,shutil,tempfile,threading
from pathlib import Path
import service_mutations as fixture
from service_mutations import Session,Handler,ThreadingHTTPServer,phrase
from pty_screen import rendered_screen
original_operation=fixture.operation
outcome='failed';phase='failed'
def operation(action,status):
 result=original_operation(action,status)
 if status=='succeeded':result.update(status=outcome,phase=phase,outcome=outcome)
 return result
fixture.operation=operation
for size in [(80,24),(120,36)]:
 for outcome,phase in [('failed','failed'),('unknown_after_crash','unknown_after_crash'),('failed','interrupted')]:
  root=Path(tempfile.mkdtemp(prefix='lasso-owned-live-retirement-'));record=root/'service-lasso-tui/operation-reconciliation.json'
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
  thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
  try:
   session=Session(server,size,config_root=root);session.text('mutator');session.send(b'\x1b[19~');session.send(b'c');session.text(phrase(server.action));session.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r')
   session.wait(lambda:record.exists() and server.polled);session.text('Phase  '+phase);session.text('Saved operation retained');raw=record.read_bytes();assert len(server.posts)==2
   session.send(b'\x1b[15~')
   if phase=='failed':
    session.text('Saved root mutation-op');session.text('failed');session.send(b't');session.text('retire local record mutation-op');assert record.read_bytes()==raw
    session.send(b'\x1b[200~retire local record mutation-op\x1b[201~\r');session.wait(lambda:not record.exists());session.text('Local metadata retired');assert len(server.posts)==2
    session.send(b'\r');session.pump(.2);assert len(server.posts)==2 # No old private continuation.
    session.send(b'\x1b');session.send(b'\x1b[19~');session.send(b'c');session.text(phrase(server.action));assert len(server.posts)==3 and server.posts[-1][0].endswith('/preview')
   else:
    session.pump(.4);session.send(b't\r');session.pump(.2);assert record.read_bytes()==raw and len(server.posts)==2
    assert 'Saved root mutation-op' not in '\n'.join(rendered_screen(session.data,*size))
   session.close();session=None;passed=True
   print(json.dumps(dict(size=size,outcome=outcome,phase=phase,noRestart=True,backendPostsDuringRetirement=2,newExplicitPreview=phase=='failed',recordRetired=phase=='failed',ptyRestored=True)),flush=True)
  except BaseException:
   if session is not None:print(json.dumps(dict(screen=rendered_screen(session.data,*size))),flush=True)
   raise
  finally:
   if session is not None:session.close()
   server.shutdown();thread.join();server.server_close()
   if passed:shutil.rmtree(root)
   else:print('Retained owned live-retirement fixture',root,flush=True)
