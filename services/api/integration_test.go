//go:build integration

// Runs the API against a real Postgres (downloaded and started by
// embedded-postgres, no Docker needed):
//
//	go test -tags integration ./...
package main

import (
	"bytes"
	"context"
	"encoding/json"
	"io"
	"net/http"
	"net/http/httptest"
	"os"
	"strings"
	"testing"

	embeddedpostgres "github.com/fergusstrange/embedded-postgres"
)

// fakeProvider records which key and model it was called with.
type fakeProvider struct{ key string }

var lastCall struct{ key, model string }

func (f *fakeProvider) Check(_ context.Context, model, text string) ([]RawSuggestion, Usage, error) {
	lastCall.key, lastCall.model = f.key, model
	return []RawSuggestion{{Original: "has", Replacement: "have", Kind: KindGrammar, Explanation: "Use have with I."}},
		Usage{InputTokens: 1_000_000, OutputTokens: 100_000}, nil
}

func TestIntegration(t *testing.T) {
	dir := t.TempDir()
	pg := embeddedpostgres.NewDatabase(embeddedpostgres.DefaultConfig().
		Port(54329).Username("grammish").Password("grammish").Database("grammish").
		RuntimePath(dir + "/rt").DataPath(dir + "/data"))
	if err := pg.Start(); err != nil {
		t.Fatalf("start postgres: %v", err)
	}
	defer pg.Stop()

	ctx := context.Background()
	db, err := openDB(ctx, "postgres://grammish:grammish@localhost:54329/grammish?sslmode=disable")
	if err != nil {
		t.Fatal(err)
	}
	defer db.Close()
	if err := migrate(ctx, db); err != nil {
		t.Fatal(err)
	}
	if err := migrate(ctx, db); err != nil { // idempotent
		t.Fatal(err)
	}

	seal, _ := newSealer(strings.Repeat("ab", 32))
	s := &server{
		cfg:     config{webURL: "http://web.test", webOrigins: []string{"http://web.test"}, adminEmails: map[string]bool{"boss@x.com": true}},
		db:      db,
		sealer:  seal,
		limiter: newLimiter(600, 100),
	}
	providerFactory = func(name, key string) (Provider, error) { return &fakeProvider{key: key}, nil }
	os.Setenv("ANTHROPIC_API_KEY", "env-house-key")
	srv := httptest.NewServer(s.routes())
	defer srv.Close()

	call := func(method, path, token string, body any, wantStatus int) map[string]any {
		t.Helper()
		var rd io.Reader
		if body != nil {
			b, _ := json.Marshal(body)
			rd = bytes.NewReader(b)
		}
		req, _ := http.NewRequest(method, srv.URL+path, rd)
		if token != "" {
			req.Header.Set("Authorization", "Bearer "+token)
		}
		resp, err := http.DefaultClient.Do(req)
		if err != nil {
			t.Fatal(err)
		}
		defer resp.Body.Close()
		data, _ := io.ReadAll(resp.Body)
		if resp.StatusCode != wantStatus {
			t.Fatalf("%s %s: status %d, want %d: %s", method, path, resp.StatusCode, wantStatus, data)
		}
		out := map[string]any{}
		json.Unmarshal(data, &out)
		return out
	}

	// Accounts
	admin := call("POST", "/v1/auth/signup", "", map[string]string{"email": "Boss@x.com", "password": "password1"}, 201)
	adminTok := admin["token"].(string)
	if role := admin["user"].(map[string]any)["role"]; role != "admin" {
		t.Fatalf("admin email got role %v", role)
	}
	call("POST", "/v1/auth/signup", "", map[string]string{"email": "boss@x.com", "password": "password1"}, 409)
	call("POST", "/v1/auth/signup", "", map[string]string{"email": "u@x.com", "password": "short"}, 400)
	call("POST", "/v1/auth/signup", "", map[string]string{"email": "u@x.com", "password": "password2", "name": "U"}, 201)
	call("POST", "/v1/auth/login", "", map[string]string{"email": "u@x.com", "password": "wrong-pass"}, 401)
	tok := call("POST", "/v1/auth/login", "", map[string]string{"email": "u@x.com", "password": "password2"}, 200)["token"].(string)
	call("GET", "/v1/me", "", nil, 401)
	call("GET", "/v1/admin/users", tok, nil, 403)

	// Check with the house key from env, default provider and model
	res := call("POST", "/v1/check", tok, map[string]string{"text": "I has a dog", "app": "notepad.exe"}, 200)
	if lastCall.key != "env-house-key" || lastCall.model != "claude-opus-5-5" {
		t.Fatalf("house route: got key=%q model=%q", lastCall.key, lastCall.model)
	}
	if sug := res["suggestions"].([]any); len(sug) != 1 {
		t.Fatalf("suggestions: %v", res)
	}

	// Admin stores a house key: it wins over env
	call("PUT", "/v1/admin/providers/anthropic", adminTok, map[string]any{"api_key": "sk-house-db-1234"}, 200)
	call("POST", "/v1/check", tok, map[string]string{"text": "I has a cat"}, 200)
	if lastCall.key != "sk-house-db-1234" {
		t.Fatalf("db house key not used: %q", lastCall.key)
	}

	// User picks a provider that is disabled: refused. Admin enables it.
	call("PUT", "/v1/me/settings", tok, map[string]string{"provider": "openai", "model": "gpt-x"}, 400)
	call("PUT", "/v1/admin/providers/openai", adminTok, map[string]any{"enabled": true}, 200)
	call("PUT", "/v1/me/settings", tok, map[string]string{"provider": "openai", "model": "gpt-x"}, 200)
	// BYOK for openai
	call("PUT", "/v1/me/api-keys/openai", tok, map[string]string{"key": "sk-user-own-9876"}, 200)
	keys := call("GET", "/v1/me/api-keys", tok, nil, 200)["keys"].([]any)
	if len(keys) != 1 || keys[0].(map[string]any)["last4"] != "9876" {
		t.Fatalf("keys: %v", keys)
	}
	call("POST", "/v1/check", tok, map[string]string{"text": "I has a fish"}, 200)
	if lastCall.key != "sk-user-own-9876" || lastCall.model != "gpt-x" {
		t.Fatalf("byok route: key=%q model=%q", lastCall.key, lastCall.model)
	}

	// Usage: 3 checks; the two house-key ones cost 4 + 0.1*20 = $6 each, BYOK is free
	total := call("GET", "/v1/me/usage", tok, nil, 200)["total"].(map[string]any)
	if total["checks"].(float64) != 3 || total["cost_usd"].(float64) != 12 {
		t.Fatalf("usage total: %v", total)
	}
	au := call("GET", "/v1/admin/usage", adminTok, nil, 200)
	if len(au["by_provider"].([]any)) != 2 {
		t.Fatalf("admin breakdown: %v", au["by_provider"])
	}
	users := call("GET", "/v1/admin/users", adminTok, nil, 200)["users"].([]any)
	if len(users) != 2 {
		t.Fatalf("admin users: %v", users)
	}

	// Default provider cannot be disabled
	call("PUT", "/v1/admin/providers/anthropic", adminTok, map[string]any{"enabled": false}, 400)

	// Desktop sign-in: start, pending, approve in the browser, receive token
	start := call("POST", "/v1/device/start", "", nil, 200)
	dc, uc := start["device_code"].(string), start["user_code"].(string)
	if !strings.HasPrefix(start["verification_url"].(string), "http://web.test/device?code=") {
		t.Fatalf("verification url: %v", start["verification_url"])
	}
	if st := call("POST", "/v1/device/token", "", map[string]string{"device_code": dc}, 200)["status"]; st != "pending" {
		t.Fatalf("status before approve: %v", st)
	}
	call("POST", "/v1/device/approve", tok, map[string]string{"user_code": "WRONG-CODE"}, 404)
	call("POST", "/v1/device/approve", tok, map[string]string{"user_code": strings.ToLower(uc)}, 204)
	got := call("POST", "/v1/device/token", "", map[string]string{"device_code": dc}, 200)
	desktopTok, _ := got["token"].(string)
	if got["status"] != "approved" || desktopTok == "" {
		t.Fatalf("after approve: %v", got)
	}
	if me := call("GET", "/v1/me", desktopTok, nil, 200); me["user"].(map[string]any)["email"] != "u@x.com" {
		t.Fatalf("desktop token user: %v", me)
	}
	if st := call("POST", "/v1/device/token", "", map[string]string{"device_code": dc}, 200)["status"]; st != "expired" {
		t.Fatalf("device code reused: %v", st)
	}

	// Logout kills the session
	call("POST", "/v1/auth/logout", tok, nil, 204)
	call("GET", "/v1/me", tok, nil, 401)

	// CORS preflight from the dashboard origin
	req, _ := http.NewRequest("OPTIONS", srv.URL+"/v1/me", nil)
	req.Header.Set("Origin", "http://web.test")
	resp, _ := http.DefaultClient.Do(req)
	if resp.Header.Get("Access-Control-Allow-Origin") != "http://web.test" {
		t.Fatalf("CORS header missing")
	}
}
