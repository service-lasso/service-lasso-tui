"""Generated Linux native Core/TUI keyboard proof. No existing state or release."""
import argparse, ast, base64, fcntl, hashlib, json, os
from pathlib import Path
import pty, re, secrets, select, shutil, struct, subprocess, sys, termios, time
import urllib.request
from native_terminal_custody import Custody, require
source = ast.parse(Path(__file__).with_name('terminal.py').read_text())
decoder = next(n for n in source.body if isinstance(n, ast.FunctionDef) and n.name == 'rendered_screen')
exec(compile(ast.Module(body=[decoder], type_ignores=[]), '<existing screen decoder>', 'exec'))

def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()

class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl):
        return None

def run(a):
    require(sys.platform == 'linux' and hasattr(os, 'pidfd_open'), 'native Linux required')
    binary, core = Path(a.binary).resolve(strict=True), Path(a.core).resolve(strict=True)
    pins = json.loads((core / 'pins.json').read_text())
    require(pins['source'] == a.core_source, 'Core source mismatch')
    require(re.fullmatch('[a-f0-9]{40}', a.tui_source) is not None, 'source pin malformed')
    require(binary.read_bytes()[:4] == b'\x7fELF', 'native executable required')
    def check_pins():
        require(digest(binary) == a.tui_sha, 'TUI binary changed')
        for name, expected in pins['participants'].items():
            require(digest(core / name) == expected, 'Core participant changed')
    check_pins()
    evidence = Path(a.evidence).absolute()
    evidence.mkdir(mode=0o700, parents=True, exist_ok=False)
    (evidence / 'generated-terminal-proof').write_text('generated-only\n')
    outcomes = []
    for cols, rows in ([(80, 24)] if a.expiry else [(80, 24), (120, 36)]):
        root = evidence / f'{cols}x{rows}'
        root.mkdir(mode=0o700)
        work, catalog = root / 'workspace', root / 'services'
        work.mkdir(mode=0o700)
        (catalog / 'demo').mkdir(parents=True, mode=0o700)
        (catalog / 'demo' / 'service.json').write_text(json.dumps(dict(id='demo', name='Demo',
            executable=str(core / 'lasso-process-fixture'), args=['pty'],
            terminal=dict(enabled=True, rows=24, cols=80))))
        admin, observer = secrets.token_hex(32), secrets.token_hex(32)
        env = dict(PATH='', HOME=str(root), USERPROFILE=str(root), XDG_CONFIG_HOME=str(root/'config'),
            XDG_STATE_HOME=str(root/'state'), TERM='xterm-256color', LANG='C.UTF-8',
            SERVICE_LASSO_API_TOKEN=admin, LASSO_OBSERVER_TOKEN=observer,
            SERVICE_LASSO_INSTANCE_REGISTRY_PATH=str(root/'instances.json'),
            SERVICE_LASSO_HOST_PORT_REGISTRY_PATH=str(root/'ports.json'))
        custody = Custody({**{n:core/n for n in pins['participants']}, 'tui':binary})
        gateway = child = None
        master = slave = None
        transcript = bytearray()
        success, stage = False, 'gateway startup'
        try:
            with (root/'gateway-stderr').open('wb') as stderr:
                gateway = subprocess.Popen([str(core/'lasso-gateway'), str(work), str(catalog),
                    str(core/'lasso-process-custodian'), str(core/'lasso-api')],
                    stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=stderr, env=env)
            custody.root(gateway.pid)
            ready, end = bytearray(), time.monotonic()+15
            while b'\n' not in ready and time.monotonic()<end:
                custody.capture()
                if select.select([gateway.stdout], [], [], .02)[0]:
                    chunk = os.read(gateway.stdout.fileno(), 4096)
                    require(chunk, 'gateway exited before readiness')
                    ready.extend(chunk)
                    require(len(ready)<=16384, 'readiness overflow')
            require(b'\n' in ready, 'readiness timed out')
            origin = json.loads(ready.split(b'\n')[0])['api']
            require(re.fullmatch(r'http://127\.0\.0\.1:[0-9]+', origin) is not None, 'unexpected origin')
            opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect)
            def request(path, body=None, headers=None):
                req = urllib.request.Request(origin+path,
                    data=None if body is None else json.dumps(body).encode(),
                    headers={'x-service-lasso-admin-token':admin,'content-type':'application/json',**(headers or {})})
                with opener.open(req, timeout=5) as response:
                    raw = response.read(98305)
                    require(len(raw)<=98304, 'response overflow')
                    value=json.loads(raw)
                    if path.startswith('/api/operator/v2/'):
                        require(response.headers['cache-control']=='no-store', 'cache policy')
                        require(value['contractVersion']=='service-lasso-operator.v2', 'contract mismatch')
                        return value['data']
                    return value
            request('/api/services/demo/start', {'confirm':True})
            custody.capture()
            terminal='/api/operator/v2/services/demo/terminal'
            before=request(terminal)
            require(before['availability']['available'], 'native terminal unavailable')
            services=[h for h in custody.held.values() if h.role=='lasso-process-fixture']
            require(len(services)==1, 'exactly one native process required')
            service=services[0]
            stage='TUI startup'
            master,slave=pty.openpty()
            fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',rows,cols,0,0))
            original=termios.tcgetattr(slave)
            tui_env={**env,'TUI_NATIVE_TOKEN':admin}
            version=subprocess.run([str(binary),'--version'],env=tui_env,capture_output=True,timeout=5)
            require(version.returncode==0 and a.tui_source.encode() in version.stdout, 'version identity mismatch')
            child=subprocess.Popen([str(binary),'--api',origin,'--token-env','TUI_NATIVE_TOKEN','--no-mouse'],
                stdin=slave,stdout=slave,stderr=slave,env=tui_env,start_new_session=True)
            custody.root(child.pid)
            def read_screen():
                custody.capture()
                if select.select([master],[],[],.03)[0]:
                    try: data=os.read(master,65536)
                    except OSError: data=b''
                    transcript.extend(data)
                    require(len(transcript)<=2097152,'PTY overflow')
                require(admin.encode() not in transcript and observer.encode() not in transcript,'credential rendered')
                return '\n'.join(rendered_screen(transcript,cols,rows))
            def wait_for(*needles):
                end=time.monotonic()+12
                while time.monotonic()<end:
                    screen=read_screen()
                    mode = needles[0] if needles[0] in ['Read-only', 'Input enabled', 'Confirm terminal input'] else None
                    current = screen.splitlines()[2].strip()
                    if all(n in screen for n in needles) and (mode is None or current.startswith(mode)):
                        return screen
                    require(child.poll() is None,'TUI exited before frame')
                raise RuntimeError('current keyboard frame unavailable')
            def elapse_until(deadline):
                # Real timers, with live custody/frame/privacy checks throughout.
                while time.monotonic()<deadline:
                    read_screen()
                    require(child.poll() is None,'TUI exited during real expiry wait')
                    service.valid()
            def send(data):
                require(child.poll() is None,'TUI exited before input')
                require(os.write(master,data)==len(data),'keyboard partial write')
            wait_for('Demo','Stack')
            send(b'\r'); wait_for('Overview')
            send(b'P'); wait_for('Lifecycle')
            send(b't'); wait_for('Read-only attachment')
            send(b'\r')
            stage='readonly attachment'
            wait_for('Read-only','Esc or Ctrl+]')
            attached_at=time.monotonic()
            send(b'not-forwarded-before-confirm')
            send(b'\x1bOQ')
            stage='explicit preview'
            wait_for('Confirm terminal input','Enter enable input')
            if a.expiry:
                stage='real preview expiry'
                elapse_until(time.monotonic()+62)
                send(b'\r')
                wait_for('Read-only','Input confirmation expired','F2 request input')
                send(b'\x1bOQ')
                wait_for('Confirm terminal input','Enter enable input')
            send(b'\r')
            stage='explicit input'
            wait_for('Input enabled','Typing/paste')
            if a.expiry:
                stage='real controller expiry'
                elapse_until(time.monotonic()+302)
                wait_for('Read-only','F2 request input')
                send(b'\x1bOQ')
                wait_for('Confirm terminal input','Enter enable input')
                send(b'\r')
                wait_for('Input enabled','Typing/paste')
            witness=f'native-ui-{cols}-{rows}-{secrets.token_hex(4)}'
            send(witness.encode()+b'\r')
            wait_for('accepted='+witness,f'size={rows-6}x{cols-2}')
            send(b'\x1bOQ'); wait_for('Read-only','F2 request input')
            if a.expiry:
                stage='real viewer expiry'
                elapse_until(attached_at+903)
                expired=wait_for('Unavailable','Esc or Ctrl+]')
                require(witness not in expired,'expired viewer retained private cells')
            stage='detach and terminal restoration'
            send(b'\x1d' if cols==120 else b'\x1b')
            wait_for('Read-only attachment')
            send(b'\x03' if cols==120 else b'q')
            end=time.monotonic()+8
            while child.poll() is None and time.monotonic()<end: read_screen()
            require(child.wait(timeout=1)==0,'TUI unsuccessful exit')
            require(termios.tcgetattr(slave)==original,'terminal settings not restored')
            service.valid()
            after=request(terminal)
            require(after['sessionId']==before['sessionId'] and after['availability']['available'],
                'detach changed native session')
            stage='independent effect and resize readback'
            viewer=request(terminal+'/attach',{})
            headers={'x-service-lasso-terminal-viewer':viewer['leaseToken']}
            output,cursor=bytearray(),0
            for _ in range(32):
                page=request(terminal+f'/output?after={cursor}',headers=headers)
                require(not page['gap'],'unexpected output gap')
                for frame in page['frames']:
                    for part in frame['dataBase64Parts']: output.extend(base64.b64decode(part,validate=True))
                require(len(output)<=262144,'independent output overflow')
                cursor=page['sequence']
                if cursor==page['latestSequence']: break
            require(output.count(('accepted='+witness).encode())==1,'input effect not exactly once')
            require(b'not-forwarded-before-confirm' not in output,'readonly typing reached process')
            require(f'size={rows-6}x{cols-2}'.encode() in output,'native geometry not observed')
            request(terminal+'/detach',{},headers)
            service.valid()
            stage='reattach and final output drain'
            # A second actual App lifetime reattaches to the original launch.
            # Existing input effects are already independently checked above.
            transcript.clear()
            child=subprocess.Popen([str(binary),'--api',origin,'--token-env','TUI_NATIVE_TOKEN','--no-mouse'],
                stdin=slave,stdout=slave,stderr=slave,env=tui_env,start_new_session=True)
            custody.root(child.pid)
            wait_for('Demo','Stack')
            send(b'\r'); wait_for('Overview')
            send(b'P'); wait_for('Lifecycle')
            send(b't'); wait_for('Read-only attachment')
            send(b'\r'); wait_for('Read-only','Esc or Ctrl+]')
            require(request(terminal)['sessionId']==before['sessionId'], 'reattach changed launch')
            service.valid()
            stage='old generation refusal and explicit fresh attachment'
            request('/api/services/demo/stop', {'confirm':True})
            end=time.monotonic()+5
            while not service.exited() and time.monotonic()<end: time.sleep(.01)
            require(service.exited(), 'stopped native process did not exit')
            request('/api/services/demo/start', {'confirm':True})
            custody.capture()
            fresh=request(terminal)
            require(fresh['availability']['available'] and fresh['sessionId']!=before['sessionId'],
                'restart did not produce a distinct native session')
            current=[h for h in custody.held.values() if h.role=='lasso-process-fixture' and not h.exited()]
            require(len(current)==1, 'exactly one replacement native process required')
            service=current[0]
            service.valid()
            refused=wait_for('Unavailable','Esc or Ctrl+]')
            require(witness not in refused, 'old private cells survived generation refusal')
            send(b'\x1b'); wait_for('Read-only attachment')
            # Retry only read-only entry during the fresh detail read. No F2,
            # enable or input is issued before positive fresh attachment.
            end=time.monotonic()+8
            while time.monotonic()<end:
                screen=read_screen()
                if screen.splitlines()[2].strip()=='Read-only' and 'Esc or Ctrl+]' in screen: break
                if 'Read-only attachment' in screen: send(b'\r')
            else: raise RuntimeError('fresh terminal entry unavailable')
            require(request(terminal)['sessionId']==fresh['sessionId'], 'fresh attachment selected wrong launch')
            send(b'\x1bOQ'); wait_for('Confirm terminal input','Enter enable input')
            send(b'\r'); wait_for('Input enabled','Typing/paste')
            stage='explicit output gap'
            send(b'burst\r')
            wait_for('Some earlier output was discarded by Core','end-burst')
            stage='final output drain'
            send(b'finish\r')
            wait_for('Closed · final output','private-final-tail-witness')
            require(service.exited(), 'final output did not retain ended native launch')
            send(b'\x1b'); wait_for('Read-only attachment')
            send(b'q')
            end=time.monotonic()+8
            while child.poll() is None and time.monotonic()<end: read_screen()
            require(child.wait(timeout=1)==0,'reattached TUI unsuccessful exit')
            require(termios.tcgetattr(slave)==original,'reattached terminal settings not restored')
            stage='observer terminal refusal'
            request('/api/services/demo/start', {'confirm':True})
            custody.capture()
            observer_session=request(terminal)
            require(observer_session['availability']['available'], 'observer negative requires live terminal')
            transcript.clear()
            child=subprocess.Popen([str(binary),'--api',origin,'--token-env','TUI_NATIVE_TOKEN','--no-mouse'],
                stdin=slave,stdout=slave,stderr=slave,env={**tui_env,'TUI_NATIVE_TOKEN':observer},start_new_session=True)
            custody.root(child.pid)
            wait_for('Demo','Stack')
            send(b'\r'); wait_for('Overview')
            send(b'P'); wait_for('Lifecycle')
            send(b't'); wait_for('Read-only attachment')
            send(b'\r'); wait_for('Unavailable','Esc or Ctrl+]')
            observer_witness='observer-must-not-reach-native'
            send(b'\x1bOQ\r'+observer_witness.encode()+b'\r')
            send(b'\x1b'); wait_for('Read-only attachment')
            send(b'q')
            end=time.monotonic()+8
            while child.poll() is None and time.monotonic()<end: read_screen()
            require(child.wait(timeout=1)==0,'observer TUI unsuccessful exit')
            require(termios.tcgetattr(slave)==original,'observer terminal settings not restored')
            viewer=request(terminal+'/attach',{})
            headers={'x-service-lasso-terminal-viewer':viewer['leaseToken']}
            page=request(terminal+'/output?after=0',headers=headers)
            require(not page['gap'] and page['sequence']==page['latestSequence'],'observer output incomplete')
            observed=b''.join(base64.b64decode(part,validate=True) for frame in page['frames'] for part in frame['dataBase64Parts'])
            require(observer_witness.encode() not in observed,'observer typing reached native process')
            request(terminal+'/detach',{},headers)
            require(request(terminal)['sessionId']==observer_session['sessionId'], 'observer changed native launch')
            stage='clean owner shutdown'
            gateway.stdin.close()
            require(gateway.wait(timeout=10)==0,'gateway unsuccessful shutdown')
            require(custody.drained(),'native actors survived shutdown')
            check_pins()
            success=True
            outcomes.append(dict(cols=cols,rows=rows,readOnly=True,explicitEnable=True,inputEffectCount=1,
                nativeResizeObserved=True,sameLiveSessionAfterDetach=True,processIdentityHeld=True,
                terminalRestored=True,cleanExit=True,capturedActorsDrained=True,
                reattachedSameSession=True,oldGenerationRefused=True,freshAttachmentExplicit=True,observerDenied=True,observerInputSuppressed=True,outputGapDisplayed=True,finalOutputDrained=True,nativeProcessExitedAfterFinish=True))
            if a.expiry:
                outcomes[-1].update(realPreviewExpiry=True,realControllerExpiry=True,
                    realViewerExpiry=True,expiredViewerCellsCleared=True,
                    freshApprovalAfterPreviewAndControllerExpiry=True)
            (evidence/f'{cols}x{rows}-receipt.json').write_text(json.dumps(outcomes[-1],indent=2)+'\n')
            shutil.rmtree(root)
        except BaseException as error:
            safe=bytes(transcript).replace(admin.encode(),b'[credential]').replace(observer.encode(),b'[credential]')
            fd=os.open(root/'failed-pty',os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
            with os.fdopen(fd,'wb') as capture: capture.write(safe)
            (root/'failure.json').write_text(json.dumps(dict(stage=stage,type=type(error).__name__)))
            raise RuntimeError(f'generated proof failed during {stage}; private root retained') from None
        finally:
            if not success:
                custody.kill()
                for process in [child,gateway]:
                    if process is not None: process.wait(timeout=5)
                custody.drained()
            custody.close()
            for fd in [master,slave]:
                if fd is not None: os.close(fd)
    receipt=dict(scope=('linux-generated-native-managed-terminal-expiry-keyboard' if a.expiry else 'linux-generated-native-managed-terminal-keyboard'),qualified=False,
        tuiSource=a.tui_source,tuiSha256=a.tui_sha,coreSource=a.core_source,participants=pins['participants'],
        cases=outcomes,otherHostsVerified=False,sshVerified=False,catalogVerified=False)
    (evidence/'receipt.json').write_text(json.dumps(receipt,indent=2)+'\n')
    print(json.dumps(receipt,separators=(',',':')))

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['binary','core','core-source','tui-source','tui-sha','evidence']:
        parser.add_argument('--'+name,required=True)
    parser.add_argument('--expiry',action='store_true')
    run(parser.parse_args())
