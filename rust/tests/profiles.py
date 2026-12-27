"""Native profile/OAuth/TLS and local-retirement proof. Generated loopback fixtures only."""
import datetime as dt
import fcntl
import json
import os
from pathlib import Path
import pty
import select
import signal
import ssl
import struct
import subprocess
import sys
import tempfile
import termios
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from urllib.parse import urlsplit

BINARY = str(Path(sys.argv[1]).resolve(strict=True))
TOKENS = {'a': 'private-profile-a-canary', 'b': 'private-profile-b-canary'}
ERROR = 'private-response-canary-never-render'
os.umask(0o077)


def envelope(data):
    return dict(contractVersion='service-lasso-operator.v2', requestId='fixture',
                generatedAt=dt.datetime.now(dt.timezone.utc).isoformat(timespec='milliseconds').replace('+00:00', 'Z'), data=data)


def document(path, identity):
    if path.endswith('/discovery'):
        return envelope(dict(metadataRevision='rev', modelEpoch='epoch', supportedJourneys=['overview'], mutationSemantics='unavailable',
            limits=dict(requestBytes=65536,responseBytes=262144,errorBytes=8192,depth=16,totalValues=8192,propertyNameBytes=128,
                        publicStringBytes=4096,idBytes=128,summaryBytes=512,displayNameBytes=256,descriptionBytes=1024,pageRows=100,contextBytes=4096),
            capabilities=[dict(id='read_overview',availability=dict(supported=True,available=True,reasonCode=None),requiredProfile='observer',
                               requiredScopes=['service-lasso:read'],confirmationPolicy='none',bindingRequirements=[])]))
    if path.endswith('/reconciliation-context'):
        return dict(contractVersion='service-lasso-durable-reconciliation-context.v1',
                    context={key+'Binding': 'slrc_'+identity*64 for key in ['instance','workspace','actor','client']})
    if path.endswith('/services'):
        row=dict(serviceId='profile-'+identity,displayName='Profile '+identity,description='Isolated profile fixture',definitionRevision='rev',
                 generation='gen',modelEpoch='epoch',installed='yes',configured='yes',running='yes',healthStatus='unknown',updateStatus='not_checked',
                 inboxUnread=None,queuePending=None,capabilityIds=[])
        return envelope(dict(snapshotId='snap',sourceRevision='rev',rows=[row],nextCursor=None,truncated=False,
                             expiresAt=(dt.datetime.now(dt.timezone.utc)+dt.timedelta(minutes=5)).isoformat(timespec='milliseconds').replace('+00:00','Z')))
    return None


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        server = self.server
        local = self.headers.get('x-service-lasso-admin-token', '')
        bearer = self.headers.get('Authorization', '')
        expected = TOKENS[server.identity]
        authorized = (bearer == 'Bearer '+expected and not local) if server.oauth else (local == expected and not bearer)
        server.calls.append((urlsplit(self.path).path, authorized))
        server.leaked |= any(token in local+bearer for key,token in TOKENS.items() if key != server.identity)
        status, data = 200, document(urlsplit(self.path).path, server.identity)
        if not authorized:
            status, data = 401, dict(error=dict(code='private',message=ERROR))
        elif server.redirect:
            self.send_response(302)
            self.send_header('Location', server.redirect)
            self.end_headers()
            return
        elif data is None:
            status, data = 404, {}
        body = json.dumps(data).encode()
        self.send_response(status)
        self.send_header('Content-Type', 'application/json')
        self.send_header('Content-Length', str(len(body)))
        self.end_headers()
        self.wfile.write(body)


def serve(identity, oauth=False, certificate=None):
    server = ThreadingHTTPServer(('127.0.0.1', 0), Handler)
    server.daemon_threads = True
    server.identity,server.oauth,server.calls,server.leaked,server.redirect = identity,oauth,[],False,None
    if certificate:
        context=ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
        context.load_cert_chain(*certificate)
        server.socket=context.wrap_socket(server.socket,server_side=True)
    thread=threading.Thread(target=server.serve_forever,daemon=True)
    thread.start()
    return server,thread


class Session:
    def __init__(self, args, extra=None):
        assert sys.platform=="linux", "owned XDG custody proof requires Linux"
        self.config_root=Path(tempfile.mkdtemp(prefix="lasso-owned-profile-config-"))
        self.master,self.slave=pty.openpty()
        fcntl.ioctl(self.slave,termios.TIOCSWINSZ,struct.pack('HHHH',40,140,0,0))
        self.before=termios.tcgetattr(self.slave)
        env=dict(os.environ,PATH='',TERM='xterm-256color',TOKEN_A=TOKENS['a'],TOKEN_B=TOKENS['b'],XDG_CONFIG_HOME=str(self.config_root),APPDATA=str(self.config_root))
        for key in ['SERVICE_LASSO_API_URL','SERVICE_LASSO_API_PROFILE','SERVICE_LASSO_API_TOKEN_ENV','SERVICE_LASSO_CONNECTIONS_CONFIG','SERVICE_LASSO_API_TOKEN','SSL_CERT_FILE','SSL_CERT_DIR']:
            env.pop(key,None)
        if extra:env.update(extra)
        self.proc=subprocess.Popen([BINARY,*args],stdin=self.slave,stdout=self.slave,stderr=self.slave,env=env)
        self.data=bytearray()

    def pump(self, seconds=.1):
        end=time.monotonic()+seconds
        while time.monotonic()<end:
            if select.select([self.master],[],[],min(.05,max(0,end-time.monotonic())))[0]:
                self.data.extend(os.read(self.master,65536))
        assert all(token.encode() not in self.data for token in [*TOKENS.values(),ERROR,'wrong-private-token']), 'private material rendered'

    def wait(self, predicate, seconds=12):
        end=time.monotonic()+seconds
        while time.monotonic()<end:
            self.pump()
            if predicate():return
            assert self.proc.poll() is None, 'native client exited before expected state'
        raise AssertionError('native profile expectation not observed')

    def text(self, needle):
        self.wait(lambda:needle.encode() in self.data)

    def send(self, data):
        os.write(self.master,data)
        self.pump(.15)

    def close(self):
        try:
            self.send(b'\x03')
            assert self.proc.wait(timeout=10)==0
            self.pump()
            assert termios.tcgetattr(self.slave)==self.before, 'terminal modes not restored'
            assert b'\x1b[?1049l' in self.data, 'alternate screen not restored'
        finally:
            if self.proc.poll() is None:self.proc.kill();self.proc.wait()
            os.close(self.master);os.close(self.slave)


def inventory_calls(server):
    return sum(path.endswith('/services') for path,_ in server.calls)


with tempfile.TemporaryDirectory(prefix='lasso-native-profiles-') as directory:
    root=Path(directory)
    servers=[]
    try:
        a,at=serve('a');b,bt=serve('b',oauth=True)
        servers.extend([(a,at),(b,bt)])
        profiles=root/'connections.json'
        config=dict(defaultProfile='a',profiles=dict(a=dict(url=f'http://127.0.0.1:{a.server_port}',tokenEnv='TOKEN_A'),
                    b=dict(url=f'http://127.0.0.1:{b.server_port}',tokenEnv='TOKEN_B',authMode='oauth-bearer',scopes=['service-lasso:read'])))
        profiles.write_text(json.dumps(config));original=profiles.read_bytes()
        s=Session(['--connections',str(profiles),'--no-mouse'])
        try:
            s.wait(lambda:inventory_calls(a)>0);s.text('profile-a')
            s.send(b'\x1bOQ');s.send(b'\x1bc')  # Instances, then its scoped Alt+C.
            s.wait(lambda:inventory_calls(b)>0)
            s.pump(.3);before=len(a.calls);s.pump(2.3)
            assert len(a.calls)==before, 'retired profile kept issuing requests'
            s.send(b'\x1b[21~');s.text('Session retired locally')
            s.pump(.3);before=len(b.calls);s.pump(2.3)
            assert len(b.calls)==before, 'logout kept issuing requests'
            s.send(b'\r');s.text('fresh credential')
            assert len(b.calls)==before, 'logout reused an environment credential implicitly'
            s.send(b'\t');s.send(b'\x1b[200~'+TOKENS['b'].encode()+b'\x1b[201~');s.send(b'\r')
            s.wait(lambda:len(b.calls)>before and inventory_calls(b)>1)
            assert not a.leaked and not b.leaked
        finally:s.close()
        assert profiles.read_bytes()==original, 'profile file was changed'

        # Refused authentication bodies stay off screen and support a fresh login.
        s=Session(['--connect','--api',f'http://127.0.0.1:{a.server_port}','--no-mouse'])
        try:
            s.text('Connect to Service Lasso');s.send(b'\t');s.send(b'wrong-private-token');s.send(b'\r')
            s.text('Authentication refused')
            s.send(b'\t');s.send(TOKENS['a'].encode());s.send(b'\r')
            before=inventory_calls(a);s.wait(lambda:inventory_calls(a)>before)
        finally:s.close()

        # Verified TLS uses a generated process-local trust file, never host trust.
        def openssl(*args):
            subprocess.run(['openssl',*args],cwd=root,check=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
        openssl('req','-x509','-newkey','rsa:2048','-nodes','-keyout','ca.key','-out','ca.pem','-days','1','-subj','/CN=Native profile fixture root')
        openssl('req','-newkey','rsa:2048','-nodes','-keyout','server.key','-out','server.csr','-subj','/CN=localhost')
        (root/'extensions').write_text('subjectAltName=DNS:localhost\nbasicConstraints=critical,CA:FALSE\nkeyUsage=critical,digitalSignature,keyEncipherment\nextendedKeyUsage=serverAuth\n')
        openssl('x509','-req','-in','server.csr','-CA','ca.pem','-CAkey','ca.key','-CAcreateserial','-out','server.pem','-days','1','-extfile','extensions')
        tls,tt=serve('b',oauth=True,certificate=(root/'server.pem',root/'server.key'));servers.append((tls,tt))
        config['profiles']['tls']=dict(url=f'https://localhost:{tls.server_port}',tokenEnv='TOKEN_B',authMode='oauth-bearer',scopes=['service-lasso:read'])
        profiles.write_text(json.dumps(config));tls_original=profiles.read_bytes()
        s=Session(['--connections',str(profiles),'--profile','tls','--no-mouse'],{'SSL_CERT_FILE':str(root/'ca.pem')})
        try:s.wait(lambda:inventory_calls(tls)>0);s.text('profile-b')
        finally:s.close()
        before=len(tls.calls)
        s=Session(['--connect','--api',f'https://localhost:{tls.server_port}','--no-mouse'],
                  {'SSL_CERT_FILE':str(root/'ca.pem'),'SERVICE_LASSO_API_TOKEN':TOKENS['a']})
        try:
            s.text('Connect to Service Lasso');s.send(b'\x1bOS');s.send(b'\r');s.text('fresh credential')
            assert len(tls.calls)==before, 'authentication mode change reused another credential'
            s.send(b'\t');s.send(TOKENS['b'].encode());s.send(b'\r');s.wait(lambda:inventory_calls(tls)>1)
            s.send(b'\x1b[21~');s.text('Session retired locally');before=inventory_calls(tls)
            s.send(b'\t');s.send(TOKENS['b'].encode());s.send(b'\r');s.wait(lambda:inventory_calls(tls)>before)
        finally:s.close()
        before=len(tls.calls)
        s=Session(['--connections',str(profiles),'--profile','tls','--no-mouse'])
        try:s.text('Core inventory unavailable');s.pump(.3);assert len(tls.calls)==before
        finally:s.close()
        s=Session(['--connections',str(profiles),'--profile','tls','--api',f'https://127.0.0.1:{tls.server_port}','--no-mouse'],{'SSL_CERT_FILE':str(root/'ca.pem')})
        try:s.text('Core inventory unavailable');s.pump(.3);assert len(tls.calls)==before
        finally:s.close()
        assert profiles.read_bytes()==tls_original

        # Redirects cannot forward the selected profile credential to another origin.
        before=len(b.calls);a.redirect=f'http://127.0.0.1:{b.server_port}/api/operator/v2/discovery'
        s=Session(['--connections',str(profiles),'--profile','a','--no-mouse'])
        try:s.text('Invalid Core inventory response');s.pump(.3);assert len(b.calls)==before
        finally:s.close()
        a.redirect=None
        assert all(not server.leaked for server,_ in servers)
    finally:
        for server,thread in servers:server.shutdown();thread.join();server.server_close()
print('PASS native profiles, per-origin OAuth, local logout/reauthentication, verified TLS/refusals, redirect isolation and privacy')
