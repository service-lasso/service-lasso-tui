package app

import (
	"github.com/charmbracelet/x/ansi"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/ui"
	"strings"
)

func (m operatorModel) securityColumns() []ui.Column {
	width := max(20, m.width-10)
	subject := max(26, width/3)
	return []ui.Column{{Name: "SUBJECT", Width: subject}, {Name: "POLICY / GRANT / DESCRIPTION", Width: max(12, width-subject-1)}}
}
func (m operatorModel) securityTableRows(rows []api.OperatorSecurityRow) []string {
	var cells [][]string
	for _, row := range rows {
		switch {
		case row.Policy != nil:
			p := row.Policy
			for _, field := range []struct {
				name  string
				value bool
			}{{"Remote authentication required", p.RemoteAuthRequired}, {"Trust proxy headers", p.TrustProxyHeaders}, {"SSO enabled", p.SSOEnabled}, {"Local token configured", p.LocalTokenConfigured}, {"Local operator configured", p.LocalOperatorConfigured}, {"Force SSO", p.ForceSSO}, {"First run pending", p.FirstRunPending}, {"Credentials acknowledged", p.CredentialsAcknowledged}} {
				cells = append(cells, []string{"Runtime policy", field.name + ": " + operatorSecurityYesNo(field.value)})
			}
		case row.Actor != nil:
			subject := "Current actor: " + row.Actor.ActorKind
			if len(row.Actor.Permissions) == 0 {
				cells = append(cells, []string{subject, "Effective grants: none"})
			}
			for _, grant := range row.Actor.Permissions {
				cells = append(cells, []string{subject, "Effective grants: " + grant})
			}
		case row.Group != nil:
			group := row.Group
			subject := "Built-in group: " + group.Label + " (" + group.GroupID + ")"
			note := ""
			if group.RequiredForRecovery {
				note = " · required for recovery"
			}
			if len(group.Permissions) == 0 {
				cells = append(cells, []string{subject, "Template grants: none" + note})
			}
			for _, grant := range group.Permissions {
				if grant == "*" {
					grant = "all (*)"
				}
				cells = append(cells, []string{subject, "Template grants: " + grant + note})
			}
		case row.Permission != nil:
			p := row.Permission
			cells = append(cells, []string{"Permission:", p.PermissionID + " · " + p.Label + " · " + strings.Join(p.Markers, ", ")})
		case row.Provider != nil:
			cells = append(cells, []string{"Identity provider kind", row.Provider.ProviderKind})
		}
	}
	if len(cells) == 0 {
		return nil
	}
	expanded := [][]string{}
	columns := m.securityColumns()
	for _, cell := range cells {
		left := strings.Split(ansi.Hardwrap(operatorText(cell[0]), columns[0].Width, false), "\n")
		right := strings.Split(ansi.Hardwrap(operatorText(cell[1]), columns[1].Width, false), "\n")
		for i := 0; i < max(len(left), len(right)); i++ {
			a, b := "", ""
			if i < len(left) {
				a = left[i]
			}
			if i < len(right) {
				b = right[i]
			}
			expanded = append(expanded, []string{a, b})
		}
	}
	cells = expanded
	table := ui.Table{Columns: m.securityColumns(), Rows: cells, Selected: -1, Width: max(1, m.width-8), Height: len(cells) + 1, Theme: operatorUITheme()}
	rendered := table.Render()
	for i := 1; i < len(rendered); i++ {
		rendered[i] = strings.TrimPrefix(rendered[i], "  ")
	}
	return rendered[1:]
}
