"""Exercise the compiled client on a Linux PTY. No external Core or token required."""
import datetime as dt
import fcntl
import json
import os
import pty
import select
import struct
import subprocess
import sys
import termios
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BINARY = sys.argv[1]
TOKEN = "private-fixture-credential"
CANARY = "private-server-error-never-render"


def inventory():
    now = dt.datetime.now(dt.timezone.utc)

    def stamp(t):
        return t.isoformat(timespec="milliseconds").replace("+00:00", "Z")

    row = dict(serviceId="fixture-api", displayName="Example inventory",
               description="Local fixture", definitionRevision="rev-1",
               generation="g1", modelEpoch="e1", installed="yes", configured="yes",
               running="yes", healthStatus="unhealthy", updateStatus="not_checked",
               inboxUnread=2, queuePending=None, capabilityIds=["read_overview"])
    return dict(contractVersion="service-lasso-operator.v2", requestId="read-1",
                generatedAt=stamp(now), data=dict(
                    snapshotId="snap1", sourceRevision="rev1", rows=[row],
                    nextCursor=None, truncated=False,
                    expiresAt=stamp(now + dt.timedelta(minutes=1))))


def view_response(url):
    frame = inventory()
    page = frame["data"]
    row = page["rows"][0]
    available = dict(supported=True, available=True, reasonCode=None)
    query = urllib.parse.parse_qs(url.query)
    if url.path.endswith("/fixture-api"):
        frame["data"] = dict(summary=row, provider=dict(role="service", availability=available),
                             dependencies=[], endpoints=[], variableMetadata=[],
                             setupMetadata=[], actionMetadata=[])
    elif url.path.endswith("/logs"):
        older = "cursor" in query
        page.update(expiresAt=EXPIRY, nextCursor=None if older or "search" in query else "older",
                    rows=[dict(serviceId="fixture-api", rowId="old" if older else "new",
                               stream="stderr", runId="run", truncated=False,
                               time=frame["generatedAt"], text="archived" if older else "needle")])
    elif url.path.endswith("/stack-runtime"):
        frame["data"] = dict(observedAt=frame["generatedAt"], coreUptimeMs=60000,
                             activeOperations=dict(scope="workspace", count=3),
                             rows=[dict(serviceId=s, uptimeMs=1000, restartCount=None)
                                   for s in query["serviceId"]], incidents=[])
    elif url.path.endswith("/graph"):
        node = dict(serviceId="fixture-api", role="service", presence="present", availability=available)
        page["rows"] = [dict(node=node, edges=[], edgeOffset=0, edgeTotal=0, complete=True)]
    elif server.batch:
        page["rows"].extend(dict(row, serviceId=f"service-{i}") for i in range(25))
    return frame


EXPIRY = inventory()["data"]["expiresAt"]


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_GET(self):
        url = urllib.parse.urlsplit(self.path)
        self.server.calls.append((url.path, urllib.parse.parse_qs(url.query),
                                  self.headers.get("x-service-lasso-admin-token") == TOKEN))
        status = self.server.status
        if status == 0:
            self.server.pending.set()
            self.server.release.wait(5)
            return
        self.send_response(status)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(view_response(url) if status == 200 else {"message": CANARY}).encode())


def session(args, token, test):
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", 30, 120, 0, 0))
    original = termios.tcgetattr(slave)
    env = dict(TERM="xterm-256color", LANG="C.UTF-8", PATH=os.environ["PATH"])
    if token:
        env["FIXTURE_TOKEN"] = token
    proc = subprocess.Popen([BINARY, *args], stdin=slave, stdout=slave, stderr=slave, env=env)
    output = bytearray()

    def send(data):
        os.write(master, data)

    def expect(*words):
        deadline = time.monotonic() + 4
        begin = len(output)
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                output.extend(os.read(master, 65536))
                if all(word.encode() in output[begin:] for word in words):
                    return
        raise AssertionError(f"Missing terminal markers {words}")

    try:
        test(send, expect)
        send(b"q")
        assert proc.wait(timeout=2) == 0
        while select.select([master], [], [], 0)[0]:
            output.extend(os.read(master, 65536))
        assert original == termios.tcgetattr(slave)
        for code in (b"\x1b[?1006h", b"\x1b[?1006l"):
            assert (code in output) == ("--no-mouse" not in args)
        assert b"\x1b[?1049h" in output and b"\x1b[?1049l" in output
        assert TOKEN.encode() not in output and CANARY.encode() not in output
        assert (b"DEMO" in output) == ("--demo" in args)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        os.close(master)
        os.close(slave)


with ThreadingHTTPServer(("127.0.0.1", 0), Handler) as server:
    server.calls = []
    server.status = 200
    server.pending = threading.Event()
    server.release = threading.Event()
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    args = ["--api", f"http://127.0.0.1:{server.server_port}", "--token-env", "FIXTURE_TOKEN"]

    def views(send, expect):
        expect("Current", "fixture-api")
        send(b"\x1b[<0;47;1M\x1b[<0;47;1m")  # click Details
        expect("Definition", "Provider")
        send(b"4")
        expect("needle", "older available")
        send(b"n")
        expect("archived")
        send(b"/needle\r")
        expect("needle", "records")
        send(b"2")
        expect("Core uptime", "Healthy")
        send(b"3")
        expect("Impact", "Node ")

    server.batch = True
    session(args, TOKEN, views)
    assert all(auth for _, _, auth in server.calls)
    logs = [q for path, q, _ in server.calls if path.endswith("/fixture-api/logs")]
    assert len(logs) == 3 and logs[1]["cursor"] == ["older"]
    assert logs[2]["search"] == ["needle"] and "cursor" not in logs[2]
    batches = [q["serviceId"] for path, q, _ in server.calls if path.endswith("/stack-runtime")]
    assert [len(ids) for ids in batches] == [25, 1]
    assert len(set(batches[0] + batches[1])) == 26
    assert server.calls[-1][0] == "/api/operator/v2/graph"
    server.batch = False
    server.calls.clear()

    def live(send, expect):
        expect("Current", "fixture-api")
        send(b" ")
        expect("Paused")
        server.status = 503
        send(b"\x12")  # Ctrl+R requests one refresh while paused.
        expect("Stale", "Core inventory unavailable")
        server.status = 403
        send(b"\x12")
        # Ratatui emits only changed cells, reusing the previous "Core " prefix.
        expect("Unavailable", "denied")
        server.status = 200
        send(b"\x12")
        expect("fixture-api")
        server.status = 0
        send(b"\x12")
        assert server.pending.wait(2)  # quit must not wait on the network

    try:
        session(["--demo", "--no-mouse"], None, lambda _, expect: expect("DEMO", "postgres"))
        session(args, TOKEN, live)
        assert server.calls == [("/api/operator/v2/services",
                                 {"limit": ["25"], "filter": ["all"]}, True)] * 5
    finally:
        server.release.set()
        server.shutdown()
        thread.join()
print("PASS · details, log paging and search, runtime batches, graph, demo, live inventory, pause, stale, denied, retry, pending exit, terminal restore")
