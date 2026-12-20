package ui

import (
	"fmt"
	"strings"
	"testing"
	"unicode/utf8"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/muesli/termenv"
)

const (
	testAccent   = "#00FF00"
	testBorder   = "#FF0000"
	testMuted    = "#808080"
	testText     = "#FFFFFF"
	testPanel    = "#000000"
	testBadge    = "#0000FF"
	testAccentFG = "38;2;0;255;0"
	testBorderFG = "38;2;255;0;0"
	testMutedFG  = "38;2;128;128;128"
	testTextFG   = "38;2;255;255;255"
	testBadgeFG  = "38;2;0;0;255"
	testPanelBG  = "48;2;0;0;0"
)

type styledCell struct {
	r      rune
	fg, bg string
	bold   bool
}

func enableTestColor(t *testing.T) {
	t.Helper()
	t.Setenv("NO_COLOR", "")
	previous := lipgloss.ColorProfile()
	lipgloss.SetColorProfile(termenv.TrueColor)
	t.Cleanup(func() { lipgloss.SetColorProfile(previous) })
}

func testColorTheme() Theme {
	return Theme{
		Bg: testPanel, Panel: testPanel, Border: testBorder,
		Text: testText, Muted: testMuted, Accent: testAccent, Selection: testAccent,
	}
}

func parseStyledCells(line string) []styledCell {
	var cells []styledCell
	fg, bg := "", ""
	bold := false
	for i := 0; i < len(line); {
		if line[i] == '\x1b' && i+1 < len(line) && line[i+1] == '[' {
			j := i + 2
			for j < len(line) && line[j] != 'm' {
				j++
			}
			if j < len(line) {
				seq := line[i+2 : j]
				if seq == "" || seq == "0" {
					fg, bg, bold = "", "", false
				} else {
					parts := strings.Split(seq, ";")
					for k := 0; k < len(parts); k++ {
						switch parts[k] {
						case "0":
							fg, bg, bold = "", "", false
						case "1":
							bold = true
						case "22":
							bold = false
						case "38":
							if k+4 < len(parts) && parts[k+1] == "2" {
								fg = "38;2;" + parts[k+2] + ";" + parts[k+3] + ";" + parts[k+4]
								k += 4
							}
						case "48":
							if k+4 < len(parts) && parts[k+1] == "2" {
								bg = "48;2;" + parts[k+2] + ";" + parts[k+3] + ";" + parts[k+4]
								k += 4
							}
						}
					}
				}
				i = j + 1
				continue
			}
		}
		r, size := utf8.DecodeRuneInString(line[i:])
		cells = append(cells, styledCell{r: r, fg: fg, bg: bg, bold: bold})
		i += size
	}
	return cells
}

func findStyledText(cells []styledCell, text string) int {
	target := []rune(text)
	for i := 0; i+len(target) <= len(cells); i++ {
		match := true
		for j := range target {
			if cells[i+j].r != target[j] {
				match = false
				break
			}
		}
		if match {
			return i
		}
	}
	return -1
}

func makeRailItems(count int) []RailItem {
	items := make([]RailItem, count)
	for i := range items {
		items[i] = RailItem{Key: fmt.Sprint(i + 1), Label: fmt.Sprintf("item %d", i+1)}
	}
	return items
}

func serviceScreenFixture(theme Theme) ServiceScreen {
	content := make([]string, 8)
	for i := range content {
		content[i] = fmt.Sprintf("row %d", i)
	}
	return ServiceScreen{
		Width: 60, Height: 12, Theme: theme,
		Header:  "Header",
		TopLeft: "Views", TopRight: "Services",
		Rail: []RailItem{
			{Key: "1", Label: "Stack", Active: true},
			{Key: "2", Label: "Fleet"},
			{Key: "3", Label: "Graph"},
		},
		RailWidth: 14,
		Content:   content,
	}
}

func assertCell(t *testing.T, cells []styledCell, index int, glyph rune, fg string, bold bool) {
	t.Helper()
	if index < 0 || index >= len(cells) {
		t.Fatalf("cell index %d out of range (len %d)", index, len(cells))
	}
	cell := cells[index]
	if cell.r != glyph {
		t.Fatalf("cell %d glyph = %q, want %q", index, cell.r, glyph)
	}
	if cell.fg != fg {
		t.Fatalf("cell %d (%q) fg = %q, want %q", index, cell.r, cell.fg, fg)
	}
	if cell.bold != bold {
		t.Fatalf("cell %d (%q) bold = %v, want %v", index, cell.r, cell.bold, bold)
	}
}

func TestServiceScreenActiveTitleDot(t *testing.T) {
	t.Run("focused top left", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.TopLeftFocused = true
		top := s.Render()[1]
		if !strings.Contains(top, "╭─ ● Views") {
			t.Fatalf("focused left title missing dot: %q", top)
		}
		if !strings.Contains(top, "┬─ Services") || strings.Contains(top, "● Services") {
			t.Fatalf("unfocused right title has dot: %q", top)
		}
	})

	t.Run("focused top right", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.TopRightFocused = true
		top := s.Render()[1]
		if !strings.Contains(top, "╭─ Views") || strings.Contains(top, "● Views") {
			t.Fatalf("unfocused left title has dot: %q", top)
		}
		if !strings.Contains(top, "┬─ ● Services") {
			t.Fatalf("focused right title missing dot: %q", top)
		}
	})

	t.Run("focused separator", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.Separators = map[int]ServiceSeparator{
			3: {Title: "Inspector", Focused: true},
			6: {Title: "Logs"},
		}
		lines := s.Render()
		if !strings.Contains(lines[2+3], "├─ ● Inspector") {
			t.Fatalf("focused separator missing dot: %q", lines[2+3])
		}
		if !strings.Contains(lines[2+6], "├─ Logs") || strings.Contains(lines[2+6], "● Logs") {
			t.Fatalf("unfocused separator has dot: %q", lines[2+6])
		}
	})

	t.Run("ASCII markers", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true, ASCII: true})
		s.TopLeftFocused = true
		s.Separators = map[int]ServiceSeparator{
			3: {Title: "Inspector", Focused: true},
			6: {Title: "Logs"},
		}
		lines := s.Render()
		if !strings.Contains(lines[1], "+- * Views") || strings.Contains(lines[1], "* Services") {
			t.Fatalf("ASCII focused left title incorrect: %q", lines[1])
		}
		if !strings.Contains(lines[2+3], "+- * Inspector") || strings.Contains(lines[2+6], "* Logs") {
			t.Fatalf("ASCII separator title incorrect: %q / %q", lines[2+3], lines[2+6])
		}
		s.TopLeftFocused = false
		s.TopRightFocused = true
		top := s.Render()[1]
		if !strings.Contains(top, "+- * Services") || strings.Contains(top, "* Views") {
			t.Fatalf("ASCII focused right title incorrect: %q", top)
		}
	})
}

func TestServiceScreenFocusedPanelBorders(t *testing.T) {
	enableTestColor(t)
	theme := testColorTheme()

	t.Run("focused top left paints all four sides", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.TopLeftFocused = true
		s.Separators = map[int]ServiceSeparator{3: {Title: "Inspector"}}
		lines := s.Render()
		top := parseStyledCells(lines[1])
		if len(top) != s.Width {
			t.Fatalf("top width = %d, want %d", len(top), s.Width)
		}
		assertCell(t, top, 0, '╭', testAccentFG, false)
		assertCell(t, top, 1, '─', testAccentFG, false)
		assertCell(t, top, 15, '┬', testAccentFG, false)
		assertCell(t, top, 16, '─', testBorderFG, false)
		assertCell(t, top, s.Width-1, '╮', testBorderFG, false)
		if idx := findStyledText(top, "● Views"); idx < 0 || top[idx].fg != testAccentFG || !top[idx].bold {
			t.Fatalf("focused left title not bold accent: %#v", top[idx])
		}
		if idx := findStyledText(top, "Services"); idx < 0 || top[idx].fg != testMutedFG || top[idx].bold {
			t.Fatalf("unfocused right title not muted: %#v", top[idx])
		}
		for row := 0; row <= 7; row++ {
			cells := parseStyledCells(lines[2+row])
			if row == 3 {
				assertCell(t, cells, 0, '│', testAccentFG, false)
				assertCell(t, cells, 15, '├', testAccentFG, false)
				assertCell(t, cells, 16, '─', testBorderFG, false)
				assertCell(t, cells, s.Width-1, '┤', testBorderFG, false)
				continue
			}
			assertCell(t, cells, 0, '│', testAccentFG, false)
			assertCell(t, cells, 15, '│', testAccentFG, false)
			assertCell(t, cells, s.Width-1, '│', testBorderFG, false)
		}
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testAccentFG, false)
		assertCell(t, bottom, 1, '─', testAccentFG, false)
		assertCell(t, bottom, 15, '┴', testAccentFG, false)
		assertCell(t, bottom, 16, '─', testBorderFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testBorderFG, false)
	})

	t.Run("focused top right without separators paints all four sides", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.TopRightFocused = true
		lines := s.Render()
		top := parseStyledCells(lines[1])
		assertCell(t, top, 0, '╭', testBorderFG, false)
		assertCell(t, top, 1, '─', testBorderFG, false)
		assertCell(t, top, 15, '┬', testAccentFG, false)
		assertCell(t, top, 16, '─', testAccentFG, false)
		assertCell(t, top, s.Width-1, '╮', testAccentFG, false)
		if idx := findStyledText(top, "● Services"); idx < 0 || top[idx].fg != testAccentFG || !top[idx].bold {
			t.Fatalf("focused right title not bold accent: %#v", top[idx])
		}
		if idx := findStyledText(top, "Views"); idx < 0 || top[idx].fg != testMutedFG || top[idx].bold {
			t.Fatalf("unfocused left title not muted: %#v", top[idx])
		}
		for row := 0; row <= 7; row++ {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 0, '│', testBorderFG, false)
			assertCell(t, cells, 15, '│', testAccentFG, false)
			assertCell(t, cells, s.Width-1, '│', testAccentFG, false)
		}
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testBorderFG, false)
		assertCell(t, bottom, 1, '─', testBorderFG, false)
		assertCell(t, bottom, 15, '┴', testAccentFG, false)
		assertCell(t, bottom, 16, '─', testAccentFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testAccentFG, false)
	})

	t.Run("focused middle band", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.Separators = map[int]ServiceSeparator{
			2: {Title: "Inspector", Focused: true},
			5: {Title: "Logs"},
		}
		lines := s.Render()
		top := parseStyledCells(lines[1])
		assertCell(t, top, 0, '╭', testBorderFG, false)
		assertCell(t, top, 15, '┬', testBorderFG, false)
		assertCell(t, top, s.Width-1, '╮', testBorderFG, false)
		for _, row := range []int{0, 1, 6, 7} {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 15, '│', testBorderFG, false)
			assertCell(t, cells, s.Width-1, '│', testBorderFG, false)
		}
		for _, row := range []int{3, 4} {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 15, '│', testAccentFG, false)
			assertCell(t, cells, s.Width-1, '│', testAccentFG, false)
		}
		sepTop := parseStyledCells(lines[2+2])
		assertCell(t, sepTop, 15, '├', testAccentFG, false)
		assertCell(t, sepTop, 16, '─', testAccentFG, false)
		assertCell(t, sepTop, s.Width-1, '┤', testAccentFG, false)
		if idx := findStyledText(sepTop, "● Inspector"); idx < 0 || sepTop[idx].fg != testAccentFG || !sepTop[idx].bold {
			t.Fatalf("focused separator title not bold accent: %#v", sepTop[idx])
		}
		sepBottom := parseStyledCells(lines[2+5])
		assertCell(t, sepBottom, 15, '├', testAccentFG, false)
		assertCell(t, sepBottom, 16, '─', testAccentFG, false)
		assertCell(t, sepBottom, s.Width-1, '┤', testAccentFG, false)
		if idx := findStyledText(sepBottom, "Logs"); idx < 0 || sepBottom[idx].fg != testMutedFG || sepBottom[idx].bold {
			t.Fatalf("unfocused separator title not muted: %#v", sepBottom[idx])
		}
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testBorderFG, false)
		assertCell(t, bottom, 15, '┴', testBorderFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testBorderFG, false)
	})

	t.Run("focused last band paints bottom border", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.Separators = map[int]ServiceSeparator{
			2: {Title: "Inspector"},
			5: {Title: "Logs", Focused: true},
		}
		lines := s.Render()
		early := parseStyledCells(lines[2+2])
		assertCell(t, early, 15, '├', testBorderFG, false)
		assertCell(t, early, 16, '─', testBorderFG, false)
		assertCell(t, early, s.Width-1, '┤', testBorderFG, false)
		sep := parseStyledCells(lines[2+5])
		assertCell(t, sep, 15, '├', testAccentFG, false)
		assertCell(t, sep, 16, '─', testAccentFG, false)
		assertCell(t, sep, s.Width-1, '┤', testAccentFG, false)
		if idx := findStyledText(sep, "● Logs"); idx < 0 || sep[idx].fg != testAccentFG || !sep[idx].bold {
			t.Fatalf("focused separator title not bold accent: %#v", sep[idx])
		}
		for _, row := range []int{6, 7} {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 15, '│', testAccentFG, false)
			assertCell(t, cells, s.Width-1, '│', testAccentFG, false)
		}
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testBorderFG, false)
		assertCell(t, bottom, 1, '─', testBorderFG, false)
		assertCell(t, bottom, 15, '┴', testAccentFG, false)
		assertCell(t, bottom, 16, '─', testAccentFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testAccentFG, false)
	})

	t.Run("focused top band with separators", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.TopRightFocused = true
		s.Separators = map[int]ServiceSeparator{
			2: {Title: "Inspector"},
			5: {Title: "Logs"},
		}
		lines := s.Render()
		top := parseStyledCells(lines[1])
		assertCell(t, top, 0, '╭', testBorderFG, false)
		assertCell(t, top, 15, '┬', testAccentFG, false)
		assertCell(t, top, s.Width-1, '╮', testAccentFG, false)
		for _, row := range []int{0, 1} {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 15, '│', testAccentFG, false)
			assertCell(t, cells, s.Width-1, '│', testAccentFG, false)
		}
		sep := parseStyledCells(lines[2+2])
		assertCell(t, sep, 15, '├', testAccentFG, false)
		assertCell(t, sep, 16, '─', testAccentFG, false)
		assertCell(t, sep, s.Width-1, '┤', testAccentFG, false)
		for _, row := range []int{3, 4, 6, 7} {
			cells := parseStyledCells(lines[2+row])
			assertCell(t, cells, 15, '│', testBorderFG, false)
			assertCell(t, cells, s.Width-1, '│', testBorderFG, false)
		}
		later := parseStyledCells(lines[2+5])
		assertCell(t, later, 15, '├', testBorderFG, false)
		assertCell(t, later, 16, '─', testBorderFG, false)
		assertCell(t, later, s.Width-1, '┤', testBorderFG, false)
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testBorderFG, false)
		assertCell(t, bottom, 15, '┴', testBorderFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testBorderFG, false)
	})

	t.Run("no rail outer frame follows focus", func(t *testing.T) {
		s := serviceScreenFixture(theme)
		s.Rail = nil
		s.TopLeft = ""
		s.TopRight = "Services"
		s.TopRightFocused = true
		lines := s.Render()
		top := parseStyledCells(lines[1])
		assertCell(t, top, 0, '╭', testAccentFG, false)
		assertCell(t, top, s.Width-1, '╮', testAccentFG, false)
		bottom := parseStyledCells(lines[10])
		assertCell(t, bottom, 0, '╰', testAccentFG, false)
		assertCell(t, bottom, s.Width-1, '╯', testAccentFG, false)
		body := parseStyledCells(lines[2])
		assertCell(t, body, 0, '│', testAccentFG, false)
		assertCell(t, body, s.Width-1, '│', testAccentFG, false)
	})
}

func TestServiceScreenBadgeInTopPanelMode(t *testing.T) {
	enableTestColor(t)
	theme := testColorTheme()
	s := serviceScreenFixture(theme)
	s.Width = 100
	s.TopRight = "@archive · Overview"
	s.TopRightFocused = true
	s.Badge = "■ Stopped"
	s.BadgeColor = testBadge
	topLine := s.Render()[1]
	plain := ansi.Strip(topLine)
	if !strings.Contains(plain, "● @archive · Overview") {
		t.Fatalf("focused right title missing: %q", plain)
	}
	if !strings.HasSuffix(plain, " ■ Stopped ╮") {
		t.Fatalf("badge not right-aligned before corner: %q", plain)
	}
	titleEnd := strings.Index(plain, "● @archive · Overview") + len("● @archive · Overview")
	badgeStart := strings.Index(plain, "■ Stopped")
	if titleEnd < 0 || badgeStart < titleEnd {
		t.Fatalf("unexpected title/badge positions: %q", plain)
	}
	between := plain[titleEnd:badgeStart]
	if !strings.Contains(between, "─") {
		t.Fatalf("missing rule between right title and badge: %q", between)
	}
	cells := parseStyledCells(topLine)
	badgeCell := findStyledText(cells, "■ Stopped")
	if badgeCell < 0 {
		t.Fatalf("badge missing from styled top line")
	}
	assertCell(t, cells, badgeCell, '■', testBadgeFG, false)
	if cells[badgeCell].bg != testPanelBG {
		t.Fatalf("badge background = %q, want %q", cells[badgeCell].bg, testPanelBG)
	}

	s.BadgeColor = ""
	defaultLine := s.Render()[1]
	defaultCells := parseStyledCells(defaultLine)
	badgeCell = findStyledText(defaultCells, "■ Stopped")
	if badgeCell < 0 {
		t.Fatalf("default badge missing")
	}
	assertCell(t, defaultCells, badgeCell, '■', testTextFG, false)

	s.Rail = nil
	s.TopLeft = ""
	noRailPlain := ansi.Strip(s.Render()[1])
	if !strings.Contains(noRailPlain, "● @archive · Overview") || !strings.HasSuffix(noRailPlain, " ■ Stopped ╮") {
		t.Fatalf("badge missing without rail: %q", noRailPlain)
	}
}

func TestServiceScreenScrollCueInBottomLeftRailBorder(t *testing.T) {
	t.Run("down cue", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[0].Active = true
		s.RailWidth = 17
		bottom := s.Render()[10]
		if !strings.Contains(bottom, "╰────── ↓ 6 more ─┴") {
			t.Fatalf("missing down cue: %q", bottom)
		}
	})

	t.Run("up cue", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[13].Cursor = true
		s.RailWidth = 17
		bottom := s.Render()[10]
		if !strings.Contains(bottom, "╰────── ↑ 6 more ─┴") {
			t.Fatalf("missing up cue: %q", bottom)
		}
	})

	t.Run("cursor in first viewport keeps top visible", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[5].Cursor = true
		s.RailWidth = 17
		bottom := s.Render()[10]
		if !strings.Contains(bottom, "╰────── ↓ 6 more ─┴") || strings.Contains(bottom, "↑") {
			t.Fatalf("first viewport scrolled unexpectedly: %q", bottom)
		}
	})

	t.Run("ASCII cue", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true, ASCII: true})
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[0].Active = true
		s.RailWidth = 17
		bottom := s.Render()[10]
		if !strings.Contains(bottom, "+------ v 6 more -+") {
			t.Fatalf("missing ASCII down cue: %q", bottom)
		}
	})

	t.Run("cue omitted when it does not fit", func(t *testing.T) {
		s := serviceScreenFixture(Theme{Mono: true})
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[0].Active = true
		s.RailWidth = 10
		bottom := s.Render()[10]
		if strings.Contains(bottom, "more") {
			t.Fatalf("cue rendered despite insufficient width: %q", bottom)
		}
	})

	t.Run("cue styling", func(t *testing.T) {
		enableTestColor(t)
		s := serviceScreenFixture(testColorTheme())
		s.Width = 60
		s.Height = 12
		s.Rail = makeRailItems(14)
		s.Rail[0].Active = true
		s.RailWidth = 17
		s.TopLeftFocused = true
		bottom := parseStyledCells(s.Render()[10])
		assertCell(t, bottom, 0, '╰', testAccentFG, false)
		assertCell(t, bottom, 1, '─', testAccentFG, false)
		assertCell(t, bottom, 7, ' ', testMutedFG, false)
		assertCell(t, bottom, 8, '↓', testMutedFG, false)
		assertCell(t, bottom, 17, '─', testAccentFG, false)
		assertCell(t, bottom, 18, '┴', testAccentFG, false)
	})
}
