"""Native configure/reload confirmation and fresh readback on isolated HTTP/PTys."""
import datetime as dt
import tempfile
import fcntl,json,os,pty,select,struct,subprocess,sys,termios,threading,time
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from pty_screen import rendered_screen
BINARY=str(Path(sys.argv[1]).resolve(strict=True))
TOKEN='private-mutation-fixture-token-00000000'
ERROR='private-mutation-server-canary'
AVAILABLE=dict(supported=True,available=True,reasonCode=None)
EXPIRY='2099-01-01T00:00:00.000Z'
ACTIONS=['service_install','service_configure','service_start','service_stop','service_restart','update_check','update_download','service_reload']
def stamp():return dt.datetime.now(dt.timezone.utc).isoformat(timespec='milliseconds').replace('+00:00','Z')
def envelope(value):return dict(contractVersion='service-lasso-operator.v2',requestId='fixture',generatedAt=stamp(),data=value)
def context():return dict(contractVersion='service-lasso-durable-reconciliation-context.v1',context={key+'Binding':'slrc_'+'4'*64 for key in ['instance','workspace','actor','client']})
def phrase(action):return 'confirm '+action.replace('_','-')+' '+'a'*32
class Handler(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def reply(self,status,value):
  raw=json.dumps(value).encode();self.send_response(status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
 def auth(self):
  assert self.headers.get('x-service-lasso-admin-token')==TOKEN
  assert not self.headers.get('Authorization')
 def do_GET(self):
  self.auth();server=self.server;path=urlsplit(self.path).path;server.gets.append(path)
  if path.endswith('/discovery'):
   data=dict(metadataRevision='rev',modelEpoch='epoch',supportedJourneys=['overview'],mutationSemantics='legacy_serialized_current_model',limits=dict(requestBytes=65536,responseBytes=262144,errorBytes=8192,depth=16,totalValues=8192,propertyNameBytes=128,publicStringBytes=4096,idBytes=128,summaryBytes=512,displayNameBytes=256,descriptionBytes=1024,pageRows=100,contextBytes=4096),capabilities=[dict(id='read_overview',availability=AVAILABLE,requiredProfile='observer',requiredScopes=['service-lasso:read'],confirmationPolicy='none',bindingRequirements=[])])
  elif path.endswith('/reconciliation-context'):self.reply(200,context());return
  elif path.endswith('/services'):
   if server.polled:server.fresh_reads+=1
   row=dict(serviceId='mutator',displayName='Mutator',description='Isolated native mutation fixture',definitionRevision='definition',generation='gen',modelEpoch='epoch',installed='yes',configured='yes' if server.configured else 'no',running='yes',healthStatus='unknown',updateStatus='not_checked',inboxUnread=None,queuePending=None,capabilityIds=[])
   data=dict(snapshotId='snapshot',sourceRevision='source',expiresAt=EXPIRY,nextCursor=None,truncated=False,rows=[row])
  elif path.endswith('/lifecycle-availability'):
   data=dict(serviceId='mutator',definitionRevision='definition',generation='gen',modelEpoch='epoch',capabilities=[dict(id=a,availability=AVAILABLE,requiredProfile='operator',requiredScopes=['service-lasso:read','service-lasso:lifecycle:write'],confirmationPolicy='required',bindingRequirements=['definition_revision','runtime_generation','model_epoch']) for a in ACTIONS],mutationBindings=[dict(actionId=a,availability=AVAILABLE,expectedRevision='revision') for a in ACTIONS],availability=AVAILABLE)
  elif path.endswith('/operations/mutation-op'):
   server.polled=True;data=dict(operation=operation(server.action,'succeeded'))
  else:self.reply(404,dict(message=ERROR));return
  self.reply(200,envelope(data))
 def do_POST(self):
  self.auth();server=self.server;path=urlsplit(self.path).path;body=json.loads(self.rfile.read(int(self.headers['Content-Length'])));server.posts.append((path,body))
  if path.endswith('/preview'):
   assert body==dict(actionId=server.action,definitionRevision='definition',expectedRevision='revision',input={})
   data=dict(planId='mutation-plan',serviceId='mutator',actionId=server.action,definitionRevision='definition',expectedRevision='revision',generation='gen',modelEpoch='epoch',targets=['mutator'],effects=['materialize_config' if server.action=='service_configure' else 'reload_runtime'],availability=AVAILABLE,confirmation=dict(required=True,id='approval',phraseKey=phrase(server.action),expiresAt=EXPIRY),expiresAt=EXPIRY)
  else:
   assert path.endswith('/execute');assert set(body)=={'planId','expectedRevision','idempotencyKey','confirmationId','confirmationResponse'}
   assert body['planId']=='mutation-plan' and body['expectedRevision']=='revision' and body['confirmationId']=='approval' and body['confirmationResponse']==phrase(server.action)
   assert len(body['idempotencyKey'])==32 and all(c in '0123456789abcdef' for c in body['idempotencyKey'])
   server.configured=True;data=dict(kind='accepted',operation=operation(server.action,'queued'))
  self.reply(200,envelope(data))
def operation(action,status):return dict(operationId='mutation-op',actionId=action,serviceId='mutator',targets=['mutator'],status=status,phase='completed' if status=='succeeded' else 'preflight',outcome=status if status=='succeeded' else None,correlationId='correlation',createdAt='2026-01-01T00:00:00.000Z',updatedAt=stamp(),expiresAt=EXPIRY,cancellationSupported=False)
class Session:
 def __init__(self,server,size,token=TOKEN,config_root=None,extra_args=(),demo=False,storage_unavailable=False):
  assert sys.platform in ['linux','darwin'], "owned native custody proof requires Linux or macOS"
  home=None
  if sys.platform=='darwin':
   assert config_root is None, 'macOS fixture requires a generated private home'
   # Canonicalize only this newly created fixture, not supplied refusal paths.
   home=Path(tempfile.mkdtemp(prefix='lasso-owned-macos-home-')).resolve(strict=True)
   (home/'Library').mkdir(mode=0o700);self.config_root=home/'Library/Application Support';self.config_root.mkdir(mode=0o700)
  else:self.config_root=Path(config_root) if config_root else Path(tempfile.mkdtemp(prefix="lasso-owned-ui-config-"))
  self.token=token;self.size=size;self.master,self.slave=pty.openpty();fcntl.ioctl(self.slave,termios.TIOCSWINSZ,struct.pack('HHHH',size[1],size[0],0,0));self.before=termios.tcgetattr(self.slave)
  env=dict(os.environ,PATH='',TERM='xterm-256color',SERVICE_LASSO_API_TOKEN=token,XDG_CONFIG_HOME=str(self.config_root),APPDATA=str(self.config_root))
  if home is not None:env['HOME']=str(home)
  if storage_unavailable:
   for name in ['HOME','XDG_CONFIG_HOME','APPDATA']:env.pop(name,None)
  for name in ['SERVICE_LASSO_API_URL','SERVICE_LASSO_API_PROFILE','SERVICE_LASSO_API_TOKEN_ENV','SERVICE_LASSO_CONNECTIONS_CONFIG']:env.pop(name,None)
  args=[BINARY,'--demo','--no-mouse',*extra_args] if demo else [BINARY,'--api',f'http://127.0.0.1:{server.server_port}','--no-mouse',*extra_args]
  self.proc=subprocess.Popen(args,stdin=self.slave,stdout=self.slave,stderr=self.slave,env=env);self.data=bytearray()
 def pump(self,seconds=.1):
  end=time.monotonic()+seconds
  while time.monotonic()<end:
   if select.select([self.master],[],[],min(.03,max(0,end-time.monotonic())))[0]:self.data.extend(os.read(self.master,65536))
  assert self.token.encode() not in self.data and ERROR.encode() not in self.data
 def wait(self,predicate):
  end=time.monotonic()+12
  while time.monotonic()<end:
   self.pump()
   if predicate():return
   assert self.proc.poll() is None
  raise AssertionError('native mutation state not observed')
 def text(self,value):self.wait(lambda:value in "\n".join(rendered_screen(self.data,*self.size)))
 def send(self,value):os.write(self.master,value);self.pump(.12)
 def close(self,key=b'\x03'):
  if getattr(self,'closed',False):return
  self.closed=True
  try:
   self.send(key);assert self.proc.wait(timeout=10)==0;self.pump();assert termios.tcgetattr(self.slave)==self.before;assert b'\x1b[?1049l' in self.data
  finally:
   if self.proc.poll() is None:self.proc.kill();self.proc.wait()
   os.close(self.master);os.close(self.slave)
def fixture_proof():
 for size in [(80,24),(120,36)]:
  for action,key in [('service_configure',b'c'),('service_reload',b'R')]:
   server=ThreadingHTTPServer(('127.0.0.1',0),Handler);server.daemon_threads=True;server.action=action;server.posts=[];server.gets=[];server.polled=False;server.fresh_reads=0;server.configured=action!='service_configure'
   thread=threading.Thread(target=server.serve_forever,daemon=True);thread.start();session=Session(server,size)
   try:
    session.text('mutator');session.send(b'\x1b[19~');session.text('Configure');session.text('Reload');session.send(key);session.wait(lambda:len(server.posts)==1);session.text(phrase(action));session.send(b'\r');session.text('Type the exact');assert len(server.posts)==1
    session.send(b'\x1b[200~'+phrase(action).encode()+b'\x1b[201~\r');session.wait(lambda:server.polled and server.fresh_reads>0);session.text('succeeded');assert len(server.posts)==2
    record=session.config_root/'service-lasso-tui/operation-reconciliation.json'
    assert not record.exists()
    session.send(b'\x1b[15~');session.pump(.3);assert not record.exists(),'fresh read resurrected retired metadata'
    session.send(b'\x1b');session.pump(.3);assert len(server.posts)==2,'completed effect replayed on navigation'
   finally:session.close();server.shutdown();thread.join();server.server_close()
 print('PASS native configure/reload exact confirmation, fresh readback, no replay, private canaries and PTY restoration at80x24/120x36')

if __name__=='__main__':fixture_proof()
