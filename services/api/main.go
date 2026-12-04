// Command api is the Grammish backend. Phase 1: a single /v1/check endpoint
// protected by a development token. Accounts, provider selection and usage
// metering arrive in phase 2.
package main

import (
	"crypto/subtle"
	"encoding/json"
	"errors"
	"log"
	"net/http"
	"os"
	"strings"
	"time"
)

type server struct {
	provider Provider
	devToken string
}

type checkRequest struct {
	Text string `json:"text"`
	App  string `json:"app,omitempty"` // process name, for logs and future per-app rules
}

type checkResponse struct {
	Provider    string       `json:"provider"`
	Suggestions []Suggestion `json:"suggestions"`
	ElapsedMs   int64        `json:"elapsed_ms"`
}

func main() {
	addr := env("GRAMMISH_ADDR", ":8787")
	devToken := os.Getenv("GRAMMISH_DEV_TOKEN")
	if devToken == "" {
		log.Fatal("GRAMMISH_DEV_TOKEN must be set (any long random string; the desktop app sends it)")
	}
	s := &server{
		provider: NewAnthropicProvider(os.Getenv("ANTHROPIC_API_KEY"), env("GRAMMISH_ANTHROPIC_MODEL", "claude-opus-5-5")),
		devToken: devToken,
	}

	mux := http.NewServeMux()
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, _ *http.Request) { w.Write([]byte("ok")) })
	mux.HandleFunc("POST /v1/check", s.auth(s.handleCheck))

	log.Printf("grammish api listening on %s", addr)
	srv := &http.Server{Addr: addr, Handler: mux, ReadHeaderTimeout: 10 * time.Second}
	log.Fatal(srv.ListenAndServe())
}

func (s *server) auth(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		token, ok := strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
		if !ok || subtle.ConstantTimeCompare([]byte(token), []byte(s.devToken)) != 1 {
			writeError(w, http.StatusUnauthorized, "invalid token")
			return
		}
		next(w, r)
	}
}

func (s *server) handleCheck(w http.ResponseWriter, r *http.Request) {
	var req checkRequest
	if err := json.NewDecoder(http.MaxBytesReader(w, r.Body, 64<<10)).Decode(&req); err != nil {
		writeError(w, http.StatusBadRequest, "invalid JSON body")
		return
	}
	text := truncate(req.Text)
	if strings.TrimSpace(text) == "" {
		writeJSON(w, http.StatusOK, checkResponse{Provider: s.provider.Name(), Suggestions: []Suggestion{}})
		return
	}

	start := time.Now()
	raw, err := s.provider.Check(r.Context(), text)
	if err != nil {
		if errors.Is(err, r.Context().Err()) {
			return // client gave up (user kept typing)
		}
		log.Printf("check failed (app=%q): %v", req.App, err)
		writeError(w, http.StatusBadGateway, "provider error")
		return
	}
	elapsed := time.Since(start).Milliseconds()
	suggestions := resolveOffsets(text, raw)
	log.Printf("check app=%q chars=%d suggestions=%d/%d %dms", req.App, len(text), len(suggestions), len(raw), elapsed)
	writeJSON(w, http.StatusOK, checkResponse{Provider: s.provider.Name(), Suggestions: suggestions, ElapsedMs: elapsed})
}

func writeJSON(w http.ResponseWriter, status int, v any) {
	w.Header().Set("Content-Type", "application/json")
	w.WriteHeader(status)
	json.NewEncoder(w).Encode(v)
}

func writeError(w http.ResponseWriter, status int, msg string) {
	writeJSON(w, status, map[string]string{"error": msg})
}

func env(key, def string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return def
}
