package app

import (
	"fmt"
	"time"
)

// observationPoll is a value owned by the reducer. Its clock is supplied by the
// caller, so no goroutine, timer or mutable cache escapes Bubble Tea ownership.
type observationPending struct {
	Ticket operatorTicket
	Cursor *string
}
type observationPoll struct {
	RetentionAllowed                    bool
	Pending                             *observationPending
	Observed, Displayed, Attempted, Due time.Time
	Failures                            int
	InFlight                            bool
	Serial                              uint64
}

func observationCadence(journey string, service bool) time.Duration {
	if journey == "overview" {
		return 5 * time.Second
	}
	if journey == "logs" {
		return time.Second
	}
	if service {
		return 2 * time.Second
	}
	return 15 * time.Second
}

func (p *observationPoll) begin(now time.Time, cadence time.Duration, visible, force bool) (uint64, bool) {
	if !visible || p.InFlight || (!force && !p.Due.IsZero() && now.Before(p.Due)) {
		return 0, false
	}
	if !force && p.Due.IsZero() && !p.Observed.IsZero() && now.Before(p.Observed.Add(cadence)) {
		return 0, false
	}
	p.Serial++
	p.InFlight = true
	p.Attempted = now
	return p.Serial, true
}
func (p *observationPoll) finish(serial uint64, now time.Time, cadence time.Duration, success bool) bool {
	if !p.InFlight || serial != p.Serial {
		return false
	}
	p.InFlight = false
	if success {
		p.Failures = 0
		p.RetentionAllowed = true
		p.Observed = now
		p.Due = now.Add(cadence)
		return true
	}
	p.Failures++
	retry := time.Second
	for i := 1; i < p.Failures && retry < 15*time.Second; i++ {
		retry *= 2
	}
	if retry > 15*time.Second {
		retry = 15 * time.Second
	}
	p.Due = now.Add(retry)
	return true
}
func (p observationPoll) status(now time.Time, cadence time.Duration) string {
	if p.Failures > 0 {
		retry := p.Due.Sub(now)
		if retry < 0 {
			retry = 0
		}
		seconds := int((retry + time.Second - 1) / time.Second)
		if p.Observed.IsZero() {
			return fmt.Sprintf("✕ offline · retry %ds", seconds)
		}
		return fmt.Sprintf("◌ stale %ds · retry %ds", observationAge(now, p.Observed), seconds)
	}
	if p.Observed.IsZero() {
		return "connecting"
	}
	if now.Sub(p.Observed) > cadence*2 {
		return fmt.Sprintf("◌ stale %ds", observationAge(now, p.Observed))
	}
	return fmt.Sprintf("● live %ds", int(cadence/time.Second))
}
func observationAge(now, observed time.Time) int {
	if now.Before(observed) {
		return 0
	}
	return int(now.Sub(observed) / time.Second)
}

// observationScope intentionally contains request identity only at delivery
// admission (operatorTicket); cache receipts bind to the full read selection.
type observationScope struct {
	Selection operatorPageSelection
	Journey   string
	Section   int
}
type operatorObservationTick struct {
	Epoch, Serial uint64
	At            time.Time
}
type operatorObserved struct {
	Settlement bool

	Scope  observationScope `json:"-"`
	Ticket operatorTicket   `json:"-"`
	Serial uint64
	Loaded operatorLoaded `json:"-"`
}
