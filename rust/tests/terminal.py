"""Exercise the compiled client on a Linux PTY. No external Core or token required."""
import datetime as dt
import fcntl
import json
import os
import pty
import re
import select
import struct
import subprocess
import sys
import termios
import tempfile
import threading
import time
import urllib.parse
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

BINARY = sys.argv[1:]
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


PHRASE = "confirm service-start " + "a" * 32
AVAILABLE = dict(supported=True, available=True, reasonCode=None)
SERVICE = "fixture-api"


def lifecycle(path):
    frame = inventory()
    if path.endswith("/lifecycle-availability"):
        actions = ["service_install", "service_configure", "service_start", "service_stop",
                   "service_restart", "update_check", "update_download", "service_reload"]
        frame["data"] = dict(
            serviceId=SERVICE, definitionRevision="rev-1", generation="g1", modelEpoch="e1",
            capabilities=[dict(id=a, availability=AVAILABLE, requiredProfile="operator",
                               requiredScopes=["service-lasso:read", "service-lasso:lifecycle:write"],
                               confirmationPolicy="required",
                               bindingRequirements=["definition_revision", "runtime_generation", "model_epoch"])
                          for a in actions],
            mutationBindings=[dict(actionId=a, availability=AVAILABLE, expectedRevision="rev")
                              for a in actions], availability=AVAILABLE)
    elif path.endswith("/preview"):
        frame["data"] = dict(
            planId="plan-1", serviceId=SERVICE, actionId="service_start", definitionRevision="rev-1",
            expectedRevision="rev", generation="g1", modelEpoch="e1", targets=["db", SERVICE],
            effects=["start_runtime"], availability=AVAILABLE, expiresAt=EXPIRY,
            confirmation=dict(required=True, id="approval", phraseKey=PHRASE, expiresAt=EXPIRY))
    else:
        op = dict(operationId="fixture-op", serviceId=SERVICE, actionId="service_start",
                  targets=[SERVICE], status="queued", phase="preflight", outcome=None,
                  correlationId="correlation", createdAt="2026-01-01T00:00:00.000Z",
                  updatedAt=frame["generatedAt"], expiresAt=EXPIRY, cancellationSupported=False)
        if path.endswith("/execute"):
            frame["data"] = dict(kind="accepted", operation=op)
        else:
            op.update(status="succeeded", outcome="succeeded", phase="completed")
            frame["data"] = dict(operation=op)
    return frame


CATALOG_PHRASE = "confirm service-install " + "b" * 32

def catalog_response(path, body=None):
    frame = inventory()
    selection = dict(packageId="pkg", version="v1", assetName="release.zip", source="org/repo",
                     sha256="c"*64, serviceId=SERVICE, serviceVersion="v1")
    if path.endswith("/register/availability"):
        frame["data"] = dict(availability=AVAILABLE, expectedRevision="catalog-rev", allowlist=[dict(repo="org/repo")])
    elif path.endswith("/availability"):
        frame["data"] = dict(actionId="service_install", expectedRevision="catalog-rev", selection=selection,
                             availability=AVAILABLE, confirmationPolicy="required")
    elif path.endswith("/preview"):
        confirmation=dict(required=True,id="catalog-confirm",phraseKey=CATALOG_PHRASE)
        if path.endswith("/register/preview"):
            assert body==dict(expectedRevision="catalog-rev",repo="org/repo",tag="v1",expectedCommit="d"*40,expectedManifestSha256="e"*64)
            frame["data"] = dict(planId="catalog-plan", expectedRevision="catalog-rev",
                                 selection=dict(repo="org/repo",tag="v1",expectedCommit="d"*40,expectedManifestSha256="e"*64,targetServiceId=SERVICE),confirmation=confirmation,expiresAt=EXPIRY)
        else:
            assert body==dict(expectedRevision="catalog-rev")
            confirmation["expiresAt"]=EXPIRY
            frame["data"]=dict(scope="catalog",actionId="service_install",planId="catalog-plan",expectedRevision="catalog-rev",generation="g1",selection=selection,targets=[SERVICE],effects=["catalog_install"],confirmation=confirmation,expiresAt=EXPIRY)
    else:
        action=server.catalog_action
        op=dict(operationId="catalog-op",actionId=action,serviceId=SERVICE,targets=[SERVICE],status="queued",phase="preflight",outcome=None,correlationId="catalog-corr",createdAt="2026-01-01T00:00:00.000Z",updatedAt=frame["generatedAt"],expiresAt=EXPIRY,cancellationSupported=False)
        if path.endswith("/execute"):
            assert body["planId"]=="catalog-plan" and body["expectedRevision"]=="catalog-rev" and body["confirmationId"]=="catalog-confirm" and body["confirmationResponse"]==CATALOG_PHRASE
            frame["data"]=dict(kind="accepted",operation=op)
        else:
            op.update(status="succeeded",phase="completed",outcome="succeeded")
            frame["data"]=dict(operation=op,result=dict(operationId="catalog-op",actionId=action,serviceId=SERVICE,targets=[SERVICE],effects=["catalog_install" if action=="service_install" else "service_registration"],summary="Completed",resultingState=[dict(serviceId=SERVICE,installed=True,configured=False,running=False)]))
    return frame


def view_response(url):
    if "/catalog/pkg/install/" in url.path or url.path.endswith(("/register/availability","/operations/catalog-op")):
        return catalog_response(url.path)
    if url.path.endswith(("/lifecycle-availability", "/operations/fixture-op")):
        return lifecycle(url.path)
    frame = inventory()
    page = frame["data"]
    if getattr(server,"empty_inventory",False) and url.path.endswith("/services"):
        page["rows"] = []
        return frame
    row = page["rows"][0]
    available = dict(supported=True, available=True, reasonCode=None)
    query = urllib.parse.parse_qs(url.query)
    if url.path.endswith("/discovery"):
        limits = dict(requestBytes=65536, responseBytes=262144, errorBytes=8192, depth=16,
                      totalValues=8192, propertyNameBytes=128, publicStringBytes=4096,
                      idBytes=128, summaryBytes=512, displayNameBytes=256,
                      descriptionBytes=1024, pageRows=100, contextBytes=4096)
        frame["data"] = dict(metadataRevision="rev", modelEpoch="e1", supportedJourneys=["overview"],
                             mutationSemantics="unavailable", limits=limits,
                             capabilities=[dict(id="read_overview", availability=available,
                                                requiredProfile="observer", requiredScopes=["service-lasso:read"],
                                                confirmationPolicy="none", bindingRequirements=[])])
    elif url.path.endswith("/reconciliation-context"):
        return dict(contractVersion="service-lasso-durable-reconciliation-context.v1",
                    context={k+"Binding": "slrc_"+"a"*64 for k in ("instance", "workspace", "actor", "client")})
    elif url.path.endswith("/security"):
        page["rows"] = [dict(rowId="fixture-policy",label="fixture-policy",kind="permission",permissionId="service.read")]
    elif url.path.endswith("/inbox"):
        page["rows"] = [dict(rowId="inbox-1",serviceId="fixture-api",kind="health_observation",
                             status="unread",summary="Admitted Inbox observation",createdAt=frame["generatedAt"])]
    elif url.path.endswith("/catalog"):
        installed=getattr(server,"catalog_installed",False)
        page["rows"] = [dict(rowId="pkg", packageId="pkg", displayName="Fixture package",
                             category="Storage", approved=True, installed=installed,
                             serviceId=SERVICE if installed else None, installedVersion="v1" if installed else None)]
    elif url.path.endswith("/installed"):
        page["rows"]=[dict(rowId=SERVICE,serviceId=SERVICE,name="Installed fixture",role="service",declaredVersion="v1",installedVersion="v1",installed=False,configured=False,running=False)]
    elif url.path.endswith("/fixture-api"):
        frame["data"] = dict(summary=row, provider=dict(role="service", availability=available),
                             dependencies=[], endpoints=[], variableMetadata=[],
                             setupMetadata=[], actionMetadata=[])
    elif url.path.endswith("/logs"):
        older = "cursor" in query
        page.update(expiresAt=EXPIRY, nextCursor=None if older or "search" in query else "older",
                    rows=[dict(serviceId="fixture-api", rowId="old" if older else "new",
                               stream="stderr", runId="run", truncated=False,
                               time=frame["generatedAt"], text="archived" if older else "needle")])
    elif url.path.endswith("/health-check-samples"):
        frame["data"] = dict(observedAt=frame["generatedAt"], windowSeconds=900,
                             rows=[dict(serviceId=s, state="configured",
                                        samples=[dict(at=frame["generatedAt"], passed=True, durationMs=12)])
                                   for s in query["serviceId"]])
    elif url.path.endswith("/resource-samples"):
        frame["data"] = dict(epoch="1"*32, observedAt=frame["generatedAt"], monotonicMs=1000,
                             totalBytes=8589934592, freeBytes=4294967296, cpu=None, network=None, disks=None,
                             rows=[dict(serviceId=s,root=dict(epoch="2"*32,cpuMs=100,rssKiB=440320))
                                   for s in query.get("serviceId", [])])
    elif url.path.endswith("/stack-runtime"):
        frame["data"] = dict(observedAt=frame["generatedAt"], coreUptimeMs=60000,
                             activeOperations=dict(scope="workspace", count=3),
                             rows=[dict(serviceId=s, uptimeMs=1000, restartCount=None)
                                   for s in query.get("serviceId", [])], incidents=[])
    elif url.path.endswith("/graph"):
        node = dict(serviceId="fixture-api", role="service", presence="present", availability=available)
        page["rows"] = [dict(node=node, edges=[], edgeOffset=0, edgeTotal=0, complete=True)]
    elif server.batch:
        page["rows"].extend(dict(row, serviceId=f"service-{i}") for i in range(25))
    return frame


EXPIRY = inventory()["data"]["expiresAt"]


class FixtureServer(ThreadingHTTPServer):
    # Join accepted requests before the foreground trial can report success.
    daemon_threads = False

    def __init__(self, address, handler):
        self.failures = []
        self.accepted = {}
        self.quit_event = None
        super().__init__(address, handler)

    def get_request(self):
        conn, address = super().get_request()
        self.accepted[conn] = self.quit_event
        conn.settimeout(10)
        return conn, address

    def shutdown_request(self, request):
        self.accepted.pop(request, None)
        super().shutdown_request(request)

    def handle_error(self, request, client_address):
        # Avoid printing a request or exception containing fixture credentials.
        error, _, trace = sys.exc_info()
        while trace.tb_next is not None:
            trace = trace.tb_next
        self.failures.append((error.__name__, trace.tb_lineno))

    def verify(self):
        if self.failures:
            raise AssertionError("unexpected terminal fixture handler failure", self.failures)


def expected_disconnect(error, exiting, path, status, authorized):
    return (isinstance(error, (BrokenPipeError, ConnectionResetError))
            and exiting is not None and exiting.is_set() and authorized
            and status == 200 and path == "/api/operator/v2/services")


def fixture_controls():
    exiting = threading.Event()
    inventory_path = "/api/operator/v2/services"
    assert not expected_disconnect(BrokenPipeError(), exiting, inventory_path, 200, True)
    exiting.set()
    for error in (BrokenPipeError(), ConnectionResetError()):
        assert expected_disconnect(error, exiting, inventory_path, 200, True)
        for args in [(None, inventory_path, 200, True), (exiting, "/logs", 200, True),
                     (exiting, inventory_path, 401, True), (exiting, inventory_path, 200, False)]:
            assert not expected_disconnect(error, *args)
    assert not expected_disconnect(AssertionError(), exiting, inventory_path, 200, True)

    def faulty(request, address, fixture):
        raise AssertionError("generated handler fault")

    with FixtureServer(("127.0.0.1", 0), faulty) as fixture:
        import socket
        with socket.create_connection(fixture.server_address, timeout=3):
            fixture.handle_request()
    try:
        fixture.verify()
    except AssertionError:
        return
    raise AssertionError("fixture lost a worker exception")


fixture_controls()


class Handler(BaseHTTPRequestHandler):
    def log_message(self, *_):
        pass

    def do_POST(self):
        assert self.headers.get("x-service-lasso-admin-token") == TOKEN
        if "/catalog/pkg/install/" in self.path or "/register/" in self.path:
            data=json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            self.server.catalog_posts.append(self.path)
            if self.path.endswith("/execute"):
                self.server.catalog_action="service_registration" if "/register/" in self.path else "service_install"
                self.server.catalog_installed=True
            response=catalog_response(self.path,data)
            self.send_response(200)
            self.send_header("Content-Type","application/json")
            self.end_headers()
            self.wfile.write(json.dumps(response).encode())
            return
        assert self.path in [f"/api/operator/v2/services/{SERVICE}/{verb}"
                             for verb in ["preview", "execute"]]
        data = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
        if self.path.endswith("/execute"):
            assert data["confirmationResponse"] == PHRASE and data["planId"] == "plan-1"
            assert len(data["idempotencyKey"]) == 32
        else:
            assert data["actionId"] == "service_start"
        self.server.posts.append(self.path.rsplit("/", 1)[-1])
        self.send_response(200)
        self.send_header("Content-Type", "application/json")
        self.end_headers()
        self.wfile.write(json.dumps(lifecycle(self.path)).encode())

    def do_GET(self):
        exiting = self.server.accepted[self.request]
        url = urllib.parse.urlsplit(self.path)
        self.server.calls.append((url.path, urllib.parse.parse_qs(url.query),
                                  self.headers.get("x-service-lasso-admin-token") == TOKEN))
        status = self.server.status
        if url.path.endswith("/logs") and self.server.revoke:
            self.server.log_pending.set()
            assert self.server.log_release.wait(5)
            status = 401
        if status == 0:
            self.server.pending.set()
            self.server.release.wait(5)
            return
        body = json.dumps(view_response(url) if status == 200 else {"message": CANARY}).encode()
        try:
            self.send_response(status)
            self.send_header("Content-Type", "application/json")
            self.end_headers()
            self.wfile.write(body)
        except (BrokenPipeError, ConnectionResetError) as error:
            authorized = self.headers.get("x-service-lasso-admin-token") == TOKEN
            if not expected_disconnect(error, exiting, url.path, status, authorized):
                raise


def rendered_screen(output, cols, rows):
    """Decode the controlled PTY's screen, including reused ANSI cells."""
    text = bytes(output).decode("utf-8", "replace")
    lines = [[" "] * cols for _ in range(rows)]
    x = y = i = 0
    while i < len(text):
        if text[i] == "\x1b":
            match = re.match(r"\x1b\[([0-?]*)([ -/]*)([@-~])", text[i:])
            if not match:
                break  # An incomplete escape will be decoded on the next read.
            raw, _, command = match.groups()
            values = [int(n or 0) for n in raw.split(";")] if not raw.startswith("?") else []
            n = (values[0] if values else 0) or 1
            if command in "Hf":
                y = n - 1
                x = ((values[1] if len(values) > 1 else 0) or 1) - 1
            elif command == "G": x = n - 1
            elif command == "A": y = max(0, y - n)
            elif command == "B": y += n
            elif command == "C": x += n
            elif command == "D": x = max(0, x - n)
            elif command == "K" and 0 <= y < rows:
                mode = values[0] if values else 0
                start, end = (0, cols) if mode == 2 else ((0, min(cols, x + 1)) if mode == 1 else (min(x, cols), cols))
                lines[y][start:end] = [" "] * (end - start)
            elif command == "J" and values and values[0] == 2:
                lines = [[" "] * cols for _ in range(rows)]
            i += len(match.group())
            continue
        char = text[i]
        if char == "\r": x = 0
        elif char == "\n": y += 1
        elif char == "\b": x = max(0, x - 1)
        elif char >= " ":
            if 0 <= y < rows and x < cols: lines[y][x] = char
            x += 1
        i += 1
    return ["".join(line) for line in lines]


def rendered_status(output, cols):
    return rendered_screen(output, cols, 2)[1]


# The reused 'a' is absent from the new byte stream but present on screen.
assert rendered_status(b"\x1b[2;1HStale\x1b[2;1HUn\x1b[2;4Hvailable", 80).startswith("Unavailable")


def session(args, token, test, rows=30, cols=120, *, quit_server=None):
    with tempfile.TemporaryDirectory(prefix="lasso-pty-config-") as config:
        run_session(args, token, test, rows, cols, quit_server, config)


def run_session(args, token, test, rows, cols, quit_server, config):
    exiting = threading.Event() if quit_server is not None else None
    if quit_server is not None:
        quit_server.quit_event = exiting
    master, slave = pty.openpty()
    fcntl.ioctl(slave, termios.TIOCSWINSZ, struct.pack("HHHH", rows, cols, 0, 0))
    original = termios.tcgetattr(slave)
    env = dict(TERM="xterm-256color", LANG="C.UTF-8", PATH=os.environ["PATH"], XDG_CONFIG_HOME=config)
    if token:
        env["FIXTURE_TOKEN"] = token
    proc = subprocess.Popen([*BINARY, *args], stdin=slave, stdout=slave, stderr=slave, env=env)
    output = bytearray()

    def send(data):
        os.write(master, data)

    def expect(*words, rendered=False, screen=False):
        deadline = time.monotonic() + 4
        begin = len(output)
        while time.monotonic() < deadline:
            if select.select([master], [], [], 0.1)[0]:
                output.extend(os.read(master, 65536))
                if screen:
                    observed = "\n".join(rendered_screen(output, cols, rows))
                    if all(word in observed for word in words):
                        return
                    continue
                observed = rendered_status(output, cols) if rendered else output[begin:]
                if all((word in observed if rendered else word.encode() in observed) for word in words):
                    return
        raise AssertionError(f"Missing terminal markers {words}")

    try:
        test(send, expect)
        if exiting is not None:
            exiting.set()
        send(b"q")
        assert proc.wait(timeout=2) == 0
        while select.select([master], [], [], 0)[0]:
            output.extend(os.read(master, 65536))
        assert original == termios.tcgetattr(slave)
        for code in (b"\x1b[?1006h", b"\x1b[?1006l"):
            assert (code in output) == ("--no-mouse" not in args)
        assert b"\x1b[?1049h" in output and b"\x1b[?1049l" in output
        assert TOKEN.encode() not in output and CANARY.encode() not in output
        assert (b"SIMULATION" in output) == ("--demo" in args)
    finally:
        if proc.poll() is None:
            proc.kill()
            proc.wait()
        if quit_server is not None:
            quit_server.quit_event = None
        os.close(master)
        os.close(slave)


def wide_dashboard(send, expect):
    expect("SIMULATION")
    send(b"2")
    expect("Top consumers", "Network", "Requests")
    send(b"t")
    expect("15m")
    send(b"h")
    expect("Readiness check passed", "healthy", "redis", screen=True)
    send(b"A")
    expect("exceeds 50 ms threshold", "grafana", screen=True)
    send(b"D")
    expect("Mount", "Capacity", "Disk utilisation", screen=True)


session(["--demo"], None, wide_dashboard, rows=54, cols=240)


with FixtureServer(("127.0.0.1", 0), Handler) as server:
    server.calls = []
    server.revoke = False
    server.log_pending = threading.Event()
    server.log_release = threading.Event()
    server.status = 200
    server.pending = threading.Event()
    server.release = threading.Event()
    thread = threading.Thread(target=server.serve_forever, daemon=True)
    thread.start()
    args = ["--api", f"http://127.0.0.1:{server.server_port}", "--token-env", "FIXTURE_TOKEN"]

    def views(send, expect):
        expect("Current", "fixture-api", "needle")
        send(b"\x1b[<0;40;30M\x1b[<0;40;30m")  # click Details
        expect("Definition", "Provider")
        send(b"l")
        expect("needle", "older available")
        send(b"n")
        expect("archived")
        send(b"/needle\r")
        expect("needle", "records")
        send(b"2")
        expect("Top consumers")
        send(b"h")
        expect("Service health", "fixture-api", "unhealthy", screen=True)
        send(b"3")
        expect("Impact", "Topology", "fixture-api", screen=True)
        send(b"5")
        expect("Fixture package", "Storage", screen=True)

    server.batch = True
    session(args, TOKEN, views, quit_server=server)
    assert all(auth for _, _, auth in server.calls)
    logs = [q for path, q, _ in server.calls if path.endswith("/fixture-api/logs")]
    assert len(logs) in (3, 4) and logs[-2]["cursor"] == ["older"]
    assert logs[-1]["search"] == ["needle"] and "cursor" not in logs[-1]
    batches = [q["serviceId"] for path, q, _ in server.calls if path.endswith("/stack-runtime")]
    assert [len(ids) for ids in batches] == [25, 1, 25, 1, 25, 1], batches
    assert len(set(batches[0] + batches[1])) == 26
    assert [q["serviceId"] for path, q, _ in server.calls if path.endswith("/health-check-samples")] == batches[2:4]
    assert batches[:2] == batches[2:4] == batches[4:]
    # The optional status strip may finish after the catalog frame.
    paths = [path for path, _, _ in server.calls]
    catalog = "/api/operator/v2/catalog"
    assert paths.count(catalog) == 1
    assert paths[paths.index(catalog)+1:] in ([], ["/api/operator/v2/services"])
    server.batch = False
    server.calls.clear()

    def activity_logs(send, expect):
        expect("Current", "fixture-api", "needle")
        send(b"4")
        expect("needle", "stderr")
        send(b"I")
        expect("Admitted Inbox observation")
        send(b"L")
        expect("needle", "stderr")

    session(args,TOKEN,activity_logs,quit_server=server)
    scoped_logs=[(path,q) for path,q,_ in server.calls if path.endswith("/logs")]
    assert len(scoped_logs)==3 and all(path.endswith("/fixture-api/logs") and query["stream"]==["combined"] for path,query in scoped_logs)
    assert any(path.endswith("/inbox") for path,_,_ in server.calls)
    server.calls.clear()

    def no_running_activity(send, expect):
        expect("Stack")
        send(b"4")
        expect("No running service")

    server.empty_inventory=True
    session(args,TOKEN,no_running_activity,quit_server=server)
    assert not any(path.endswith("/logs") for path,_,_ in server.calls)
    server.empty_inventory=False
    server.calls.clear()

    def denied_activity(send, expect):
        expect("Current", "fixture-api", "needle")
        server.status=401
        send(b"4")
        expect("authentication required")

    session(args,TOKEN,denied_activity)
    server.status=200
    server.calls.clear()

    def administration_runtime(send, expect):
        expect("Current", "fixture-api", "needle")
        send(b"7")
        expect("60000", "Active", "operations", "Services")
        send(b"S")
        expect("fixture-policy", "service.read")
        send(b"R")
        expect("60000", "Active", "operations")

    session(args, TOKEN, administration_runtime, quit_server=server)
    assert all(auth for _, _, auth in server.calls)
    runtime_reads = [q for path, q, _ in server.calls if path.endswith("/stack-runtime")]
    assert any("serviceId" not in query for query in runtime_reads)
    server.calls.clear()

    def setup(send, expect):
        expect("Connect to Service Lasso")
        send(b"\t\x1b[200~" + TOKEN.encode() + b"\x1b[201~\r")
        expect("Current", "fixture-api", "needle")

    session(["--connect", *args], None, setup)
    assert server.calls and all(auth for _, _, auth in server.calls)
    server.calls.clear()

    def actions(send, expect):
        expect("Current", "fixture-api", "needle")
        send(b"s")
        expect("start_runtime", PHRASE)
        send(b"\r")
        expect("Type the exact confirmation phrase")
        assert server.posts == ["preview"]
        send(b"\x1b[200~" + PHRASE.encode() + b"\x1b[201~\r")
        expect("succeeded", "completed")
        send(b"\x1b")
        expect("fixture-api")

    server.posts = []
    session(args, TOKEN, actions, quit_server=server)
    assert server.posts == ["preview", "execute"]
    assert any(path.endswith("/operations/fixture-op") for path, _, _ in server.calls)
    server.calls.clear()

    def catalog_actions(send,expect):
        expect("Current","fixture-api")
        send(b"5")
        expect("Fixture package","Storage",screen=True)
        send(b"a")
        expect("catalog_install",CATALOG_PHRASE,screen=True)
        send(b"\r")
        expect("Type the exact confirmation phrase")
        assert len(server.catalog_posts)==1
        send(b"\x1b[200~"+CATALOG_PHRASE.encode()+b"\x1b[201~\r")
        expect("succeeded","installed true",screen=True)
        send(b"\x1b")
        time.sleep(0.15)
        send(b"R")
        expect("org/repo",screen=True)
        send(b"a")
        expect("Repository","Manifest SHA256",screen=True)
        for i,value in enumerate(["org/repo","v1","d"*40,"e"*64]):
            send(b"\x1b[200~"+value.encode()+b"\x1b[201~"+(b"\t" if i<3 else b"\r"))
        expect("registration",CATALOG_PHRASE,screen=True)
        send(b"\x1b[200~"+CATALOG_PHRASE.encode()+b"\x1b[201~\r")
        expect("succeeded","registered true",screen=True)
        send(b"\x1b")
        time.sleep(0.1)
    server.catalog_posts=[]
    server.catalog_action="service_install"
    session(args,TOKEN,catalog_actions,rows=39,cols=128, quit_server=server)
    assert [p.rsplit("/",1)[1] for p in server.catalog_posts]==["preview","execute","preview","execute"]
    server.calls.clear()

    def revoke(send, expect):
        expect("Current", "fixture-api")
        assert server.log_pending.wait(3)
        send(b" ")
        expect("Resume", rendered=True)
        server.log_release.set()
        expect("Unavailable", "authentication required")
        server.revoke = False
        send(b"\x12")
        expect("fixture-api", "needle")

    server.revoke = True
    session(args, TOKEN, revoke)
    assert sum(path.endswith("/discovery") for path, _, _ in server.calls) == 2
    server.calls.clear()

    def live(send, expect):
        expect("Current", "fixture-api", "needle")
        send(b" ")
        expect("Resume", rendered=True)
        server.status = 503
        send(b"\x12")  # Ctrl+R requests one refresh while paused.
        expect("Stale", "Core inventory unavailable")
        server.status = 403
        send(b"\x12")
        # Ratatui reuses individual status cells; assert the actual rendered row.
        expect("Unavailable", "denied", rendered=True)
        server.status = 200
        send(b"\x12")
        expect("fixture-api", "needle")
        server.status = 0
        send(b"\x12")
        assert server.pending.wait(2)  # quit must not wait on the network

    try:
        session(["--demo", "--no-mouse"], None, lambda _, expect: expect("SIMULATION", "postgres"),cols=128)
        session(args, TOKEN, live)
        assert all(auth for _, _, auth in server.calls)
        assert [path.rsplit("/", 1)[1] for path, _, _ in server.calls[:2]] == ["discovery", "reconciliation-context"]
        assert [call for call in server.calls if call[0].endswith("/services")] == [("/api/operator/v2/services",
                                 {"limit": ["25"], "filter": ["all"]}, True)] * 5
    finally:
        server.release.set()
        server.shutdown()
        thread.join()
server.verify()
print("PASS · setup, discovery, confirmed lifecycle and receipt, Catalog install and exact-release registration with durable postconditions, details, log paging and search, runtime batches, graph, demo, live inventory, pause, stale, denied, retry, pending exit, terminal restore")
