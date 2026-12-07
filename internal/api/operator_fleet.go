package api

import (
	"context"
	"slices"
)

const (
	OperatorRuntimeScope = "runtime"
	OperatorStartAll     = "runtime_start_all"
	OperatorStopAll      = "runtime_stop_all"
	OperatorDoctor       = "service_recovery_doctor"
)

func OperatorFleetAction(action string) bool {
	return action == OperatorStartAll || action == OperatorStopAll
}

type OperatorFleetAvailability struct {
	RuntimeRevision  string                    `json:"runtimeRevision"`
	Generation       string                    `json:"generation"`
	ModelEpoch       string                    `json:"modelEpoch"`
	Capabilities     []OperatorCapability      `json:"capabilities"`
	MutationBindings []OperatorMutationBinding `json:"mutationBindings"`
	Availability     OperatorAvailability      `json:"availability"`
}

func (a OperatorFleetAvailability) valid() bool {
	if !a.Availability.Valid() || !OperatorID(a.RuntimeRevision) || !OperatorID(a.Generation) || !OperatorID(a.ModelEpoch) ||
		len(a.Capabilities) != 2 || len(a.MutationBindings) != 2 {
		return false
	}
	for i, cap := range a.Capabilities {
		binding := a.MutationBindings[i]
		if cap.ID != [...]string{OperatorStartAll, OperatorStopAll}[i] ||
			!operatorCapabilityValid(cap) || cap.RequiredProfile != "administrator" || cap.ConfirmationPolicy != "required" ||
			!slices.Contains(cap.RequiredScopes, "service-lasso:read") || !slices.Contains(cap.RequiredScopes, "service-lasso:runtime:admin") ||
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
	return operatorRequest(ctx, c, "GET", "/runtime/availability", nil, OperatorFleetAvailability.valid, 200)
}

func (c *Client) OperatorFleetPreview(ctx context.Context, action, revision, generation, epoch string) (OperatorPreview, error) {
	if !OperatorFleetAction(action) || !OperatorID(revision) || !OperatorID(generation) || !OperatorID(epoch) {
		return OperatorPreview{}, &OperatorPublicError{Code: "invalid_request"}
	}
	body := struct {
		ActionID         string `json:"actionId"`
		ExpectedRevision string `json:"expectedRevision"`
	}{ActionID: action, ExpectedRevision: revision}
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
