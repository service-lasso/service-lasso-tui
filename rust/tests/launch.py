"""Direct native entrypoint proof: no Go, PATH, credentials, or external Core."""
import fcntl
import os
import pty
import select
import struct
import subprocess
import sys
import termios
import time

binary = os.path.abspath(sys.argv[1])
canary = 'private-launch-canary-never-render'
env = dict(os.environ, PATH='', TERM='xterm-256color',
           SERVICE_LASSO_API_URL='invalid-' + canary,
           SERVICE_LASSO_API_TOKEN_ENV='invalid-' + canary,
           SERVICE_LASSO_API_TOKEN=canary)


def command(args, success, needle):
    result = subprocess.run([binary, *args], env=env, capture_output=True, timeout=10)
    output = result.stdout + result.stderr
    assert (result.returncode == 0) == success, (args, output)
    assert needle in output, (args, output)
    assert canary.encode() not in output
    assert b'\x1b[' not in output
    return result


version = command(['--version'], True, b' ').stdout.decode().strip()
assert len(version.split()) == 2, version
assert version != '0.1.0 unknown', version
command(['--rust', '--version'], True, version.encode())
for flag in ['--help', '-h']:
    command([flag], True, b'7 Admin')
    command(['--rust', flag], True, b'--version')
for args in [['--go'], ['--rust', '--rust'], ['--version', '--token', canary],
             ['--help', '--unknown'], ['--token', canary], ['--profile', canary]]:
    command(args, False, b'.')
command(['--demo', '--still'], False, b'An interactive terminal is required.')


def terminal(args, needles, keys):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack('HHHH', 40, 140, 0, 0))
    before = termios.tcgetattr(slave)
    proc = subprocess.Popen([binary, *args], stdin=slave, stdout=slave, stderr=slave, env=env)
    output = bytearray()

    def wait_for(needle):
        deadline = time.monotonic() + 10
        start = len(output)
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                output.extend(os.read(master, 65536))
            if needle in output[start:]:
                return
            assert proc.poll() is None, bytes(output)
        raise AssertionError((needle, bytes(output[-4000:])))

    try:
        wait_for(needles[0])
        for key, needle in zip(keys, needles[1:]):
            os.write(master, key)
            wait_for(needle)
        os.write(master, b'\x03')
        assert proc.wait(timeout=10) == 0
        while select.select([master], [], [], 0.1)[0]:
            output.extend(os.read(master, 65536))
        assert b'\x1b[?1049l' in output, 'alternate screen not restored'
        assert termios.tcgetattr(slave) == before, 'terminal modes not restored'
        assert canary.encode() not in output
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


terminal(['--rust', '--demo', '--still', '--no-mouse'],
         [b'Stack', b'Dashboard', b'Graph', b'Activity', b'Catalog', b'Infrastructure', b'Administration'],
         [b'2', b'3', b'4', b'5', b'6', b'7'])
# Explicit numeric endpoint overrides poison; --token-env overrides poisoned selector.
# Closed loopback port exercises offline setup without writes or live API calls.
terminal(['--api', 'http://127.0.0.1:1', '--token-env', 'ABSENT_LAUNCH_TOKEN', '--no-mouse'],
         [b'Core'], [])
print('native help/version, private failures, empty-PATH seven-workspace and offline PTY passed')
