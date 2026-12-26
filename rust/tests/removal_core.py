"""Actual native guarded retain-data removal against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('REMOVAL_TEST_ORIGIN');token=os.environ.pop('REMOVAL_TEST_TOKEN');service=os.environ.pop('REMOVAL_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='demo','only the generated removal fixture is admitted'
base=f'/api/operator/v2/services/{service}'
denied=os.environ.pop('REMOVAL_TEST_DENIED','0')=='1'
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
    assert json.loads(body)['actionId']=='service_remove_retain_data'
    plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status==200:
    data=json.loads(raw)['data'];submissions.append(dict(keys=sorted(data),operation={k:data.get('operation',{}).get(k) for k in ['status','phase','outcome','cancellationSupported','actionId']},operationKeys=sorted(data.get('operation',{}))))
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
columns=int(os.environ.pop('REMOVAL_TEST_COLUMNS','80'));rows=int(os.environ.pop('REMOVAL_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text(service);session.text('Current');session.send(b'\x1b[19~');session.text('Remove');session.send(b'D');session.text('Remove service')
 if denied:
  session.text('Core does not admit this form');session.send(b'p');session.text('Core does not admit this source selection');assert not plans and not any(m=='POST' for m,_,_ in calls)
 else:
  session.text('private_recovery');session.send(b'p');session.wait(lambda:len(plans)==1);plan=plans[0];assert plan['effects']==['detach_registration','remove_eligible_artifact','retain_data','retain_recovery'] and plan['targets']==['demo']
  phrase=plan['confirmation']['phraseKey'];session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.text(phrase);session.send(b'\r');assert not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
  session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('no longer contains the service')
 count=sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls);assert count==(0 if denied else 1)
 session.send(b'\x1b');session.pump(.3);assert sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)==count
 session.close();session=None
 print(json.dumps(dict(action='service_remove_retain_data',observerRefused=denied,executePosts=count,nativeKeyboard=True,terminalRestored=True,columns=columns,rows=rows)))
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
