# Active · #364 · Rust Catalog guarded actions

CA1 Catalog install uses Core catalog availability and exact public selection, revision-bound preview, typed confirmation, and one consumed submission. Registration accepts only approved repository, release tag, exact commit and manifest digest, binds all fields to Core preview, and rechecks policy/context before execute.
CA2 Updates expose check/download via lifecycle grants and install via the Core update form. All actions require current authorization/revision, explicit confirmation, context continuity and durable operation readback. No automatic submission retry is permitted after an uncertain outcome.
CA3 Catalog keyboard routes and registration form retain input ownership and cancellation. Offline demo sends no mutation. Receipts distinguish acceptance from success and verify operation identity. Tests use isolated loopback fixtures, never an active user instance.
