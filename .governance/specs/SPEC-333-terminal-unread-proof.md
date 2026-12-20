# SPEC-333: Conditional Go terminal unread proof

Issue #333; extends SPEC-006 without changing the Go UI contract.

- UNREAD-1 Require Stack location, service summary and NAME/STATE/UPTIME/PORT
  independently of the optional unread badge. The empty inventory summary is
  `0 services`; positive inventory summaries retain their state-count separator.
- UNREAD-2 Before navigation, query the owned Core fleet inbox with filter=unread,
  no serviceId or cursor. Require successful, valid projection evidence. Count
  only visible unread rows; require the exact positive badge (including + for a
  partial page). A complete zero projection must not require a zero badge.
- UNREAD-3 Preserve successful TUI inbox request observation and all subsequent
  navigation, raw-mode, help, quit and reap checks. Regress complete empty,
  positive, partial and unavailable/malformed projection behavior.
