//go:build unix

package main

import (
	"os/exec"
	"syscall"
)

// launch replaces this process with carina, so signals and the exit code
// are carina's own.
func launch(binary string, args, environ []string) error {
	path, err := exec.LookPath(binary)
	if err != nil {
		return err
	}
	return syscall.Exec(path, append([]string{binary}, args...), environ)
}
