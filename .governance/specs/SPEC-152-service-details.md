# SPEC-152 Primary Service Details

Active Development #152 under SPEC-001 TUI-DASHBOARD and TUI-KEYBOARD and
SPEC-007 operator theme. Stack Enter and the existing Services menu open the
selected service's admitted detail. Use the shared terminal theme to show its
identity, description, lifecycle and health, and installed/configured state.
Unknown fields remain unknown. Keep the existing Overview, Dependencies and
Endpoints tabs. Bound rows to the terminal and allow keyboard traversal of
long dependency and endpoint lists.

Offer direct keyboard navigation to the same service's Lifecycle and Logs
from an admitted current detail. Navigation issues only the existing read.
A pending mutation, missing or failed read, stale selection and custody
warning retain the original safe view. The compact and monochrome layouts
carry the same actionable text. Verify focused Go tests and live 120×32 and
80×24 terminal inspection of a healthy service in the full disposable default
Core stack.

## NAV-5 — shared service section chrome (#255)

At L2 every service section uses a bordered identity, reported process/health
and single description line, followed by breadcrumb and discoverable section
keys. Unknown observations stay explicit; no locally inferred uptime is shown.
Primary sections and a more row wrap without dropping keys at 80×24 and 120×36.
Managed terminal attachment and L3 safety/editor rendering retain their dedicated
behavior. Safety lines take precedence in constrained viewports. Validate actual
View output across every service section at both required sizes.
