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

type configExternalOptions struct {
	Ticket     *operatorTicket
	Operations []api.OperatorConfigOperation
}
type configExternalResult struct {
	Owner      *operatorTicket               `json:"-"`
	Form       api.OperatorConfigForm        `json:"-"`
	Operations []api.OperatorConfigOperation `json:"-"`
	Err        error                         `json:"-"`
}

// No shell is involved, and no runtime credentials are inherited by the editor.
// EDITOR supports an executable and plain arguments; quoting uses a tiny literal
// parser without expansion, substitution, redirection or command evaluation.
func configEditorWords(text string) ([]string, error) {
	var words []string
	var word strings.Builder
	quote := rune(0)
	started := false
	runes := []rune(text)
	for i := 0; i < len(runes); i++ {
		r := runes[i]
		if r == '\\' && i+1 < len(runes) && (runes[i+1] == quote && quote != '\'' || quote == 0 && (runes[i+1] == ' ' || runes[i+1] == '\t' || runes[i+1] == '"' || runes[i+1] == '\'')) {
			i++
			word.WriteRune(runes[i])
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
	if quote != 0 {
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

// The private projection exists only while the suspended terminal actually runs
// the editor, not while an Exec message is merely queued.
type configExternalProcess struct {
	form           api.OperatorConfigForm
	options        configExternalOptions
	words          []string
	stdin          io.Reader
	stdout, stderr io.Writer
	result         configExternalResult
}

func (p *configExternalProcess) SetStdin(reader io.Reader)  { p.stdin = reader }
func (p *configExternalProcess) SetStdout(writer io.Writer) { p.stdout = writer }
func (p *configExternalProcess) SetStderr(writer io.Writer) { p.stderr = writer }
func (p *configExternalProcess) Run() error {
	p.result = configExternalResult{Form: p.form, Owner: p.options.Ticket}
	projectionForm := p.form
	projectionForm.Fields = append([]api.OperatorField(nil), p.form.Fields...)
	for i, field := range projectionForm.Fields {
		for _, operation := range p.options.Operations {
			if operation.Selector == field.Selector {
				if operation.Op == "set" {
					projectionForm.Fields[i].Value = operation.Value
				} else if operation.Op == "unset" {
					projectionForm.Fields[i].Value = []byte("null")
				}
			}
		}
	}
	document, err := configProjectionYAML(projectionForm)
	if err != nil {
		p.result.Err = err
		return nil
	}
	directory, err := os.MkdirTemp("", "service-lasso-config-")
	if err != nil {
		p.result.Err = errors.New("Cannot create private editor workspace")
		return nil
	}
	defer os.RemoveAll(directory)
	root, err := os.OpenRoot(directory)
	if err != nil {
		p.result.Err = errors.New("Cannot open private editor workspace")
		return nil
	}
	defer root.Close()
	defer root.Remove("editable.yaml")
	path := filepath.Join(directory, "editable.yaml")
	if os.WriteFile(path, document, 0600) != nil {
		p.result.Err = errors.New("Cannot create private editor projection")
		return nil
	}
	command := exec.Command(p.words[0], append(append([]string(nil), p.words[1:]...), path)...)
	command.Env = configEditorEnvironment()
	command.Dir = directory
	command.Stdin = p.stdin
	command.Stdout = p.stdout
	command.Stderr = p.stderr
	if command.Run() != nil {
		p.result.Err = errors.New("Editor did not save successfully; no changes applied")
		return nil
	}
	document, err = configReadEditorDocument(root)
	if err != nil {
		p.result.Err = err
		return nil
	}
	p.result.Operations, p.result.Err = configProjectionOperations(p.form, document)
	return nil
}
func configReadEditorDocument(root *os.Root) ([]byte, error) {
	before, err := root.Lstat("editable.yaml")
	if err != nil || !before.Mode().IsRegular() {
		return nil, errConfigProjection
	}
	file, err := root.Open("editable.yaml")
	if err != nil {
		return nil, errConfigProjection
	}
	defer file.Close()
	info, err := file.Stat()
	if err != nil || !info.Mode().IsRegular() || !os.SameFile(before, info) || info.Size() > api.OperatorRequestBytes {
		return nil, errConfigProjection
	}
	document, err := io.ReadAll(io.LimitReader(file, api.OperatorRequestBytes+1))
	if err != nil || len(document) > api.OperatorRequestBytes {
		return nil, errConfigProjection
	}
	return document, nil
}
func newConfigExternalProcess(form api.OperatorConfigForm, editor string, options ...configExternalOptions) (*configExternalProcess, error) {
	words, err := configEditorWords(editor)
	if err != nil {
		return nil, err
	}
	resolved, err := exec.LookPath(words[0])
	if err != nil {
		return nil, errors.New("EDITOR executable is unavailable")
	}
	resolved, err = filepath.Abs(resolved)
	if err != nil {
		return nil, errors.New("EDITOR executable is unavailable")
	}
	words[0] = resolved
	process := &configExternalProcess{form: form, words: words}
	if len(options) > 0 {
		process.options = options[0]
	}
	return process, nil
}
func configExternalCommand(form api.OperatorConfigForm, editor string, options ...configExternalOptions) (tea.Cmd, error) {
	process, err := newConfigExternalProcess(form, editor, options...)
	if err != nil {
		return nil, err
	}
	return tea.Exec(process, func(err error) tea.Msg {
		if err != nil {
			return configExternalResult{Form: form, Owner: process.options.Ticket, Err: errors.New("Editor execution interrupted; no changes applied")}
		}
		return process.result
	}), nil
}
