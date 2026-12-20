package app

import (
	"strings"
	"time"

	"github.com/charmbracelet/x/ansi"
)

func operatorSnapshotStatus(snapshot, expiry string, complete, stale, truncated bool, rows int, now time.Time) string {
	if snapshot == "" {
		return ""
	}
	status := "incomplete"
	if complete {
		status = "complete"
		if rows == 0 {
			status = "complete; no rows"
		}
	}
	if truncated {
		status = "truncated; omitted rows remain unknown"
	}
	if stale || operatorSnapshotExpired(expiry, now) {
		status = "stale; retained rows need refresh"
	}
	if relative := operatorRelativeExpiry(expiry, now); relative != "" {
		return "Snapshot: " + status + " · " + relative
	}
	return "Snapshot: " + status
}

func operatorRelativeExpiry(expiry string, now time.Time) string {
	if expiry == "" {
		return ""
	}
	parsed, err := time.Parse(time.RFC3339Nano, expiry)
	if err != nil {
		return ""
	}
	if !parsed.After(now) {
		return "expired"
	}
	return "expires in " + operatorCompactDuration(parsed.Sub(now))
}

func (m operatorModel) l1SnapshotLine(width int) string {
	status := m.snapshotStatus()
	if strings.TrimSpace(status) == "" || width <= 0 {
		return ""
	}
	left, right := status, ""
	if at := strings.LastIndex(status, " · expires "); at >= 0 {
		left = status[:at]
		right = strings.TrimPrefix(status[at+3:], " ")
	}
	muted := operatorPlainStyle.Foreground(operatorMuted)
	available := max(1, width-1)
	if right != "" && ansi.StringWidth(right)+4 <= available {
		left = ansi.Truncate(" "+left, max(1, available-ansi.StringWidth(right)-1), "…")
		gap := max(1, available-ansi.StringWidth(left)-ansi.StringWidth(right))
		return stackPad(muted, left+strings.Repeat(" ", gap)+right, width)
	}
	return stackPad(muted, " "+left, width)
}
func (m operatorModel) snapshotStatus() string {
	if !m.pageSelectionCurrent() {
		return ""
	}
	now := m.observationTime()
	switch m.journey {
	case "overview":
		p := m.services
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "graph":
		p := m.graph
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, false, len(p.Nodes), now)
	case "variables":
		p := m.variables
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "endpoints":
		p := m.endpoints
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "health_history":
		p := m.health
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "history":
		p := m.history
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "inbox":
		p := m.inbox
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "queue":
		p := m.queue
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "audit":
		p := m.audit
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	case "logs":
		p := m.logs
		return operatorSnapshotStatus(p.Snapshot, p.Expiry, p.Complete, p.Stale, p.Truncated, len(p.Rows), now)
	}
	return m.adminSnapshotStatus()
}
