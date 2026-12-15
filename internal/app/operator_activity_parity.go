package app

import (
	"github.com/charmbracelet/x/ansi"
	"strings"
	"time"
)

func (m operatorModel) queueItemDetail() ([]string, bool) {
	if m.journey != "queue" || m.navigationItem == "" || m.navigationLevel() != 2 {
		return nil, false
	}
	if !m.pageSelectionCurrent() || m.observationDisplayBlocked() || m.pageSelectionExpired(time.Now()) {
		return []string{"Selected Queue metadata unavailable; refresh the current scoped read."}, true
	}
	for _, r := range m.queue.Rows {
		if r.RowID == m.navigationItemID {
			lines := []string{r.ServiceID + " · " + r.Kind + " · " + r.Status, r.Summary}
			if r.PlanID != nil {
				lines = append(lines, "Plan ID: "+*r.PlanID, "Planned action: not reported by Core.", "Plan metadata does not authorize execution; use the guarded Run plan flow.")
			} else {
				lines = append(lines, "No plan reported for this Queue row.")
			}
			var wrapped []string
			for _, line := range lines {
				wrapped = append(wrapped, strings.Split(ansi.Hardwrap(operatorText(line), max(10, m.width-12), false), "\n")...)
			}
			return wrapped, true
		}
	}
	return []string{"Selected Queue row is no longer present in the current read."}, true
}
