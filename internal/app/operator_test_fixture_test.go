package app

import (
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

func dashboardTestModel() operatorModel {
	binding := selectedOperatorTestContext("a")
	redis := "service-definition-1"
	generation := "generation-1"
	return operatorModel{
		epoch: 1, width: 120, height: 30, focus: 1, journey: "overview", binding: binding,
		discovery: &api.OperatorDiscovery{},
		services: operatorPageState[api.OperatorService]{Rows: []api.OperatorService{
			operatorJourneyService("demo-api"), operatorJourneyService("demo-web"),
		}, Snapshot: "snapshot", Revision: "revision"},
		service:   "demo-api",
		detail:    &api.OperatorDetail{Summary: operatorJourneyService("demo-api"), Provider: api.OperatorProvider{Role: "service", Availability: api.OperatorAvailability{Supported: true, Available: true}}},
		lifecycle: &api.OperatorLifecycleAvailability{ServiceID: "demo-api", DefinitionRevision: &redis, Generation: &generation, ModelEpoch: &generation, Availability: api.OperatorAvailability{Supported: true, Available: true}, Capabilities: []api.OperatorCapability{{ID: "service_stop", Availability: api.OperatorAvailability{Supported: true, Available: true}}}, MutationBindings: []api.OperatorMutationBinding{{ActionID: "service_stop", ExpectedRevision: &redis, Availability: api.OperatorAvailability{Supported: true, Available: true}}}},
	}
}
