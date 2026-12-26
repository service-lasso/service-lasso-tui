"""Native Catalog install keyboard against an explicitly supplied owned Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('CATALOG_TEST_ORIGIN');token=os.environ.pop('CATALOG_TEST_ADMIN_TOKEN');observer=os.environ.pop('CATALOG_TEST_OBSERVER_TOKEN');package=os.environ.pop('CATALOG_TEST_PACKAGE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert package=='different-package','only the generated fixed-ZIP catalog fixture is admitted'
columns=int(os.environ.pop('CATALOG_TEST_COLUMNS','80'));rows=int(os.environ.pop('CATALOG_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
calls=[];plans=[];submissions=[];installed=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def forward(self):
  assert self.path.startswith('/api/operator/v2/')
  identity=self.headers.get('x-service-lasso-admin-token');assert identity in [token,observer]
  size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
  body=self.rfile.read(size) if size else None
  headers={'x-service-lasso-admin-token':identity}
  if body is not None:headers['Content-Type']='application/json'
  connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10)
  try:
   connection.request(self.command,self.path,body,headers);response=connection.getresponse();raw=response.read(262145);assert len(raw)<=262144
   calls.append((self.command,self.path,response.status,identity==observer))
   if self.command=='GET' and self.path.split('?')[0]=='/api/operator/v2/installed' and response.status==200:
    if 'cursor=' not in self.path:installed.clear()
    installed.extend(json.loads(raw)['data']['rows'])
   if self.command=='POST' and self.path.endswith('/preview') and response.status==200:
    assert self.path==f'/api/operator/v2/catalog/{package}/install/preview'
    assert set(json.loads(body))=={'expectedRevision'};plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status in [200,202]:
    assert self.path==f'/api/operator/v2/catalog/{package}/install/execute'
    assert set(json.loads(body))=={'planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'}
    submissions.append(json.loads(raw)['data'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=observer);session.text('Current');session.send(b'5');session.text('Catalog service');session.send(b'a');session.text('Core denied lifecycle access')
 assert any(status==403 and denied for _,_,status,denied in calls);assert not any(m=='POST' for m,_,_,_ in calls)
 session.close();session=None
 session=Session(relay,(columns,rows),token=token);session.text('Current');session.send(b'5');session.text('Catalog service');session.send(b'a');session.wait(lambda:len(plans)==1)
 phrase=plans[0]['confirmation']['phraseKey'];session.text(phrase);session.send(b'\r');session.text('Type the exact');assert not submissions
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('Core catalog readback');session.text('installed true');session.text('version v1')
 assert len(submissions)==1
 receipt=submissions[0]['operation'];assert receipt['serviceId']=='catalog-service' and receipt['actionId']=='service_install'
 session.send(b'\x1b');session.send(b'1');session.text('Current');session.send(b'5');session.text('Catalog service');session.pump(.3);assert len(submissions)==1
 session.send(b'I');session.wait(lambda:bool(installed));session.pump(.2);session.text('Installed ·');session.text('Catalog service')
 row=next(row for row in installed if row['serviceId']=='catalog-service');assert row['installed'] is True and row['running'] is False and row['installedVersion'] is None
 assert len(submissions)==1
 session.close();session=None
 print(json.dumps(dict(catalogInstall=True,catalogProjectionVerified=True,installedProjectionVerified=True,sameRootRead=False,observerRefused=True,receipt=dict(operationId=receipt['operationId']),nativeKeyboard=True,executePosts=1,terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert all(value.encode() not in session.data for value in [token,observer])
  print(json.dumps(dict(calls=[(m,p,s,d) for m,p,s,d in calls],screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
