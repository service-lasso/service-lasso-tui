# #364 · Rust Catalog action parity

Development · Owner catalog364 · SPEC-364 CA1–CA3.
Scope: approved package install, release registration and selected-service updates.
Proof: Rust client contract/fault tests, keyboard tests, formatting/build, hosted checks and distinct review. No active workspace mutation or release.

Local proof (isolated loopback, Linux): workspace Rust tests; fmt; workspace Clippy with warnings denied; native debug build; rust/tests/terminal.py including package installation and four-field registration, rejected confirmation and durable postconditions. No active user instance was mutated. Hosted review/checks and postmerge verification pending.

Actual isolated Core proof: `LASSO_CORE_PROBE_TARGET=/tmp/tui-364-target node rust/tests/catalog_core.mjs /home/maxbarrass/projects/service-lasso/service-lasso` passes install and registration through the Rust Client against Core HTTP, including exact Catalog version and registration target readback. Core checkout HEAD observed `02d48aed86ee7a597b6d7af49b5bc7a8635a9297`; separately measured loaded dist JavaScript SHA256 `ef916bb061eef492bae8ba434513c2f863fc17ff68e1f431a59fbfecfba5ee0b` (source HEAD alone is not a dist build identity). All workspace, services, registry and fixture release data were temporary and removed by finally cleanup.

Retained failed observations: first real-Core install receipt was rejected because the optional result was absent; first real-Core registration completion was rejected because runtime installed=false despite successful registration. Fixes preserve optional-result validation and separately verify exact Catalog package/version versus registered target existence. The first reusable probe attempt lacked a Rust toolchain under its isolated HOME; it now explicitly carries only the existing Cargo/Rustup toolchain paths while isolating Core state. Updated unit, PTY and actual-Core regressions pass.
