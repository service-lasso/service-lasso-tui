package app

import (
	"fmt"
	"sort"
	"strings"
	"unicode/utf8"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/ansi"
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

// operatorRootPeer is shared by palette labels and target depth. A peer is an
// L1 destination without an item; service-addressed destinations remain L2.
func operatorRootPeer(journey string) bool {
	root := operatorRoot(journey)
	return journey == operatorRoots[root] || journey == "graph" || root == 2 || root == 4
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
		if operatorRootPeer(journey) && (journey == "graph" || operatorRoot(journey) == 2 || operatorRoot(journey) == 4) {
			label += " > " + operatorViewLabel(journey)
		}
		if service != "" {
			label = "L2 · Stack > " + service + " > " + operatorViewLabel(journey)
			if journey == "detail" {
				label = "L2 · Stack > " + service + " > Overview"
			}
		} else if !operatorRootPeer(journey) {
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
		if target.Service != "" || !operatorRootPeer(target.Journey) {
			m.navigationParent = &operatorNavigationFrame{Journey: operatorRoots[operatorRoot(target.Journey)]}
			if parent != nil && operatorRoot(parent.Journey) == operatorRoot(target.Journey) {
				m.navigationParent = parent
			}
		}
		m.journey, m.service, m.focus = target.Journey, target.Service, 1
		m.railFocused = false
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
	lines := []string{"> " + operatorText(p.Query) + "▏", fmt.Sprintf("Views and loaded services · %d/%d · read navigation", len(items), len(p.Items))}
	visible := max(1, m.overlayContentHeight()-len(lines))
	itemRows := make([][]string, len(items))
	available := max(1, m.overlayBodyWidth()-2)
	for i, item := range items {
		rows := operatorReviewWrap(item.Label, available)
		positions, _ := fuzzyPositions(strings.Join(rows, ""), p.Query)
		selected := make(map[int]bool, len(positions))
		for _, position := range positions {
			selected[position] = true
		}
		offset := 0
		for row, text := range rows {
			styled := ""
			for _, r := range text {
				value := string(r)
				if selected[offset] {
					value = operatorRender(operatorBaseStyle.Bold(true).Foreground(operatorAmber), value)
				}
				styled += value
				offset++
			}
			rows[row] = styled
		}
		hint := m.paletteKeys(item)
		if hint != "" {
			last := len(rows) - 1
			if ansi.StringWidth(rows[last]+hint) <= available {
				rows[last] += hint
			} else {
				rows = append(rows, strings.TrimSpace(hint))
			}
		}
		for row := range rows {
			marker := "  "
			if i == p.Selected && row == 0 {
				marker = "> "
			}
			rows[row] = marker + rows[row]
		}
		itemRows[i] = rows
	}
	if len(items) > 0 {
		selected := min(max(0, p.Selected), len(items)-1)
		start, end := selected, selected+1
		used := len(itemRows[selected])
		for start > 0 && used+len(itemRows[start-1]) <= visible {
			start--
			used += len(itemRows[start])
		}
		for end < len(items) && used+len(itemRows[end]) <= visible {
			used += len(itemRows[end])
			end++
		}
		for i := start; i < end; i++ {
			lines = append(lines, itemRows[i]...)
		}
	}

	if len(items) == 0 {
		lines = append(lines, "No matching views or observed services.")
	}
	return m.overlayScreen("Command palette", lines)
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
