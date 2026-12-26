"""Native typed Inbox review on an explicitly supplied owned generated Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('INBOX_TEST_ORIGIN');token=os.environ.pop('INBOX_TEST_TOKEN');url=urlsplit(origin)
assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('INBOX_TEST_COLUMNS','80'));rows=int(os.environ.pop('INBOX_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
denied=os.environ.pop('INBOX_TEST_DENIED','0')=='1';calls=[];patches=[]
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
   if self.command=='PATCH':
    edit=json.loads(body);assert set(edit) in [{'expectedRevision','op'},{'expectedRevision','op','visibility'}];patches.append(edit)
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:conn.close()
 do_GET=forward
 do_PATCH=forward
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text('demo');session.send(b'4');session.pump(.3);session.send(b'I');session.text('Inbox');session.pump(.3);session.send(b'M');session.text('Inbox review');session.text('30 rows')
 if denied:
  session.send(b'm');session.text('write unavailable');assert len(patches)==0
 else:
  session.send(b'm');session.text('Review Inbox review');session.text('Mark this Inbox item read');assert len(patches)==0
  session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Inbox projection verified');assert len(patches)==1
  session.send(b'\x1b');session.send(b'M');session.text('Inbox review');session.text('30 rows');session.send(b'H');session.text('Set Inbox visibility hidden');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Inbox projection verified');assert len(patches)==2
  session.send(b'\x1b');session.send(b'M');session.text('Inbox review');session.text('29 rows')
  for i in range(7):session.send(b'\t');session.pump(.1)
  session.text('hidden');session.text('1 rows');session.send(b'H');session.text('Set Inbox visibility visible');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Inbox projection verified');assert len(patches)==3
  session.send(b'\x1b');session.pump(.3);assert len(patches)==3
 session.close();session=None
 print(json.dumps(dict(nativeKeyboard=True,observerRefused=denied,patchPosts=len(patches),terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 if session is not None:session.close()
 relay.shutdown();thread.join();relay.server_close()
