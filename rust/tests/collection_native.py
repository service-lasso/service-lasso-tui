"""Read-only Explorer keyboard against an explicitly supplied generated native fixture."""
import http.client,json,os,threading,sys
from http.server import BaseHTTPRequestHandler,ThreadingHTTPServer
from urllib.parse import urlsplit
from service_mutations import Session
from pty_screen import rendered_screen
assert len(sys.argv)==3 and sys.argv[2] in ['broker','security','mcp','network','routes']
kind=sys.argv[2];origin=os.environ.pop('FLEET_TEST_ORIGIN');token=os.environ.pop('FLEET_TEST_ADMIN_TOKEN')
url=urlsplit(origin);assert url.scheme=='http' and url.hostname=='127.0.0.1' and url.port and not url.path
columns=int(os.environ.pop('EXPLORER_TEST_COLUMNS','80'));rows=int(os.environ.pop('EXPLORER_TEST_ROWS','24'));assert (columns,rows) in [(80,24),(120,36)]
route={'broker':'secrets-broker','security':'security','mcp':'mcp','network':'network','routes':'routes'}[kind];shortcut={'broker':b'B','security':b'S','mcp':b'M','network':b'N','routes':b'R'}[kind]
calls=[];observed=[];writes=[]
class Relay(BaseHTTPRequestHandler):
 def log_message(self,*_):pass
 def do_GET(self):
  assert self.path.startswith('/api/operator/v2/') and self.headers.get('x-service-lasso-admin-token')==token
  connection=http.client.HTTPConnection(url.hostname,url.port,timeout=10)
  try:
   connection.request('GET',self.path,headers={'x-service-lasso-admin-token':token});response=connection.getresponse();raw=response.read(262145);assert len(raw)<=262144
   calls.append((self.path,response.status))
   if self.path.split('?')[0]=='/api/operator/v2/'+route and response.status==200:
    if 'cursor=' not in self.path:observed.clear()
    observed.extend(json.loads(raw)['data']['rows'])
   self.send_response(response.status);self.send_header('Content-Type','application/json');self.send_header('Content-Length',str(len(raw)));self.end_headers();self.wfile.write(raw)
  finally:connection.close()
 def do_POST(self):
  writes.append((self.command,self.path));self.send_error(500,'read-only fixture')
 do_PATCH=do_POST
 do_PUT=do_POST
 do_DELETE=do_POST
relay=ThreadingHTTPServer(('127.0.0.1',0),Relay);relay.daemon_threads=True;thread=threading.Thread(target=relay.serve_forever,daemon=True);thread.start();session=None
try:
 session=Session(relay,(columns,rows),token=token);session.text('Current');session.send(b'6' if kind in ['network','routes'] else b'7');session.pump(.2);session.send(shortcut)
 session.wait(lambda:bool(observed));session.pump(.3)
 if kind=='broker':
  assert len(observed)==1 and observed[0]['ref']=='services/demo/runtime/DEMO_TOKEN' and observed[0]['status']=='present'
  session.wait(lambda:'services/demo/runtime/DEMO_TOKEN' in ''.join(line.split('│')[-2].strip() for line in rendered_screen(session.data,*session.size) if line.count('│')>=4));session.text('present')
 else:
  label={'security':'Security','mcp':'MCP','network':'Network','routes':'Routes'}[kind]
  session.wait(lambda:f'{label} · {len(observed)+(1 if kind=="network" else 0)}' in '\n'.join(rendered_screen(session.data,*session.size)))
  assert observed and all('rowId' in row for row in observed)
  if kind in ['network','routes']:
   assert len(observed)==30 and all(row['serviceId']=='api' and (row['allocated'] is True if kind=='network' else row['state']=='active') for row in observed)
   session.text('allocated' if kind=='network' else 'active')
 assert not writes
 count=len(observed);session.send(b'1');session.text('Current');assert len(observed)==count
 session.close();session=None
 assert not writes
 print(json.dumps(dict(explorer=kind,count=count,rows=[dict(id=row['ref'] if kind=='broker' else row['rowId']) for row in observed],projectionOnly=True,effectsVerified=False,nativeKeyboard=True,terminalRestored=True,columns=columns,rowsHigh=rows)))
except BaseException:
 if session is not None:
  assert token.encode() not in session.data
  print(json.dumps(dict(calls=calls,screenTail='\n'.join(rendered_screen(session.data,*session.size)))),file=sys.stderr)
 raise
finally:
 try:
  if session is not None:session.close()
 finally:relay.shutdown();thread.join();relay.server_close()
