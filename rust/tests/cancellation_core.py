"""Actual native selected action/setup against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('SELECTED_TEST_ORIGIN');token=os.environ.pop('SELECTED_TEST_ADMIN_TOKEN');service=os.environ.pop('SELECTED_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service in ['demo','setup'],'only generated selected fixtures are admitted'
mode=os.environ.pop('SELECTED_TEST_MODE');name=os.environ.pop('SELECTED_TEST_NAME');assert mode in ['action','setup']
from pathlib import Path
import select,re
workspace=Path(os.environ.pop('CANCEL_TEST_WORKSPACE'));executable=Path(os.environ.pop('CANCEL_TEST_EXECUTABLE'));held=[]
lost=os.environ.pop('CANCEL_TEST_LOST_REPLY','0')=='1'
expected_status='running'
route='action-form' if mode=='action' else 'setup-form'
connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10);connection.request('GET',f'/api/operator/v2/services/{service}/{route}',headers={'x-service-lasso-admin-token':token});response=connection.getresponse();assert response.status==200;form=json.loads(response.read())['data'];connection.close()
rows_source=form['actions' if mode=='action' else 'steps'];selected=next(i for i,r in enumerate(rows_source) if r['actionId' if mode=='action' else 'stepId']==name)
base=f'/api/operator/v2/services/{service}'
calls=[];plans=[];submissions=[]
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
   if self.command=='POST' and self.path.endswith('/preview') and response.status==200:
    assert json.loads(body)['actionId']==('declared_action_run' if mode=='action' else 'setup_step_run')
    plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status==200:
    data=json.loads(raw)['data'];assert data['operation']['cancellationSupported'] is True;submissions.append(dict(operationId=data['operation']['operationId'],keys=sorted(data),operation={k:data.get('operation',{}).get(k) for k in ['status','phase','outcome','cancellationSupported','actionId']},operationKeys=sorted(data.get('operation',{}))))
   if self.command=='POST' and self.path.endswith('/cancel'):
    assert json.loads(body)=={};assert response.status==200;reply=json.loads(raw)['data'];assert reply['status']=='requested';assert reply['operationId']==submissions[0]['operationId']
   outgoing=response.status
   if lost and self.command=='POST' and self.path.endswith('/cancel'):
    outgoing=503;raw=b'{"error":"PRIVATE-CANCEL-REPLY"}'
   self.send_response(outgoing);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
columns=int(os.environ.pop('SELECTED_TEST_COLUMNS','80'));rows=int(os.environ.pop('SELECTED_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text(service);session.text('Current')
 if service=='setup':session.send(b'\x1b[B')
 session.send(b'\x1b[19~');session.text('Declared actions');session.send(b'a' if mode=='action' else b't');session.text('Declared actions' if mode=='action' else 'Setup steps')
 for _ in range(selected):session.send(b'\x1b[B')
 session.send(b'p');session.wait(lambda:len(plans)==1);plan=plans[0]
 assert plan['effects']==(['run_declared_action'] if mode=='action' else ['run_setup']) and plan['targets']==[service]
 phrase=plan['confirmation']['phraseKey'];session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.text(phrase);session.send(b'\r');assert not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text(expected_status)
 session.text('C Review cancellation');session.send(b'C');session.text('Review cancellation');assert not any(m=='POST' and p.endswith('/cancel') for m,p,_ in calls)
 session.send(b'\x1b');session.pump(.2);assert not any(m=='POST' and p.endswith('/cancel') for m,p,_ in calls)
 session.send(b'C');session.text('Review cancellation')
 runroot=workspace/'.service-lasso/native-state/services/run'/service
 def ready():
  directories=[p for p in runroot.iterdir() if re.fullmatch('[a-f0-9]{64}',p.name)] if runroot.exists() else []
  return len(directories)==1 and (directories[0]/'data/held.json').exists()
 session.wait(ready);directory=next(p for p in runroot.iterdir() if re.fullmatch('[a-f0-9]{64}',p.name));pids=json.loads((directory/'data/held.json').read_text());assert len(set(pids))==2
 for pid in pids:
  fd=os.pidfd_open(pid);assert Path(f'/proc/{pid}/exe').resolve()==executable.resolve();assert Path(f'/proc/{pid}/cwd').resolve()==directory.resolve();poll=select.poll();poll.register(fd,select.POLLIN);assert not poll.poll(0);held.append((fd,poll))
 session.send(b'y');session.text('cancelled');session.text('Cancellation outcome unknown' if lost else 'Cancellation requested');root=submissions[0]['operationId'];cancel_index=next(i for i,(m,p,_) in enumerate(calls) if m=='POST' and p.endswith('/cancel'));assert any(m=='GET' and p=='/api/operator/v2/operations/'+root for m,p,_ in calls[cancel_index+1:]);assert b'PRIVATE-CANCEL-REPLY' not in session.data
 assert sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)==1 and sum(m=='POST' and p.endswith('/cancel') for m,p,_ in calls)==1
 for fd,poll in held:assert poll.poll(2000),'owned action descendant still live';os.close(fd)
 held=[];session.send(b'C');session.send(b'y');session.pump(.3);assert sum(m=='POST' and p.endswith('/cancel') for m,p,_ in calls)==1
 session.send(b'\x1b');session.pump(.2);assert sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)==1
 session.close();session=None
 print(json.dumps(dict(kind=mode,status='cancelled',lostReply=lost,executePosts=1,cancelPosts=1,declinedReviewNoPost=True,sameRootRead=True,liveProcessHandlesDrained=2,noRepeatedCancellation=True,nativeKeyboard=True,terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  tail='\n'.join(rendered_screen(session.data,*session.size))
  print(json.dumps(dict(calls=calls,submissions=submissions,screenTail=tail)),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:
  for fd,_ in held:os.close(fd)
  relay.shutdown();thread.join();relay.server_close()
