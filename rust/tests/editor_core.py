"""Actual native scalar editor against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('CONFIG_TEST_ORIGIN');token=os.environ.pop('CONFIG_TEST_ADMIN_TOKEN');service=os.environ.pop('CONFIG_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='demo','only the generated editor fixture is admitted'
base=f'/api/operator/v2/services/{service}'
calls=[];plans=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def forward(self):
  assert self.path.startswith('/api/operator/v2/') and self.headers.get('x-service-lasso-admin-token')==token
  size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
  body=self.rfile.read(size) if size else None
  headers={'x-service-lasso-admin-token':token}
  if body is not None:headers['Content-Type']='application/json'
  connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10)
  try:
   connection.request(self.command,self.path,body,headers);response=connection.getresponse();raw=response.read(262145);assert len(raw)<=262144
   calls.append((self.command,self.path,response.status))
   if self.command=='POST' and self.path.endswith('/config-preview') and response.status==200:
    assert json.loads(body)['operations']==[dict(op='set',selector='monitoring.enabled',value=True)]
    plans.append(json.loads(raw)['data'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
def monitoring():
 connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10);connection.request('GET',base+'/config-form',headers={'x-service-lasso-admin-token':token});response=connection.getresponse();assert response.status==200;form=json.loads(response.read())['data'];connection.close();return next(f['value'] for f in form['fields'] if f['selector']=='monitoring.enabled')
columns=int(os.environ.pop('CONFIG_TEST_COLUMNS','80'));rows=int(os.environ.pop('CONFIG_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 import fcntl,termios,subprocess,select
 from pathlib import Path
 from unittest.mock import patch
 mode=os.environ.pop('CONFIG_EDITOR_MODE');executable=os.environ.pop('CONFIG_EDITOR');receipt=Path(os.environ.pop('CONFIG_EDITOR_RECEIPT'));target=Path(os.environ.pop('CONFIG_EDITOR_TARGET'))
 assert mode in ['success','nonzero','oversized','invalid','symlink','interrupt','badexe']
 os.environ['EDITOR']='"'+executable+'" '+mode+' "'+str(receipt)+'" "'+str(target)+'" \'literal $TOKEN\''
 os.environ['AWS_SECRET_ACCESS_KEY']='PRIVATE-EDITOR-CANARY'
 before=monitoring();original=subprocess.Popen
 def controlling(*args,**kwargs):
  kwargs['start_new_session']=True;kwargs['preexec_fn']=lambda:fcntl.ioctl(0,termios.TIOCSCTTY,0)
  return original(*args,**kwargs)
 with patch('service_mutations.subprocess.Popen',controlling):session=Session(relay,(columns,rows),token=token)
 session.text(service);session.text('Current');session.send(b'\x1b[19~');session.text('Configuration fields');session.send(b'e');session.text('Public scalar configuration');session.send(b'E')
 pidfd=None
 if mode=='interrupt':
  session.wait(lambda:b'EDITOR_READY_FOR_INTERRUPT' in session.data);assert termios.tcgetattr(session.slave)==session.before
  value=json.loads(receipt.read_text());pidfd=os.pidfd_open(value['pid']);assert int(next(line.split()[1] for line in Path(f'/proc/{session.proc.pid}/status').read_text().splitlines() if line.startswith('SigIgn:')),16)&2;session.send(b'\x03')
 if mode=='success':
  session.text('1 staged');assert not plans and not any(m=='POST' for m,_,_ in calls);assert monitoring()==before
  session.send(b'p');session.wait(lambda:len(plans)==1);session.text('Set monitoring.enabled = true');phrase=plans[0]['confirmation']['phraseKey'];session.text(phrase)
  session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('scalar configuration postcondition verified');assert monitoring() is True
 else:
  session.text({'badexe':'Cannot start EDITOR','invalid':'does not match the original public scalar form','symlink':'bounded regular file','oversized':'bounded regular file'}.get(mode,'Editor did not save successfully'))
  session.text('0 staged');session.send(b'p');session.text('Stage valid changes');assert not plans and not any(m=='POST' for m,_,_ in calls);assert monitoring()==before
 if mode!='badexe':
  value=json.loads(receipt.read_text());assert not Path(value['directory']).exists(),'private editor projection not removed'
 if pidfd is not None:
  poll=select.poll();poll.register(pidfd,select.POLLIN);assert poll.poll(1000),'direct editor process did not exit';os.close(pidfd)
 assert not any(p.name.startswith('service-lasso-config-') for p in Path(os.environ['TMPDIR']).iterdir())
 assert session.proc.poll() is None and bytes('PRIVATE-EDITOR-CANARY','ascii') not in session.data
 assert not int(next(line.split()[1] for line in Path(f'/proc/{session.proc.pid}/status').read_text().splitlines() if line.startswith('SigIgn:')),16)&2,'parent Ctrl+C disposition not restored'
 assert session.data.count(b'\x1b[?1049h')>=2 and session.data.count(b'\x1b[?1049l')>=1
 session.close();session=None
 print(json.dumps(dict(mode=mode,nativeKeyboard=True,terminalRestored=True,projectionRemoved=True,privateEnvironmentExcluded=mode!='badexe',executePosts=sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls),columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  tail='\n'.join(rendered_screen(session.data,*session.size))
  print(json.dumps(dict(calls=calls,screenTail=tail)),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:
   if mode=='interrupt' and session.proc.poll() is None:session.send(b'\x03');session.pump(.4)
   session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
