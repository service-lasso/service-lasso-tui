# Dashboard check history (#339)

Active extension to SPEC-337 D1/D2. Read only the existing operator/v2
health-check-samples route in batches of up to 25 selected inventory IDs.
Validate frame identity, timestamps, ordering, count, window and states.
Use only observed HTTP checks for the timeline. Never substitute a probe
for aggregate health or treat unavailable fields as a count of zero.
Preserve runtime, incident access, authorization revocation and partial data.
Prove malformed and missing data, live read-only rendering, narrow and wide
layouts and terminal restore. No release, workspace or catalog mutation.
