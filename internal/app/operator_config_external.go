package app

import (
	"errors"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"strings"

	tea "github.com/charmbracelet/bubbletea"
	"github.com/service-lasso/service-lasso-tui/internal/api"
)

type configExternalResult struct {
	Form       api.OperatorConfigForm
	Operations []api.OperatorConfigOperation
	Err        error
}

// No shell is involved, and no runtime credentials are inherited by the editor.
// EDITOR supports an executable and plain arguments; quoting uses a tiny literal
// parser without expansion, substitution, redirection or command evaluation.
func configEditorWords(text string) ([]string, error) {
	var words []string
	var word strings.Builder
	quote := rune(0)
	escape, started := false, false
	for _, r := range text {
		if escape {
			word.WriteRune(r)
			escape = false
			started = true
			continue
		}
		if r == '\\' && quote != '\'' {
			escape = true
			started = true
			continue
		}
		if quote != 0 {
			if r == quote {
				quote = 0
			} else {
				word.WriteRune(r)
			}
			started = true
			continue
		}
		if r == '\'' || r == '"' {
			quote = r
			started = true
			continue
		}
		if r == ' ' || r == '\t' || r == '\n' {
			if started {
				words = append(words, word.String())
				word.Reset()
				started = false
			}
			continue
		}
		word.WriteRune(r)
		started = true
	}
	if quote != 0 || escape {
		return nil, errors.New("EDITOR has an incomplete quoted argument")
	}
	if started {
		words = append(words, word.String())
	}
	if len(words) == 0 || words[0] == "" {
		return nil, errors.New("Set EDITOR to an editor executable")
	}
	return words, nil
}
func configEditorEnvironment() []string {
	var environment []string
	for _, key := range []string{"PATH", "HOME", "USERPROFILE", "SYSTEMROOT", "WINDIR", "COMSPEC", "PATHEXT", "TEMP", "TMP", "TMPDIR", "TERM", "COLORTERM", "LANG", "LC_ALL", "LC_CTYPE", "USER", "LOGNAME"} {
		if value, ok := os.LookupEnv(key); ok {
			environment = append(environment, key+"="+value)
		}
	}
	return environment
}
func configExternalCommand(form api.OperatorConfigForm, editor string) (tea.Cmd, error) {
	words, err := configEditorWords(editor)
	if err != nil {
		return nil, err
	}
	document, err := configProjectionYAML(form)
	if err != nil {
		return nil, err
	}
	directory, err := os.MkdirTemp("", "service-lasso-config-")
	if err != nil {
		return nil, errors.New("Cannot create private editor workspace")
	}
	path := filepath.Join(directory, "editable.yaml")
	if os.WriteFile(path, document, 0600) != nil {
		os.RemoveAll(directory)
		return nil, errors.New("Cannot create private editor projection")
	}
	command := exec.Command(words[0], append(words[1:], path)...)
	command.Env = configEditorEnvironment()
	return tea.ExecProcess(command, func(editorErr error) tea.Msg {
		defer os.RemoveAll(directory)
		result := configExternalResult{Form: form}
		if editorErr != nil {
			result.Err = errors.New("Editor did not save successfully; no changes applied")
			return result
		}
		info, err := os.Lstat(path)
		if err != nil || !info.Mode().IsRegular() || info.Size() > api.OperatorRequestBytes {
			result.Err = errConfigProjection
			return result
		}
		file, err := os.Open(path)
		if err != nil {
			result.Err = errConfigProjection
			return result
		}
		defer file.Close()
		document, err := io.ReadAll(io.LimitReader(file, api.OperatorRequestBytes+1))
		if err != nil {
			result.Err = errConfigProjection
			return result
		}
		result.Operations, result.Err = configProjectionOperations(form, document)
		return result
	}), nil
}
