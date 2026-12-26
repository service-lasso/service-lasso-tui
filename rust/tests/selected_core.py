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
expected_status=os.environ.pop('SELECTED_TEST_STATUS','succeeded')
route='action-form' if mode=='action' else 'setup-form'
connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10);connection.request('GET',f'/api/operator/v2/services/{service}/{route}',headers={'x-service-lasso-admin-token':token});response=connection.getresponse();assert response.status==200;form=json.loads(response.read())['data'];connection.close()
rows_source=form['actions' if mode=='action' else 'steps'];selected=next(i for i,r in enumerate(rows_source) if r['actionId' if mode=='action' else 'stepId']==name)
base=f'/api/operator/v2/services/{service}'
calls=[];plans=[];submissions=[]
def operation_text():
 screen=rendered_screen(session.data,*session.size);top=next((line for line in screen if '╭ F3' in line),'')
 if not top:return ''
 left=top.index('╭ F3');right=top.rfind('╮')
 return ''.join(line[left+1:right].strip() for line in screen)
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
    data=json.loads(raw)['data'];submissions.append(dict(keys=sorted(data),operation={k:data.get('operation',{}).get(k) for k in ['status','phase','outcome','cancellationSupported','actionId']},operationKeys=sorted(data.get('operation',{}))))
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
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
 count=lambda:sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 if expected_status=='failed':
  record=session.config_root/'service-lasso-tui/operation-reconciliation.json';session.wait(record.exists);raw=record.read_bytes();saved=json.loads(raw);root=saved['operationId'];assert saved['version']==3 and saved['serviceId']==service
  session.text('Saved operation retained');session.send(b'\x1b[15~');session.text('Saved root '+root);session.send(b't');phrase='retire local record '+root;session.text('Retire resolved local metadata only');session.text('retire local record')
  session.wait(lambda:root in operation_text())
  assert record.read_bytes()==raw and count()==1
  session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.wait(lambda:not record.exists());session.text('Local metadata retired');assert count()==1
  assert any(m=='GET' and p=='/api/operator/v2/operations/'+root for m,p,_ in calls)
 assert count()==1;session.send(b'\x1b');session.pump(.3);assert count()==1
 session.close();session=None
 print(json.dumps(dict(status=expected_status,executePosts=1,nativeKeyboard=True,failedLocalRetirementWithoutRestart=expected_status=='failed',terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  tail='\n'.join(rendered_screen(session.data,*session.size))
  print(json.dumps(dict(calls=calls,submissions=submissions,screenTail=tail)),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
