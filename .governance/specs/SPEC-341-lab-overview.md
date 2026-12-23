# Active · #341 Dashboard parity
Extend SPEC-320 VIS-1/3. Show Overview first, synchronized CPU, memory,
network and API requests, 1/5/15 minute range, consumers and service drill-in.
Keep health, runtime and incidents accessible. Use monotonic measured deltas
with gaps on reset, missing reads or pause. Identify Linux terminal host
measurements separately from operator/v2 telemetry. Never attribute a local
process to a service without evidence. Only demo mode may generate history.
Verify 80x24 through 240x54, keyboard, pointer, refresh and live PTY.

Monitor details follow the lab section shortcuts. Display Linux terminal-host
block-device throughput independently per device using kernel sector counters.
Do not sum partitions or claim these are service mounts. Show observed incidents
in Alerts and preserve access to the previous health and runtime inspector.
