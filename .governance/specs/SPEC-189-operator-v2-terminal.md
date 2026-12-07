# SPEC-189 — Read-only operator terminal and explicit input

Active. TUI #189 uses the Service Lasso Core #1869 terminal HTTP contract.
Parent parity tracker is TUI #159.

TER-1. Open Terminal from Service Details on a supported loopback connection.
An attachment starts read-only. Show unsupported, blocked, expired and closed
states. Reserve Ctrl+] to leave immediately, revoking the viewer and any input
authority without stopping the service. A closed terminal drains retained data
before reporting completion.

TER-2. Require an explicit input request and a fresh, bound confirmation for
each controller grant. Show the exact operation and its effects before a separate confirmation.
Keep its short-lived challenge inside the viewer and display the active input mode. Forward only supported keys and bounded paste. Resize
the process only while the confirmed controller is active. Cancel, disable,
detach, stale selection, expiry and generation changes prevent further input.

TER-3. Use a bounded, closed operator/v2 transport for the terminal alone.
Keep viewer/controller credentials, approvals and raw terminal I/O outside
the generic observation and Bubble Tea message lifetimes. Release the
private session on navigation or exit. Render bounded owned cells, process
only local cursor, erase and style controls, and ignore host effects. Show
loss on a retained output gap. Never replay output or persist granted data.

TER-4. Test closed DTOs, binding and confirmation refusals, output cursor
continuity, rendering of split UTF-8, control containment, reserved keys and
resize. Exercise the managed terminal through real Core in the Linux, macOS
and Windows ordinary local E2E lanes, including Windows ConPTY. Verify Echo
input, resize, continued service after detach and final output. Test evidence
may match known fixture text and finite results without keeping raw frames.
