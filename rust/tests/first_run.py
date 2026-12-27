"""Native first-run XDG initialization; no-follow denials and demo no-write."""
import json,shutil,subprocess,tempfile,threading
from pathlib import Path
from service_mutations import BINARY,Session,Handler,ThreadingHTTPServer,phrase
from pty_screen import rendered_screen
for size in [(80,24),(120,36)]:
 for scenario in ['nested','symlink','regular','demo']:
  outer=Path(tempfile.mkdtemp(prefix='lasso-owned-first-run-'));foreign=outer/'foreign';foreign.mkdir(mode=0o700);(foreign/'sentinel').write_bytes(b'unchanged')
  if scenario=='symlink':(outer/'base').symlink_to(foreign,target_is_directory=True)
  if scenario=='regular':(outer/'base').write_bytes(b'regular-sentinel')
  root=outer/'base/config';record=root/'service-lasso-tui/operation-reconciliation.json'
  server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action='service_configure';server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=False
  thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=None;passed=False
  try:
   session=Session(server,size,config_root=root,demo=scenario=='demo')
   if scenario=='demo':
    session.text('local-dev');assert not root.exists() and not server.gets and not server.posts
    for flag in ['--help','--version']:
     result=subprocess.run([BINARY,flag],env={'PATH':'','XDG_CONFIG_HOME':str(root)},capture_output=True,timeout=5);assert result.returncode==0 and not root.exists()
   else:
    session.text('mutator');session.send(b'\x1b[19~');session.send(b'c')
    if scenario=='nested':
     session.text(phrase(server.action));session.send(b'\x1b[200~'+phrase(server.action).encode()+b'\x1b[201~\r');session.text('succeeded');assert len(server.posts)==2
     for part in [outer/'base',root,root/'service-lasso-tui']:assert part.stat().st_mode & 0o7777==0o700
     assert not record.exists() and (root/'service-lasso-tui/operation-reconciliation.json.custody').stat().st_size==131072
    else:
     session.text('Local custody unconfirmed');assert not server.posts
     assert (foreign/'sentinel').read_bytes()==b'unchanged' and not (foreign/'config').exists()
     if scenario=='regular':assert (outer/'base').read_bytes()==b'regular-sentinel'
   session.close();session=None;passed=True
   print(json.dumps(dict(size=size,case=scenario,privateDirectories=scenario=='nested',noFollowRefused=scenario in ['symlink','regular'],backendPosts=len(server.posts),demoWrites=False,ptyRestored=True)),flush=True)
  except BaseException:
   if session is not None:print(json.dumps(dict(observedScreen=rendered_screen(session.data,*size))),flush=True)
   raise
  finally:
   if session is not None:session.close()
   server.shutdown();thread.join();server.server_close()
   if passed:shutil.rmtree(outer)
   else:print('Retained owned first-run fixture',outer,flush=True)
