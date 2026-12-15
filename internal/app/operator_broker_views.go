package app

import (
	"fmt"
	"sort"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
)

var operatorBrokerSections = []operatorSection{
	{"i", "Inventory", "secrets_broker"}, {"p", "Providers", "secrets_broker"},
	{"t", "Topology", "secrets_broker"}, {"r", "Review", "secrets_broker"}, {"f", "RAM files", "secrets_broker"},
}

func (m operatorModel) brokerInspecting() bool {
	return m.journey == "secrets_broker" && m.service == "" && m.navigationLevel() == 2
}
func (m operatorModel) brokerSectionIndex() int {
	return max(0, min(m.brokerSection, len(operatorBrokerSections)-1))
}
func (m operatorModel) brokerOpenAvailable() bool {
	return m.journey == "secrets_broker" && m.navigationLevel() == 1 && !m.loading && m.pageSelectionCurrent() && !m.observationDisplayBlocked() && m.filteredRowAvailable()
}

// Section switches are presentation-only: no new scope, HTTP read, draft or
// permission is manufactured by moving within the same admitted inventory.
func (m operatorModel) brokerCommand(key string) func(*operatorModel) tea.Cmd {
	if !m.brokerInspecting() {
		return nil
	}
	if key == "esc" {
		return func(m *operatorModel) tea.Cmd {
			if m.navigationParent != nil {
				offset := m.navigationParent.Row - m.navigationParent.Scroll
				m.navigationParent.Row = m.row
				m.navigationParent.Scroll = max(0, m.row-offset)
			}
			return m.navigationBack()
		}
	}
	if key == "left" || key == "right" {
		return func(m *operatorModel) tea.Cmd {
			direction := 1
			if key == "left" {
				direction = -1
			}
			m.brokerSection = (m.brokerSectionIndex() + len(operatorBrokerSections) + direction) % len(operatorBrokerSections)
			m.brokerOffset = 0
			return nil
		}
	}
	for index, section := range operatorBrokerSections {
		if key == section.Key {
			return func(m *operatorModel) tea.Cmd { m.brokerSection, m.brokerOffset = index, 0; return nil }
		}
	}
	switch key {
	case "up", "k", "down", "j", "home", "end", "pgup", "pgdown":
		return func(m *operatorModel) tea.Cmd {
			delta := 1
			if key == "up" || key == "k" {
				delta = -1
			}
			if key == "pgup" {
				delta = -max(1, m.height/2)
			}
			if key == "pgdown" {
				delta = max(1, m.height/2)
			}
			m.brokerOffset += delta
			if key == "home" {
				m.brokerOffset = 0
			}
			if key == "end" {
				m.brokerOffset = len(m.brokerWrappedContent())
			}
			m.brokerOffset = max(0, min(m.brokerOffset, max(0, len(m.brokerWrappedContent())-1)))
			return nil
		}
	}
	return nil
}

func (m operatorModel) brokerScopeLabel() string {
	if m.pageSelectionExpired(m.observationTime()) {
		return "Inventory scope: expired retained snapshot; refresh required for current coverage"
	}
	if m.secretsBroker.Complete && !m.secretsBroker.Truncated && !m.secretsBroker.Stale {
		return "Inventory scope: complete admitted snapshot"
	}
	return "Inventory scope: incomplete or retained; membership shown is observed only"
}
func brokerGroups(rows []api.OperatorSecretsBrokerRow) map[string]map[string][]api.OperatorSecretsBrokerRow {
	groups := map[string]map[string][]api.OperatorSecretsBrokerRow{}
	for _, row := range rows {
		if groups[row.Provider] == nil {
			groups[row.Provider] = map[string][]api.OperatorSecretsBrokerRow{}
		}
		groups[row.Provider][row.Namespace] = append(groups[row.Provider][row.Namespace], row)
	}
	return groups
}
func brokerSortedKeys[T any](values map[string]T) []string {
	keys := make([]string, 0, len(values))
	for key := range values {
		keys = append(keys, key)
	}
	sort.Strings(keys)
	return keys
}
func (m operatorModel) brokerContent() []string {
	if m.loading {
		return []string{"Loading Secrets Broker metadata..."}
	}
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() {
		notice := m.errorText
		if notice == "" {
			notice = "Current Secrets Broker read unavailable; refresh to re-establish this view."
		}
		return []string{notice}
	}
	lines := []string{m.brokerScopeLabel()}
	if m.errorText != "" {
		lines = append(lines, m.errorText)
	}
	if status := m.secretsBroker.status(); status != "" {
		lines = append(lines, status)
	}
	groups := brokerGroups(m.secretsBroker.Rows)
	switch m.brokerSectionIndex() {
	case 0:
		lines = append(lines, "Reference state is not provider health or mapping status.")
		if len(m.secretsBroker.Rows) == 0 {
			return append(lines, "No references in the admitted inventory.")
		}
		for _, row := range m.secretsBroker.Rows {
			lines = append(lines, operatorSecretsBrokerRows([]api.OperatorSecretsBrokerRow{row})...)
		}
	case 1:
		lines = append(lines, "Providers observed in admitted inventory (not a provider catalogue):")
		if len(groups) == 0 {
			lines = append(lines, "No provider membership observed in the admitted inventory.")
		}
		for _, provider := range brokerSortedKeys(groups) {
			lines = append(lines, "Provider: "+provider, "  Observed namespaces: "+strings.Join(brokerSortedKeys(groups[provider]), ", "))
		}
		lines = append(lines, "Health, lifecycle, priority and last checked: not reported by Core.", "Provider test, refresh and reconnect: unavailable; guarded v2 flow not advertised.")
	case 2:
		lines = append(lines, "Observed provider > namespace > reference > consuming service:")
		if len(groups) == 0 {
			lines = append(lines, "No relationships observed in the admitted inventory.")
		}
		for _, provider := range brokerSortedKeys(groups) {
			lines = append(lines, provider)
			for _, namespace := range brokerSortedKeys(groups[provider]) {
				lines = append(lines, "  "+namespace)
				for _, row := range groups[provider][namespace] {
					lines = append(lines, "    "+row.Ref+" ["+row.Status+"]")
					if len(row.ServiceIDs) == 0 {
						lines = append(lines, "      Consuming services: none in this reference row")
					}
					for _, service := range row.ServiceIDs {
						lines = append(lines, "      "+service)
					}
				}
			}
		}
		lines = append(lines, "Secret-like variable mapping hints: not reported by Core.")
	case 3:
		lines = append(lines, "Mapping review: not reported by Core.", "Unmapped secret-like variables and mapping status are unavailable.", "No zero-findings or resolved-mapping claim can be made from reference state.", "Upstream projection: Core #2162.")
	case 4:
		lines = append(lines, "RAM/WebDAV file metadata: not reported by Core.", "File names, sizes, grants and download counts are unavailable.", "Upstream projection: Core #2162.")
	}
	return append(lines, "Read-only metadata · reveal and KV writes remain browser-only.")
}
func (m operatorModel) brokerWrappedContent() []string {
	wrapped := []string{}
	for _, line := range m.brokerContent() {
		wrapped = append(wrapped, strings.Split(ansi.Wordwrap(operatorText(line), max(1, m.width-4), ""), "\n")...)
	}
	return wrapped
}

func (m operatorModel) brokerView() string {
	width := max(1, m.width)
	labels := make([]string, len(operatorBrokerSections))
	for i, s := range operatorBrokerSections {
		labels[i] = s.Key + " " + s.Label
	}
	tabs := ui.Tabs(labels, m.brokerSectionIndex(), width)
	context, global := m.overlayFooterParts()
	budget := max(1, m.height-2-len(tabs)-len(context)-len(global)-2)
	wrapped := m.brokerWrappedContent()
	offset := max(0, min(m.brokerOffset, max(0, len(wrapped)-budget)))
	body := wrapped[offset:min(len(wrapped), offset+budget)]
	title := fmt.Sprintf("Secrets Broker · %s", operatorBrokerSections[m.brokerSectionIndex()].Label)
	body = (ui.Panel{Title: title, Lines: body, Width: width, Height: budget + 2, Theme: operatorUITheme()}).Render()
	return m.renderScreen(ui.Screen{Header: m.operatorConnectionHeader(width), Breadcrumb: m.navigationBreadcrumb(), Tabs: tabs, Body: body, ContextFooter: context, GlobalFooter: global})
}
