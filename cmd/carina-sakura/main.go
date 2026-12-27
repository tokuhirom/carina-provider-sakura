// Command carina-sakura runs the carina CLI with a SAKURA Cloud access
// token.
//
// It reads the service principal key the way every SAKURA Cloud tool does
// (SAKURA_* environment variables, then the selected SAKURA profile; see
// https://github.com/sacloud/guide/blob/main/profile/README.md), exchanges
// it for an access token with sacloud-sdk-go, and runs carina with the
// token in SAKURA_BEARER_TOKEN, the provider's default source for
// bearer_token.
//
// When a profile is in use, sacloud-sdk-go caches the token in the profile
// directory, so runs share it until it expires. Every argument goes to carina unchanged. CARINA_BIN selects the carina
// binary. See docs/adr/0007-credentials-through-provider-block.md.
package main

import (
	"context"
	"errors"
	"fmt"
	"io"
	"os"
	"slices"
	"strings"
	"time"

	"github.com/sacloud/sacloud-sdk-go/common/saclient"
)

// TokenVariable is the variable carina-sakura sets for carina.
const TokenVariable = "SAKURA_BEARER_TOKEN"

// errNoCredentials means neither the environment nor a profile holds a key.
var errNoCredentials = errors.New("no SAKURA Cloud service principal key in the environment or the SAKURA profile")

// token is an access token and when it expires (nil when unknown).
type token struct {
	value     string
	expiresAt *time.Time
}

// obtainToken exchanges the configured service principal key for an
// access token, using sacloud-sdk-go's profile and environment handling.
func obtainToken(ctx context.Context, environ []string) (*token, error) {
	environ, err := withDefaultProfile(environ)
	if err != nil {
		return nil, err
	}
	var client saclient.Client
	if err := client.SetEnviron(environ); err != nil {
		return nil, err
	}
	auth, err := client.GetAuth(ctx)
	if err != nil {
		return nil, fmt.Errorf("cannot obtain a SAKURA Cloud access token: %w", err)
	}
	switch header := auth.Authorization; {
	case header == "":
		return nil, errNoCredentials
	case strings.HasPrefix(header, "Bearer "):
		return &token{value: strings.TrimPrefix(header, "Bearer "), expiresAt: auth.ExpiresAt}, nil
	default:
		return nil, errors.New("only an API key (access token and secret) is configured; " +
			"the SAKURA Cloud provider for Carina supports service principal keys only " +
			"(service_principal_id, service_principal_key_kid and private_key or private_key_path)")
	}
}

// withDefaultProfile selects the profile named "default" when neither
// SAKURA_PROFILE nor a "current" file names one. The profile guide says
// "default" is the default name, but sacloud-sdk-go v0.9.1 loads no
// profile at all without a "current" file
// (common/saclient/parameter.go, populateProfileName).
func withDefaultProfile(environ []string) ([]string, error) {
	if lookup(environ, "SAKURA_PROFILE") != "" {
		return environ, nil
	}
	op, err := saclient.NewProfileOp(environ)
	if err != nil {
		// No home directory: the SDK loads no profile either.
		return environ, nil
	}
	if name, err := op.GetCurrentName(); err == nil && name != "" {
		return environ, nil
	}
	names, err := op.List()
	if err != nil {
		return nil, err
	}
	for _, name := range names {
		if name == "default" {
			return append(slices.Clip(environ), "SAKURA_PROFILE=default"), nil
		}
	}
	return environ, nil
}

// launcher runs carina; it returns only if carina could not be started.
type launcher func(binary string, args, environ []string) error

// run is main without the process: it returns the exit code.
func run(ctx context.Context, args, environ []string, stderr io.Writer, launch launcher) int {
	if len(args) == 1 && (args[0] == "--carina-sakura-help") {
		fmt.Fprint(stderr, usage)
		return 0
	}
	binary := lookup(environ, "CARINA_BIN")
	if binary == "" {
		binary = "carina"
	}
	if lookup(environ, TokenVariable) == "" {
		tok, err := obtainToken(ctx, environ)
		switch {
		case errors.Is(err, errNoCredentials):
			fmt.Fprintf(stderr, "carina-sakura: %v; running carina without credentials\n", err)
		case err != nil:
			fmt.Fprintf(stderr, "carina-sakura: %v\n", err)
			return 2
		default:
			environ = append(environ, TokenVariable+"="+tok.value)
			if tok.expiresAt != nil {
				fmt.Fprintf(stderr, "carina-sakura: SAKURA Cloud access token valid until %s\n",
					tok.expiresAt.Local().Format("2006-01-02 15:04:05 MST"))
			}
		}
	}
	if err := launch(binary, args, environ); err != nil {
		fmt.Fprintf(stderr, "carina-sakura: cannot run %s: %v\n", binary, err)
		return 127
	}
	return 0
}

const usage = `usage: carina-sakura <carina arguments...>

Runs carina with a SAKURA Cloud access token in SAKURA_BEARER_TOKEN,
obtained from the service principal key in SAKURA_* environment variables
or the SAKURA profile (SAKURA_PROFILE, the "current" file, or "default").
An existing SAKURA_BEARER_TOKEN is passed through unchanged.
Set CARINA_BIN to choose the carina binary.
`

func lookup(environ []string, name string) string {
	for i := len(environ) - 1; i >= 0; i-- {
		if key, value, ok := strings.Cut(environ[i], "="); ok && key == name {
			return value
		}
	}
	return ""
}

func main() {
	os.Exit(run(context.Background(), os.Args[1:], os.Environ(), os.Stderr, launch))
}
