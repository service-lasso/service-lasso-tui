"""Native update check/download/install keyboard in a supplied generated Core fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('UPDATE_TEST_ORIGIN');token=os.environ.pop('UPDATE_TEST_ADMIN_TOKEN');observer=os.environ.pop('UPDATE_TEST_OBSERVER_TOKEN')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('UPDATE_TEST_COLUMNS','80'));rows=int(os.environ.pop('UPDATE_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
calls=[];plans=[];submissions=[];readbacks={};installed=[]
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
   if self.command=='POST':
    assert identity==token and self.path in ['/api/operator/v2/services/pinned/preview','/api/operator/v2/services/pinned/execute']
    if self.path.endswith('/preview') and response.status==200:
     plan=json.loads(raw)['data'];assert plan['actionId'] in ['update_check','update_download','update_install'];plans.append(plan)
    if self.path.endswith('/execute') and response.status in [200,202]:submissions.append(json.loads(raw)['data'])
   if self.command=='GET' and self.path.startswith('/api/operator/v2/operations/') and response.status==200:
    data=json.loads(raw)['data'];readbacks[data['operation']['operationId']]=data
   if self.command=='GET' and self.path.split('?')[0]=='/api/operator/v2/installed' and response.status==200:
    if 'cursor=' not in self.path:installed.clear()
    installed.extend(json.loads(raw)['data']['rows'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
def updates_page():
 session.text('Current');session.send(b'5');session.send(b'U');session.text('Pinned');session.send(b'/pinned\r');session.text('Pinned')
def visible_root(root):
 return root in ''.join(line.strip(' │╭╮╰╯─') for line in rendered_screen(session.data,*session.size))
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=observer);updates_page();session.send(b'c');session.wait(lambda:any(status==403 and denied for _,_,status,denied in calls));session.text('Core denied lifecycle access');assert not any(m=='POST' for m,_,_,_ in calls);session.close();session=None
 session=Session(relay,(columns,rows),token=token);updates_page();receipts=[]
 for index,(action,key) in enumerate([('update_check',b'c'),('update_download',b'w'),('update_install',b'a')]):
  session.send(key);session.wait(lambda:len(plans)==index+1);plan=plans[-1];assert plan['actionId']==action and plan['targets']==['pinned']
  phrase=plan['confirmation']['phraseKey'] or '';session.text(phrase if phrase else 'Core requires no phrase');session.send(b'\x1b[6~'*5)
  if phrase:
   session.send(b'\r');session.text('Type the exact');assert len(submissions)==index
   session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~')
  session.send(b'\r');session.wait(lambda:len(submissions)==index+1);accepted=submissions[-1]['operation'];root=accepted['operationId'];assert accepted['serviceId']=='pinned' and accepted['actionId']==action
  session.wait(lambda:visible_root(root));session.text('succeeded')
  if action=='update_check':session.text('Core update-form');session.text('check')
  elif action=='update_download':session.text('download artifact not independently verified')
  else:session.text('exact confirmed artifact tag v2')
  observed=readbacks.get(root,submissions[-1])['operation'];assert observed['status']=='succeeded' and observed['phase']=='completed'
  assert root in readbacks or accepted['status']=='succeeded'
  receipts.append(dict(actionId=action,receipt=dict(operationId=root,status=observed['status'],phase=observed['phase'],sourceObservationFailed=False)))
  session.send(b'\x1b');session.pump(.2);assert len(submissions)==index+1
 assert len(set(r['receipt']['operationId'] for r in receipts))==3
 row=next(r for r in installed if r['serviceId']=='pinned');assert row['installed'] is True and row['installedVersion']=='v2'
 session.send(b'1');session.text('Current');session.pump(.2);assert len(submissions)==3
 session.close();session=None
 print(json.dumps(dict(updates=True,observerRefused=True,sameRootReads=all(r['receipt']['operationId'] in readbacks for r in receipts),downloadArtifactIndependentlyVerified=False,initialInstalledVersion='v1',installedVersion='v2',receipts=receipts,nativeKeyboard=True,executePosts=3,terminalRestored=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert all(value.encode() not in session.data for value in [token,observer])
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
