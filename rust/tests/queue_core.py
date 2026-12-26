"""Native typed Queue review on an explicitly supplied owned generated Core fixture."""
import http.client,json,os,threading,sys,datetime as dt
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('QUEUE_TEST_ORIGIN');token=os.environ.pop('QUEUE_TEST_TOKEN');url=urlsplit(origin)
assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('QUEUE_TEST_COLUMNS','80'));rows=int(os.environ.pop('QUEUE_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
denied=os.environ.pop('QUEUE_TEST_DENIED','0')=='1';calls=[];patches=[];plans=[];submissions=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def forward(self):
  assert self.path.startswith('/api/operator/v2/') and self.headers.get('x-service-lasso-admin-token')==token
  size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
  body=self.rfile.read(size) if size else None
  conn=http.client.HTTPConnection(url.hostname,url.port,timeout=10)
  try:
   headers={'x-service-lasso-admin-token':token}
   if body is not None:headers['Content-Type']='application/json'
   conn.request(self.command,self.path,body,headers);response=conn.getresponse();raw=response.read(262145);assert len(raw)<=262144
   calls.append((self.command,self.path,response.status))
   if self.command=='POST':
    edit=json.loads(body)
    if self.path.endswith('/execute'):
     assert set(edit)=={'planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'};assert len(plans)==1;assert edit['planId']==plans[0]['planId'] and edit['expectedRevision']==plans[0]['expectedRevision'] and edit['confirmationId']==plans[0]['confirmation']['id'] and edit['confirmationResponse']==plans[0]['confirmation']['phraseKey'];submissions.append(edit)
    elif self.path.endswith('/preview'):
     assert set(edit)=={'expectedRevision'};assert response.status==200;plans.append(json.loads(raw)['data'])
    else:
     assert self.path.endswith('/defer') or self.path.endswith('/acknowledge');assert set(edit) in [{'expectedRevision'},{'expectedRevision','deferredUntil'}];patches.append(edit)
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:conn.close()
 do_GET=forward
 do_POST=forward
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text('demo');session.send(b'4');session.pump(.3);session.send(b'Q');session.text('Queue');session.pump(.3);session.send(b'M');session.text('Queue review');session.text('31 rows')
 if denied:
  session.send(b'K');session.text('write unavailable');session.send(b'P');session.text('plan unavailable');assert len(patches)==0
 else:
  session.send(b'P');session.text('Review Queue plan');session.text('start_runtime');assert not submissions
  session.send(b'\r');session.text('Type the exact');assert not submissions
  assert len(plans)==1;phrase=plans[0]['confirmation']['phraseKey'];session.text(phrase)
  session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Fresh Queue projection verified');session.text('Fresh Queue runtime source verified');assert len(submissions)==1
  session.send(b'\x1b');session.send(b'M');session.text('Queue review');session.text('31 rows');session.send(b'\x1b[B');session.send(b'Y');session.text('Defer until')
  until=(dt.datetime.now(dt.timezone.utc)+dt.timedelta(minutes=5)).isoformat(timespec='milliseconds').replace('+00:00','Z')
  session.send(b'\x1b[200~'+until.encode()+b'\x1b[201~\r');session.text('Review Queue review');session.text('Defer this Queue item');assert len(patches)==0
  session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Queue projection verified');assert len(patches)==1
  session.send(b'\x1b');session.send(b'M');session.text('Queue review');session.text('31 rows')
  for name in ['open','acknowledged','deferred']:session.send(b'\t');session.text('Queue review · '+name)
  session.text('1 rows');session.send(b'K');session.text('Acknowledge this Queue item');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Queue projection verified');assert len(patches)==2
  session.send(b'\x1b');session.pump(.3);assert len(patches)==2 and len(submissions)==1
 session.close();session=None
 print(json.dumps(dict(nativeKeyboard=True,observerRefused=denied,reviewPosts=len(patches),guardedSubmissions=len(submissions),terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 if session is not None:session.close()
 relay.shutdown();thread.join();relay.server_close()
