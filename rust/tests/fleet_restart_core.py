"""Actual native runtime fleet reviews on an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('FLEET_TEST_ORIGIN');token=os.environ.pop('FLEET_TEST_TOKEN');url=urlsplit(origin)
assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('FLEET_TEST_COLUMNS','80'));rows=int(os.environ.pop('FLEET_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
denied=os.environ.pop('FLEET_TEST_DENIED','0')=='1';calls=[];plans=[];submissions=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def forward(self):
  assert self.path.startswith('/api/operator/v2/') and self.headers.get('x-service-lasso-admin-token')==token
  size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
  body=self.rfile.read(size) if size else None
  conn=http.client.HTTPConnection(url.hostname,url.port,timeout=15)
  try:
   headers={'x-service-lasso-admin-token':token}
   if body is not None:headers['Content-Type']='application/json'
   conn.request(self.command,self.path,body,headers);response=conn.getresponse();raw=response.read(262145);assert len(raw)<=262144;calls.append((self.command,self.path,response.status))
   if self.command=='POST':
    edit=json.loads(body)
    if self.path=='/api/operator/v2/runtime/preview':
     assert set(edit)==({'actionId','expectedRevision','autostart'} if edit['actionId']=='runtime_set_autostart' else {'actionId','expectedRevision'});assert response.status==200;plans.append(json.loads(raw)['data'])
    elif self.path=='/api/operator/v2/runtime/execute':
     assert set(edit)=={'actionId','planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'};p=plans[-1];assert edit['actionId']==p['actionId'] and edit['planId']==p['planId'] and edit['expectedRevision']==p['expectedRevision'] and edit['confirmationId']==p['confirmation']['id'] and edit['confirmationResponse']==p['confirmation']['phraseKey'];submissions.append(json.loads(raw)['data']['operation'])
    else:raise AssertionError('unexpected effect route')
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:conn.close()
 do_GET=forward
 do_POST=forward
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text('api');session.send(b'b');session.text('Start all');session.send(b'M');session.text('Fleet runtime')
 def review(key,action,targets):
  before=len(plans);session.send(key);session.wait(lambda:len(plans)==before+1);p=plans[-1]
  assert p['actionId']==action and p['targets']==targets
  phrase=p['confirmation']['phraseKey'];session.text(phrase);session.send(b'\x1b[6~');session.send(b'\x1b[6~')
  before_exec=len(submissions);session.send(b'\r');session.text('Type the exact');assert len(submissions)==before_exec
  session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Fresh fleet state verified');assert len(submissions)==before_exec+1
  return submissions[-1]['operationId']
 initial=review(b'A','runtime_start_all',['db','api']);session.send(b'\x1b');session.send(b'M');session.text('Fleet runtime')
 stopped=review(b'W','runtime_stop_all',['api','db']);session.text('Enter reviews a fresh Start all');session.pump(.3);assert len(plans)==2 and len(submissions)==2
 before=len(plans);session.send(b'\r');session.wait(lambda:len(plans)==before+1);p=plans[-1];assert p['actionId']=='runtime_start_all' and p['targets']==['db','api'];assert len(submissions)==2
 assert any(m=='GET' and path=='/api/operator/v2/operations/'+stopped for m,path,_ in calls),'original stop root was not reread'
 phrase=p['confirmation']['phraseKey'];session.text(phrase);session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('Type the exact');assert len(submissions)==2
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Fresh fleet state verified');assert len(submissions)==3
 started=submissions[-1]['operationId'];assert len({initial,stopped,started})==3
 session.wait(lambda:all(root in ''.join(c for line in rendered_screen(session.data,*session.size) for c in line if c.isalnum() or c in '_-') for root in [stopped,started]));session.send(b'\x1b');session.send(b'M');session.text('Fleet runtime')
 declined=review(b'W','runtime_stop_all',['api','db']);session.text('Esc leaves stopped');session.send(b'\x1b');session.pump(.3);assert len(submissions)==4 and len(plans)==4
 session.send(b'M');session.text('Fleet runtime');session.pump(.3);assert len(submissions)==4 and len(plans)==4,'declined start resumed'
 session.close();session=None
 print(json.dumps(dict(nativeKeyboard=True,previewPosts=len(plans),executePosts=len(submissions),terminalRestored=True,columns=columns,rows=rows,stopOperation=stopped,startOperation=started,declinedStopOperation=declined,distinctRoots=True,noAutomaticAdvance=True,declineRemainsStopped=True)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 if session is not None:session.close()
 relay.shutdown();thread.join();relay.server_close()
