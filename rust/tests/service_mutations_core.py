"""Exact local Core/native-TUI integration. Requires explicit normally landed binaries."""
import hashlib,http.client,json,os,select,shutil,subprocess,sys,tempfile,threading,time
from pathlib import Path
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from types import SimpleNamespace
from service_mutations import Session,TOKEN
BINARY=Path(sys.argv[1]).resolve(strict=True)
CORE=Path(sys.argv[2]).resolve(strict=True)
EXPECTED=sys.argv[3]
assert (CORE.parent/'revision').read_text().strip()==EXPECTED
root=Path(tempfile.mkdtemp(prefix='sl-tui374-core-'))
root.chmod(0o700)
work=root/'workspace';services=root/'services';service=services/'demo';service.mkdir(parents=True)
private='private-owned-config-content-canary'
(service/'service.json').write_text(json.dumps(dict(id='demo',name='Mutation integration demo',executable=str(CORE/'lasso-process-fixture'),args=['sleep'],config=dict(files=[dict(path='runtime/proof.txt',content=private)]))))
env={'PATH':'','SERVICE_LASSO_API_TOKEN':TOKEN,'LASSO_OBSERVER_TOKEN':'isolated-observer-token-000000000000000'}
subprocess.run([str(CORE/'state-fixture'),str(work),'create'],env=env,check=True,capture_output=True)
stderr=(root/'gateway-stderr.log').open('wb')
owner=subprocess.Popen([str(CORE/'lasso-gateway'),str(work),str(services),str(CORE/'lasso-process-custodian'),str(CORE/'lasso-api')],env=env,stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr)
relay=None;thread=None;session=None;confirmed=False
try:
 assert select.select([owner.stdout],[],[],20)[0],'Core gateway readiness timed out'
 ready=json.loads(owner.stdout.readline());host=ready['api'].split('://',1)[1]
 calls=[];plans=[]
 class Relay(BaseHTTPRequestHandler):
  def log_message(self,*_):pass
  def forward(self):
   assert self.path.startswith('/api/operator/v2/') and self.headers.get('x-service-lasso-admin-token')==TOKEN
   size=int(self.headers.get('Content-Length','0'));assert 0<=size<=65536
   body=self.rfile.read(size) if size else None
   headers={'x-service-lasso-admin-token':TOKEN}
   if body is not None:headers['content-type']='application/json'
   connection=http.client.HTTPConnection(host,timeout=15)
   try:
    connection.request(self.command,self.path,body,headers);response=connection.getresponse();raw=response.read(262145);assert len(raw)<=262144
    calls.append((self.command,self.path,response.status))
    if self.command=='POST' and self.path.endswith('/preview') and response.status==200:plans.append(json.loads(raw)['data'])
    self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
   finally:connection.close()
  do_GET=forward
  do_POST=forward
 relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True
 thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start()
 # Native client speaks directly through a controlled loopback observation relay;
 # this does not manufacture successful Core replies or mutate requests.
 session=Session(SimpleNamespace(server_port=relay.server_port),(80,24))
 session.text('demo');session.send(b'\x1b[19~');session.text('Configure');session.send(b'c')
 session.wait(lambda:len(plans)==1);plan=plans[0];assert plan['actionId']=='service_configure' and plan['effects']==['materialize_config']
 session.text(plan['confirmation']['phraseKey']);session.send(b'\r')
 assert not any(method=='POST' and path.endswith('/execute') for method,path,_ in calls)
 session.send(b'\x1b[200~'+plan['confirmation']['phraseKey'].encode()+b'\x1b[201~\r')
 session.text('succeeded');session.text('Fresh Core inventory')
 execute_count=sum(method=='POST' and path.endswith('/execute') for method,path,_ in calls);assert execute_count==1
 files=list((work/'.service-lasso/native-state/services/run/demo').glob('*/runtime/proof.txt'))
 assert len(files)==1 and files[0].read_text()==private
 assert private.encode() not in session.data
 session.send(b'\x1b');before=len(plans);session.send(b'\x1b[19~');session.send(b'R');session.text('Action unavailable');session.pump(.4)
 assert len(plans)==before and sum(method=='POST' and path.endswith('/execute') for method,path,_ in calls)==1,'unsupported reload dispatched'
 # Check the actual source reason, without adding a mutation or substituting a grant.
 connection=http.client.HTTPConnection(host,timeout=10);connection.request('GET','/api/operator/v2/services/demo/lifecycle-availability',headers={'x-service-lasso-admin-token':TOKEN});response=connection.getresponse();data=json.loads(response.read())['data'];connection.close()
 reload=next(row for row in data['mutationBindings'] if row['actionId']=='service_reload')
 assert reload['availability']==dict(supported=True,available=False,reasonCode='source_unavailable') and reload['expectedRevision'] is None
 session.close();session=None
 relay.shutdown();thread.join();relay.server_close();relay=None
 owner.stdin.close();assert owner.wait(timeout=15)==0;confirmed=True
 print(json.dumps(dict(coreRevision=EXPECTED,tuiExecutableSHA256=hashlib.sha256(BINARY.read_bytes()).hexdigest(),configureActualFile=True,configureExecutePosts=execute_count,typedConfirmation=True,freshReadback=True,reloadRefused=True,reloadReason='source_unavailable',liveUserWrites=False,confirmedOwnerShutdown=True)))
finally:
 cleanup_errors=[]
 if session is not None:
  try:session.close()
  except BaseException:cleanup_errors.append('native client cleanup')
 if relay is not None:
  try:relay.shutdown();thread.join();relay.server_close()
  except BaseException:cleanup_errors.append('observation relay cleanup')
 if owner.poll() is None:
  if not owner.stdin.closed:owner.stdin.close()
  try:confirmed=owner.wait(timeout=15)==0
  except subprocess.TimeoutExpired:confirmed=False
 else:confirmed=owner.returncode==0
 stderr.close()
 if confirmed:shutil.rmtree(root)
 else:print('Unconfirmed Core shutdown pid='+str(owner.pid)+'; retained owned evidence '+str(root),file=sys.stderr)
 if cleanup_errors:raise RuntimeError(', '.join(cleanup_errors))
