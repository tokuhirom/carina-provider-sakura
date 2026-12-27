package main

import (
	"bytes"
	"context"
	"crypto/rand"
	"crypto/rsa"
	"crypto/x509"
	"encoding/pem"
	"fmt"
	"net"
	"net/http"
	"os"
	"os/exec"
	"path/filepath"
	"strings"
	"testing"
	"time"
)

// sakumockIAM starts `sakumock iam` and returns its token endpoint. The
// binary comes from SAKUMOCK_BIN or PATH; without it the test is skipped,
// unless SAKUMOCK_REQUIRED=1.
func sakumockIAM(t *testing.T) string {
	t.Helper()
	binary := os.Getenv("SAKUMOCK_BIN")
	if binary == "" {
		var err error
		if binary, err = exec.LookPath("sakumock"); err != nil {
			if os.Getenv("SAKUMOCK_REQUIRED") == "1" {
				t.Fatal("SAKUMOCK_REQUIRED=1 but no sakumock binary was found")
			}
			t.Skip("set SAKUMOCK_BIN or put sakumock on PATH")
		}
	}
	listener, err := net.Listen("tcp", "127.0.0.1:0")
	if err != nil {
		t.Fatal(err)
	}
	addr := listener.Addr().String()
	listener.Close()
	cmd := exec.Command(binary, "iam", "--addr", addr)
	if err := cmd.Start(); err != nil {
		t.Fatal(err)
	}
	t.Cleanup(func() { _ = cmd.Process.Kill(); _ = cmd.Wait() })
	deadline := time.Now().Add(20 * time.Second)
	for {
		if resp, err := http.Get("http://" + addr + "/_sakumock/health"); err == nil {
			resp.Body.Close()
			break
		}
		if time.Now().After(deadline) {
			t.Fatalf("sakumock did not start on %s", addr)
		}
		time.Sleep(50 * time.Millisecond)
	}
	return "http://" + addr + "/service-principals/oauth2/token"
}

// testKey returns a throwaway RSA key as PKCS#8 PEM.
func testKey(t *testing.T) string {
	t.Helper()
	key, err := rsa.GenerateKey(rand.Reader, 2048)
	if err != nil {
		t.Fatal(err)
	}
	der, err := x509.MarshalPKCS8PrivateKey(key)
	if err != nil {
		t.Fatal(err)
	}
	return string(pem.EncodeToMemory(&pem.Block{Type: "PRIVATE KEY", Bytes: der}))
}

// baseEnv isolates a test from the developer's own profile and variables.
func baseEnv(t *testing.T) []string {
	return []string{
		"HOME=" + t.TempDir(),
		"SAKURA_PROFILE_DIR=" + t.TempDir(),
		"PATH=" + os.Getenv("PATH"),
	}
}

// captured records what run would have launched.
type captured struct {
	binary  string
	args    []string
	environ []string
}

func (c *captured) launch(binary string, args, environ []string) error {
	c.binary, c.args, c.environ = binary, args, environ
	return nil
}

func TestExchangesKeyFromEnvironment(t *testing.T) {
	endpoint := sakumockIAM(t)
	env := append(baseEnv(t),
		"SAKURA_TOKEN_ENDPOINT="+endpoint,
		"SAKURA_SERVICE_PRINCIPAL_ID=100000000001",
		"SAKURA_SERVICE_PRINCIPAL_KEY_KID=kid-1",
		"SAKURA_PRIVATE_KEY="+testKey(t),
		"CARINA_BIN=/opt/carina",
	)
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), []string{"plan", "-o", "x"}, env, &stderr, got.launch); code != 0 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if got.binary != "/opt/carina" || strings.Join(got.args, " ") != "plan -o x" {
		t.Fatalf("launched %q %q", got.binary, got.args)
	}
	token := lookup(got.environ, TokenVariable)
	if !strings.HasPrefix(token, "mock-access-token-") {
		t.Fatalf("token %q; stderr %s", token, stderr.String())
	}
	if !strings.Contains(stderr.String(), "valid until") {
		t.Fatalf("no expiry notice: %s", stderr.String())
	}
}

func TestExchangesKeyFromProfileWithKeyPath(t *testing.T) {
	endpoint := sakumockIAM(t)
	env := baseEnv(t)
	dir := lookup(env, "SAKURA_PROFILE_DIR")
	keyPath := filepath.Join(dir, "sp.pem")
	if err := os.WriteFile(keyPath, []byte(testKey(t)), 0o600); err != nil {
		t.Fatal(err)
	}
	profile := fmt.Sprintf("version: 1\ncredentials:\n  service_principal_id: \"100000000001\"\n"+
		"  service_principal_key_kid: kid-1\n  private_key_path: %s\n", keyPath)
	if err := os.MkdirAll(filepath.Join(dir, "staging"), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "staging", "config.yaml"), []byte(profile), 0o600); err != nil {
		t.Fatal(err)
	}
	env = append(env, "SAKURA_PROFILE=staging", "SAKURA_TOKEN_ENDPOINT="+endpoint)
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), []string{"apply"}, env, &stderr, got.launch); code != 0 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if token := lookup(got.environ, TokenVariable); !strings.HasPrefix(token, "mock-access-token-") {
		t.Fatalf("token %q; stderr %s", token, stderr.String())
	}
}

func TestAPIKeyOnlyIsRejected(t *testing.T) {
	env := append(baseEnv(t), "SAKURA_ACCESS_TOKEN=a", "SAKURA_ACCESS_TOKEN_SECRET=b")
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), []string{"plan"}, env, &stderr, got.launch); code != 2 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if !strings.Contains(stderr.String(), "service principal keys only") || got.binary != "" {
		t.Fatalf("stderr %s, launched %q", stderr.String(), got.binary)
	}
}

func TestNothingConfiguredStillRunsCarina(t *testing.T) {
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), []string{"validate"}, baseEnv(t), &stderr, got.launch); code != 0 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if got.binary != "carina" || lookup(got.environ, TokenVariable) != "" {
		t.Fatalf("launched %q with %v", got.binary, got.environ)
	}
	if !strings.Contains(stderr.String(), "without credentials") {
		t.Fatalf("stderr %s", stderr.String())
	}
}

func TestExistingTokenIsPassedThrough(t *testing.T) {
	env := append(baseEnv(t), TokenVariable+"=given", "SAKURA_SERVICE_PRINCIPAL_ID=1")
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), nil, env, &stderr, got.launch); code != 0 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if lookup(got.environ, TokenVariable) != "given" {
		t.Fatalf("environ %v", got.environ)
	}
}

func TestIncompleteKeyIsAnError(t *testing.T) {
	env := append(baseEnv(t), "SAKURA_SERVICE_PRINCIPAL_ID=1")
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), nil, env, &stderr, got.launch); code != 2 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
}

func TestDefaultProfileIsUsedWithoutCurrentFile(t *testing.T) {
	endpoint := sakumockIAM(t)
	env := baseEnv(t)
	dir := lookup(env, "SAKURA_PROFILE_DIR")
	profile := fmt.Sprintf("version: 1\ncredentials:\n  service_principal_id: \"1\"\n"+
		"  service_principal_key_kid: kid-1\n  private_key: |\n    %s\n",
		strings.ReplaceAll(strings.TrimSpace(testKey(t)), "\n", "\n    "))
	if err := os.MkdirAll(filepath.Join(dir, "default"), 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(dir, "default", "config.yaml"), []byte(profile), 0o600); err != nil {
		t.Fatal(err)
	}
	env = append(env, "SAKURA_TOKEN_ENDPOINT="+endpoint)
	var got captured
	var stderr bytes.Buffer
	if code := run(context.Background(), []string{"plan"}, env, &stderr, got.launch); code != 0 {
		t.Fatalf("exit %d: %s", code, stderr.String())
	}
	if token := lookup(got.environ, TokenVariable); !strings.HasPrefix(token, "mock-access-token-") {
		t.Fatalf("token %q; stderr %s", token, stderr.String())
	}
	// SAKURA_PROFILE is only for the SDK, not passed on to carina.
	if lookup(got.environ, "SAKURA_PROFILE") != "" {
		t.Fatalf("leaked SAKURA_PROFILE: %v", got.environ)
	}
}

// TestTokenAcrossRuns pins what the documentation says about saved plans:
// separate carina-sakura processes get the same token when a profile is in
// use, because sacloud-sdk-go caches it in the profile directory, and a new
// token each time when the key comes from the environment alone.
func TestTokenAcrossRuns(t *testing.T) {
	endpoint := sakumockIAM(t)
	dir := t.TempDir()
	wrapper := filepath.Join(dir, "carina-sakura")
	if out, err := exec.Command("go", "build", "-o", wrapper, ".").CombinedOutput(); err != nil {
		t.Fatalf("build: %v\n%s", err, out)
	}
	carina := filepath.Join(dir, "carina")
	script := "#!/bin/sh\nprintf %s \"$" + TokenVariable + "\"\n"
	if err := os.WriteFile(carina, []byte(script), 0o700); err != nil {
		t.Fatal(err)
	}
	runTwice := func(env []string) (string, string) {
		t.Helper()
		var tokens [2]string
		for i := range tokens {
			cmd := exec.Command(wrapper, "plan")
			cmd.Env = append(env, "CARINA_BIN="+carina, "SAKURA_TOKEN_ENDPOINT="+endpoint)
			out, err := cmd.Output()
			if err != nil {
				t.Fatal(err)
			}
			tokens[i] = string(out)
			if !strings.HasPrefix(tokens[i], "mock-access-token-") {
				t.Fatalf("token %q", tokens[i])
			}
		}
		return tokens[0], tokens[1]
	}

	key := testKey(t)
	env := append(baseEnv(t),
		"SAKURA_SERVICE_PRINCIPAL_ID=100000000001",
		"SAKURA_SERVICE_PRINCIPAL_KEY_KID=kid-1",
		"SAKURA_PRIVATE_KEY="+key,
	)
	if first, second := runTwice(env); first == second {
		t.Errorf("environment only: both runs got %q", first)
	}

	env = baseEnv(t)
	profileDir := filepath.Join(lookup(env, "SAKURA_PROFILE_DIR"), "default")
	profile := fmt.Sprintf("version: 1\ncredentials:\n  service_principal_id: \"100000000001\"\n"+
		"  service_principal_key_kid: kid-1\n  private_key: |\n    %s\n",
		strings.ReplaceAll(strings.TrimSpace(key), "\n", "\n    "))
	if err := os.MkdirAll(profileDir, 0o700); err != nil {
		t.Fatal(err)
	}
	if err := os.WriteFile(filepath.Join(profileDir, "config.yaml"), []byte(profile), 0o600); err != nil {
		t.Fatal(err)
	}
	if first, second := runTwice(env); first != second {
		t.Errorf("profile: runs got %q and %q", first, second)
	}
}
