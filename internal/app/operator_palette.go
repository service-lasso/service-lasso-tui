package app

import (
	"fmt"
	"sort"
	"strings"
	"unicode/utf8"

	tea "github.com/charmbracelet/bubbletea"
)

type operatorPaletteItem struct{ Label, Search, Journey, Service string }
type operatorPalette struct {
	Query    string
	Selected int
	Items    []operatorPaletteItem
}

// Subsequence matching permits abbreviated service IDs without inventing actions.
func paletteScore(query, target string) (int, bool) {
	wanted, candidate := []rune(strings.ToLower(query)), []rune(strings.ToLower(target))
	if len(wanted) == 0 {
		return 0, true
	}
	at, score, previous := 0, 0, -1
	for _, letter := range wanted {
		for at < len(candidate) && candidate[at] != letter {
			at++
		}
		if at == len(candidate) {
			return 0, false
		}
		if previous < 0 {
			score += at * 4
		} else {
			score += at - previous - 1
		}
		previous = at
		at++
	}
	return score, true
}
func (p *operatorPalette) matches() []operatorPaletteItem {
	type ranked struct {
		item  operatorPaletteItem
		score int
	}
	found := []ranked{}
	for _, item := range p.Items {
		if score, ok := paletteScore(p.Query, item.Search); ok {
			if strings.EqualFold(p.Query, item.Journey) {
				score = -1000
			} else if item.Service != "" && strings.EqualFold(p.Query, item.Service) {
				score = -900
				if item.Journey == "detail" {
					score = -950
				}
			}
			found = append(found, ranked{item, score})
		}
	}
	sort.SliceStable(found, func(i, j int) bool { return found[i].score < found[j].score })
	items := make([]operatorPaletteItem, len(found))
	for i, item := range found {
		items[i] = item.item
	}
	return items
}
func (m *operatorModel) openPalette() {
	selected := m.service
	if m.journey == "overview" && m.focus == 1 && m.pageSelectionCurrent() {
		rows := m.overviewServices()
		if m.row >= 0 && m.row < len(rows) {
			selected = rows[m.row].ServiceID
		}
	}
	p := &operatorPalette{}
	for _, journey := range operatorViews {
		service := ""
		if operatorJourneyNeedsService(journey) {
			if selected == "" {
				continue
			}
			service = selected
		}
		label := fmt.Sprintf("L1 · %s", operatorRootLabels[operatorRoot(journey)])
		if journey == "security" {
			label += " > Security"
		}
		if service != "" {
			label = "L2 · Stack > " + service + " > " + operatorViewLabel(journey)
			if journey == "detail" {
				label = "L2 · Stack > " + service + " > Overview"
			}
		} else if journey != operatorRoots[operatorRoot(journey)] {
			label = "L2 · " + operatorRootLabels[operatorRoot(journey)] + " > " + operatorViewLabel(journey)
		}
		p.Items = append(p.Items, operatorPaletteItem{label, label + " " + journey, journey, service})
	}
	seen := map[string]bool{selected: true}
	for _, service := range m.services.Rows {
		if service.ServiceID == "" || seen[service.ServiceID] {
			continue
		}
		seen[service.ServiceID] = true
		label := "L2 · Stack > " + service.ServiceID + " > Overview"
		p.Items = append(p.Items, operatorPaletteItem{label, service.ServiceID + " " + service.DisplayName, "detail", service.ServiceID})
	}
	m.palette = p
}
func (m *operatorModel) paletteKey(key tea.KeyMsg) tea.Cmd {
	p := m.palette
	// Text batches must never be interpreted as control-key names.
	if key.Type == tea.KeyRunes {
		if !key.Alt && utf8.RuneCountInString(p.Query)+len(key.Runes) <= 128 {
			p.Query += string(key.Runes)
			p.Selected = 0
		}
		return nil
	}
	if key.Type == tea.KeySpace {
		if !key.Alt && utf8.RuneCountInString(p.Query) < 128 {
			p.Query += " "
			p.Selected = 0
		}
		return nil
	}
	switch key.Type {
	case tea.KeyEsc, tea.KeyCtrlK:
		m.palette = nil
	case tea.KeyCtrlC:
		m.invalidate()
		return tea.Quit
	case tea.KeyUp:
		if p.Selected > 0 {
			p.Selected--
		}
	case tea.KeyDown:
		if p.Selected+1 < len(p.matches()) {
			p.Selected++
		}
	case tea.KeyBackspace, tea.KeyCtrlH:
		value := []rune(p.Query)
		if len(value) > 0 {
			p.Query = string(value[:len(value)-1])
			p.Selected = 0
		}
	case tea.KeyEnter:
		items := p.matches()
		if p.Selected < 0 || p.Selected >= len(items) {
			return nil
		}
		target := items[p.Selected]
		m.palette = nil
		m.navigationTaskOpen = false
		m.navigationInspection = ""
		m.navigationInspectionAction = ""
		if m.draft.Dirty && !m.draft.Sent {
			m.draft.Retired = true
		}
		m.navigationTasksRetired = m.navigationRetainedTaskPending()
		if m.catalogInstall != nil && !m.catalogInstall.Sent {
			m.catalogInstall = nil
		}
		if m.registerForm != nil && !m.registerForm.Sent {
			m.registerForm = nil
		}
		if m.configHistory.Restore != nil && !m.configHistory.Restore.Sent {
			m.configHistory.Restore = nil
		}
		m.configHistory.Diff = nil
		m.logSearchDraft = nil
		m.pinnedRelease = nil
		m.cancelReviewID = ""
		m.declaredReadReview = false
		m.navigationItem = ""
		m.navigationItemID = ""
		parent := m.navigationParent
		if parent == nil && m.navigationLevel() == 1 {
			parent = &operatorNavigationFrame{m.journey, "", m.row, m.scroll, m.detailTab, m.configTab}
		}
		m.rememberJourneyPosition()
		m.invalidate()
		m.navigationParent = nil
		if target.Service != "" || target.Journey != operatorRoots[operatorRoot(target.Journey)] {
			m.navigationParent = &operatorNavigationFrame{Journey: operatorRoots[operatorRoot(target.Journey)]}
			if parent != nil && operatorRoot(parent.Journey) == operatorRoot(target.Journey) {
				m.navigationParent = parent
			}
		}
		m.journey, m.service, m.focus = target.Journey, target.Service, 1
		if target.Journey == "detail" {
			m.detailTab = 0
		}
		m.restoreJourneyPosition()
		// Only the existing read loader is reachable. No editor/preview/submit call.
		return m.load(nil)
	}
	return nil
}
func (m operatorModel) paletteView() string {
	p := m.palette
	items := p.matches()
	lines := []string{m.navigationBreadcrumb() + " · Command palette", "> " + operatorText(p.Query) + "▏", "Views and loaded services · read navigation"}
	visible := m.height - 6
	if visible < 1 {
		visible = 1
	}
	if m.height == 0 {
		visible = 12
	}
	start := operatorVisibleStart(p.Selected, len(items), visible)
	for i := start; i < len(items) && i < start+visible; i++ {
		marker := "  "
		if i == p.Selected {
			marker = "> "
		}
		lines = append(lines, marker+operatorText(items[i].Label+m.paletteKeys(items[i])))
	}
	if len(items) == 0 {
		lines = append(lines, "No matching views or observed services.")
	}
	lines = append(lines, m.bindings().ForScope(m.keyScope()).Footer(m, false), m.operatorGlobalHints())
	width := m.width
	if width < 1 {
		width = 80
	}
	for i := range lines {
		lines[i] = padLine(lines[i], width)
	}
	if m.height > 0 && len(lines) > m.height {
		lines = lines[:m.height]
	}
	return strings.Join(lines, "\n")
}

// Only expose destination keys that are admitted in the current scope.
func (m operatorModel) paletteKeys(item operatorPaletteItem) string {
	m.palette = nil
	m.helpOpen = false
	candidates := []string{}
	if m.navigationLevel() == 1 && item.Service == "" && item.Journey == operatorRoots[operatorRoot(item.Journey)] {
		candidates = append(candidates, fmt.Sprint(operatorRoot(item.Journey)+1))
	}
	if m.navigationLevel() == 2 && m.service != "" && item.Service == m.service {
		for _, section := range m.navigationSections() {
			if section.Journey == item.Journey {
				candidates = append(candidates, section.Key)
				break
			}
		}
	}
	var hints []string
	for _, binding := range m.bindings().ForScope(m.keyScope()) {
		if enabled, _ := binding.Enabled(m); enabled {
			for _, candidate := range candidates {
				for _, k := range binding.Keys.Keys() {
					if candidate == k {
						hints = append(hints, k)
					}
				}
			}
		}
	}
	if len(hints) == 0 {
		return ""
	}
	return " [" + strings.Join(hints, "/") + "]"
}
