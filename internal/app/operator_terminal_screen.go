package app

import (
	"strings"
	"unicode"
	"unicode/utf8"

	"github.com/charmbracelet/lipgloss"
	"github.com/charmbracelet/x/ansi"
	"github.com/charmbracelet/x/ansi/parser"
	"github.com/rivo/uniseg"
)

const (
	terminalScreenRows = 80
	terminalScreenCols = 240
	terminalCellBytes  = 32
)

type terminalCellStyle struct {
	bold, inverse bool
	foreground    uint8
	background    uint8
}

type terminalCell struct {
	text  string
	style terminalCellStyle
	width int // 0 is blank, -1 is continuation of a double-width cell.
}

// terminalScreen owns local cells. The parser never writes to the host or
// originates responses to application queries.
type terminalScreen struct {
	parser     *ansi.Parser
	cells      [][]terminalCell
	rows       int
	cols       int
	row        int
	col        int
	style      terminalCellStyle
	positioned bool

	pending    [utf8.UTFMax]byte
	pendingLen int
	joinRow    int
	joinCol    int
	canJoin    bool
}

func newTerminalScreen(rows, cols int) *terminalScreen {
	screen := &terminalScreen{parser: new(ansi.Parser)}
	screen.parser.SetParamsSize(16)
	screen.parser.SetDataSize(1)
	discardString := func(data []byte) { clear(data) }
	screen.parser.SetHandler(ansi.Handler{
		Print:     screen.print,
		Execute:   screen.execute,
		HandleCsi: screen.csi,
		HandleOsc: func(_ int, data []byte) { discardString(data) },
		HandleDcs: func(_ ansi.Cmd, _ ansi.Params, data []byte) { discardString(data) },
		HandlePm:  discardString,
		HandleApc: discardString,
		HandleSos: discardString,
	})
	screen.parser.Reset()
	screen.resize(rows, cols)
	return screen
}

func (s *terminalScreen) resize(rows, cols int) {
	rows, cols = max(1, min(rows, terminalScreenRows)), max(1, min(cols, terminalScreenCols))
	if s.rows == rows && s.cols == cols {
		return
	}
	cells := make([][]terminalCell, rows)
	for row := range cells {
		cells[row] = make([]terminalCell, cols)
		if row < len(s.cells) {
			copy(cells[row], s.cells[row])
			if cells[row][cols-1].width == 2 {
				cells[row][cols-1] = terminalCell{}
			}
		}
	}
	s.cells, s.rows, s.cols = cells, rows, cols
	s.row, s.col = min(s.row, rows-1), min(s.col, cols-1)
	s.canJoin = false
}

func (s *terminalScreen) reset() {
	for _, row := range s.cells {
		clear(row)
	}
	s.row, s.col = 0, 0
	s.style = terminalCellStyle{}
	s.positioned = false
	s.parser.Reset()
	clear(s.pending[:])
	s.pendingLen = 0
	s.canJoin = false
}

func (s *terminalScreen) feed(data []byte) {
	for _, next := range data {
		s.feedByte(next)
	}
}

// Decode UTF-8 before giving the parser individual ANSI bytes. An invalid UTF-8
// lead must not consume a following ESC, and a UTF-8 continuation inside a
// valid rune must not become a C1 escape or control-string terminator.
func (s *terminalScreen) feedByte(next byte) {
	if s.pendingLen == 0 && (next < 0xc2 || next > 0xf4) {
		if next < 0xa0 {
			s.parser.Advance(next)
		} else if s.parser.State() == parser.GroundState {
			s.print(utf8.RuneError)
		}
		return
	}
	s.pending[s.pendingLen] = next
	s.pendingLen++
	if !utf8.FullRune(s.pending[:s.pendingLen]) {
		return
	}
	r, size := utf8.DecodeRune(s.pending[:s.pendingLen])
	tail := s.pending
	tailLen := s.pendingLen
	clear(s.pending[:])
	s.pendingLen = 0
	if s.parser.State() == parser.GroundState {
		s.print(r)
	}
	for _, byteValue := range tail[size:tailLen] {
		s.feedByte(byteValue)
	}
}

func (s *terminalScreen) print(r rune) {
	if !unicode.IsPrint(r) && r != '\u200d' {
		return
	}
	text := string(r)
	width := uniseg.StringWidth(text)
	if s.canJoin {
		previous := &s.cells[s.joinRow][s.joinCol]
		// Prevent one combining sequence from growing with the input stream.
		joined := previous.text + text
		graphemes := uniseg.NewGraphemes(joined)
		if graphemes.Next() && graphemes.Str() == joined {
			joinedWidth := graphemes.Width()
			if len(joined) <= terminalCellBytes && joinedWidth >= 1 && joinedWidth <= 2 &&
				s.joinCol+joinedWidth <= s.cols {
				if joinedWidth > previous.width {
					s.clearCell(s.joinRow, s.joinCol+1)
					s.cells[s.joinRow][s.joinCol+1] = terminalCell{width: -1}
				} else if joinedWidth < previous.width {
					s.cells[s.joinRow][s.joinCol+1] = terminalCell{}
				}
				previous.text, previous.width = joined, joinedWidth
				s.col = s.joinCol + joinedWidth
			}
			return
		}
	}
	if width < 1 || width > 2 || width > s.cols {
		return
	}
	if s.col+width > s.cols {
		s.newLine()
		s.col = 0
	}
	s.clearCell(s.row, s.col)
	if width == 2 {
		s.clearCell(s.row, s.col+1)
		s.cells[s.row][s.col+1] = terminalCell{width: -1}
	}
	s.cells[s.row][s.col] = terminalCell{text: text, style: s.style, width: width}
	s.joinRow, s.joinCol, s.canJoin = s.row, s.col, true
	s.col += width
}

func (s *terminalScreen) clearCell(row, col int) {
	cell := s.cells[row][col]
	s.cells[row][col] = terminalCell{}
	if cell.width == -1 && col > 0 {
		s.cells[row][col-1] = terminalCell{}
	}
	if cell.width == 2 && col+1 < s.cols {
		s.cells[row][col+1] = terminalCell{}
	}
}

func (s *terminalScreen) newLine() {
	s.canJoin = false
	if s.row < s.rows-1 {
		s.row++
		return
	}
	top := s.cells[0]
	copy(s.cells, s.cells[1:])
	clear(top)
	s.cells[s.rows-1] = top
}

func (s *terminalScreen) execute(control byte) {
	switch control {
	case '\r':
		s.col = 0
	case '\n', '\v', '\f':
		s.newLine()
		s.col = min(s.col, s.cols-1)
	case '\b':
		s.col = max(0, s.col-1)
	case '\t':
		s.col = min((s.col/8+1)*8, s.cols-1)
	default:
		return
	}
	s.canJoin = false
}

func (s *terminalScreen) csi(cmd ansi.Cmd, params ansi.Params) {
	if cmd.Prefix() != 0 || cmd.Intermediate() != 0 {
		return
	}
	for _, param := range params {
		value := param.Param(0)
		if param.HasMore() || value < 0 || value > 1000 {
			return
		}
	}
	value, _, _ := params.Param(0, 1)
	count := max(value, 1)
	s.canJoin = false
	switch cmd.Final() {
	case 'A':
		s.row = max(0, s.row-count)
	case 'B':
		s.row = min(s.rows-1, s.row+count)
	case 'C':
		s.col = min(s.cols-1, s.col+count)
	case 'D':
		s.col = max(0, min(s.cols-1, s.col)-count)
	case 'G':
		s.col = min(s.cols-1, count-1)
	case 'H', 'f':
		s.positioned = true
		col, _, _ := params.Param(1, 1)
		s.row, s.col = min(s.rows-1, count-1), min(s.cols-1, max(0, col-1))
	case 'J':
		mode, _, _ := params.Param(0, 0)
		s.eraseView(mode)
	case 'K':
		mode, _, _ := params.Param(0, 0)
		s.eraseLine(mode)
	case 'm':
		s.sgr(params)
	}
}

func (s *terminalScreen) eraseLine(mode int) {
	col := min(s.col, s.cols-1)
	switch mode {
	case 0:
		for index := col; index < s.cols; index++ {
			s.clearCell(s.row, index)
		}
	case 1:
		for index := 0; index <= col; index++ {
			s.clearCell(s.row, index)
		}
	case 2:
		clear(s.cells[s.row])
	}
}

func (s *terminalScreen) eraseView(mode int) {
	switch mode {
	case 0:
		s.eraseLine(0)
		for row := s.row + 1; row < s.rows; row++ {
			clear(s.cells[row])
		}
	case 1:
		s.eraseLine(1)
		for row := 0; row < s.row; row++ {
			clear(s.cells[row])
		}
	case 2:
		for _, row := range s.cells {
			clear(row)
		}
	}
}

func (s *terminalScreen) sgr(params ansi.Params) {
	if len(params) == 0 {
		s.style = terminalCellStyle{}
		return
	}
	for i := 0; i < len(params); i++ {
		value := params[i].Param(0)
		switch {
		case value == 0:
			s.style = terminalCellStyle{}
		case value == 1 || value == 22:
			s.style.bold = value == 1
		case value == 7 || value == 27:
			s.style.inverse = value == 7
		case value >= 30 && value <= 37:
			s.style.foreground = uint8(value - 29)
		case value == 39:
			s.style.foreground = 0
		case value >= 40 && value <= 47:
			s.style.background = uint8(value - 39)
		case value == 49:
			s.style.background = 0
		case value >= 90 && value <= 97:
			s.style.foreground = uint8(value - 81)
		case value >= 100 && value <= 107:
			s.style.background = uint8(value - 91)
		case value == 38 || value == 48 || value == 58:
			// Discard extended color payload as a group.
			mode, _, _ := params.Param(i+1, 0)
			switch mode {
			case 2:
				i += 4
			case 5:
				i += 2
			default:
				return
			}
		}
	}
}

// terminalPalette reproduces an attached program's own ANSI SGR colours. It is
// passthrough terminal output, not TUI chrome, so the operator theme does not
// recolour it; themed screens still own every application colour below.
var terminalPalette = [...]lipgloss.Color{"", "0", "1", "2", "3", "4", "5", "6", "7", "8", "9", "10", "11", "12", "13", "14", "15"}

func (style terminalCellStyle) render(text string) string {
	if style == (terminalCellStyle{}) {
		return text
	}
	result := lipgloss.NewStyle().Bold(style.bold).Reverse(style.inverse)
	if style.foreground != 0 {
		result = result.Foreground(terminalPalette[style.foreground])
	}
	if style.background != 0 {
		result = result.Background(terminalPalette[style.background])
	}
	return result.Render(text)
}

func (s *terminalScreen) render(width, height int) []string {
	width, height = max(0, min(width, s.cols)), max(0, min(height, s.rows))
	first := 0
	if !s.positioned {
		// A line-oriented program follows its cursor. Full-screen applications
		// address a fixed viewport, including a cursor parked below its header.
		first = min(s.rows-height, max(0, s.row-height+1))
	}
	lines := make([]string, height)
	for i, row := range s.cells[first : first+height] {
		var line, run strings.Builder
		var style terminalCellStyle
		last := min(len(row), width)
		for last > 0 && row[last-1].width == 0 {
			last--
		}
		for col, cell := range row[:last] {
			if cell.width == -1 {
				continue
			}
			if cell.style != style {
				line.WriteString(style.render(run.String()))
				run.Reset()
				style = cell.style
			}
			if cell.width > 0 && col+cell.width <= width {
				run.WriteString(cell.text)
			} else {
				run.WriteByte(' ')
			}
		}
		line.WriteString(style.render(run.String()))
		lines[i] = line.String()
	}
	return lines
}
