"""Actual native guarded configuration restore against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('HISTORY_TEST_ORIGIN');token=os.environ.pop('HISTORY_TEST_ADMIN_TOKEN');service=os.environ.pop('HISTORY_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='demo','only the generated history fixture is admitted'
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
   if self.command=='POST' and self.path.endswith('/restore/preview') and response.status==200:
    assert set(json.loads(body))=={'expectedRevision'}
    plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status==200:
    data=json.loads(raw)['data'];submissions.append(dict(keys=sorted(data),operation={k:data.get('operation',{}).get(k) for k in ['status','phase','outcome','cancellationSupported','actionId']},operationKeys=sorted(data.get('operation',{}))))
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
columns=int(os.environ.pop('HISTORY_TEST_COLUMNS','80'));rows=int(os.environ.pop('HISTORY_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text(service);session.text('Current');session.send(b'\x1b[19~');session.text('Configuration history');session.send(b'h');session.text('Configuration history · redacted source')
 session.send(b'\x1b[B');session.send(b'p');session.text('Read the selected redacted diff before restore');assert not plans
 session.send(b'\r');session.text('Redacted selected backup diff');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'p');session.wait(lambda:len(plans)==1);plan=plans[0]
 assert any(m=='GET' and p.endswith('/config-form') and status==200 for m,p,status in calls)
 phrase=plan['confirmation']['phraseKey'];session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.text(phrase);session.send(b'\r');assert not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Fresh configuration hash verified')
 count=lambda:sum(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 assert count()==1;session.send(b'\x1b');session.pump(.3);assert count()==1
 session.close();session=None
 print(json.dumps(dict(action='config_restore',status='succeeded',hashVerified=True,executePosts=1,nativeKeyboard=True,terminalRestored=True,columns=columns,rows=rows)))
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
