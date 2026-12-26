"""Actual native guarded doctor against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('DOCTOR_TEST_ORIGIN');token=os.environ.pop('DOCTOR_TEST_ADMIN_TOKEN');service=os.environ.pop('DOCTOR_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='api','only the generated doctor fixture is admitted'
base=f'/api/operator/v2/services/{service}'
denied=os.environ.pop('DOCTOR_TEST_DENIED','0')=='1'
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
    value=json.loads(body);assert set(value)=={'actionId','definitionRevision','expectedRevision'} and value['actionId']=='service_recovery_doctor'
    assert value['definitionRevision']==value['expectedRevision']
    plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status==200:
    assert set(json.loads(body))=={'planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'}
    data=json.loads(raw)['data'];assert data['operation']['cancellationSupported'] is False;submissions.append(dict(keys=sorted(data),operation={k:data.get('operation',{}).get(k) for k in ['status','phase','outcome','cancellationSupported','actionId']},operationKeys=sorted(data.get('operation',{}))))
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
columns=int(os.environ.pop('DOCTOR_TEST_COLUMNS','80'));rows=int(os.environ.pop('DOCTOR_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text(service);session.text('Current');session.send(b'\x1b[19~');session.text('Recovery Doctor');session.send(b'o')
 if denied:
  session.text('Core denied lifecycle access');assert not plans and not any(m=='POST' for m,_,_ in calls)
 else:
  session.wait(lambda:len(plans)==1)
  plan=plans[0];assert plan['effects']==['run_recovery_doctor'] and plan['targets']==['api']
  phrase=plan['confirmation']['phraseKey'];session.text(phrase);session.send(b'\r');session.text('Type the exact');assert not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
  session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded')
  count=lambda:sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
  assert count()==1;session.send(b'\x1b');session.pump(.3);assert count()==1
 session.close();session=None
 print(json.dumps(dict(action='service_recovery_doctor',status='denied' if denied else 'succeeded',executePosts=0 if denied else 1,observerRefused=denied,nativeKeyboard=True,terminalRestored=True,columns=columns,rows=rows)))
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
