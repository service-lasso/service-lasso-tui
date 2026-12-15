package app

import (
	"fmt"
	"strings"
	"time"

	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

// A record is one closed DTO, regardless of how many lines its detail uses.
// Its identity is never a formatted label, index, or expanded policy line.
type operatorAdminRecord struct {
	ID, Subject, Summary string
	Detail               []string
}

func (m operatorModel) adminRecords() ([]operatorAdminRecord, bool) {
	var records []operatorAdminRecord
	add := func(id, subject, summary string, detail []string) {
		records = append(records, operatorAdminRecord{id, subject, summary, detail})
	}
	switch m.journey {
	case "runtime":
		if m.adminRuntime != nil {
			f := m.adminRuntime
			add("core-runtime", "Core", "observed uptime "+stackUptime(f.CoreUptimeMS, ""), []string{"Source: operator/v2 stack-runtime (Core only)", "Observed: " + f.ObservedAt, "Observed uptime: " + stackUptime(f.CoreUptimeMS, ""), "Receipt: " + m.adminRuntimeFreshness(), "Status / summary / last check / last restart: not reported by Core."})
		}
	case "admin_variables":
	// Core's Variables route requires a service ID. A successful navigation is
	// not an inventory receipt and must not synthesize one from service reads.
	case "network":
		for _, r := range m.network.Rows {
			add(r.RowID, r.ServiceID+"/"+r.EndpointID, r.Exposure+" · allocated="+operatorSecurityYesNo(r.Allocated), append(operatorNetworkRows([]api.OperatorNetworkRow{r}), "Bind / URL: not reported by Core."))
		}
	case "routes":
		for _, r := range m.routes.Rows {
			add(r.RowID, r.ServiceID+"/"+r.EndpointID, r.Provider+" · "+r.State+operatorRouteIntentLabel(r.IntentOnly), append(operatorRoutesRows([]api.OperatorRoutesRow{r}), "Host / path / target URL: not reported by Core."))
		}
	case "installed":
		for _, r := range m.installed.Rows {
			add(r.RowID, r.ServiceID+": "+r.Name, "installed="+operatorSecurityYesNo(r.Installed)+" running="+operatorSecurityYesNo(r.Running), append(operatorInstalledRows([]api.OperatorInstalledRow{r}), "Package / install / config / data paths: not reported by Core."))
		}
	case "mcp":
		for _, r := range m.mcp.Rows {
			detail := operatorMcpRows([]api.OperatorMcpRow{r})
			subject, summary := r.RowID, "metadata"
			if len(detail) > 0 {
				subject = detail[0]
			}
			if r.Status != nil {
				summary = r.Status.Mode
			}
			add(r.RowID, subject, summary, append(detail, "Connection URL / stdio / clients / role matrix / approvals: not reported by Core."))
		}
	case "security":
		for _, r := range m.security.Rows {
			subject, summary := r.RowID, "read-only"
			if r.Policy != nil {
				subject = "Runtime policy"
			}
			if r.Actor != nil {
				subject = "Current actor: " + r.Actor.ActorKind
				summary = r.Actor.ActorKind
			}
			if r.Group != nil {
				subject = "Group template: " + r.Group.Label
				summary = "template, not membership"
			}
			if r.Permission != nil {
				subject = "Permission: " + r.Permission.PermissionID
				summary = r.Permission.Label
			}
			if r.Provider != nil {
				subject = "Identity provider kind"
				summary = r.Provider.ProviderKind
			}
			add(r.RowID, subject, summary, append(operatorSecurityRows([]api.OperatorSecurityRow{r}), "Actor IDs / assignments / provider mappings: not reported by Core."))
		}
	case "telemetry":
		for _, r := range m.telemetry.Rows {
			detail := operatorTelemetryRows([]api.OperatorTelemetryRow{r})
			subject := "Signal"
			if len(detail) > 0 {
				subject = detail[0]
			}
			summary := "aggregate metadata"
			if r.Summary != nil {
				subject = "API requests"
				summary = fmt.Sprintf("%d/%d retained · %d dropped", r.Summary.RetainedCount, r.Summary.Capacity, r.Summary.DroppedCount)
			}
			add(r.RowID, subject, summary, append(detail, "Request-rate / latency time series: not reported by Core."))
		}
	default:
		return nil, false
	}
	return records, true
}
func (m operatorModel) adminCoverageNote() string {
	switch m.journey {
	case "admin_variables":
		return "Global Variables inventory: not reported by Core (Core #2161)."
	case "runtime":
		return "Core observation only; service runtimes remain scoped to Stack rows."
	case "network":
		return "Bind / URL: not reported by Core."
	case "routes":
		return "Host / path / target URL: not reported by Core."
	case "installed":
		return "Package / install / config / data paths: not reported by Core."
	case "mcp":
		return "Connection / clients / role matrix / approvals: not reported by Core."
	case "security":
		return "Actor IDs / assignments / mappings: not reported by Core."
	case "telemetry":
		return "Time series: not reported by Core; aggregate signals below."
	}
	return ""
}
func (m operatorModel) adminItemDetail() ([]string, bool) {
	records, ok := m.adminRecords()
	if !ok {
		return nil, false
	}
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() || m.formReadFailed() && !m.observationCanRenderRetained() || m.pageSelectionExpired(time.Now()) {
		return []string{"Selected metadata unavailable; refresh the current scoped read."}, true
	}
	for _, r := range records {
		if r.ID == m.navigationItemID {
			lines := []string{}
			for _, line := range append([]string{r.Subject + " · " + r.Summary}, r.Detail...) {
				lines = append(lines, strings.Split(ansi.Hardwrap(operatorText(line), max(10, m.width-12), false), "\n")...)
			}
			return lines, true
		}
	}
	return []string{"Selected record is no longer present in the current read. Escape to the table."}, true
}
func (m operatorModel) adminTableColumns() []ui.Column {
	width := max(20, m.width-8)
	left := max(12, width/2)
	return []ui.Column{{Name: "SUBJECT", Width: left}, {Name: "REPORTED STATE", Width: max(8, width-left-3)}}
}
func (m operatorModel) adminTableRows(records []operatorAdminRecord) []string {
	cells := make([][]string, len(records))
	for i, r := range records {
		cells[i] = []string{operatorText(r.Subject), operatorText(r.Summary)}
	}
	t := ui.Table{Columns: m.adminTableColumns(), Rows: cells, Selected: -1, Width: max(1, m.width-4), Height: len(cells) + 1, Theme: operatorUITheme()}
	lines := t.Render()
	if len(lines) == 0 {
		return nil
	}
	for i := 1; i < len(lines); i++ {
		lines[i] = strings.TrimPrefix(lines[i], "  ")
	}
	return lines[1:]
}
func (m operatorModel) adminTableHeading() string {
	c := m.adminTableColumns()
	return ui.Fit(c[0].Name, c[0].Width) + " " + c[1].Name
}

func (m operatorModel) activitySummary() string {
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() {
		return ""
	}
	scope := m.service
	if scope == "" {
		scope = "actor-visible services"
	}
	switch m.journey {
	case "inbox":
		p := m.inbox
		if p.Snapshot == "" {
			return "Inbox counters: current scope not yet reported."
		}
		unread, visible, hidden := 0, 0, 0
		for _, r := range p.Rows {
			if r.Status == "unread" {
				unread++
			}
			if r.Visibility == "hidden" {
				hidden++
			} else {
				visible++
			}
		}
		limit := "complete filter"
		if !p.Complete || p.Truncated {
			limit = "partial filter"
		}
		if p.Stale || m.pageSelectionExpired(time.Now()) {
			limit = "retained filter"
		}
		other := "hidden total unknown"
		if m.filter() == "hidden" {
			other = "visible total unknown"
		}
		return fmt.Sprintf("Inbox %s loaded rows: unread %d · visible %d · hidden %d\n%s; %s", m.filter(), unread, visible, hidden, limit, other)
	case "audit":
		if m.audit.Snapshot == "" {
			return "Audit integrity / source / durable count: not yet reported."
		}
		verified, unverified, failed := 0, 0, 0
		for _, r := range m.audit.Rows {
			if r.Integrity == "failed" {
				failed++
				unverified++
			} else if r.Integrity == "verified" {
				verified++
			} else {
				unverified++
			}
		}
		integrity := "unverified"
		if failed == len(m.audit.Rows) && failed > 0 {
			integrity = "failed rows"
		}
		if verified > 0 && unverified == 0 {
			integrity = "verified rows"
		}
		if verified > 0 && unverified > 0 {
			integrity = "mixed"
		}
		if m.observationRetained(m.observationTime()) {
			integrity = "retained " + integrity
		} else if !m.audit.Complete || m.audit.Truncated {
			integrity = "partial " + integrity
		}
		return fmt.Sprintf("Audit: %s · %d projected rows · failed %d\nSource: operator/v2 Audit projection · %s / %s\nDurable count unknown; whole chain not reported; source may be capped.", integrity, len(m.audit.Rows), failed, scope, m.filter())
	}
	return ""
}

func (m operatorModel) adminDetailActive() bool {
	return operatorAdminRecordJourney(m.journey) && m.navigationLevel() == 2 && m.navigationItem != ""
}
func (m *operatorModel) moveAdminDetail(key string) {
	lines, _ := m.adminItemDetail()
	last := max(0, len(lines)-1)
	switch key {
	case "up", "k":
		m.adminDetailOffset--
	case "down", "j":
		m.adminDetailOffset++
	case "pgup":
		m.adminDetailOffset -= max(1, m.height-16)
	case "pgdown":
		m.adminDetailOffset += max(1, m.height-16)
	case "home":
		m.adminDetailOffset = 0
	case "end":
		m.adminDetailOffset = last
	}
	m.adminDetailOffset = max(0, min(last, m.adminDetailOffset))
}

func operatorRouteIntentLabel(intent bool) string {
	if intent {
		return " [intent]"
	}
	return ""
}

func operatorAdminRecordJourney(journey string) bool {
	switch journey {
	case "runtime", "admin_variables", "security", "mcp", "network", "routes", "installed", "telemetry":
		return true
	}
	return false
}
func (m operatorModel) adminRuntimeFreshness() string {
	now := m.observationTime()
	if m.adminRuntimeReceipt.IsZero() || now.Before(m.adminRuntimeReceipt) {
		return "receipt time unavailable; refresh"
	}
	age := now.Sub(m.adminRuntimeReceipt).Truncate(time.Second)
	if age > 3*m.observationInterval() {
		return fmt.Sprintf("retained observation, %s old; refresh", age)
	}
	return fmt.Sprintf("observed %s ago", age)
}
