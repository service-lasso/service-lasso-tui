# #399 controlled seed observations

Scope: SPEC-399 S1–S3, ordinary Python harness only. Base develop 2f195b4.
The retained real Windows failure is #385 job161402514360, after lifecycle stop
at config history seed backup. Prior #392 failed at the same broad stage.
Neither failure identifies an underlying cause; no retry implies attribution.

Controlled checks: `python3 scripts/local-e2e-config-seed.test.py` passes four
cases with subcases: initial GET / PUT / subsequent GET HTTPError, identical
exception object propagation, no additional requests, transport/timeout/invalid
JSON failures, shape and original acceptance refusal, success request order and
unchanged PUT payload. Canary never appears in emitted observations.
`node --test scripts/local-e2e-forms.test.mjs`: 12 pass.
`python3 -m py_compile scripts/local_e2e_config_seed.py scripts/local-e2e-forms.py`
and `git diff --check`: pass. These are controlled Linux checks, not Windows
ConPTY or real-runtime acceptance. Native Windows evidence remains required.

Observation is attached to existing checks before execution. Exact fixed step
labels localize GET/decode/PUT/acceptance/readback failures, with finite category
and numeric HTTP error status only. Existing outer failure handling still owns
the original exception; no URL, error string, body, content or revision ID enters
this new evidence. Existing request count, timeout, acceptance and runtime remain.
