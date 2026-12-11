package api

import (
	"encoding/json"
	"strings"
	"testing"
)

func configHistoryHash(seed string) string { return strings.Repeat(seed, 64) }

func configHistoryBackupsFixture() OperatorConfigBackups {
	reason := "save-initial-to-second"
	next := "cursor"
	return OperatorConfigBackups{
		ServiceID: "demo-api",
		Revisions: []OperatorConfigRevision{{
			RevisionID: "20261211-abcdef123456", CreatedAt: "2026-12-11T00:00:00.000Z",
			Actor: "test-actor", Reason: &reason, PreviousHash: configHistoryHash("a"),
			CurrentHash: configHistoryHash("b"), ValidationStatus: "valid",
		}},
		Page:        OperatorConfigBackupsPage{NextCursor: &next},
		CurrentHash: configHistoryHash("c"),
	}
}

func configHistoryDiffFixture() OperatorConfigDiff {
	return OperatorConfigDiff{
		ServiceID: "demo-api", RevisionID: "20261211-abcdef123456",
		BackupHash: configHistoryHash("a"), CurrentHash: configHistoryHash("c"),
		Lines: []OperatorConfigDiffLine{
			{Kind: "context", Text: "alpha"},
			{Kind: "removed", Text: "beta\told"},
			{Kind: "added", Text: "gamma"},
		},
		Truncated: false,
	}
}

func configHistoryDriftFixture() OperatorConfigDrift {
	desired, current := configHistoryHash("a"), configHistoryHash("b")
	desiredSize, currentSize := 10, 11
	desiredPreview, currentPreview := "line one\nline two", "line one\nline three"
	return OperatorConfigDrift{
		ServiceID: "demo-api", CheckedAt: "2026-12-11T00:00:00.000Z", Configured: true,
		Summary: OperatorConfigDriftSummary{Total: 2, Drifted: 1, Unchanged: 1, Changed: 1},
		Files: []OperatorConfigDriftFile{
			{Path: "app/config.json", Status: "changed", DesiredHash: &desired, CurrentHash: &current,
				DesiredSize: &desiredSize, CurrentSize: &currentSize,
				DesiredPreview: &desiredPreview, CurrentPreview: &currentPreview},
			{Path: "app/static.txt", Status: "unchanged"},
		},
	}
}

func configHistoryRestoreFixture() OperatorConfigRestorePreview {
	id := "confirmation"
	phrase := "confirm service-configure " + strings.Repeat("0", 32)
	return OperatorConfigRestorePreview{
		PlanID: "mcp-plan-" + strings.Repeat("1", 32), ExpectedRevision: "definition-revision",
		RevisionID: "20261211-abcdef123456", BackupHash: configHistoryHash("a"), CurrentHash: configHistoryHash("c"),
		DiffSummary:  OperatorConfigRestoreSummary{Added: 2, Removed: 1},
		Confirmation: OperatorConfigRestoreConfirmation{Required: true, ID: &id, PhraseKey: &phrase},
		ExpiresAt:    "2026-12-11T00:05:00.000Z",
	}
}

func TestOperatorConfigHistoryDecodesClosedProjections(t *testing.T) {
	backupsRaw, err := json.Marshal(configHistoryBackupsFixture())
	if err != nil {
		t.Fatal(err)
	}
	var backups OperatorConfigBackups
	if err := decodeOperator(backupsRaw, &backups, OperatorResponseBytes); err != nil {
		t.Fatalf("valid backups rejected: %v", err)
	}
	if !operatorConfigBackupsValid(backups, "demo-api", 25) {
		t.Fatal("valid backups failed semantic validation")
	}

	diffRaw, _ := json.Marshal(configHistoryDiffFixture())
	var diff OperatorConfigDiff
	if err := decodeOperator(diffRaw, &diff, OperatorResponseBytes); err != nil {
		t.Fatalf("valid diff rejected: %v", err)
	}
	if !operatorConfigDiffValid(diff, "demo-api", "20261211-abcdef123456") {
		t.Fatal("valid diff failed semantic validation")
	}

	driftRaw, _ := json.Marshal(configHistoryDriftFixture())
	var drift OperatorConfigDrift
	if err := decodeOperator(driftRaw, &drift, OperatorResponseBytes); err != nil {
		t.Fatalf("valid drift rejected: %v", err)
	}
	if !operatorConfigDriftValid(drift, "demo-api") {
		t.Fatal("valid drift failed semantic validation")
	}

	planRaw, _ := json.Marshal(configHistoryRestoreFixture())
	var plan OperatorConfigRestorePreview
	if err := decodeOperator(planRaw, &plan, OperatorResponseBytes); err != nil {
		t.Fatalf("valid restore preview rejected: %v", err)
	}
	if !operatorConfigRestorePreviewValid(plan, "demo-api", "20261211-abcdef123456") {
		t.Fatal("valid restore preview failed semantic validation")
	}
	if !OperatorConfigRestoreConfirmationValid(plan, *plan.Confirmation.PhraseKey) {
		t.Fatal("valid confirmation phrase rejected")
	}
}

func TestOperatorConfigHistoryRejectsExtraAndMalformedFields(t *testing.T) {
	backupsRaw, _ := json.Marshal(configHistoryBackupsFixture())
	for name, raw := range map[string]string{
		"extra top-level": strings.TrimSuffix(string(backupsRaw), "}") + `,"content":"private"}`,
		"extra revision":  strings.Replace(string(backupsRaw), `"validationStatus":"valid"`, `"validationStatus":"valid","content":"private"`, 1),
		"extra page":      strings.Replace(string(backupsRaw), `"nextCursor":"cursor"`, `"nextCursor":"cursor","offset":1`, 1),
	} {
		t.Run("backups "+name, func(t *testing.T) {
			var decoded OperatorConfigBackups
			if err := decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes); err == nil {
				t.Fatal("extra backup field was accepted")
			}
		})
	}
	badRevision := configHistoryBackupsFixture()
	badRevision.Revisions[0].RevisionID = "../../etc/passwd"
	if operatorConfigBackupsValid(badRevision, "demo-api", 25) {
		t.Fatal("traversal revision id was accepted")
	}
	badHash := configHistoryBackupsFixture()
	badHash.CurrentHash = "XYZ"
	if operatorConfigBackupsValid(badHash, "demo-api", 25) {
		t.Fatal("malformed current hash was accepted")
	}

	diffRaw, _ := json.Marshal(configHistoryDiffFixture())
	if strings.Contains(string(diffRaw), "private") {
		t.Fatal("fixture unexpectedly contains private text")
	}
	for name, raw := range map[string]string{
		"extra line": strings.Replace(string(diffRaw), `"text":"alpha"`, `"text":"alpha","path":"/private"`, 1),
		"extra diff": strings.TrimSuffix(string(diffRaw), "}") + `,"content":"private"}`,
	} {
		t.Run("diff "+name, func(t *testing.T) {
			var decoded OperatorConfigDiff
			if err := decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes); err == nil {
				t.Fatal("extra diff field was accepted")
			}
		})
	}
	badKind := configHistoryDiffFixture()
	badKind.Lines[0].Kind = "modified"
	if operatorConfigDiffValid(badKind, "demo-api", badKind.RevisionID) {
		t.Fatal("unknown diff line kind was accepted")
	}
	longText := configHistoryDiffFixture()
	longText.Lines[0].Text = strings.Repeat("x", 4097)
	if operatorConfigDiffValid(longText, "demo-api", longText.RevisionID) {
		t.Fatal("oversized diff line was accepted")
	}
	tooMany := configHistoryDiffFixture()
	tooMany.Lines = nil
	for i := 0; i < 401; i++ {
		tooMany.Lines = append(tooMany.Lines, OperatorConfigDiffLine{Kind: "context", Text: "x"})
	}
	if operatorConfigDiffValid(tooMany, "demo-api", tooMany.RevisionID) {
		t.Fatal("diff line count bound was not enforced")
	}

	driftRaw, _ := json.Marshal(configHistoryDriftFixture())
	for name, raw := range map[string]string{
		"extra file": strings.Replace(string(driftRaw), `"status":"unchanged"`, `"status":"unchanged","absolutePath":"/private"`, 1),
		"extra root": strings.TrimSuffix(string(driftRaw), "}") + `,"content":"private"}`,
	} {
		t.Run("drift "+name, func(t *testing.T) {
			var decoded OperatorConfigDrift
			if err := decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes); err == nil {
				t.Fatal("extra drift field was accepted")
			}
		})
	}
	badSummary := configHistoryDriftFixture()
	badSummary.Summary.Total = 3
	if operatorConfigDriftValid(badSummary, "demo-api") {
		t.Fatal("inconsistent drift summary was accepted")
	}
	badStatus := configHistoryDriftFixture()
	badStatus.Files[1].Status = "weird"
	if operatorConfigDriftValid(badStatus, "demo-api") {
		t.Fatal("unknown drift status was accepted")
	}

	planRaw, _ := json.Marshal(configHistoryRestoreFixture())
	for name, raw := range map[string]string{
		"extra plan":         strings.TrimSuffix(string(planRaw), "}") + `,"serviceId":"demo-api"}`,
		"extra confirmation": strings.Replace(string(planRaw), `"phraseKey":`, `"expiresAt":"2026-12-11T00:05:00.000Z","phraseKey":`, 1),
	} {
		t.Run("preview "+name, func(t *testing.T) {
			var decoded OperatorConfigRestorePreview
			if err := decodeOperator(json.RawMessage(raw), &decoded, OperatorResponseBytes); err == nil {
				t.Fatal("extra restore preview field was accepted")
			}
		})
	}
	badPhrase := configHistoryRestoreFixture()
	wrong := "confirm service-install " + strings.Repeat("0", 32)
	badPhrase.Confirmation.PhraseKey = &wrong
	if operatorConfigRestorePreviewValid(badPhrase, "demo-api", badPhrase.RevisionID) {
		t.Fatal("wrong action phrase was accepted")
	}
	valid := configHistoryRestoreFixture()
	if OperatorConfigRestoreConfirmationValid(valid, *valid.Confirmation.PhraseKey+"-wrong") {
		t.Fatal("wrong confirmation response was accepted")
	}
	if OperatorConfigRestoreConfirmationValid(valid, "") {
		t.Fatal("empty confirmation response was accepted")
	}
}
