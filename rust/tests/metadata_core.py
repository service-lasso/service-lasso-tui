"""Actual native Graph metadata and independent local pin against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('META_TEST_ORIGIN');token=os.environ.pop('META_TEST_TOKEN');service=os.environ.pop('META_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='demo','only the generated reload fixture is admitted'
base=f'/api/operator/v2/services/{service}'
denied=os.environ.pop('META_TEST_DENIED','0')=='1'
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
   if self.command=='PATCH':
    edit=json.loads(body);assert set(edit)=={'expectedRevision','favorite','position'}
    assert edit['favorite'] in [True,False] and edit['position'] in [dict(x=4,y=-7),None]
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
 do_PATCH=forward
def metadata():
 connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10);connection.request('GET',base+'/meta',headers={'x-service-lasso-admin-token':token});response=connection.getresponse();assert response.status==200;value=json.loads(response.read())['data'];connection.close();return value
columns=int(os.environ.pop('META_TEST_COLUMNS','80'));rows=int(os.environ.pop('META_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 original=metadata();assert original['favorite'] is False and original['position'] is None
 session=Session(relay,(columns,rows),token=token);session.text(service);session.text('Current');session.send(b'*');session.pump(.2);assert metadata()==original
 session.send(b'3');session.wait(lambda:any(m=='GET' and '/graph?' in p for m,p,_ in calls));session.pump(.3);session.send(b'M');session.text('Core Graph preferences')
 if denied:
  session.text('write');session.send(b'f');session.send(b'p');session.text('read only');assert not any(m=='PATCH' for m,_,_ in calls)
 else:
  session.send(b'f');session.send(b'l');session.send(b'\x15');session.send(b'\x1b[200~4,-7\x1b[201~\r');session.send(b'p');session.text('Review Core preferences');session.text('Core favorite true');session.text('Core layout 4,-7');assert not any(m=='PATCH' for m,_,_ in calls)
  session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Core preferences verified');assert metadata()['favorite'] is True and metadata()['position']==dict(x=4,y=-7)
  session.send(b'\x1b');session.send(b'M');session.text('Current Core favorite true');session.send(b'f');session.send(b'c');session.send(b'p');session.text('Review Core preferences');session.text('Core favorite false');session.text('Clear Core layout preference');session.send(b'\x1b[6~');session.send(b'\x1b[6~');session.send(b'\r');session.text('applied');session.text('Fresh Core preferences verified');assert metadata()['favorite'] is False and metadata()['position'] is None
 session.send(b'\x1b');session.send(b'1');session.text('Current');session.send(b'F');session.text('Favourites · 1');assert metadata()['favorite'] is False
 before=metadata();session.send(b'*');session.text('No session favourites');assert metadata()==before
 count=sum(m=='PATCH' for m,_,_ in calls);assert count==(0 if denied else 2)
 session.close();session=None
 print(json.dumps(dict(nativeKeyboard=True,observerRefused=denied,patchPosts=count,localPinIndependent=True,favoriteFalse=True,layoutCleared=True,terminalRestored=True,columns=columns,rows=rows)))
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
