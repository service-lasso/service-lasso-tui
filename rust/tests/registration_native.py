"""Native exact-release registration keyboard in a supplied generated Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('REGISTRATION_TEST_ORIGIN');token=os.environ.pop('REGISTRATION_TEST_ADMIN_TOKEN');observer=os.environ.pop('REGISTRATION_TEST_OBSERVER_TOKEN')
values=[os.environ.pop('REGISTRATION_TEST_'+key) for key in ['REPO','TAG','EXPECTED_COMMIT','EXPECTED_MANIFEST_SHA256']]
assert values[:3]==['service-lasso/lasso-node','v1.0.0','b'*40] and len(values[3])==64
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('REGISTRATION_TEST_COLUMNS','80'));rows=int(os.environ.pop('REGISTRATION_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
calls=[];plans=[];submissions=[];grants=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def forward(self):
  identity=self.headers.get('x-service-lasso-admin-token');assert identity in [token,observer]
  assert self.path.startswith('/api/operator/v2/')
  size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
  body=self.rfile.read(size) if size else None;headers={'x-service-lasso-admin-token':identity}
  if body is not None:headers['Content-Type']='application/json'
  connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10)
  try:
   connection.request(self.command,self.path,body,headers);response=connection.getresponse();raw=response.read(262145);assert len(raw)<=262144
   calls.append((self.command,self.path,response.status,identity==observer))
   if self.command=='GET' and self.path=='/api/operator/v2/register/availability' and response.status==200:grants.append((identity==observer,json.loads(raw)['data']))
   if self.command=='POST':
    assert identity==token and self.path in ['/api/operator/v2/register/preview','/api/operator/v2/register/execute']
    if self.path.endswith('/preview') and response.status==200:
     data=json.loads(body);revision=data.pop('expectedRevision');assert revision
     assert data==dict(zip(['repo','tag','expectedCommit','expectedManifestSha256'],values));plans.append(json.loads(raw)['data'])
    if self.path.endswith('/execute') and response.status in [200,202]:
     assert set(json.loads(body))=={'planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'};submissions.append(json.loads(raw)['data'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 def fill():
  session.send(b'a');session.text('Manifest SHA256')
  for i,value in enumerate(values):
   session.send(b'\x1b[200~'+value.encode()+b'\x1b[201~');session.send(b'\t' if i<3 else b'\r')
 session=Session(relay,(columns,rows),token=observer);session.text('Current');session.send(b'5');session.send(b'R');session.text('a Register release');session.wait(lambda:any(denied and not data['availability']['available'] and data['availability']['reasonCode']=='permission_denied' for denied,data in grants));fill();session.text('Action unavailable');session.text('permission denied');assert not any(m=='POST' for m,_,_,_ in calls);session.close();session=None
 session=Session(relay,(columns,rows),token=token);session.text('Current');session.send(b'5');session.send(b'R');session.text('a Register release');fill()
 session.wait(lambda:len(plans)==1);phrase=plans[0]['confirmation']['phraseKey'];session.text(phrase);session.send(b'\x1b[6~'*4);session.send(b'\r');session.text('Type the exact');assert not submissions
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Core registration readback');session.text('registered true')
 assert len(submissions)==1;receipt=submissions[0]['operation'];assert receipt['serviceId']=='added' and receipt['actionId']=='service_registration' and receipt['status']=='succeeded'
 session.send(b'\x1b');session.send(b'1');session.text('Current');session.pump(.2);assert len(submissions)==1
 session.close();session=None
 print(json.dumps(dict(registration=True,registeredRowVerified=True,sameRootRead=False,observerRefused=True,runtimeInstallationImplied=False,repositoryIndependentlyReadBack=False,receipt=dict(operationId=receipt['operationId']),nativeKeyboard=True,executePosts=1,terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert all(value.encode() not in session.data for value in [token,observer])
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
