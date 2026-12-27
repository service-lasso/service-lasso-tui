"""A locally vanished record is not evidence that this UI retired it."""
import json,shutil,tempfile,threading
from pathlib import Path
from service_mutations import Session,Handler,ThreadingHTTPServer,context
from pty_screen import rendered_screen
for size in [(80,24),(120,36)]:
 root=Path(tempfile.mkdtemp(prefix='lasso-owned-retirement-disappearance-'));directory=root/'service-lasso-tui';directory.mkdir(mode=0o700);record=directory/'operation-reconciliation.json'
 raw=json.dumps(dict(version=3,operationId='mutation-op',serviceId='mutator',actionId='service_configure',context=context()['context'])).encode();record.write_bytes(raw);record.chmod(0o600)
 server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=True
 thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
 try:
  session=Session(server,size,config_root=root);session.text('mutator');session.send(b'\x1bOR');session.send(b'\x1b[15~');session.text('Saved root mutation-op');session.send(b't');session.text('retire local record mutation-op')
  journal=(directory/'operation-reconciliation.json.custody').read_bytes();assert journal==b''
  record.unlink() # Controlled external disappearance, after review and before submit.
  session.send(b'\x1b[200~retire local record mutation-op\x1b[201~\r');session.text('Local retirement unconfirmed')
  assert not record.exists() and (directory/'operation-reconciliation.json.custody').read_bytes()==journal
  assert not server.posts and not (directory/'operation-reconciliation.json.publication').exists()
  assert 'Local metadata retired.' not in '\n'.join(rendered_screen(session.data,*size))
  session.close();session=None;passed=True
  print(json.dumps(dict(size=size,externalDisappearance=True,retirementConfirmed=False,backendPosts=0,journalUnchanged=True,ptyRestored=True)),flush=True)
 except BaseException:
  if session is not None:print(json.dumps(dict(observedScreen=rendered_screen(session.data,*size))),flush=True)
  raise
 finally:
  if session is not None:session.close()
  server.shutdown();thread.join();server.server_close()
  if passed:shutil.rmtree(root)
  else:print('Retained owned disappearance fixture',root,flush=True)
