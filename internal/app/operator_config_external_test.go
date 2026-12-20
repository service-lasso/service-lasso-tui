package app

import (
	"encoding/json"
	"os"
	"path/filepath"
	"reflect"
	"runtime"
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
	root, err := os.OpenRoot(directory)
	if err != nil {
		t.Fatal(err)
	}
	defer root.Close()
	file := filepath.Join(directory, "editable.yaml")
	replacement := filepath.Join(directory, "replacement.yaml")
	if os.WriteFile(replacement, []byte("enabled: true\n"), 0600) != nil || os.Rename(replacement, file) != nil {
		t.Fatal("fixture")
	}
	if _, err := configReadEditorDocument(root); err != nil {
		t.Fatal("valid atomic save refused")
	}
	os.Remove(file)
	outside := filepath.Join(t.TempDir(), "outside.yaml")
	os.WriteFile(outside, []byte("private"), 0600)
	if os.Symlink(outside, file) == nil {
		if _, err := configReadEditorDocument(root); err == nil {
			t.Fatal("foreign symlink read")
		}
	}
}

func TestConfigEditorActualProcessRoundTripCleanupAndRefusal(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("POSIX process fixture; argument and projection contracts are platform independent")
	}
	t.Setenv("SERVICE_LASSO_API_TOKEN", "never-inherit")
	for _, test := range []struct {
		name, document string
		invalid        bool
	}{
		{"valid", "enabled: true\nautostart: false\n", false},
		{"invalid", "enabled: [\n", true},
	} {
		t.Run(test.name, func(t *testing.T) {
			directory := t.TempDir()
			marker := filepath.Join(directory, "path.txt")
			editor := filepath.Join(directory, "editor")
			script := "#!/bin/sh\nset -eu\ntest -z \"${SERVICE_LASSO_API_TOKEN+x}\"\nprintf '%s' \"$1\" > '" + marker + "'\ncat > \"$1\" <<'YAML'\n" + test.document + "YAML\n"
			if err := os.WriteFile(editor, []byte(script), 0700); err != nil {
				t.Fatal(err)
			}
			process := &configExternalProcess{form: projectionForm(), words: []string{editor}}
			if err := process.Run(); err != nil {
				t.Fatal(err)
			}
			if (process.result.Err != nil) != test.invalid {
				t.Fatalf("unexpected result: %v", process.result.Err)
			}
			if !test.invalid && (len(process.result.Operations) != 1 || process.result.Operations[0].Selector != "enabled") {
				t.Fatalf("operations: %#v", process.result.Operations)
			}
			projection, err := os.ReadFile(marker)
			if err != nil {
				t.Fatal("editor never ran")
			}
			if _, err = os.Stat(string(projection)); !os.IsNotExist(err) {
				t.Fatal("private projection survived process completion")
			}
			if _, err = os.Stat(filepath.Dir(string(projection))); !os.IsNotExist(err) {
				t.Fatal("private workspace survived process completion")
			}
		})
	}
}

func TestConfigEditorReaderKeepsOriginalOwnedRoot(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("directory rename with open handles is platform dependent")
	}
	parent := t.TempDir()
	directory := filepath.Join(parent, "owned")
	os.Mkdir(directory, 0700)
	os.WriteFile(filepath.Join(directory, "editable.yaml"), []byte("enabled: true\n"), 0600)
	root, err := os.OpenRoot(directory)
	if err != nil {
		t.Fatal(err)
	}
	defer root.Close()
	moved := filepath.Join(parent, "moved")
	if os.Rename(directory, moved) != nil {
		t.Fatal("rename fixture")
	}
	outside := t.TempDir()
	os.WriteFile(filepath.Join(outside, "editable.yaml"), []byte("foreign data"), 0600)
	if os.Symlink(outside, directory) != nil {
		t.Fatal("symlink fixture")
	}
	document, err := configReadEditorDocument(root)
	if err != nil || string(document) != "enabled: true\n" {
		t.Fatalf("reader lost owned root: %s %v", document, err)
	}
}

func TestConfigExternalMessageNeverSerializesPrivateFormOrDraft(t *testing.T) {
	message := configExternalResult{Form: projectionForm()}
	raw, err := json.Marshal(message)
	if err != nil || string(raw) != "{}" {
		t.Fatalf("private editor message serialized: %s %v", raw, err)
	}
}

func TestConfigEditorConfiguredRelativeExecutableRunsInPrivateDirectory(t *testing.T) {
	if runtime.GOOS == "windows" {
		t.Skip("POSIX executable fixture")
	}
	directory := t.TempDir()
	t.Chdir(directory)
	script := "#!/bin/sh\nset -eu\ntest \"$1\" = '--literal'\ncat > \"$2\" <<'YAML'\nenabled: true\nautostart: false\nYAML\n"
	if err := os.WriteFile("editor", []byte(script), 0700); err != nil {
		t.Fatal(err)
	}
	process, err := newConfigExternalProcess(projectionForm(), "./editor --literal")
	if err != nil {
		t.Fatal(err)
	}
	if err = process.Run(); err != nil || process.result.Err != nil {
		t.Fatalf("relative executable failed after private working directory: %v / %v", err, process.result.Err)
	}
	if !filepath.IsAbs(process.words[0]) || len(process.result.Operations) != 1 || process.result.Operations[0].Selector != "enabled" {
		t.Fatal("relative editor or literal argument lost")
	}
}
