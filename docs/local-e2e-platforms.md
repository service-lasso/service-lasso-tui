# Ordinary platform terminal evidence

The ordinary workflow runs the full source operator/v2 suite on Linux,
macOS and Windows. Its pinned Core revision supplies the shared privacy
and source-build fixture. The managed terminal mode additionally starts a
production Core generation from that exact artifact. All three jobs report
ordinary-source coverage. Protected native release qualification has its
own platform scope and evidence. The source suite still requires a separate
guarded OAuth fixture to prove permission denial.

Windows requires Python 3.12 AMD64, the Go version in `go.mod`, Node 22.23.2 and pywinpty 3.0.5 installed from `scripts/requirements-conpty.txt` with `--require-hashes --only-binary=:all: --no-deps`. CI creates an owned private virtual environment. The runner receives the actual Python executable with `--python` and actual npm-cli.js with `--npm-cli`; Core invokes npm through the selected Node binary, never a `.cmd` shim. Python bytecode writes are disabled so tests cannot dirty the source checkout.

Before raw output or token acquisition, the runner verifies the exact clean Core source revision and imports its shared private utility. Windows roots are created with a protected inheritable current-user+SYSTEM DACL and actual readback; chmod is not used as Windows privacy. Full SID/ACE proofs remain private. Summaries carry only the verified policy and proof hash. Child profiles/cache/temp paths stay under private roots. The parent prepares private result files through the same Core writer before
launching the ConPTY child and verifies their privacy afterward. The managed
terminal mode discards its live terminal text and retains only the closed
result. Other modes keep their existing private terminal capture.

The approved CPython 3.12 AMD64 wheel has SHA256 `d62946adf14b15b54c0b8d785f93fe18b04da23f4ad59e2e8c4612646e9abd23`; its `winpty/ptyprocess.py` has SHA256 `52a9ab4b0e8de72d775a96587982530f9e70e009ab89d11faf703093eb1c8988`. The adapter verifies that installed source hash before running. The [pinned upstream implementation](https://github.com/andfoy/pywinpty/blob/v3.0.5/winpty/ptyprocess.py) creates its socket reader/server/thread at lines 39–51, implements close at 126–141 and wait/isalive at 237–252. Direct socket byte reads avoid its potentially blocking UTF-8 continuation read. Actual source status and wait must agree; EOF alone cannot pass q. Both original sockets close and the reader thread must join. Missing cleanup fields produce a failed result; forced cleanup never passes.

After visible UI and successful operator/v2 Core-read readiness, the Windows lane checks graph/inbox/queue/audit navigation, help text, Escape view restoration, resize and q. The separate forms driver checks typed forms and lifecycle actions. It records timings, consistent actual wait status, pinned helper identity and token-leak Booleans. VT/wrap normalization is limited to visible startup/help/token checks; raw bytes stay private.

## ConPTY readiness and stability (#187)

Use a clean TUI issue checkout and the exact reviewed Core develop SHA. The local
Windows host must run Python 3.12 AMD64 and pinned pywinpty 3.0.5 from an owned
private virtual environment, Node 22.23.2 with its actual npm-cli.js, and the Go
version in go.mod. Pass the resolved Python/npm paths to run-local-e2e.mjs;
Python launchers, npm.cmd and a different pywinpty source hash do not qualify.
The workflow's setup/private-directory steps are the reference preparation.

Socket poll timeouts continue within the original bounded expectation deadline.
Readiness checks normalized visible text, then successful operator/v2 Core
requests before navigation. A failure summary reports only failedExpectation,
exception type and capturedBytes; terminal bytes and detailed logs remain private
on the executing host. Owned process exit, original socket closure and reader
join are still required. Increasing a timeout or forcing cleanup cannot pass.

For ten consecutive hosted observations, dispatch Ordinary source local E2E on
the same exact reviewed TUI commit with core_revision fixed and windows_only=true.
Use ten distinct workflow runs, record every result, and do not rerun failures
as a substitute for a consecutive sequence. The default PR matrix stays Linux,
Windows and macOS. Hosted Windows evidence does not establish a local work-PC
result; a local failure needs that host's closed summary and private diagnostics.

Historical run 47316887384 / Windows job 144986111079 retained a pre-readiness
RuntimeError with no keys sent, healthy exit/socket/reader cleanup, and passing
forms/backend stages. Its closed summary cannot establish the original failing
expectation or exception cause. The new diagnostic distinguishes future failures.
