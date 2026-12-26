# #375 · Rust managed terminal

Active, feature/375-rust-terminal from current develop b3417c1.

- SPEC-375 TERM-1: closed transient local transport and private viewer/control owner.
- TERM-2: explicit enable/input/resize, reserved detach/quit and retired/stale refusal.
- TERM-3: bounded owned cells, continuity/gap/final-output and host-control containment.
- PROOF-1: protocol/Go reference/ownership negatives before UI adoption.
- PROOF-2: actual Core/client/native keyboard, host and SSH evidence separately gated.

Core #2551 owns missing operator/v2 terminal HTTP adapter; exact inventory is
TERMINAL-CONTRACT-375.md. Core native PTY tests and generated commands HTTP do not
prove it. #373 profiles is merged; #374 durable mutation custody is independent
pending integration. #280 SSH/terminal robustness remains separately tracked.
No source/client/host/release readiness inferred from this specification.
