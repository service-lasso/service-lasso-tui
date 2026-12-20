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
	useRust, publicTail := selectRust(publicTail, os.Getenv("SERVICE_LASSO_TUI_CLIENT"), os.Getenv("SERVICE_LASSO_API_PROFILE"), os.Getenv("SERVICE_LASSO_CONNECTIONS_CONFIG"))
	if useRust {
		os.Exit(runRust(publicTail))
	}
	if status := runPublicCommand(startup, receiver, publicZero, publicTail, nil); status != 0 {
		os.Exit(status)
	}
}
