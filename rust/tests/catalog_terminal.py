"""Linux catalog UI child; calling generated fixture owns Core/service custody."""
import argparse, ast, fcntl, hashlib, json, os
from pathlib import Path
import pty, re, select, shutil, struct, subprocess, sys, tempfile, termios, time
import urllib.request
from native_terminal_custody import Custody, require
source=ast.parse(Path(__file__).with_name('terminal.py').read_text())
decoder=next(n for n in source.body if isinstance(n,ast.FunctionDef) and n.name=='rendered_screen')
exec(compile(ast.Module(body=[decoder],type_ignores=[]),'<existing screen decoder>','exec'))
class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, req, fp, code, msg, headers, newurl): return None

def digest(path): return hashlib.sha256(Path(path).read_bytes()).hexdigest()

def run(a):
    require(sys.platform=='linux' and hasattr(os,'pidfd_open'),'Linux pidfd required')
    require(Path(a.binary).is_absolute(),'absolute TUI path required')
    binary=Path(a.binary).resolve(strict=True)
    require(re.fullmatch('[a-f0-9]{40}',a.revision) is not None,'revision pin malformed')
    require(digest(binary)==a.sha256,'TUI pin mismatch')
    origin=os.environ['TERMINAL_UI_TEST_ORIGIN']
    token=os.environ['TERMINAL_UI_TEST_ADMIN_TOKEN']
    service=os.environ['TERMINAL_UI_TEST_SERVICE']
    require(service=='echo-tui','explicit catalog Echo required')
    require(re.fullmatch(r'http://127\.0\.0\.1:[0-9]+',origin) is not None,'generated loopback required')
    require(0<len(token)<=8192 and token.isascii() and not any(c.isspace() for c in token),'credential malformed')
    raw_scratch=Path(os.environ['TERMINAL_UI_TEST_SCRATCH'])
    require(raw_scratch.is_absolute(),'absolute generated scratch required')
    require(not raw_scratch.is_symlink() and raw_scratch.is_dir(),'generated scratch required')
    scratch=raw_scratch.resolve(strict=True)
    info=scratch.stat()
    require(info.st_uid==os.getuid() and info.st_mode & 0o777==0o700,'private owned scratch required')
    require(not (scratch/'generated-catalog-ui').is_symlink(),'regular generated marker required')
    require((scratch/'generated-catalog-ui').read_bytes()==b'generated-catalog-ui-v1\n','generated marker required')
    result=Path(a.result)
    require(result.is_absolute(),'absolute result required')
    require(result.parent==scratch and not result.exists(),'new result in scratch required')
    opener=urllib.request.build_opener(urllib.request.ProxyHandler({}),NoRedirect)
    def metadata():
        req=urllib.request.Request(origin+'/api/operator/v2/services/echo-tui/terminal',
            headers={'x-service-lasso-admin-token':token})
        with opener.open(req,timeout=5) as response:
            raw=response.read(98305)
            require(len(raw)<=98304 and response.headers['cache-control']=='no-store','bounded private metadata required')
            value=json.loads(raw)
            require(value['contractVersion']=='service-lasso-operator.v2','contract mismatch')
            data=value['data']
            require(data['serviceId']==service and data['availability']['available'],'live catalog terminal required')
            return data
    cases=[]
    for cols,rows in [(80,24),(120,36)]:
        root=Path(tempfile.mkdtemp(prefix=f'ui-{cols}-{rows}-',dir=scratch))
        env=dict(PATH='',HOME=str(root),USERPROFILE=str(root),XDG_CONFIG_HOME=str(root/'config'),
            XDG_STATE_HOME=str(root/'state'),TERM='xterm-256color',LANG='C.UTF-8',TUI_CATALOG_TOKEN=token)
        custody=Custody({'tui':binary})
        child=None
        master=slave=None
        output=bytearray()
        passed=False
        stage='startup'
        try:
            before=metadata()
            version=subprocess.run([str(binary),'--version'],env=env,capture_output=True,timeout=5)
            require(version.returncode==0 and a.revision.encode() in version.stdout,'product identity mismatch')
            master,slave=pty.openpty()
            fcntl.ioctl(slave,termios.TIOCSWINSZ,struct.pack('HHHH',rows,cols,0,0))
            original=termios.tcgetattr(slave)
            child=subprocess.Popen([str(binary),'--api',origin,'--token-env','TUI_CATALOG_TOKEN','--no-mouse'],
                stdin=slave,stdout=slave,stderr=slave,env=env,start_new_session=True)
            held=custody.root(child.pid)
            def screen():
                custody.capture()
                if select.select([master],[],[],.03)[0]:
                    try: raw=os.read(master,65536)
                    except OSError: raw=b''
                    output.extend(raw)
                    require(len(output)<=2097152,'controlled PTY capture overflow')
                require(token.encode() not in output,'credential rendered')
                return '\n'.join(rendered_screen(output,cols,rows))
            def wait_for(*needles):
                end=time.monotonic()+12
                while time.monotonic()<end:
                    text=screen()
                    mode=needles[0] if needles[0] in ['Read-only','Input enabled','Confirm terminal input'] else None
                    if all(n in text for n in needles) and (mode is None or text.splitlines()[2].strip().startswith(mode)):
                        return text
                    require(child.poll() is None,'TUI exited before frame')
                raise RuntimeError('current catalog frame unavailable')
            def send(raw):
                held.valid()
                require(os.write(master,raw)==len(raw),'controlled keyboard partial write')
            wait_for('echo-tui','Stack')
            send(b'/echo-tui\r\r'); wait_for('Overview','echo-tui')
            send(b'P'); wait_for('Lifecycle')
            send(b't'); wait_for('Read-only attachment')
            stage='readonly native Echo cells'
            send(b'\r'); wait_for('Read-only','echo-tui · Terminal','Echo','Esc or Ctrl+]')
            stage='explicit resize approval'
            send(b'\x1bOQ'); wait_for('Confirm terminal input','Enter enable input')
            send(b'\r'); wait_for('Input enabled','Typing/paste')
            after=metadata()
            require(after['sessionId']==before['sessionId'],'approval changed native session')
            require(after['rows']==rows-6 and after['cols']==cols-2,'Core geometry readback mismatch')
            send(b'\x1bOQ'); wait_for('Read-only','F2 request input')
            stage='detach and restoration'
            send(b'\x1d' if cols==120 else b'\x1b'); wait_for('Read-only attachment')
            send(b'\x03' if cols==120 else b'q')
            end=time.monotonic()+8
            while child.poll() is None and time.monotonic()<end: screen()
            require(child.wait(timeout=1)==0 and held.exited(),'TUI did not exit cleanly')
            require(termios.tcgetattr(slave)==original,'host terminal not restored')
            require(metadata()['sessionId']==before['sessionId'],'detach changed native session')
            require(digest(binary)==a.sha256,'TUI binary changed')
            cases.append(dict(cols=cols,rows=rows,nativeEchoCells=True,readOnly=True,explicitEnable=True,
                coreGeometryReadback=True,disabled=True,sameAvailableSessionAfterDetach=True,
                ownTuiExited=True,terminalRestored=True))
            passed=True
            shutil.rmtree(root)
        except BaseException as error:
            safe=bytes(output).replace(token.encode(),b'[credential]')
            fd=os.open(root/'failed-pty',os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
            with os.fdopen(fd,'wb') as capture: capture.write(safe)
            (root/'failure.json').write_text(json.dumps(dict(stage=stage,type=type(error).__name__)))
            raise RuntimeError(f'generated catalog UI failed during {stage}; private root retained') from None
        finally:
            if not passed:
                custody.kill()
                if child is not None: child.wait(timeout=5)
            custody.close()
            for fd in [master,slave]:
                if fd is not None: os.close(fd)
    receipt=dict(scope='generated-linux-catalog-echo-terminal-ui',qualified=False,tuiSource=a.revision,
        tuiSha256=a.sha256,cases=cases,inputEffectVerified=False,serviceProcessIdentityVerifiedByChild=False,
        coreCustodyVerifiedByChild=False,otherHostsVerified=False,sshVerified=False)
    raw=(json.dumps(receipt,separators=(',',':'))+'\n').encode()
    fd=os.open(result,os.O_WRONLY|os.O_CREAT|os.O_EXCL,0o600)
    with os.fdopen(fd,'wb') as stream:
        stream.write(raw); stream.flush(); os.fsync(stream.fileno())
    sys.stdout.buffer.write(raw)

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    for name in ['binary','sha256','revision','result']: parser.add_argument('--'+name,required=True)
    run(parser.parse_args())
