package app

import (
	"strings"
	"testing"
	"time"
)

func TestObservationCadences(t *testing.T) {
	for _, tc := range []struct {
		journey string
		service bool
		want    time.Duration
	}{{"overview", false, 5 * time.Second}, {"detail", true, 2 * time.Second}, {"logs", true, 2 * time.Second}, {"inbox", false, 15 * time.Second}, {"security", false, 15 * time.Second}, {"catalog", false, 15 * time.Second}, {"instances", false, 15 * time.Second}, {"fleet", false, 15 * time.Second}} {
		if got := observationCadence(tc.journey, tc.service); got != tc.want {
			t.Fatalf("%s: %s", tc.journey, got)
		}
	}
}
func TestObservationClockLifecycle(t *testing.T) {
	now := time.Unix(100, 0)
	var p observationPoll
	cadence := 2 * time.Second
	if _, ok := p.begin(now, cadence, false, false); ok {
		t.Fatal("hidden read")
	}
	id, ok := p.begin(now, cadence, true, false)
	if !ok {
		t.Fatal("first read")
	}
	if _, ok = p.begin(now, cadence, true, true); ok {
		t.Fatal("overlapping forced read")
	}
	if p.finish(id+1, now, cadence, true) {
		t.Fatal("foreign completion")
	}
	if !p.finish(id, now, cadence, true) {
		t.Fatal("lost completion")
	}
	if p.status(now, cadence) != "● live 2s" {
		t.Fatal(p.status(now, cadence))
	}
	if _, ok = p.begin(now.Add(time.Second), cadence, true, false); ok {
		t.Fatal("early read")
	}
	id, ok = p.begin(now.Add(cadence), cadence, true, false)
	if !ok {
		t.Fatal("cadence")
	}
	delays := []time.Duration{1, 2, 4, 8, 15, 15}
	for i, delay := range delays {
		at := now.Add(cadence)
		if i > 0 {
			at = p.Due
			id, ok = p.begin(at, cadence, true, false)
			if !ok {
				t.Fatal("retry")
			}
		}
		p.finish(id, at, cadence, false)
		if p.Due.Sub(at) != delay*time.Second {
			t.Fatalf("backoff %d: %s", i, p.Due.Sub(at))
		}
		if p.Observed != now {
			t.Fatal("failed read replaced last good")
		}
		if _, ok = p.begin(p.Due.Add(-time.Nanosecond), cadence, true, false); ok {
			t.Fatal("early retry")
		}
	}
	if got := p.status(now.Add(12*time.Second), cadence); !strings.HasPrefix(got, "◌ stale 12s") {
		t.Fatal(got)
	}
	id, ok = p.begin(p.Due, cadence, true, false)
	if !ok {
		t.Fatal("recovery")
	}
	p.finish(id, p.Due, cadence, true)
	if p.Failures != 0 {
		t.Fatal("backoff retained")
	}
}
func TestObservationOfflineAndForce(t *testing.T) {
	now := time.Unix(100, 0)
	var p observationPoll
	id, _ := p.begin(now, time.Second, true, false)
	p.finish(id, now, time.Second, false)
	if p.status(now, time.Second) != "✕ offline · retry 1s" {
		t.Fatal(p.status(now, time.Second))
	}
	if _, ok := p.begin(now, time.Second, true, true); !ok {
		t.Fatal("force did not bypass delay")
	}
}
