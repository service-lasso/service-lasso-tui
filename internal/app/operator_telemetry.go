package app

import (
	"errors"
	"fmt"
	"net/http"

	"github.com/service-lasso/service-lasso-tui/internal/api"
)

// operatorTelemetryRows renders the runtime telemetry projection rows for display.
func operatorTelemetryRows(rows []api.OperatorTelemetryRow) []string {
	var lines []string
	for _, row := range rows {
		switch {
		case row.Exporter != nil:
			exporter := row.Exporter
			lines = append(lines,
				"Exporter: "+exporter.Status+" · mode "+exporter.ExportMode+" · continuous "+exporter.ContinuousStatus,
				"  Endpoint configured: "+operatorSecurityYesNo(exporter.EndpointConfigured)+
					" · headers configured: "+operatorSecurityYesNo(exporter.HeadersConfigured)+
					" · in flight: "+operatorSecurityYesNo(exporter.InFlight),
				"  Interval: "+operatorTelemetryInterval(exporter.IntervalMs),
				"  Last attempt: "+operatorTelemetryLastAttempt(exporter),
			)
		case row.Summary != nil:
			summary := row.Summary
			lines = append(lines,
				fmt.Sprintf("API requests: %d retained of %d capacity", summary.RetainedCount, summary.Capacity),
				fmt.Sprintf("  %d dropped · %d observed · %d mutating", summary.DroppedCount, summary.TotalObservedCount, summary.MutatingCount),
				fmt.Sprintf("  Services: %d · signals: %d", summary.ServiceCount, summary.SignalCount),
			)
		case row.Status != nil:
			lines = append(lines, fmt.Sprintf("HTTP %s: %d", row.Status.Bucket, row.Status.Count))
		case row.Latency != nil:
			lines = append(lines, fmt.Sprintf("Latency %s: %d", row.Latency.Bucket, row.Latency.Count))
		}
	}
	return lines
}

func operatorTelemetryInterval(interval *int) string {
	if interval == nil {
		return "not configured"
	}
	return fmt.Sprintf("%dms", *interval)
}

func operatorTelemetryLastAttempt(exporter *api.OperatorTelemetryExporter) string {
	if exporter.LastAttemptAt == nil {
		return "never"
	}
	line := *exporter.LastAttemptAt
	if exporter.LastStatus != nil {
		line += " · " + *exporter.LastStatus
	}
	if exporter.ExporterStatusCode != nil {
		line += fmt.Sprintf(" · HTTP %d", *exporter.ExporterStatusCode)
	}
	return line
}

// operatorTelemetryReadFailure classifies telemetry read errors for display.
func operatorTelemetryReadFailure(err error) (notice string, clearSnapshot bool) {
	var public *api.OperatorPublicError
	var transport *api.OperatorError
	switch {
	case errors.As(err, &public):
		switch public.Code {
		case "authentication_required":
			return "Telemetry sign-in required.", true
		case "permission_denied":
			return "Telemetry access denied.", true
		case "not_found", "unsupported_version", "unsupported_capability", "unsupported_selector":
			return "This Core does not expose the Telemetry projection.", true
		case "binding_stale":
			return "Telemetry snapshot is stale. Press F5/Ctrl+R to refresh.", true
		case "snapshot_expired", "source_replaced":
			return "Telemetry snapshot is stale. Press F5/Ctrl+R to refresh.", false
		case "source_unavailable":
			return "Core Telemetry source unavailable. Press F5/Ctrl+R to retry.", false
		}
	case errors.As(err, &transport):
		switch transport.Status {
		case http.StatusUnauthorized:
			return "Telemetry sign-in required.", true
		case http.StatusForbidden:
			return "Telemetry access denied.", true
		case http.StatusNotFound, http.StatusMethodNotAllowed:
			return "This Core does not expose the Telemetry projection.", true
		}
		if transport.Stage == "transport" {
			return "Core connection unavailable. Press F5/Ctrl+R to retry.", false
		}
	}
	return "Telemetry read failed. Press F5/Ctrl+R to retry.", false
}
