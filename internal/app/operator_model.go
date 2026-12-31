package app

import (
	"context"
	"errors"
	"os"
	"time"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/charmbracelet/x/term"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// Tickets bind every response to its connection, selection and page request.
// Server generation/model epochs are checked separately before mutation.
type operatorTicket struct {
	Connection, Selection, Request   uint64
	Service, Journey, Filter, Search string
	Binding                          api.OperatorContext `json:"-"`
}
type operatorLoaded struct {
	Ticket operatorTicket `json:"-"`
	Cursor *string        `json:"-"`
	Data   any            `json:"-"`
	Err    error          `json:"-"`
}
type operatorBooted struct {
	Epoch     uint64
	Discovery api.OperatorDiscovery
	Context   api.OperatorContext `json:"-"`
	Restore   operatorRestoration `json:"-"`
	Err       error               `json:"-"`
}
type operatorPoll struct {
	Epoch    uint64
	ID       string
	Readback api.OperatorReadback
	Err      error               `json:"-"`
	Binding  api.OperatorContext `json:"-"`
	Sequence uint64
}
type operatorTick struct{ Epoch, Sequence uint64 }

// Original received messages remain private even when their ticket is retired.
// This process-local retention is not durable capture or finite lifetime proof.
type operatorReceivedFailure struct {
	Message any   `json:"-"`
	Err     error `json:"-"`
}
type operatorDraft struct {
	PhraseErrorPlan                                                               string
	Scope, Generation, ModelEpoch                                                 string
	ReadConnection, ReadSelection                                                 uint64
	Service, ReadService, ReadJourney, ReadFilter                                 string
	MetadataGeneration                                                            string
	ConfigModelEpoch                                                              string
	Input                                                                         []byte
	Selector, Text, Action, Definition, Expected, StepID, DeclaredID, Idempotency string
	Preview                                                                       *api.OperatorPreview
	Context                                                                       api.OperatorContext
	MutationTicket                                                                *operatorTicket
	Payload                                                                       *operatorPayloadNodeDraft
	PayloadIndex                                                                  int
	InlinePayload                                                                 bool
	PayloadPolicy                                                                 api.OperatorPayloadPolicy
	PayloadReferences                                                             []api.OperatorPayloadReference
	ReferenceIndex                                                                int
	PreviewOffset                                                                 int
	PreviewReview                                                                 bool
	SetupReview                                                                   bool
	SetupOffset                                                                   int
	ChoiceOffset                                                                  int
	ChoiceReview                                                                  bool
	LiteralNext                                                                   bool
	Dirty, Sent, Retired, Review, Force, IncludeManual                            bool
	Fields                                                                        []api.OperatorField
	Values                                                                        map[string][]byte
	FieldIndex                                                                    int
	Cursor                                                                        int
	ReferenceMode                                                                 bool
	PayloadRef                                                                    *string
	ConfigOperations                                                              []api.OperatorConfigOperation
	ConfigOriginal                                                                []api.OperatorField
	QueueRow                                                                      *api.OperatorQueueRow
	InboxRow                                                                      *api.OperatorInboxRow
	Catalog                                                                       *api.OperatorCatalog
	EditEntry                                                                     *api.OperatorCatalogEntry
	SlotIndex, TargetIndex, SourceIndex                                           int
	RootMode                                                                      string
	RootHidden, RootProtected                                                     bool
	Autostart                                                                     *bool
}

// Drafts are private editor state, not a wire DTO. This closes serialization
// for input bytes, values, context, references and mutation credentials together.
func (operatorDraft) MarshalJSON() ([]byte, error) { return []byte("{}"), nil }

type operatorModel struct {
	dependencyGraph                *operatorDependencyObservation
	listFilter                     *operatorListFilter
	configWorkspace                *configWorkspace
	configExternal                 *operatorTicket
	workspace                      operatorWorkspace
	workspaceSequence              uint64
	workspaceCancel                context.CancelFunc
	stackLogsDock                  bool
	stackPane                      int
	stackZoom                      bool
	railFocused                    bool
	l1RailCursor                   int
	l1RailExpanded                 map[int]bool
	l2RailCursor                   int
	observationClock               func() time.Time
	trustClock                     func() time.Time
	trustCertificates              []api.TrustCertificate
	trustCertificatesAvailable     bool
	trustCertificateIndex          int
	serviceTrust                   map[string]api.ServiceTrustStatus
	trustServicesAvailable         bool
	approvalModal                  *operatorApprovalModal
	approvalNotice                 string
	approvalSequence               uint64
	observationForegroundSelection observationSelection
	observationSequence            uint64
	observationOverflowGate        chan struct{}

	observationCancels map[observationScope]context.CancelFunc

	observationGates map[observationScope]chan struct{}

	observationBootstrap observationPoll

	observationPreviews map[observationScope]operatorLoaded

	observationTimer     uint64
	observationScheduled bool
	observations         map[observationScope]observationPoll
	observationSettledID string

	pendingNavigation                         *operatorPendingNavigation
	discardQuitReview                         bool
	navigationTasksRetired                    bool
	navigationItemID                          string
	navigationInspectionAction                string
	navigationInspection                      string
	navigationTaskOrigin                      *operatorNavigationFrame
	navigationLiteralNext                     bool
	navigationItem                            string
	navigationTaskOpen                        bool
	navigationParent                          *operatorNavigationFrame
	client                                    *api.Client
	ctx                                       context.Context
	connection                                string
	connections                               connectionManager
	store                                     fileOperationStore
	epoch, selection, request                 uint64
	pollTimer, pollRequest                    uint64
	pollScheduled, pollInFlight               bool
	cancelSequence                            uint64
	cancelInFlight, cancelAttempted           bool
	cancelShortcutID                          string
	cancelReviewID                            string
	terminalRefreshID, terminalRefreshWarning string
	terminalRefreshSequence                   uint64
	terminalRefreshInFlight                   bool
	terminalDetail                            *api.OperatorDetail
	serviceFrameRetained                      operatorServiceFrameObservation
	terminalRefreshFailures                   []operatorTerminalRefreshFailure
	editorFailures                            []operatorEditorFailure
	receivedFailures                          []operatorReceivedFailure
	cancel                                    context.CancelFunc
	discovery                                 *api.OperatorDiscovery
	binding                                   api.OperatorContext
	service, journey                          string
	actionAvailability                        *operatorActionAvailability
	actionAvailabilityPending                 bool
	actionAvailabilitySequence                uint64
	actionAvailabilityCancel                  context.CancelFunc
	actionAvailabilityGate                    chan struct{}
	pendingLifecycleAction                    string
	actionsReadWarning                        string
	serviceShortcutAction                     string
	activityShortcutAction                    string
	reloadShortcutOrigin                      *operatorNavigationFrame
	reloadShortcutPending                     bool
	fleetShortcutAction                       string
	fleetRestart                              *operatorFleetRestart
	detailTab                                 int
	keysNotice                                bool
	keysNoticePath                            string
	settingsOpen                              bool
	settingsRow                               int
	settingsError                             string
	preferences                               operatorPreferences
	helpQuery                                 string
	helpSearching                             bool
	helpOpen                                  bool
	helpOffset                                int
	palette                                   *operatorPalette
	filters                                   map[string]string
	logViewer                                 operatorLogViewer
	logSearch                                 string
	logSearchDraft                            *operatorDraft
	followLogs                                bool
	followTimer                               uint64
	followScheduled                           bool
	followEpoch                               uint64
	followService                             string
	followReadTicket                          *operatorTicket
	logsNotice                                string
	journeyPositions                          map[string]operatorJourneyPosition
	pageSelections                            map[string]operatorPageSelection
	failedFormSelections                      map[string]operatorPageSelection
	declaredReadReview                        bool
	declaredReadOffset                        int
	declaredReadAction                        string
	declaredReadBinding                       operatorPageSelection
	width, height, focus, row, scroll         int
	loading                                   bool
	errorText, warning, custodyWarning        string
	custodyBlocked                            bool
	restorationBlocked                        bool
	custodyOutcome                            *recordStorageOutcome
	custodyErrors                             []error
	bootInFlight                              bool
	fieldErrors                               []api.OperatorFieldError
	draft                                     operatorDraft
	overviewObservedAt                        time.Time
	overviewAttemptAt                         time.Time
	overviewPaused                            bool
	stackChecks                               map[string]stackServiceChecks
	stackChecksPending                        bool
	stackRuntime                              stackRuntimeState
	headerInbox, fleetSignals                 fleetSignalState
	services                                  operatorPageState[api.OperatorService]
	graph                                     operatorGraphState
	variables                                 operatorPageState[api.OperatorVariable]
	endpoints                                 operatorPageState[api.OperatorEndpoint]
	health                                    operatorPageState[api.OperatorHistoryRow]
	history                                   operatorPageState[api.OperatorHistoryRow]
	inbox                                     operatorPageState[api.OperatorInboxRow]
	queue                                     operatorPageState[api.OperatorQueueRow]
	audit                                     operatorPageState[api.OperatorAuditRow]
	logs                                      operatorPageState[api.OperatorLogRow]
	security                                  operatorPageState[api.OperatorSecurityRow]
	serviceSecurity                           operatorPageState[api.OperatorSecurityRow]
	serviceBroker                             operatorPageState[api.OperatorSecretsBrokerRow]
	variableCopyNotice                        string
	mcp                                       operatorPageState[api.OperatorMcpRow]
	network                                   operatorPageState[api.OperatorNetworkRow]
	installed                                 operatorPageState[api.OperatorInstalledRow]
	routes                                    operatorPageState[api.OperatorRoutesRow]
	telemetry                                 operatorPageState[api.OperatorTelemetryRow]
	secretsBroker                             operatorPageState[api.OperatorSecretsBrokerRow]
	catalog                                   operatorPageState[api.OperatorCatalogRow]
	instances                                 operatorPageState[api.OperatorInstanceRow]
	catalogInstall                            *operatorCatalogInstall
	catalogInstallOperationID                 string
	register                                  *api.OperatorRegisterAvailability
	registerStale                             bool
	registerUnsupported                       bool
	registerForm                              *operatorRegisterForm
	registerOperationID                       string
	detail                                    *api.OperatorDetail
	metadata                                  map[operatorMetaKey]operatorMetaObservation
	metadataCurrent                           map[string]operatorMetaObservation
	favoritesOnly                             bool
	meta                                      *api.OperatorMeta
	terminal                                  *operatorTerminalViewState
	terminalSerial                            uint64
	terminalCleanup                           *operatorTerminalViewState
	pinnedRelease                             *operatorPinnedRelease
	lifecycle                                 *api.OperatorLifecycleAvailability
	fleet                                     *api.OperatorFleetAvailability
	recovery                                  *api.OperatorRecovery
	recoveryHistory                           operatorPageState[api.OperatorRecoveryRow]
	config                                    *api.OperatorConfigForm
	configTab                                 int
	configHistory                             operatorConfigHistoryState
	setup                                     *api.OperatorSetupForm
	actions                                   *api.OperatorActionForm
	updates                                   *api.OperatorUpdateForm
	removal                                   *api.OperatorRemovalForm
	operation                                 *api.OperatorReadback
	saved                                     []byte
	legacyRecord                              bool
}

func NewOperator(client *api.Client, ctx context.Context, connection string) tea.Model {
	store, _ := defaultOperationStore().(fileOperationStore)
	width, height := 80, 24
	if w, h, err := term.GetSize(os.Stdout.Fd()); err == nil && w > 0 && h > 0 {
		width, height = w, h
	}
	return configureKeysNotice(operatorModel{client: client, ctx: ctx, connection: connection, store: store, epoch: 1, bootInFlight: true, journey: "overview", focus: 1, filters: map[string]string{}, width: width, height: height})
}
func NewOperatorWithConnections(client *api.Client, connections connectionManager, ctx context.Context) tea.Model {
	if connections == nil {
		return NewOperator(client, ctx, "")
	}
	model := NewOperator(client, ctx, connections.Current()).(operatorModel)
	model.connections = connections
	return model
}
func (m operatorModel) Init() tea.Cmd { return m.bootstrap() }

// Retained bytes are not authority to replace an unreadable, foreign-context,
// missing or legacy own record. Read journeys remain useful while mutation
// admission waits for exact own-ID restoration and validated migration.
func (m operatorModel) mutationBlocked() bool {
	return m.navigationTasksRetired && m.navigationRetainedTaskPending() || m.custodyBlocked || m.restorationBlocked || len(m.saved) > 0 && (m.legacyRecord || m.operation == nil)
}

func (m operatorModel) canReviewCancellation() bool {
	return !m.mutationBlocked() && m.operation != nil &&
		m.operation.Operation.CancellationSupported && m.operation.Operation.Outcome == nil &&
		!m.cancelInFlight && !m.cancelAttempted
}

func (m operatorModel) bootstrap() tea.Cmd {
	epoch, client, ctx, connection, store := m.epoch, m.client, m.ctx, m.connection, m.store
	return func() tea.Msg {
		d, err := client.OperatorDiscovery(ctx)
		if err != nil {
			return operatorBooted{Epoch: epoch, Err: err}
		}
		binding, err := client.OperatorContext(ctx)
		if err != nil {
			return operatorBooted{Epoch: epoch, Err: err}
		}
		restored, restoreErr := restoreOperator(ctx, client, connection, store)
		if restoreErr != nil {
			restored.Warning = restoreErr
		}
		after, err := client.OperatorContext(ctx)
		if err != nil || after != binding {
			return operatorBooted{Epoch: epoch, Restore: restored, Err: errors.Join(&api.OperatorError{Stage: "context"}, err, restored.Warning)}
		}
		if restored.Readback != nil && restored.Record.Context != binding {
			restored.Migration = nil
			restored.Warning = errors.Join(restored.Warning, &api.OperatorError{Stage: "context"})
		}
		return operatorBooted{Epoch: epoch, Discovery: d, Context: binding, Restore: restored}
	}
}
func (m *operatorModel) invalidate() {
	m.retainServiceFrameObservation()
	m.variableCopyNotice = ""
	m.retireForeignLogQuery()
	m.retireWorkspaceRead()
	m.captureObservationSelection()
	if m.actionAvailabilityCancel != nil {
		m.actionAvailabilityCancel()
		m.actionAvailabilityCancel = nil
	}
	m.actionAvailabilityPending = false
	m.actionAvailabilitySequence++
	m.cancelObservation()
	m.pendingLifecycleAction = ""
	m.serviceShortcutAction = ""
	m.activityShortcutAction = ""
	m.cancelShortcutID = ""
	m.reloadShortcutOrigin = nil
	m.reloadShortcutPending = false
	m.fleetShortcutAction = ""
	m.pendingNavigation = nil
	m.terminal = nil
	m.pinnedRelease = nil
	m.stackChecks = nil
	m.stackChecksPending = false
	m.stackRuntime = stackRuntimeState{}
	m.metadataCurrent = nil
	m.logSearchDraft = nil
	m.logViewer.Active = false
	m.logViewer.Search = nil
	m.declaredReadReview = false
	m.declaredReadOffset = 0
	if m.cancel != nil {
		m.cancel()
		m.cancel = nil
	}
	m.selection++
	m.request++
	m.bindObservationSelection(m.observationScope())
	m.loading = false
	m.row = 0
	m.scroll = 0
	m.errorText = ""
	m.fieldErrors = nil
	m.detail = nil
	m.meta = nil
	m.lifecycle = nil
	m.fleet = nil
	m.recovery = nil
	m.recoveryHistory = operatorPageState[api.OperatorRecoveryRow]{}
	m.config = nil
	m.configTab = 0
	restore := m.configHistory.Restore
	if restore != nil && !restore.Sent {
		restore = nil
	}
	m.configHistory = operatorConfigHistoryState{Restore: restore}
	m.setup = nil
	m.actions = nil
	m.actionsReadWarning = ""
	m.updates = nil
	m.removal = nil
	if m.catalogInstall == nil || !m.catalogInstall.Sent {
		m.catalogInstall = nil
	}
	if m.registerForm == nil || !m.registerForm.Sent {
		m.registerForm = nil
	}
}
func (m operatorModel) ticket() operatorTicket {
	return operatorTicket{m.epoch, m.selection, m.request, m.service, m.journey, m.filter(), m.readSearch(), m.binding}
}
func (m operatorModel) current(t operatorTicket) bool { return t == m.ticket() }
func (m *operatorModel) load(cursor *string) tea.Cmd  { return m.loadRead(cursor, false) }
func (m *operatorModel) loadRead(cursor *string, bracket bool) tea.Cmd {
	scope := m.observationScope()
	if p := m.observations[scope]; p.InFlight {
		var saved *string
		if cursor != nil {
			value := *cursor
			saved = &value
		}
		p.Pending = &observationPending{m.ticket(), saved}
		m.setObservation(scope, p)
		return nil
	}

	m.declaredReadReview = false
	m.declaredReadOffset = 0
	if m.discovery == nil {
		return nil
	}
	if allowed, code := operatorReadAdmission(m.discovery, m.journey); !allowed && !(bracket && m.journey == "config" && scope.Section == 1 && m.binding.Valid() && api.OperatorServiceID(m.service)) {
		m.errorText = api.OperatorMessage(code)
		m.loading = false
		return nil
	}
	if m.cancel != nil {
		m.cancel()
	}
	ctx, cancel := context.WithCancel(m.ctx)
	m.cancel = cancel
	m.request++
	m.bindObservationSelection(scope)
	m.loading = true
	if m.journey == "overview" || m.journey == "graph" || m.journey == "metadata" {
		m.metadataCurrent = nil
	}
	metadataAllowed, _ := operatorReadAdmission(m.discovery, "metadata")
	ticket, client := m.ticket(), m.client
	section := scope.Section
	var availabilityGate chan struct{}
	if m.journey == "lifecycle" || m.journey == "removal" {
		if m.actionAvailabilityGate == nil {
			m.actionAvailabilityGate = make(chan struct{}, 1)
		}
		availabilityGate = m.actionAvailabilityGate
	}
	gate := m.observationGate(scope)
	dependencyDetail := m.journey == "detail" && m.detailTab == 1
	var savedCursor *string
	if cursor != nil {
		value := *cursor
		savedCursor = &value
	}
	return func() tea.Msg {
		defer cancel()
		select {
		case gate <- struct{}{}:
			defer func() { <-gate }()
		case <-ctx.Done():
			return operatorLoaded{Ticket: ticket, Cursor: savedCursor, Err: ctx.Err()}
		}
		if err := ctx.Err(); err != nil {
			return operatorLoaded{Ticket: ticket, Cursor: savedCursor, Err: err}
		}
		if availabilityGate != nil {
			select {
			case availabilityGate <- struct{}{}:
				defer func() { <-availabilityGate }()
			case <-ctx.Done():
				return operatorLoaded{Ticket: ticket, Cursor: savedCursor, Err: ctx.Err()}
			}
		}
		if bracket {
			if err := operatorSameContext(ctx, client, ticket.Binding); err != nil {
				return operatorLoaded{Ticket: ticket, Cursor: savedCursor, Err: err}
			}
		}
		var data any
		var err error
		switch ticket.Journey {
		case "overview":
			page, readErr := client.OperatorServices(ctx, savedCursor, ticket.Filter)
			err = readErr
			if err == nil {
				read := operatorOverviewRead{Page: page, TrustPending: true}
				if metadataAllowed {
					for _, row := range page.Rows {
						read.Metadata = append(read.Metadata, operatorReadMetadata(ctx, client, ticket, row.ServiceID))
					}
				}
				data = read
			}
		case "detail":
			detail, readErr := client.OperatorDetail(ctx, ticket.Service)
			err = readErr
			if err == nil {
				if dependencyDetail {
					graph, graphErr := readDependencyGraph(ctx, client, ticket.Binding)
					data = operatorDependencyDetail{Detail: detail, Graph: graph, GraphError: graphErr, TrustPending: true}
				} else {
					data = operatorDetailRead{Detail: detail, TrustPending: true}
				}
			}
		case "graph":
			page, readErr := client.OperatorGraph(ctx, savedCursor)
			err = readErr
			if err == nil {
				read := operatorGraphRead{Page: page}
				seen := map[string]bool{}
				if metadataAllowed {
					for _, row := range page.Rows {
						if !seen[row.Node.ServiceID] {
							seen[row.Node.ServiceID] = true
							read.Metadata = append(read.Metadata, operatorReadMetadata(ctx, client, ticket, row.Node.ServiceID))
						}
					}
				}
				data = read
			}
		case "variables":
			data, err = client.OperatorVariables(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "endpoints":
			data, err = client.OperatorEndpoints(ctx, ticket.Service, savedCursor)
		case "fleet":
			fleet, readErr := client.OperatorFleetAvailability(ctx)
			err = readErr
			if err == nil {
				data = operatorFleetRead{Fleet: fleet, TrustPending: true}
			}
		case "recovery":
			data, err = client.OperatorRecovery(ctx, ticket.Service, savedCursor)
		case "lifecycle":
			lifecycle, readErr := client.OperatorLifecycleAvailability(ctx, ticket.Service)
			err = readErr
			if err == nil {
				read := operatorActionsRead{Lifecycle: lifecycle}
				declared, declaredErr := client.OperatorActionForm(ctx, ticket.Service)
				read.DeclaredError = declaredErr
				if declaredErr == nil {
					read.Declared = &declared
				}
				data = read
			}
		case "config":
			if bracket && section == 1 {
				history := operatorConfigHistoryLoaded{Ticket: ticket}
				history.Backups, err = client.OperatorConfigBackups(ctx, ticket.Service, savedCursor)
				if err == nil {
					drift, readErr := client.OperatorConfigDrift(ctx, ticket.Service)
					err = readErr
					history.Drift = &drift
				}
				history.Err = err
				data = history
			} else {
				data, err = client.OperatorConfigForm(ctx, ticket.Service)
			}
		case "setup":
			data, err = client.OperatorSetupForm(ctx, ticket.Service)
		case "declared_actions":
			data, err = client.OperatorActionForm(ctx, ticket.Service)
		case "updates":
			data, err = client.OperatorUpdateForm(ctx, ticket.Service)
		case "health_history":
			data, err = client.OperatorHealthHistory(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "history":
			data, err = client.OperatorHistory(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "inbox":
			data, err = client.OperatorInbox(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "queue":
			data, err = client.OperatorQueue(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "audit":
			data, err = client.OperatorAudit(ctx, ticket.Service, ticket.Filter, savedCursor)
		case "logs":
			data, err = client.OperatorSearchLogs(ctx, ticket.Service, ticket.Filter, ticket.Search, savedCursor)
		case "metadata":
			observation := operatorReadMetadata(ctx, client, ticket, ticket.Service)
			err = observation.Err
			data = operatorMetadataRead{observation}
		case "removal":
			data, err = client.OperatorRemovalForm(ctx, ticket.Service)
		case "security":
			page, readErr := client.OperatorSecurity(ctx, savedCursor)
			err = readErr
			if err == nil {
				data = operatorSecurityRead{Page: page, Trust: readTrustCertificates(ctx, client)}
			}
		case "service_access":
			data, err = client.OperatorSecurity(ctx, savedCursor)
		case "mcp":
			data, err = client.OperatorMcp(ctx, savedCursor)
		case "network":
			data, err = client.OperatorNetwork(ctx, savedCursor)
		case "installed":
			data, err = client.OperatorInstalled(ctx, savedCursor)
		case "routes":
			data, err = client.OperatorRoutes(ctx, savedCursor)
		case "telemetry":
			data, err = client.OperatorTelemetry(ctx, savedCursor)
		case "secrets_broker", "service_secrets":
			data, err = client.OperatorSecretsBroker(ctx, savedCursor)
		case "catalog":
			data, err = client.OperatorCatalog(ctx, savedCursor)
		case "instances":
			data, err = client.OperatorInstances(ctx, savedCursor)
		case "register":
			data, err = client.OperatorRegisterAvailability(ctx)
		default:
			err = &api.OperatorPublicError{Code: "unsupported_capability"}
		}
		if bracket && err == nil {
			err = operatorSameContext(ctx, client, ticket.Binding)
		}
		return operatorLoaded{ticket, savedCursor, data, err}
	}
}
func (m *operatorModel) applyLoaded(msg operatorLoaded) error {
	switch value := msg.Data.(type) {
	case operatorActionsRead:
		if err := m.applyLoaded(operatorLoaded{Ticket: msg.Ticket, Data: value.Lifecycle}); err != nil {
			return err
		}
		m.actions = value.Declared
		m.actionsReadWarning = ""
		if value.DeclaredError != nil {
			m.actionsReadWarning = api.SafeError(value.DeclaredError)
		}

		return nil
	case operatorMetadataRead:
		if value.Observation.Err != nil {
			return value.Observation.Err
		}
		if !operatorMetadataObservationBound(value.Observation, msg.Ticket) || value.Observation.Key.Service != msg.Ticket.Service {
			return &api.OperatorError{Stage: "response"}
		}
		m.meta = &value.Observation.Value
		m.acceptMetadata(value.Observation)
	case operatorDependencyDetail:
		detail := value.Detail
		m.detail = &detail
		m.dependencyGraph = &operatorDependencyObservation{m.pageSelection(), value.Graph, value.GraphError}
		m.applyTrustServices(value.Trust)
	case operatorDetailRead:
		detail := value.Detail
		m.detail = &detail
		m.applyTrustServices(value.Trust)
	case operatorFleetRead:
		fleet := value.Fleet
		m.fleet = &fleet
		m.applyTrustServices(value.Trust)
	case operatorSecurityRead:
		if err := m.security.append(value.Page, msg.Cursor, func(r api.OperatorSecurityRow) string { return r.RowID }); err != nil {
			return err
		}
		m.applyTrustCertificates(value.Trust)
	case operatorOverviewRead:
		for _, observation := range value.Metadata {
			if !operatorMetadataObservationBound(observation, msg.Ticket) {
				return &api.OperatorError{Stage: "response"}
			}
		}
		if err := m.services.append(value.Page, msg.Cursor, func(r api.OperatorService) string { return r.ServiceID }); err != nil {
			return err
		}
		for _, observation := range value.Metadata {
			m.acceptMetadata(observation)
		}
		m.applyTrustServices(value.Trust)
	case operatorGraphRead:
		for _, observation := range value.Metadata {
			if !operatorMetadataObservationBound(observation, msg.Ticket) {
				return &api.OperatorError{Stage: "response"}
			}
		}
		if err := m.graph.append(value.Page, msg.Cursor); err != nil {
			return err
		}
		for _, observation := range value.Metadata {
			m.acceptMetadata(observation)
		}
	case api.OperatorPage[api.OperatorService]:
		return m.services.append(value, msg.Cursor, func(r api.OperatorService) string { return r.ServiceID })
	case api.OperatorPage[api.OperatorGraphGroup]:
		return m.graph.append(value, msg.Cursor)
	case api.OperatorPage[api.OperatorVariable]:
		return m.variables.append(value, msg.Cursor, func(r api.OperatorVariable) string { return r.Scope + "\x00" + r.Name })
	case api.OperatorPage[api.OperatorEndpoint]:
		return m.endpoints.append(value, msg.Cursor, func(r api.OperatorEndpoint) string { return r.Protocol + "\x00" + r.Label })
	case api.OperatorPage[api.OperatorHistoryRow]:
		switch m.journey {
		case "health_history":
			return m.health.append(value, msg.Cursor, func(r api.OperatorHistoryRow) string { return r.RowID })
		default:
			return m.history.append(value, msg.Cursor, func(r api.OperatorHistoryRow) string { return r.RowID })
		}
	case api.OperatorPage[api.OperatorInboxRow]:
		return m.inbox.append(value, msg.Cursor, func(r api.OperatorInboxRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorQueueRow]:
		return m.queue.append(value, msg.Cursor, func(r api.OperatorQueueRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorAuditRow]:
		return m.audit.append(value, msg.Cursor, func(r api.OperatorAuditRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorLogRow]:
		if err := m.logs.append(value, msg.Cursor, func(r api.OperatorLogRow) string { return r.RowID }); err != nil {
			return err
		}
		if msg.Cursor == nil {
			m.logViewer.Tail.merge(m.pageSelection(), value.Rows)
		}
		m.logViewer.Version++
		return nil
	case api.OperatorPage[api.OperatorSecurityRow]:
		if msg.Ticket.Journey == "service_access" {
			return m.serviceSecurity.append(value, msg.Cursor, func(r api.OperatorSecurityRow) string { return r.RowID })
		}
		return m.security.append(value, msg.Cursor, func(r api.OperatorSecurityRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorMcpRow]:
		return m.mcp.append(value, msg.Cursor, func(r api.OperatorMcpRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorNetworkRow]:
		return m.network.append(value, msg.Cursor, func(r api.OperatorNetworkRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorInstalledRow]:
		return m.installed.append(value, msg.Cursor, func(r api.OperatorInstalledRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorRoutesRow]:
		return m.routes.append(value, msg.Cursor, func(r api.OperatorRoutesRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorTelemetryRow]:
		return m.telemetry.append(value, msg.Cursor, func(r api.OperatorTelemetryRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorSecretsBrokerRow]:
		if msg.Ticket.Journey == "service_secrets" {
			return m.serviceBroker.append(value, msg.Cursor, func(r api.OperatorSecretsBrokerRow) string { return r.RowID })
		}
		return m.secretsBroker.append(value, msg.Cursor, func(r api.OperatorSecretsBrokerRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorCatalogRow]:
		return m.catalog.append(value, msg.Cursor, func(r api.OperatorCatalogRow) string { return r.RowID })
	case api.OperatorPage[api.OperatorInstanceRow]:
		return m.instances.append(value, msg.Cursor, func(r api.OperatorInstanceRow) string { return r.ID })
	case api.OperatorRegisterAvailability:
		m.register = &value
		m.registerStale = false
		m.registerUnsupported = false
	case api.OperatorDetail:
		m.detail = &value
	case api.OperatorMeta:
		return &api.OperatorError{Stage: "response"}
	case api.OperatorFleetAvailability:
		m.fleet = &value
	case api.OperatorRecovery:
		return m.appendRecovery(value, msg.Cursor)
	case api.OperatorLifecycleAvailability:
		m.lifecycle = &value
	case api.OperatorConfigForm:
		m.config = &value
	case api.OperatorSetupForm:
		m.setup = &value
	case api.OperatorActionForm:
		m.actions = &value
	case api.OperatorUpdateForm:
		m.updates = &value
	case api.OperatorRemovalForm:
		m.removal = &value
	default:
		return &api.OperatorError{Stage: "response"}
	}
	return nil
}

// One timer or one own-ID read is admitted at a time. Extra bootstrap,
// submission or cancellation scheduling cannot create another polling chain.
func (m *operatorModel) nextPollTick() tea.Cmd {
	if m.pollScheduled || m.pollInFlight {
		return nil
	}
	m.pollTimer++
	m.pollScheduled = true
	epoch, sequence := m.epoch, m.pollTimer
	return tea.Tick(time.Second, func(time.Time) tea.Msg { return operatorTick{Epoch: epoch, Sequence: sequence} })
}
