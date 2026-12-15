# SPEC-274 Stack fleet signals

Active. Issue #274, Phase 3a of #263. Extends SPEC-270 without changing roots,
mutation admission or Core contracts.

- SIGNAL-1. Stack renders eight tiles: Health, Attention, Operations, Listen ports,
  Inbox unread, Broker, Traefik and Core. At less than 120 columns they wrap into
  two rows. Counts identify their admitted scope and never imply total inventory
  from partial pages. Network allocation is not evidence of listening sockets;
  label allocated observations and explicitly withhold a listen count. Traefik
  entrypoints are configuration intent, never evidence that the proxy is up.
  Broker reference inventory is not provider readiness or lockout evidence.
  Core uptime uses stack-runtime; generation lane and log volume are not reported.
- SIGNAL-2. An independent bounded read polls visible unread Inbox under current actor/
  connection context, without changing Activity pages, filters or cursors. Only a
  complete untruncated unexpired unread-filter read supplies an exact visible unread count.
  Partial reads say partial; denial or context change clears prior counts. Reads
  bracket the same Core context and use monotonic serial plus connection epoch.
  The header displays current scoped Inbox observations in every view.
- ROW-1. Services retain runtime order and admitted favorites. A favorites strip
  lists only current generation-bound positive favorite observations, with scope
  and overflow labels. UPD comes only from updateStatus; REC explicitly remains
  not reported because no fleet recovery-state projection exists. Neither field
  grants actions or equates update metadata with an installed process version.
- COPY-1. No URL can be synthesized from label, protocol, allocated port, route
  intent or Core origin. Endpoint y copy requires an explicitly admitted public
  URL. Current Core has none; show the gap and expose no copy binding. Browser
  open remains reserved. Existing Logs OSC 52 admission is unchanged.
- PROOF-274. Verify closed projection decoding, partial/expired/denied reads,
  actor/connection/late-result isolation, independent header polling and compact
  rendering. Use distinct exact-head review, all hosted platform and native
  gates, isolated Core and audited 120×36/80×24 captures before normal merge.
  Missing projections are tracked upstream; no Core code or release work.

Core source contract gaps: service-lasso/service-lasso#2157. At unsupported tiny
canvases below 80×24 the established four-signal fallback preserves selected
service/inspector and recovery controls. Supported compact 80×24 shows all eight.
