package api

import (
	"context"
	"errors"
	"slices"
)

const (
	OperatorRuntimeScope = "runtime"
	OperatorStartAll     = "runtime_start_all"
	OperatorStopAll      = "runtime_stop_all"
	OperatorReload       = "runtime_reload"
	OperatorSetAutostart = "runtime_set_autostart"
	OperatorDoctor       = "service_recovery_doctor"
)

func OperatorFleetAction(action string) bool {
	switch action {
	case OperatorStartAll, OperatorStopAll, OperatorReload, OperatorSetAutostart:
		return true
	}
	return false
}

type OperatorFleetStartup struct {
	Autostart bool `json:"autostart"`
}

type OperatorFleetAvailability struct {
	RuntimeRevision  string                    `json:"runtimeRevision"`
	Generation       string                    `json:"generation"`
	ModelEpoch       string                    `json:"modelEpoch"`
	Capabilities     []OperatorCapability      `json:"capabilities"`
	MutationBindings []OperatorMutationBinding `json:"mutationBindings"`
	Availability     OperatorAvailability      `json:"availability"`
	Startup          *OperatorFleetStartup     `json:"startup,omitempty"`
	Extended         bool                      `json:"-"`
}

func (a OperatorFleetAvailability) valid() bool {
	if !a.Availability.Valid() || !OperatorID(a.RuntimeRevision) || !OperatorID(a.Generation) || !OperatorID(a.ModelEpoch) {
		return false
	}
	count := len(a.Capabilities)
	// Older Cores return only the default start/stop projection without a
	// startup state. Extended Cores add the two known runtime actions.
	if (count != 2 && count != 4) || len(a.MutationBindings) != count || count == 2 && a.Startup != nil {
		return false
	}
	actions := []string{OperatorStartAll, OperatorStopAll}
	if count == 4 {
		actions = append(actions, OperatorReload, OperatorSetAutostart)
	}
	authority := map[string]struct{ profile, scope string }{
		OperatorStartAll:     {"administrator", "service-lasso:runtime:admin"},
		OperatorStopAll:      {"administrator", "service-lasso:runtime:admin"},
		OperatorReload:       {"operator", "service-lasso:lifecycle:write"},
		OperatorSetAutostart: {"maintainer", "service-lasso:config:write"},
	}
	for i, cap := range a.Capabilities {
		required := authority[actions[i]]
		binding := a.MutationBindings[i]
		if cap.ID != actions[i] || !operatorCapabilityValid(cap) || cap.RequiredProfile != required.profile ||
			cap.ConfirmationPolicy != "required" ||
			!slices.Contains(cap.RequiredScopes, "service-lasso:read") || !slices.Contains(cap.RequiredScopes, required.scope) ||
			binding.ActionID != cap.ID || !operatorRevisionGrant(binding.ExpectedRevision, binding.Availability) ||
			binding.Availability.Supported != cap.Availability.Supported || binding.Availability.Available != cap.Availability.Available ||
			binding.ExpectedRevision != nil && *binding.ExpectedRevision != a.RuntimeRevision {
			return false
		}
	}
	return true
}

func (a OperatorFleetAvailability) Admits(p OperatorPreview) bool {
	if !a.valid() || !a.Availability.Available || p.Scope != OperatorRuntimeScope ||
		p.Generation != a.Generation || p.ModelEpoch != a.ModelEpoch || p.ExpectedRevision != a.RuntimeRevision {
		return false
	}
	for _, binding := range a.MutationBindings {
		if binding.ActionID == p.ActionID {
			return binding.Availability.Available
		}
	}
	return false
}

func (c *Client) OperatorFleetAvailability(ctx context.Context) (OperatorFleetAvailability, error) {
	value, err := operatorRequest(ctx, c, "GET", "/runtime/availability?actions=extended", nil, OperatorFleetAvailability.valid, 200)
	if err == nil {
		value.Extended = len(value.Capabilities) == 4
		return value, nil
	}
	// Older Cores reject the extended query before evaluating availability.
	// Retry the unchanged default projection exactly once.
	var refusal *OperatorPublicError
	if !errors.As(err, &refusal) || refusal.Code != "invalid_request" {
		return OperatorFleetAvailability{}, err
	}
	value, err = operatorRequest(ctx, c, "GET", "/runtime/availability", nil, OperatorFleetAvailability.valid, 200)
	if err != nil {
		return OperatorFleetAvailability{}, err
	}
	value.Extended = false
	return value, nil
}

func (c *Client) OperatorFleetPreview(ctx context.Context, action, revision, generation, epoch string, autostart *bool) (OperatorPreview, error) {
	if !OperatorFleetAction(action) || !OperatorID(revision) || !OperatorID(generation) || !OperatorID(epoch) ||
		(action == OperatorSetAutostart) != (autostart != nil) {
		return OperatorPreview{}, &OperatorPublicError{Code: "invalid_request"}
	}
	body := struct {
		ActionID         string `json:"actionId"`
		ExpectedRevision string `json:"expectedRevision"`
		Autostart        *bool  `json:"autostart,omitempty"`
	}{ActionID: action, ExpectedRevision: revision, Autostart: autostart}
	return operatorRequest(ctx, c, "POST", "/runtime/preview", body, func(p OperatorPreview) bool {
		return operatorPreviewValid(p) && p.Scope == OperatorRuntimeScope && p.ActionID == action &&
			p.ExpectedRevision == revision && p.Generation == generation && p.ModelEpoch == epoch
	}, 200)
}

type OperatorRecovery struct {
	ServiceID          string                            `json:"serviceId"`
	DefinitionRevision string                            `json:"definitionRevision"`
	Generation         string                            `json:"generation"`
	ModelEpoch         string                            `json:"modelEpoch"`
	Doctor             OperatorDoctorCapability          `json:"doctor"`
	History            OperatorPage[OperatorRecoveryRow] `json:"history"`
}

type OperatorDoctorCapability struct {
	ID                  string               `json:"id"`
	Availability        OperatorAvailability `json:"availability"`
	RequiredProfile     string               `json:"requiredProfile"`
	RequiredScopes      []string             `json:"requiredScopes"`
	ConfirmationPolicy  string               `json:"confirmationPolicy"`
	BindingRequirements []string             `json:"bindingRequirements"`
	ExpectedRevision    *string              `json:"expectedRevision"`
}

type OperatorRecoveryRow struct {
	Kind        string  `json:"kind"`
	At          string  `json:"at"`
	Status      string  `json:"status"`
	Phase       *string `json:"phase"`
	StepCount   int     `json:"stepCount"`
	FailedSteps int     `json:"failedSteps"`
	Blocked     bool    `json:"blocked"`
}

func (r OperatorRecoveryRow) valid() bool {
	if !operatorEnum(r.Kind, "monitor", "doctor", "restart", "hook") || !OperatorTime(r.At) ||
		!operatorEnum(r.Status, "observed", "succeeded", "failed") || (r.Kind == "monitor") != (r.Status == "observed") ||
		(r.Kind == "hook") != (r.Phase != nil) || r.Phase != nil && !operatorEnum(*r.Phase, "preRestart", "postRestart", "preUpgrade", "postUpgrade", "rollback", "onFailure", "hook") ||
		r.StepCount < 0 || r.StepCount > 100 || r.FailedSteps < 0 || r.FailedSteps > r.StepCount {
		return false
	}
	return r.Kind == "doctor" || r.Kind == "hook" || r.StepCount == 0 && !r.Blocked
}

const OperatorRecoveryPageSize = 25

func (c *Client) OperatorRecovery(ctx context.Context, id string, cursor *string) (OperatorRecovery, error) {
	path, err := operatorServicePath(id)
	if err != nil {
		return OperatorRecovery{}, err
	}
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorRecovery{}, &OperatorPublicError{Code: "invalid_request"}
	}
	return operatorRequest(ctx, c, "GET", path+"/recovery"+operatorPaging(cursor, OperatorRecoveryPageSize, "", ""), nil, func(r OperatorRecovery) bool {
		d := r.Doctor
		if r.ServiceID != id || !OperatorID(r.DefinitionRevision) || !OperatorID(r.Generation) || !OperatorID(r.ModelEpoch) ||
			d.ID != OperatorDoctor || d.RequiredProfile != "operator" || d.ConfirmationPolicy != "required" ||
			!slices.Equal(d.RequiredScopes, []string{"service-lasso:read", "service-lasso:logs:read", "service-lasso:lifecycle:write"}) ||
			!slices.Equal(d.BindingRequirements, []string{"definition_revision", "runtime_generation", "artifact_revision"}) ||
			!operatorRevisionGrant(d.ExpectedRevision, d.Availability) || d.ExpectedRevision != nil && *d.ExpectedRevision != r.DefinitionRevision ||
			!r.History.ValidHeader(OperatorRecoveryPageSize) {
			return false
		}
		for _, row := range r.History.Rows {
			if !row.valid() {
				return false
			}
		}
		return true
	}, 200)
}

func operatorMutationScopeValid(scope, serviceID, action string) bool {
	if OperatorFleetAction(action) {
		return scope == OperatorRuntimeScope && serviceID == ""
	}
	return scope == "" && OperatorServiceID(serviceID)
}

func (c *Client) operatorFleetExecute(ctx context.Context, request OperatorExecuteRequest, preview OperatorPreview) (OperatorSubmission, error) {
	body := struct {
		ActionID             string `json:"actionId"`
		PlanID               string `json:"planId"`
		ExpectedRevision     string `json:"expectedRevision"`
		IdempotencyKey       string `json:"idempotencyKey"`
		ConfirmationID       string `json:"confirmationId"`
		ConfirmationResponse string `json:"confirmationResponse"`
	}{
		ActionID: preview.ActionID, PlanID: request.PlanID, ExpectedRevision: request.ExpectedRevision,
		IdempotencyKey: request.IdempotencyKey, ConfirmationID: *request.ConfirmationID,
		ConfirmationResponse: *request.ConfirmationResponse,
	}
	return operatorRequest(ctx, c, "POST", "/runtime/execute", body, func(s OperatorSubmission) bool {
		return s.Kind == "accepted" && s.Result == nil && s.Operation.Valid() &&
			s.Operation.Scope == OperatorRuntimeScope && s.Operation.ActionID == preview.ActionID &&
			slices.Equal(s.Operation.Targets, preview.Targets)
	}, 200, 202)
}
