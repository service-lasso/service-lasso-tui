package app

import (
	"fmt"
	"strings"
	"time"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
)

const (
	OperatorThemeDefault      = "default"
	OperatorThemeLight        = "light"
	OperatorThemeHighContrast = "high-contrast"
)

// operatorThemePalette is one complete semantic colour set. A theme changes only
// colours and attributes; layout, words and selection markers stay identical.
type operatorThemePalette struct {
	name                                            string
	canvas, surface, band, text, muted, teal        lipgloss.Color
	green, amber, coral, stripe, alertBand, focusBg lipgloss.Color
	focusBold, focusUnderline, brandBold            bool
}

// Dark is the existing approved palette. Light swaps to a paper canvas with
// darker semantic hues. High contrast uses pure black/white plus bold focus,
// keeps every meaningful label at full brightness, and never dims content.
var operatorThemes = map[string]operatorThemePalette{
	OperatorThemeDefault: {
		name:   OperatorThemeDefault,
		canvas: lipgloss.Color("#0B1420"), surface: lipgloss.Color("#152233"),
		band: lipgloss.Color("#223249"), text: lipgloss.Color("#D7E1EF"),
		muted: lipgloss.Color("#96A9C0"), teal: lipgloss.Color("#54DFD0"),
		green: lipgloss.Color("#ADE88E"), amber: lipgloss.Color("#FFCC70"),
		coral: lipgloss.Color("#FF8797"), stripe: lipgloss.Color("#101C2B"),
		alertBand: lipgloss.Color("#342738"), focusBg: lipgloss.Color("#1B4650"),
		focusBold: true, brandBold: true,
	},
	OperatorThemeLight: {
		name:   OperatorThemeLight,
		canvas: lipgloss.Color("#F6F8FB"), surface: lipgloss.Color("#FFFFFF"),
		band: lipgloss.Color("#DCE5F0"), text: lipgloss.Color("#18232F"),
		muted: lipgloss.Color("#4E5D6E"), teal: lipgloss.Color("#0B7285"),
		green: lipgloss.Color("#1E7B34"), amber: lipgloss.Color("#9A5B00"),
		coral: lipgloss.Color("#B42D2D"), stripe: lipgloss.Color("#EDF2F8"),
		alertBand: lipgloss.Color("#FBE2E2"), focusBg: lipgloss.Color("#C7E6EB"),
		focusBold: true, brandBold: true,
	},
	OperatorThemeHighContrast: {
		name:   OperatorThemeHighContrast,
		canvas: lipgloss.Color("#000000"), surface: lipgloss.Color("#000000"),
		band: lipgloss.Color("#000000"), text: lipgloss.Color("#FFFFFF"),
		muted: lipgloss.Color("#FFFFFF"), teal: lipgloss.Color("#FFFFFF"),
		green: lipgloss.Color("#00FF66"), amber: lipgloss.Color("#FFD700"),
		coral: lipgloss.Color("#FF5F5F"), stripe: lipgloss.Color("#000000"),
		alertBand: lipgloss.Color("#000000"), focusBg: lipgloss.Color("#000000"),
		focusBold: true, focusUnderline: true, brandBold: true,
	},
}

var activeOperatorTheme = OperatorThemeDefault

// One semantic palette for reads, editors, confirmation and retained outcomes.
// Palette values stay package variables so every render path resolves the
// selected theme; no screen owns a private fixed colour.
var (
	operatorCanvas      lipgloss.Color
	operatorSurface     lipgloss.Color
	operatorBand        lipgloss.Color
	operatorTextColor   lipgloss.Color
	operatorMuted       lipgloss.Color
	operatorTeal        lipgloss.Color
	operatorGreen       lipgloss.Color
	operatorAmber       lipgloss.Color
	operatorCoral       lipgloss.Color
	operatorStripe      lipgloss.Color
	operatorAlertBand   lipgloss.Color
	operatorFocusBG     lipgloss.Color
	operatorBaseStyle   lipgloss.Style
	operatorCanvasStyle lipgloss.Style
	operatorBandStyle   lipgloss.Style
	operatorBrandStyle  lipgloss.Style
	operatorFocusStyle  lipgloss.Style
)

func init() { _ = SetOperatorTheme(OperatorThemeDefault) }

// OperatorThemeNames lists the selectable themes in stable order.
func OperatorThemeNames() []string {
	return []string{OperatorThemeDefault, OperatorThemeLight, OperatorThemeHighContrast}
}

// ValidateOperatorTheme reports a clear error for an unsupported theme value.
// An empty value means "unset" and selects the default during resolution.
func ValidateOperatorTheme(name string) error {
	name = strings.TrimSpace(name)
	if name == "" {
		return nil
	}
	if _, ok := operatorThemes[name]; !ok {
		return fmt.Errorf("invalid theme %q: choose default, light or high-contrast", name)
	}
	return nil
}

// SetOperatorTheme applies a validated theme to every package-level palette and
// derived style. It returns an error without changing the active theme.
func SetOperatorTheme(name string) error {
	name = strings.TrimSpace(name)
	if name == "" {
		name = OperatorThemeDefault
	}
	if err := ValidateOperatorTheme(name); err != nil {
		return err
	}
	activeOperatorTheme = name
	applyOperatorPalette(operatorThemes[name])
	return nil
}

func ActiveOperatorTheme() string { return activeOperatorTheme }

func applyOperatorPalette(p operatorThemePalette) {
	operatorCanvas = p.canvas
	operatorSurface = p.surface
	operatorBand = p.band
	operatorTextColor = p.text
	operatorMuted = p.muted
	operatorTeal = p.teal
	operatorGreen = p.green
	operatorAmber = p.amber
	operatorCoral = p.coral
	operatorStripe = p.stripe
	operatorAlertBand = p.alertBand
	operatorFocusBG = p.focusBg
	rebuildOperatorThemeStyles(p)
}

// rebuildOperatorThemeStyles re-derives every package-level style from the
// active palette, including the shared view and dashboard styles.
func rebuildOperatorThemeStyles(p operatorThemePalette) {
	operatorBaseStyle = lipgloss.NewStyle().Foreground(operatorTextColor).Background(operatorSurface)
	operatorCanvasStyle = lipgloss.NewStyle().Foreground(operatorTextColor).Background(operatorCanvas)
	operatorBandStyle = lipgloss.NewStyle().Foreground(operatorTextColor).Background(operatorBand)

	brand := lipgloss.NewStyle().Foreground(operatorCanvas).Background(operatorTeal)
	if p.brandBold {
		brand = brand.Bold(true)
	}
	operatorBrandStyle = brand

	focus := lipgloss.NewStyle().Foreground(operatorTeal).Background(operatorFocusBG)
	if p.focusBold {
		focus = focus.Bold(true)
	}
	if p.focusUnderline {
		focus = focus.Underline(true)
	}
	operatorFocusStyle = focus

	tuiTitleStyle = operatorBandStyle.Bold(true)
	tuiMetaStyle = operatorBaseStyle.Foreground(operatorMuted)
	tuiSelectedStyle = operatorFocusStyle
	tuiFooterStyle = operatorBandStyle
	tuiErrorStyle = operatorBaseStyle.Bold(true).Foreground(operatorCoral)
	tuiWarningStyle = operatorBaseStyle.Foreground(operatorAmber)

	dashboardTitle = operatorBandStyle.Bold(true).Foreground(operatorTeal)
	dashboardMeta = operatorBaseStyle.Foreground(operatorMuted)
	dashboardSelect = operatorFocusStyle
	dashboardBar = operatorBandStyle
	dashboardBorder = operatorBaseStyle.Foreground(operatorMuted)
	dashboardGood = operatorBaseStyle.Foreground(operatorGreen)
	dashboardWarn = operatorBaseStyle.Foreground(operatorAmber)
	dashboardMuted = operatorBaseStyle.Foreground(operatorMuted)
}

func operatorRender(style lipgloss.Style, text string) string {
	if !tuiColorEnabled() {
		return text
	}
	return style.Render(text)
}

func operatorViewLabel(name string) string {
	switch name {
	case "overview":
		return "Stack"
	case "detail":
		return "Services"
	case "declared_actions":
		return "Actions"
	case "health_history":
		return "Health"
	case "mcp":
		return "MCP"
	case "secrets_broker":
		return "Secrets Broker"
	case "catalog":
		return "Catalog"
	case "register":
		return "Register"
	case "instances":
		return "Instances"
	}
	return strings.ToUpper(name[:1]) + strings.ReplaceAll(name[1:], "_", " ")
}

// The active tab stays visible in a bounded window of actual keyboard journeys.
// This is presentation only: it never fabricates shortcut keys or destinations.
func (m operatorModel) operatorTabs(width int) string {
	selected := 0
	for i, name := range operatorViews {
		if name == m.journey {
			selected = i
			break
		}
	}
	start := selected
	used := ansi.StringWidth(operatorViewLabel(operatorViews[selected])) + 4
	for start > 0 {
		n := ansi.StringWidth(operatorViewLabel(operatorViews[start-1])) + 4
		if used+n > width {
			break
		}
		used += n
		start--
	}
	parts := []string{}
	for i := start; i < len(operatorViews); i++ {
		label := " " + operatorViewLabel(operatorViews[i]) + " "
		if i == selected {
			label = "[" + operatorViewLabel(operatorViews[i]) + "]"
		}
		if ansi.StringWidth(strings.Join(parts, "  "))+ansi.StringWidth(label)+2 > width {
			break
		}
		if i == selected {
			label = operatorRender(operatorBrandStyle, label)
		}
		parts = append(parts, label)
	}
	return padLine(strings.Join(parts, "  "), width)
}

func (m operatorModel) operatorConnectionHeader(width int) string {
	status := "CONNECTING"
	if m.discovery != nil {
		status = "API CONNECTED"
	}
	if m.loading {
		status = "READING"
	}
	if m.errorText != "" {
		status = "READ FAILED"
	}
	profile := ansi.Truncate(operatorText(m.connection), max(8, width/4), "…")
	if profile == "" {
		profile = "default"
	}
	if width < 78 {
		return operatorRender(operatorBrandStyle, " SL ") + operatorRender(operatorBandStyle.Bold(true), padLine(fmt.Sprintf(" Service Lasso · %s · %s", profile, status), width-4))
	}
	return operatorRender(operatorBrandStyle, " SL ") + operatorRender(operatorBandStyle.Bold(true), padLine(fmt.Sprintf(" Service Lasso  operator/v2 · %s · %s", profile, status), width-4))
}

// Read receipt age is a local successful observation, never probe latency,
// runtime uptime, or evidence that the underlying snapshot remains fresh.
func (m operatorModel) overviewReadAge(now time.Time) string {
	if !m.pageSelectionCurrent() || m.overviewObservedAt.IsZero() {
		return "read age unavailable"
	}
	age := now.Sub(m.overviewObservedAt)
	if age < 0 {
		age = 0
	}
	return "updated " + age.Truncate(time.Second).String() + " ago"
}
