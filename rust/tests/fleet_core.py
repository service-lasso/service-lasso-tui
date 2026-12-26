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
 if denied:
  session.send(b'A');session.text('Fleet action unavailable');assert not plans and not submissions
 else:
  for key,action,targets,effect in [(b'A','runtime_start_all',['db','api'],'start_runtime'),(b'O','runtime_reload',['api','db'],'reload_runtime'),(b'U','runtime_set_autostart',[],'enable_autostart'),(b'U','runtime_set_autostart',[],'disable_autostart'),(b'Z','runtime_stop_all',['api','db'],'stop_runtime')]:
   before=len(submissions);session.send(key);session.text('Review ');session.wait(lambda:len(plans)==before+1);p=plans[-1];assert p['scope']=='runtime' and 'serviceId' not in p and 'definitionRevision' not in p;assert p['actionId']==action and p['targets']==targets and p['effects']==[effect]
   phrase=p['confirmation']['phraseKey'];assert phrase.startswith('confirm '+action.replace('_','-')+' ');session.text(phrase);session.send(b'\r');session.text('Type the exact');assert len(submissions)==before
   session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('no scalar postcondition' if action=='runtime_reload' else 'Fresh fleet state verified');assert len(submissions)==before+1 and submissions[-1]['targets']==targets
   session.send(b'\x1b');session.send(b'M');session.text('Fleet runtime')
  session.send(b'O');session.text('Fleet action unavailable');assert len(plans)==5 and len(submissions)==5
 session.close();session=None
 print(json.dumps(dict(nativeKeyboard=True,observerRefused=denied,previewPosts=len(plans),executePosts=len(submissions),terminalRestored=True,columns=columns,rows=rows,lastOperation=None if not submissions else submissions[-1]['operationId'])))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 if session is not None:session.close()
 relay.shutdown();thread.join();relay.server_close()
