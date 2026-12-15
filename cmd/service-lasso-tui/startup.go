package main

import (
	"context"
	"errors"
	"flag"
	"fmt"
	"github.com/charmbracelet/x/term"
	"io"
	"os"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
	"github.com/service-lasso/service-lasso-tui/internal/app"
	"github.com/service-lasso/service-lasso-tui/internal/lifetime"
)

var releaseVersion = "dev"
var releaseCommit = ""

func versionString() string {
	if releaseCommit == "" {
		return releaseVersion
	}
	return releaseVersion + " " + releaseCommit
}

type startupOccurrence struct {
	Output                                            io.Writer
	Original                                          lifetime.Original
	Receiver                                          *lifetime.Receiver
	PublicZero                                        string
	PublicTail                                        []string
	Terminal                                          tea.ProgramOption
	Context                                           context.Context
	Flags                                             *flag.FlagSet
	Manager                                           *api.ConnectionManager
	Client                                            *api.Client
	Initial, Final                                    tea.Model
	ParseFailure, ResolveFailure, RunFailure, Failure error
	Diagnostic                                        startupDiagnosticObservation
	ParserDiagnostic                                  parserDiagnosticWriter
	Status                                            int
	Attempted, Returned                               bool
}

// This actual command operation returns its outcome to its owning caller.
// Native LOCAL custody/disposition must eventually consume the SAME occurrence
// before the outer exit; returning a status here does not authorize that exit.
func runPublicCommand(startup *startupOccurrence, receiver *lifetime.Receiver, publicZero string, publicTail []string, terminal tea.ProgramOption) int {
	if startup == nil || startup.Attempted {
		return 2
	}
	startup.Attempted = true
	startup.Receiver = receiver
	startup.PublicZero = publicZero
	startup.PublicTail = publicTail
	startup.Terminal = terminal
	if err := lifetime.Require(receiver); err != nil {
		startup.Failure = err
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}
	if err := receiver.Enroll(&startup.Original, "main.startup", startup); err != nil {
		startup.Failure = err
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}
	startup.Flags = flag.NewFlagSet(publicZero, flag.ContinueOnError)
	if startup.ParserDiagnostic.Writer == nil {
		startup.ParserDiagnostic.Writer = os.Stderr
	}
	startup.Flags.SetOutput(&startup.ParserDiagnostic)
	startup.Context = lifetime.WithReceiver(context.Background(), receiver)
	version := startup.Flags.Bool("version", false, "print release version and commit")
	connect := startup.Flags.Bool("connect", false, "confirm a runtime target and log in interactively")
	apiURL := startup.Flags.String("api", "", "Service Lasso runtime API base URL")
	configPath := startup.Flags.String("connections", "", "connection profile configuration file")
	profile := startup.Flags.String("profile", "", "configured connection profile")
	tokenEnv := startup.Flags.String("token-env", "", "credential environment variable name")
	theme := startup.Flags.String("theme", "", "colour theme: auto, dark, light or high-contrast")
	adminOrigin := startup.Flags.String("service-admin-origin", "", "verified Service Admin browser origin for first-run setup")
	ascii := startup.Flags.Bool("ascii", false, "use ASCII borders and state markers")
	startup.ParseFailure = startup.Flags.Parse(publicTail)
	if startup.ParseFailure != nil {
		startup.Failure = startup.ParseFailure
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}
	if err := app.ValidateServiceAdminOrigin(*adminOrigin); err != nil {
		startup.Failure = err
		startup.Status = 2
		startup.Returned = true
		fmt.Fprintln(os.Stderr, err.Error())
		return 2
	}
	if *version {
		output := startup.Output
		if output == nil {
			output = os.Stdout
		}
		_, startup.Failure = fmt.Fprintln(output, versionString())
		startup.Status = 0
		if startup.Failure != nil {
			startup.Status = 1
		}
		startup.Returned = true
		return startup.Status
	}
	app.SetOperatorASCII(*ascii)
	requestedTheme := strings.TrimSpace(*theme)
	if err := app.ValidateOperatorTheme(requestedTheme); err != nil {
		startup.Failure = err
		fmt.Fprintln(os.Stderr, err.Error())
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}
	var model tea.Model
	interactive := terminal != nil || term.IsTerminal(os.Stdin.Fd()) && term.IsTerminal(os.Stdout.Fd())
	if *connect {
		if !interactive {
			startup.ResolveFailure = &api.OperatorError{Stage: "configuration"}
		} else {
			// An explicit connection screen deliberately starts without an implicit
			// default runtime; --api or the Core-selected workspace URL can prefill it.
			target := *apiURL
			if target == "" {
				target = os.Getenv("SERVICE_LASSO_API_URL")
			}
			model = app.NewOperatorConnect(startup.Context, receiver, target, api.AuthModeLocalAdmin)
		}
	} else {
		startup.Manager, startup.Client, startup.ResolveFailure = api.ResolveOperatorConnections(api.ConnectionOptions{
			Receiver: receiver, ConfigPath: *configPath, Profile: *profile, APIURL: *apiURL, TokenEnv: *tokenEnv, Theme: requestedTheme,
		})
		if startup.ResolveFailure == nil {
			if interactive {
				model = app.NewOperatorWithLogin(startup.Client, startup.Manager, startup.Context, receiver)
			} else {
				model = app.NewOperatorWithConnections(startup.Client, startup.Manager, startup.Context)
			}
		} else {
			var configured *api.ConfigurationError
			if interactive && startup.Manager != nil && errors.As(startup.ResolveFailure, &configured) && configured.Kind == api.ConfigurationErrorMissingCredential {
				selected := startup.Manager.CurrentProfile()
				model = app.NewOperatorConnect(startup.Context, receiver, selected.URL, selected.AuthMode)
				startup.ResolveFailure = nil
			}
		}
	}
	if startup.ResolveFailure != nil {
		startup.Failure = startup.ResolveFailure
		reportStartupFailureObserved(&startup.Diagnostic, os.Stderr, startupBoundaryForAPIError(startup.ResolveFailure), startup.ResolveFailure)
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}

	// Resolve and apply the theme before the first render. The flag wins over
	// the selected profile key, which wins over the file key and the default.
	resolvedTheme := requestedTheme
	if resolvedTheme == "" && startup.Manager != nil {
		resolvedTheme = startup.Manager.Theme()
	}
	asciiExplicit := false
	startup.Flags.Visit(func(f *flag.Flag) {
		if f.Name == "ascii" {
			asciiExplicit = true
		}
	})
	if err := app.ConfigurePresentation(resolvedTheme, *ascii, asciiExplicit); err != nil {
		startup.Failure = err
		fmt.Fprintln(os.Stderr, err.Error())
		startup.Status = 2
		startup.Returned = true
		return startup.Status
	}
	// An explicit flag also persists the selection beside the profile metadata
	// when a connection file is in use. Failure is reported but not fatal.
	if requestedTheme != "" && startup.Manager != nil {
		connectionPath := strings.TrimSpace(*configPath)
		if connectionPath == "" {
			connectionPath = strings.TrimSpace(os.Getenv("SERVICE_LASSO_CONNECTIONS_CONFIG"))
		}
		if connectionPath != "" {
			if err := api.PersistConnectionTheme(connectionPath, startup.Manager.Current(), requestedTheme); err != nil {
				fmt.Fprintln(os.Stderr, "theme applied for this session but could not be saved to the connection file")
			}
		}
	}

	target := *apiURL
	if target == "" && startup.Manager != nil {
		target = startup.Manager.CurrentProfile().URL
	}
	if target == "" {
		target = os.Getenv("SERVICE_LASSO_API_URL")
	}
	setupOrigin := *adminOrigin
	if setupOrigin == "" && startup.Manager != nil {
		setupOrigin = startup.Manager.CurrentProfile().ServiceAdminOrigin
	}
	if err := app.ValidateServiceAdminOrigin(setupOrigin); err != nil {
		startup.Failure = err
		startup.Status = 2
		startup.Returned = true
		fmt.Fprintln(os.Stderr, err.Error())
		return 2
	}
	model = app.WithBrowserOnboarding(model, startup.Context, target, setupOrigin)
	startup.Initial = model
	if terminal == nil {
		startup.Final, startup.RunFailure = app.RunOwned(model, receiver, tea.WithAltScreen())
	} else {
		startup.Final, startup.RunFailure = app.RunOwned(model, receiver, tea.WithAltScreen(), terminal)
	}
	if startup.RunFailure != nil {
		startup.Failure = startup.RunFailure
		reportStartupFailureObserved(&startup.Diagnostic, os.Stderr, startupBoundaryForProgramError(startup.RunFailure), startup.RunFailure)
		startup.Status = 1
		startup.Returned = true
		return startup.Status
	}
	startup.Status = 0
	startup.Returned = true
	return startup.Status
}
