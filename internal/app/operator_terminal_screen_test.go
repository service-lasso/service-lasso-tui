package app

import (
	"strings"
	"testing"

	"github.com/charmbracelet/x/ansi"
)

func TestTerminalScreenSplitUnicodeClustersAndWideOverwrite(t *testing.T) {
	screen := newTerminalScreen(3, 12)
	for _, next := range []byte("aé x\u0301 界 👩\u200d🔧") {
		screen.feed([]byte{next})
	}
	if got := screen.render(12, 3)[0]; got != "aé x\u0301 界 👩\u200d🔧" {
		t.Fatalf("unexpected rendered Unicode: %q", got)
	}
	screen.feed([]byte("\x1b[1;7HX"))
	if got := screen.render(12, 3)[0]; got != "aé x\u0301  X 👩\u200d🔧" {
		t.Fatalf("overwriting half a wide cell damaged neighbors: %q", got)
	}
	screen.reset()
	screen.feed([]byte("e" + strings.Repeat("\u0301", 10000)))
	if got := screen.render(12, 3)[0]; len(got) > terminalCellBytes {
		t.Fatalf("unbounded grapheme: got %d bytes", len(got))
	}
}

func TestTerminalScreenRejectsHostControlsAndMalformedUTF8(t *testing.T) {
	screen := newTerminalScreen(2, 100)
	screen.feed([]byte("before "))
	for _, original := range []string{
		"\x1b]52;c;PRIVATE-CLIPBOARD\x07",
		"\x1b]8;;https://example.invalid/private\x1b\\",
		"\x1bPqPRIVATE-IMAGE\x1b\\",
		"\x1b_PRIVATE-APC\x1b\\",
		"\x1b^PRIVATE-PM\x1b\\",
		"\x1bXPRIVATE-SOS\x1b\\",
		"\x1b[?1049h\x1b[6n\x1b[c\x1b[?2004h",
		"\u202e",
		// The broken UTF-8 rune must not eat the new OSC introducer.
		"\xe2\x1b]52;c;PRIVATE-TRUNCATED\x07",
		// Valid UTF-8 continuation 0x9c inside an OSC is not a C1 ST.
		"\x1b]0;☎œPRIVATE-TITLE\x07",
	} {
		for _, next := range []byte(original) {
			screen.feed([]byte{next})
		}
	}
	screen.feed([]byte("after"))
	got := screen.render(100, 2)[0]
	if got != "before �after" || ansi.Strip(got) != got {
		t.Fatalf("host effect or discarded data crossed the view boundary: %q", got)
	}
}

func TestTerminalScreenLocalControlAndViewportBounds(t *testing.T) {
	target := newTerminalScreen(1000, 1000)
	if target.rows != terminalScreenRows || target.cols != terminalScreenCols {
		t.Fatal("unbounded screen allocation")
	}
	target.resize(2, 10)
	target.feed([]byte("one\r\ntwo\r\nthree"))
	if got := strings.Join(target.render(10, 2), "|"); got != "two|three" {
		t.Fatalf("unexpected scroll behavior: %q", got)
	}
	target.feed([]byte("\x1b[1;1H\x1b[32mZ\x1b[0m\x1b[K"))
	if got := strings.Join(target.render(10, 2), "|"); ansi.Strip(got) != "Z|three" {
		t.Fatalf("unexpected cursor, erase or SGR result: %q", got)
	}
	target.reset()
	if got := strings.Join(target.render(10, 2), "|"); got != "|" {
		t.Fatalf("gap did not discard previous screen: %q", got)
	}
}

func TestTerminalScreenKeepsAddressedApplicationHeaderInSmallerViewport(t *testing.T) {
	screen := newTerminalScreen(32, 120)
	screen.feed([]byte("\x1b[HService header\x1b[32;1H"))
	if got := screen.render(78, 18)[0]; got != "Service header" {
		t.Fatalf("cursor parking clipped the application header: %q", got)
	}
}
