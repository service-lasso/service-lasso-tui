package main

import (
	"os"

	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

func main() {
	receiver := lifetime.NewReceiver()
	startup := &startupOccurrence{}
	publicZero := ""
	var publicTail []string
	if len(os.Args) > 0 {
		publicZero = os.Args[0]
		publicTail = os.Args[1:]
	}
	if status := runPublicCommand(startup, receiver, publicZero, publicTail, nil); status != 0 {
		os.Exit(status)
	}
}
