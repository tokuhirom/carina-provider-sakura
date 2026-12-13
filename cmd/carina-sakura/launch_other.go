//go:build !unix

package main

import (
	"errors"
	"os"
	"os/exec"
)

// launch runs carina as a child process and exits with its status.
func launch(binary string, args, environ []string) error {
	cmd := exec.Command(binary, args...)
	cmd.Env = environ
	cmd.Stdin, cmd.Stdout, cmd.Stderr = os.Stdin, os.Stdout, os.Stderr
	err := cmd.Run()
	var exit *exec.ExitError
	if errors.As(err, &exit) {
		os.Exit(exit.ExitCode())
	}
	if err != nil {
		return err
	}
	os.Exit(0)
	return nil
}
