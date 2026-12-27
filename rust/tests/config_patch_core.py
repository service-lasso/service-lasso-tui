"""Actual native scalar editor against an explicitly supplied owned Core fixture."""
import base64,http.client,json,os,struct,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
origin=os.environ.pop('CONFIG_TEST_ORIGIN');token=os.environ.pop('CONFIG_TEST_ADMIN_TOKEN');service=os.environ.pop('CONFIG_TEST_SERVICE')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
assert service=='demo','only the generated editor fixture is admitted'
base=f'/api/operator/v2/services/{service}'
calls=[];plans=[];roots=[]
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
   if self.command=='POST' and self.path.endswith('/config-preview') and response.status==200:
    assert json.loads(body)['operations']==[dict(op='set',selector='monitoring.enabled',value=True)]
    plans.append(json.loads(raw)['data'])
   if self.command=='POST' and self.path.endswith('/execute') and response.status==200:roots.append(json.loads(raw)['data']['operation']['operationId'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 do_GET=forward
 do_POST=forward
def monitoring():
 connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10);connection.request('GET',base+'/config-form',headers={'x-service-lasso-admin-token':token});response=connection.getresponse();assert response.status==200;form=json.loads(response.read())['data'];connection.close();return next(f['value'] for f in form['fields'] if f['selector']=='monitoring.enabled')
columns=int(os.environ.pop('CONFIG_TEST_COLUMNS','80'));rows=int(os.environ.pop('CONFIG_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 before=monitoring();session=Session(relay,(columns,rows),token=token,config_root=os.environ.pop('CONFIG_TEST_CONFIG_ROOT',None));session.text(service);session.text('Current');session.send(b'\x1b[19~');session.text('Configuration fields');session.send(b'e');session.text('Public scalar configuration')
 # Readonly source blocks local editing before any preview.
 session.send(b'/updates.track\r');session.send(b'\r');session.text('Core does not admit this scalar edit');assert not plans
 # Enabled=false is syntactically typed but Core's launch policy refuses it.
 session.send(b'/enabled\r');session.send(b'\r');session.send(b'\x15');session.send(b'\x1b[200~false\x1b[201~\r');session.send(b'p')
 session.wait(lambda:any(m=='POST' and p.endswith('/config-preview') and status>=400 for m,p,status in calls))
 session.wait(lambda:any(marker in '\n'.join(rendered_screen(session.data,*session.size)) for marker in ['Context changed or plan expired','Invalid Core lifecycle response','Action unavailable']))
 assert monitoring()==before and not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 session.send(b'd')  # Explicitly discard the rejected draft, never rebase/replay it.
 session.send(b'/monitoring.enabled\r');session.send(b'\r');session.send(b'\x15');session.send(b'\x1b[200~true\x1b[201~\r');session.send(b'p');session.wait(lambda:len(plans)==1);session.text('Staged configuration changes');session.text('Set monitoring.enabled = true')
 phrase=plans[0]['confirmation']['phraseKey'];session.text(phrase);session.send(b'\r');session.text('Type the exact');assert monitoring()==before;assert not any(m=='POST' and p.endswith('/execute') for m,p,_ in calls)
 session.send(b'\x1b[200~'+phrase.encode()+b'\x1b[201~\r');session.text('succeeded');session.text('scalar configuration postcondition verified');assert monitoring() is True
 count=lambda suffix:sum(m=='POST' and p.endswith(suffix) for m,p,_ in calls)
 assert count('/config-preview')==2 and count('/execute')==1
 custody=session.config_root/'service-lasso-tui'
 journal=(custody/'operation-reconciliation.json.custody').read_bytes();slots=[]
 for offset in [0,65536]:
  slot=journal[offset:offset+65536];length=struct.unpack('<I',slot[8:12])[0];slots.append(json.loads(slot[48:48+length]))
 selected=max(slots,key=lambda s:s['generation']);assert selected['phase']=='ready_to_release' and selected['effect']=='clear_applied'
 assert json.loads(base64.b64decode(selected['original']))['operationId']==roots[0]
 assert len(roots)==1
 assert not (custody/'operation-reconciliation.json').exists()
 assert not (custody/'operation-reconciliation.json.publication').exists()
 assert not (custody/'operation-reconciliation.json.publication-recovery.json').exists()
 session.send(b'\x1b');session.pump(.3);assert count('/execute')==1
 session.close();session=None
 print(json.dumps(dict(action='config_patch',status='succeeded',scalarVerified=True,guardedLocalRetirement=True,previewPosts=2,executePosts=1,nativeKeyboard=True,terminalRestored=True,readonlyRefused=True,launchPolicyRefused=True,columns=columns,rows=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  tail='\n'.join(rendered_screen(session.data,*session.size))
  print(json.dumps(dict(calls=calls,screenTail=tail)),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
