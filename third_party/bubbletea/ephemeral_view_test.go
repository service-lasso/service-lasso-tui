package tea

import (
	"bytes"
	"strings"
	"testing"
)

func TestEphemeralViewWritesWithoutRetainingFrameBytes(t *testing.T) {
	var terminal bytes.Buffer
	program := NewProgram(nil, WithOutput(&terminal))
	renderer := newRenderer(sourceWriter{program: program, writer: &terminal}, false, 60).(*standardRenderer)
	renderer.altScreenActive = true
	ordinary := "ordinary line\nshared line"

	renderer.write(ordinary)
	renderer.flush()
	terminal.Reset()
	renderer.writeFrame("SUPERSEDED_PRIVATE_FRAME", true)
	renderer.writeFrame("CHILD_PRIVATE_MARKER\nshared line", true)
	renderer.flush()
	if !strings.Contains(terminal.String(), "CHILD_PRIVATE_MARKER") ||
		strings.Contains(terminal.String(), "SUPERSEDED_PRIVATE_FRAME") {
		t.Fatal("the actual private writer did not receive exactly the current frame")
	}
	if strings.Contains(string(renderer.buf.Bytes()[:cap(renderer.buf.Bytes())]), "PRIVATE") ||
		renderer.lastRender != "" || renderer.lastRenderedLines != nil {
		t.Fatal("the standard renderer retained a private frame in its cache")
	}

	terminal.Reset()
	renderer.write(ordinary)
	renderer.flush()
	if !strings.Contains(terminal.String(), "ordinary line") || !strings.Contains(terminal.String(), "shared line") {
		t.Fatal("private-to-ordinary transition did not fully repaint")
	}

	writes, privateOccurrences := 0, 0
	for row := program.sourceOwnership.head; row != nil; row = row.next {
		if row.Source == "output.ephemeral-frames" {
			privateOccurrences++
			stats, ok := row.Input.(*ephemeralFrameStats)
			if !ok || stats.writes != 1 || stats.bytes == 0 || row.Subject != nil || row.Failure != nil {
				t.Fatal("private frame lacks bounded write-only evidence")
			}
		}
		if row.Source == "output.write" {
			writes++
			operation := row.Input.(*sourceWriteOriginal)
			if !bytes.Contains(operation.ObservedBytes, []byte("ordinary line")) ||
				bytes.Contains(operation.ObservedBytes, []byte("PRIVATE")) {
				t.Fatal("ordinary output custody was lost or contains a private frame")
			}
		}
	}
	if writes != 2 || privateOccurrences != 1 {
		t.Fatal("private and ordinary writer lifetimes were not scoped separately")
	}
}
