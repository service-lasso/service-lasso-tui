"""Linux generated native Logs keyboard proof; no existing state or release."""
import argparse, ast, base64, datetime, fcntl, hashlib, json, os, pty, re, secrets, select
from pathlib import Path
import shutil, struct, subprocess, termios, time, urllib.request
from native_terminal_custody import Custody, require

source=ast.parse(Path(__file__).with_name('terminal.py').read_text())
function=next(n for n in source.body if isinstance(n,ast.FunctionDef) and n.name=='rendered_screen')
namespace={'re':re}
exec(compile(ast.Module(body=[function],type_ignores=[]),'<retained-screen-decoder>','exec'),namespace)
rendered_screen=namespace['rendered_screen']
OSC=re.compile(rb'\x1b\]52;c;([A-Za-z0-9+/=]*)\x07')
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self,*args): return None

def digest(path):return hashlib.sha256(Path(path).read_bytes()).hexdigest()
def run(a):
    os.umask(0o077)
    require(all(re.fullmatch(r'[a-f0-9]{40}',value) for value in [a.driver_source,a.tui_source,a.core_source]),'source identity malformed')
    require(all(re.fullmatch(r'[a-f0-9]{64}',value) for value in [a.tui_sha,a.fixture_sha]),'image identity malformed')
    directory=Path(__file__).resolve().parent
    dependency_paths=[Path(__file__).resolve(),directory/'native_terminal_custody.py',directory/'terminal.py',directory/'fixtures'/'log_source.rs']
    dependencies={str(path.relative_to(directory)):digest(path) for path in dependency_paths}
    binary,core,fixture=map(lambda p:Path(p).resolve(strict=True),[a.binary,a.core,a.fixture])
    require(digest(binary)==a.tui_sha and digest(fixture)==a.fixture_sha,'participant hash mismatch')
    pins=json.loads((core/'pins.json').read_text())
    require(pins['source']==a.core_source,'Core source mismatch')
    for name,sha in pins['participants'].items():require(digest(core/name)==sha,'Core image mismatch')
    evidence=Path(a.evidence).absolute();evidence.mkdir(mode=0o700)
    outcomes=[]
    for cols,rows in [(80,24),(120,36)]:
        root=evidence/f'private-{cols}x{rows}';root.mkdir(mode=0o700)
        (root/'generated-logs-proof').write_text('generated-rust389-logs\n')
        catalog=root/'catalog';catalog.mkdir();service_root=catalog/'demo';service_root.mkdir()
        (service_root/'service.json').write_text(json.dumps(dict(id='demo',name='Logs Fixture',executable=str(fixture))))
        work=root/'work';work.mkdir();admin,observer=secrets.token_hex(32),secrets.token_hex(32)
        env=dict(PATH='',HOME=str(root),USERPROFILE=str(root),XDG_CONFIG_HOME=str(root/'config'),XDG_STATE_HOME=str(root/'state'),TERM='xterm-256color',LANG='C.UTF-8',SERVICE_LASSO_API_TOKEN=admin,LASSO_OBSERVER_TOKEN=observer,SERVICE_LASSO_INSTANCE_REGISTRY_PATH=str(root/'instances.json'),SERVICE_LASSO_HOST_PORT_REGISTRY_PATH=str(root/'ports.json'))
        custody=Custody({**{n:core/n for n in pins['participants']},'tui':binary,'logs-fixture':fixture})
        gateway=child=None;master=slave=None;transcript=bytearray();success=False;stage='gateway startup'
        try:
            with (root/'gateway-stderr').open('wb') as stderr:
                gateway=subprocess.Popen([str(core/'lasso-gateway'),str(work),str(catalog),str(core/'lasso-process-custodian'),str(core/'lasso-api')],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=stderr,env=env)
            custody.root(gateway.pid);ready=bytearray();end=time.monotonic()+15
            while b'\n' not in ready and time.monotonic()<end:
                custody.capture()
                if select.select([gateway.stdout],[],[],.02)[0]:
                    chunk=os.read(gateway.stdout.fileno(),4096);require(chunk,'gateway exited before readiness');ready.extend(chunk);require(len(ready)<=16384,'readiness overflow')
            require(b'\n' in ready,'readiness timeout');origin=json.loads(ready.split(b'\n')[0])['api'];require(re.fullmatch(r'http://127\.0\.0\.1:[0-9]+',origin) is not None,'unexpected origin')
            opener=urllib.request.build_opener(urllib.request.ProxyHandler({}),NoRedirect)
            def request(path,body=None):
                req=urllib.request.Request(origin+path,data=None if body is None else json.dumps(body).encode(),headers={'x-service-lasso-admin-token':admin,'content-type':'application/json'})
                with opener.open(req,timeout=5) as response:
                    raw=response.read(98305);require(len(raw)<=98304,'response overflow');value=json.loads(raw)
                    if path.startswith('/api/operator/v2/'):
                        require(response.headers['cache-control']=='no-store','cache policy');require(value['contractVersion']=='service-lasso-operator.v2','contract mismatch');return value['data']
                    return value
            stage='generated service launch';request('/api/services/demo/start',{'confirm':True})
            end=time.monotonic()+10
            while time.monotonic()<end:
                custody.capture();live=[h for h in custody.held.values() if h.role=='logs-fixture' and not h.exited()]
                if live:break
                time.sleep(.02)
            require(len(live)==1,'generated service identity unavailable');service=live[0]
            stage='native log DTO';page=request('/api/operator/v2/services/demo/logs?limit=25&stream=combined')
            require(page['rows'] and all(r['serviceId']=='demo' for r in page['rows']),'native Logs missing')
            master,slave=pty.openpty();fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',rows,cols,0,0));original=termios.tcgetattr(slave)
            tui_env={**env,'TUI_LOGS_TOKEN':admin}
            version=subprocess.run([str(binary),'--version'],env=tui_env,capture_output=True,timeout=5);require(version.returncode==0 and re.fullmatch(rb'[^ \n]+ '+a.tui_source.encode()+rb'\n',version.stdout) is not None,'version identity mismatch')
            child=subprocess.Popen([str(binary),'--api',origin,'--token-env','TUI_LOGS_TOKEN','--no-mouse'],stdin=slave,stdout=slave,stderr=slave,env=tui_env,start_new_session=True);custody.root(child.pid)
            def read_screen():
                custody.capture();service.valid()
                if select.select([master],[],[],.03)[0]:
                    try:data=os.read(master,65536)
                    except OSError:data=b''
                    transcript.extend(data);require(len(transcript)<=2097152,'PTY overflow')
                require(admin.encode() not in transcript and observer.encode() not in transcript,'credential rendered')
                return '\n'.join(rendered_screen(OSC.sub(b'',transcript),cols,rows))
            def wait_for(*needles,absent=None):
                end=time.monotonic()+12
                while time.monotonic()<end:
                    screen=read_screen()
                    if all(n in screen for n in needles) and (absent is None or absent not in screen):return screen
                    require(child.poll() is None,'TUI exited before frame')
                raise RuntimeError('current keyboard frame unavailable')
            def send(data):require(child.poll() is None,'TUI exited before input');require(os.write(master,data)==len(data),'keyboard partial write')
            stage='Logs selection';wait_for('Stack','Logs Fixture');send(b'l');wait_for('Enter Focus','generated line')
            send(b'\r');wait_for('Focused Logs','generated line')
            stage='local query';send(b'/gl\r');wait_for('Paused','matches','/ gl')
            before=len(OSC.findall(transcript));send(b'/y\x1b');wait_for('Focused Logs');require(len(OSC.findall(transcript))==before,'editor emitted clipboard')
            # Clear the local query without changing the Core source search.
            send(b'/\x15\r');wait_for('0 matches')
            stage='stdout wrap';send(b's');wait_for('demo · stdout · Paused','WARN generated line');send(b'w');wait_for('tail-');send(b'w');wait_for('Focused Logs',absent='tail-')
            stage='timestamps';send(b'T');wait_for('Focused Logs');send(b'T');wait_for('Focused Logs')
            stage='stderr and combined';send(b's');wait_for('demo · stderr · Paused','ERROR generated line');send(b's');wait_for('demo · combined · Paused','generated line')
            stage='copy sequence';send(b'y');wait_for('Clipboard sequence emitted');matches=OSC.findall(transcript);require(len(matches)==before+1,'clipboard emission count')
            copied=base64.b64decode(matches[-1],validate=True).decode();current=request('/api/operator/v2/services/demo/logs?limit=25&stream=combined');require(copied in [r['text'].replace('\r',r'\r').replace('\n',r'\n') for r in current['rows']],'clipboard not selected native data')
            stage='follow';send(b'f');wait_for('Following');send(b'f');wait_for('Paused')
            if cols==80:
                stage='real snapshot expiry';current=request('/api/operator/v2/services/demo/logs?limit=25&stream=combined')
                remaining=(datetime.datetime.fromisoformat(current['expiresAt'].replace('Z','+00:00'))-datetime.datetime.now(datetime.timezone.utc)).total_seconds()
                require(0<=remaining<=65,'unexpected log snapshot expiry')
                until=time.monotonic()+remaining+2
                while time.monotonic()<until:read_screen();require(child.poll() is None,'TUI exited during expiry wait')
                count=len(OSC.findall(transcript));send(b'y');wait_for('Logs unavailable');require(len(OSC.findall(transcript))==count,'expired source emitted clipboard')
            stage='return and exit';send(b'\x1b');wait_for('Enter Focus');send(b'q');require(child.wait(timeout=5)==0,'TUI unsuccessful exit');require(termios.tcgetattr(slave)==original,'terminal modes not restored');service.valid()
            stage='owner shutdown';gateway.stdin.close();require(gateway.wait(timeout=10)==0,'gateway unsuccessful shutdown');require(custody.drained(),'captured actors survived shutdown')
            require(digest(binary)==a.tui_sha and digest(fixture)==a.fixture_sha,'participant changed');
            for name,sha in pins['participants'].items():require(digest(core/name)==sha,'Core image changed')
            outcome=dict(size=f'{cols}x{rows}',nativeLogs=True,localQuery=True,editorCopyRefused=True,stdoutWrap=True,streamSelection=True,copySequenceEmitted=True,copyMatchedEscapedNativeRow=True,clipboardContentsVerified=False,realExpiryTested=cols==80,expiredCopyRefused=True if cols==80 else None,followPaused=True,terminalRestored=True,capturedActorsDrained=True,roles=sorted(h.role for h in custody.held.values()))
            outcomes.append(outcome);(evidence/f'{cols}x{rows}-receipt.json').write_text(json.dumps(outcome,indent=2)+'\n');require((root/'generated-logs-proof').read_text()=='generated-rust389-logs\n','generated marker changed');success=True;shutil.rmtree(root)
        except BaseException as error:
            safe=bytes(transcript).replace(admin.encode(),b'[credential]').replace(observer.encode(),b'[credential]')
            with (root/'failed-pty').open('xb') as capture:capture.write(safe)
            (root/'failure.json').write_text(json.dumps(dict(stage=stage,type=type(error).__name__)))
            raise RuntimeError(f'generated Logs proof failed during {stage}; private root retained') from None
        finally:
            if not success:
                custody.kill()
                for process in [child,gateway]:
                    if process is not None:
                        try:process.wait(timeout=5)
                        except subprocess.TimeoutExpired:
                            process.kill();process.wait(timeout=5)
                require(custody.drained(),'failed proof participants survived cleanup')
            custody.close()
            for fd in [master,slave]:
                if fd is not None:os.close(fd)
    for path in dependency_paths:require(digest(path)==dependencies[str(path.relative_to(directory))],'controller dependency changed')
    receipt=dict(scope='linux-generated-native-logs-keyboard',qualified=False,driverSource=a.driver_source,dependencies=dependencies,tuiSource=a.tui_source,tuiSha256=a.tui_sha,coreSource=a.core_source,participants=pins['participants'],fixtureSha256=a.fixture_sha,cases=outcomes,otherHostsVerified=False,sshVerified=False,currentCombinedCorePrivacyQualified=False)
    (evidence/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n');print(json.dumps(receipt,separators=(',',':')))
if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['binary','core','core-source','driver-source','tui-source','tui-sha','fixture','fixture-sha','evidence']:parser.add_argument('--'+name,required=True)
    run(parser.parse_args())
