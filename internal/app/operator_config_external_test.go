package app

import (
	"reflect"
	"strings"
	"testing"
)

func TestConfigEditorLiteralArgumentsAndCredentialEnvironment(t *testing.T) {
	got, err := configEditorWords(`"/path with spaces/editor" --wait 'literal $TOKEN'`)
	if err != nil || !reflect.DeepEqual(got, []string{"/path with spaces/editor", "--wait", "literal $TOKEN"}) {
		t.Fatalf("%v %v", got, err)
	}
	for _, text := range []string{"", `"unfinished`, `editor \`} {
		if _, err := configEditorWords(text); err == nil {
			t.Fatalf("accepted %q", text)
		}
	}
	t.Setenv("SERVICE_LASSO_API_TOKEN", "private")
	t.Setenv("AWS_SECRET_ACCESS_KEY", "private")
	t.Setenv("PATH", "/bin")
	environment := configEditorEnvironment()
	for _, entry := range environment {
		if strings.Contains(entry, "private") || strings.Contains(entry, "TOKEN=") {
			t.Fatal("credential inherited")
		}
	}
}
