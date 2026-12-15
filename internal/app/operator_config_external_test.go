package app

import (
	"os"
	"path/filepath"
	"reflect"
	"strings"
	"testing"
)

func TestConfigEditorLiteralArgumentsAndCredentialEnvironment(t *testing.T) {
	got, err := configEditorWords(`"/path with spaces/editor" --wait 'literal $TOKEN'`)
	if err != nil || !reflect.DeepEqual(got, []string{"/path with spaces/editor", "--wait", "literal $TOKEN"}) {
		t.Fatalf("%v %v", got, err)
	}
	for _, text := range []string{"", `"unfinished`} {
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

func TestConfigEditorWindowsAndPosixArguments(t *testing.T) {
	for _, test := range []struct {
		input string
		want  []string
	}{
		{`"C:\Program Files\Editor\edit.exe" --wait`, []string{`C:\Program Files\Editor\edit.exe`, `--wait`}},
		{`'/opt/editor path/bin/edit' --flag="a b"`, []string{`/opt/editor path/bin/edit`, `--flag=a b`}},
		{`/path\ with\ spaces/editor`, []string{`/path with spaces/editor`}},
	} {
		got, err := configEditorWords(test.input)
		if err != nil || !reflect.DeepEqual(got, test.want) {
			t.Fatalf("%q: %v %v", test.input, got, err)
		}
	}
}
func TestConfigEditorOwnedFileAndRename(t *testing.T) {
	directory := t.TempDir()
	file := filepath.Join(directory, "editable.yaml")
	replacement := filepath.Join(directory, "replacement.yaml")
	if os.WriteFile(replacement, []byte("enabled: true\n"), 0600) != nil || os.Rename(replacement, file) != nil {
		t.Fatal("fixture")
	}
	if _, err := configReadEditorDocument(directory); err != nil {
		t.Fatal("valid atomic save refused")
	}
	os.Remove(file)
	outside := filepath.Join(t.TempDir(), "outside.yaml")
	os.WriteFile(outside, []byte("private"), 0600)
	if os.Symlink(outside, file) == nil {
		if _, err := configReadEditorDocument(directory); err == nil {
			t.Fatal("foreign symlink read")
		}
	}
}
