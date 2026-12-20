package main

import (
	"crypto/sha256"
	"errors"
	"fmt"
	"io"
	"os"
	"os/exec"
	"path/filepath"
	"runtime"
)

// Set only by the paired release build. A plain Go build never trusts a sibling.
var rustDigest string

func selectRust(args []string, preference, profile, connections string) (bool, []string) {
	if len(args) > 0 {
		switch args[0] {
		case "--rust":
			return true, args[1:]
		case "--go":
			return false, args[1:]
		}
	}
	return len(args) == 0 && preference == "rust" && profile == "" && connections == "", args
}

func verifyRust(binary, digest string) error {
	info, err := os.Lstat(binary)
	if err != nil || !info.Mode().IsRegular() || len(digest) != 64 {
		return errors.New("missing Rust operator")
	}
	file, err := os.Open(binary)
	if err != nil {
		return err
	}
	defer file.Close()
	h := sha256.New()
	if _, err := io.Copy(h, file); err != nil {
		return err
	}
	if fmt.Sprintf("%x", h.Sum(nil)) != digest {
		return errors.New("Rust operator checksum mismatch")
	}
	return nil
}

func runRust(args []string) int {
	launcher, err := os.Executable()
	if err != nil {
		fmt.Fprintln(os.Stderr, "Cannot locate the TUI installation.")
		return 1
	}
	name := "service-lasso-tui-rs"
	if runtime.GOOS == "windows" {
		name += ".exe"
	}
	binary := filepath.Join(filepath.Dir(launcher), name)
	if verifyRust(binary, rustDigest) != nil {
		fmt.Fprintln(os.Stderr, "Rust operator unavailable or invalid. Reinstall the complete @tui archive or use --go.")
		return 1
	}
	cmd := exec.Command(binary, args...)
	cmd.Stdin, cmd.Stdout, cmd.Stderr = os.Stdin, os.Stdout, os.Stderr
	if err := cmd.Run(); err != nil {
		var exit *exec.ExitError
		if errors.As(err, &exit) && exit.ExitCode() >= 0 {
			return exit.ExitCode()
		}
		fmt.Fprintln(os.Stderr, "Rust operator failed to run.")
		return 1
	}
	return 0
}
