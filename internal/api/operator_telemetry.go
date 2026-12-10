package api

import (
	"context"
	"encoding/json"
)

// OperatorTelemetryRow represents a row in the read-only runtime telemetry projection.
// Each row is an exporter summary, an API request summary, or a status/latency bucket.
type OperatorTelemetryRow struct {
	RowID    string
	Exporter *OperatorTelemetryExporter
	Summary  *OperatorTelemetrySummary
	Status   *OperatorTelemetryStatus
	Latency  *OperatorTelemetryLatency
}

// OperatorTelemetryExporter describes exporter and continuous-export configuration.
type OperatorTelemetryExporter struct {
	Kind               string  `json:"kind"`
	RowID              string  `json:"rowId"`
	Scope              string  `json:"scope"`
	ObservedAt         string  `json:"observedAt"`
	Status             string  `json:"status"`
	EndpointConfigured bool    `json:"endpointConfigured"`
	ExportMode         string  `json:"exportMode"`
	ContinuousStatus   string  `json:"continuousStatus"`
	HeadersConfigured  bool    `json:"headersConfigured"`
	IntervalMs         *int    `json:"intervalMs"`
	InFlight           bool    `json:"inFlight"`
	LastAttemptAt      *string `json:"lastAttemptAt"`
	LastStatus         *string `json:"lastStatus"`
	ExporterStatusCode *int    `json:"exporterStatusCode"`
}

// OperatorTelemetrySummary describes the retained API request buffer counters.
type OperatorTelemetrySummary struct {
	Kind               string `json:"kind"`
	RowID              string `json:"rowId"`
	Scope              string `json:"scope"`
	ObservedAt         string `json:"observedAt"`
	Capacity           int    `json:"capacity"`
	RetainedCount      int    `json:"retainedCount"`
	DroppedCount       int    `json:"droppedCount"`
	TotalObservedCount int    `json:"totalObservedCount"`
	MutatingCount      int    `json:"mutatingCount"`
	ServiceCount       int    `json:"serviceCount"`
	SignalCount        int    `json:"signalCount"`
}

// OperatorTelemetryStatus counts one observed HTTP status class.
type OperatorTelemetryStatus struct {
	Kind       string `json:"kind"`
	RowID      string `json:"rowId"`
	Scope      string `json:"scope"`
	ObservedAt string `json:"observedAt"`
	Bucket     string `json:"bucket"`
	Count      int    `json:"count"`
}

// OperatorTelemetryLatency counts one observed API request latency bucket.
type OperatorTelemetryLatency struct {
	Kind       string `json:"kind"`
	RowID      string `json:"rowId"`
	Scope      string `json:"scope"`
	ObservedAt string `json:"observedAt"`
	Bucket     string `json:"bucket"`
	Count      int    `json:"count"`
}

func operatorTelemetryStatusValid(row OperatorTelemetryStatus) bool {
	return row.Kind == "api_status" && row.RowID == "api_status-"+row.Bucket &&
		row.Scope == "runtime" && OperatorTime(row.ObservedAt) &&
		operatorEnum(row.Bucket, "1xx", "2xx", "3xx", "4xx", "5xx", "unknown") && row.Count >= 0
}

func operatorTelemetryLatencyValid(row OperatorTelemetryLatency) bool {
	return row.Kind == "api_latency" && row.RowID == "api_latency-"+row.Bucket &&
		row.Scope == "runtime" && OperatorTime(row.ObservedAt) &&
		operatorEnum(row.Bucket, "lt_50ms", "50_249ms", "250_999ms", "1s_plus") && row.Count >= 0
}

func operatorTelemetrySummaryValid(row OperatorTelemetrySummary) bool {
	return row.Kind == "api_summary" && row.RowID == "telemetry-api-summary" &&
		row.Scope == "runtime" && OperatorTime(row.ObservedAt) &&
		row.Capacity >= 0 && row.RetainedCount >= 0 && row.DroppedCount >= 0 &&
		row.TotalObservedCount >= 0 && row.MutatingCount >= 0 &&
		row.ServiceCount >= 0 && row.SignalCount >= 0 &&
		row.RetainedCount <= row.Capacity &&
		row.TotalObservedCount == row.RetainedCount+row.DroppedCount &&
		row.MutatingCount <= row.RetainedCount
}

func operatorTelemetryExporterValid(row OperatorTelemetryExporter) bool {
	return row.Kind == "exporter" && row.RowID == "telemetry-exporter" &&
		row.Scope == "runtime" && OperatorTime(row.ObservedAt) &&
		operatorEnum(row.Status, "disabled", "configured") &&
		operatorEnum(row.ExportMode, "disabled", "dry_run", "export_configured") &&
		operatorEnum(row.ContinuousStatus, "disabled", "configured", "running") &&
		(row.IntervalMs == nil || *row.IntervalMs > 0) &&
		(row.LastAttemptAt == nil || OperatorTime(*row.LastAttemptAt)) &&
		(row.LastStatus == nil || operatorEnum(*row.LastStatus, "not_sent", "sent", "failed", "blocked")) &&
		(row.ExporterStatusCode == nil || (*row.ExporterStatusCode >= 100 && *row.ExporterStatusCode <= 599))
}

func operatorTelemetryRow(raw json.RawMessage) (OperatorTelemetryRow, bool) {
	var header struct {
		Kind string `json:"kind"`
	}
	if err := json.Unmarshal(raw, &header); err != nil {
		return OperatorTelemetryRow{}, false
	}
	switch header.Kind {
	case "exporter":
		var row OperatorTelemetryExporter
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && operatorTelemetryExporterValid(row) {
			return OperatorTelemetryRow{RowID: row.RowID, Exporter: &row}, true
		}
	case "api_summary":
		var row OperatorTelemetrySummary
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && operatorTelemetrySummaryValid(row) {
			return OperatorTelemetryRow{RowID: row.RowID, Summary: &row}, true
		}
	case "api_status":
		var row OperatorTelemetryStatus
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && operatorTelemetryStatusValid(row) {
			return OperatorTelemetryRow{RowID: row.RowID, Status: &row}, true
		}
	case "api_latency":
		var row OperatorTelemetryLatency
		if decodeOperator(raw, &row, OperatorResponseBytes) == nil && operatorTelemetryLatencyValid(row) {
			return OperatorTelemetryRow{RowID: row.RowID, Latency: &row}, true
		}
	}
	return OperatorTelemetryRow{}, false
}

// OperatorTelemetry reads the runtime telemetry projection page from the Core v2 API.
func (c *Client) OperatorTelemetry(ctx context.Context, cursor *string) (OperatorPage[OperatorTelemetryRow], error) {
	if cursor != nil && !OperatorID(*cursor) {
		return OperatorPage[OperatorTelemetryRow]{}, &OperatorPublicError{Code: "invalid_request"}
	}
	var rows []OperatorTelemetryRow
	page, err := operatorRequest(ctx, c, "GET", "/telemetry"+operatorPaging(cursor, 25, "", ""), nil, func(page OperatorPage[json.RawMessage]) bool {
		if !page.ValidHeader(25) {
			return false
		}
		rows = make([]OperatorTelemetryRow, 0, len(page.Rows))
		for _, raw := range page.Rows {
			row, ok := operatorTelemetryRow(raw)
			if !ok {
				return false
			}
			rows = append(rows, row)
		}
		return true
	}, 200)
	if err != nil {
		return OperatorPage[OperatorTelemetryRow]{}, err
	}
	return OperatorPage[OperatorTelemetryRow]{
		SnapshotID: page.SnapshotID, SourceRevision: page.SourceRevision, ExpiresAt: page.ExpiresAt,
		Rows: rows, NextCursor: page.NextCursor, Truncated: page.Truncated,
	}, nil
}
