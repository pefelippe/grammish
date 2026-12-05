package main

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"slices"
	"strings"
	"time"
)

type checkResponse struct {
	Provider    string       `json:"provider"`
	Model       string       `json:"model"`
	Tone        string       `json:"tone"`
	Suggestions []Suggestion `json:"suggestions"`
	ElapsedMs   int64        `json:"elapsed_ms"`
}

type textRequest struct {
	Text      string `json:"text"`
	App       string `json:"app"`        // process name of the app being typed in
	Tone      string `json:"tone"`       // neutral (default) | formal | casual
	Language  string `json:"language"`   // en | pt-BR | auto (default): detected by the app
	ExplainIn string `json:"explain_in"` // en (default) | pt-BR: the app's interface language
	Provider  string `json:"provider"`   // optional, from the app's settings
	Model     string `json:"model"`      // optional
}

// ownKeyHeader carries the person's own provider key, kept in the app's
// settings. It is used for this call only and never stored or logged.
const ownKeyHeader = "X-Provider-Key"

// genResult is one finished provider call, already metered.
type genResult struct {
	route   *route
	tone    string
	json    string
	elapsed int64
}

// generate resolves the route, enforces limits, calls the provider and
// records usage.
// It writes the HTTP error itself and returns nil when the call failed.
func (s *server) generate(w http.ResponseWriter, r *http.Request, kind string, req textRequest, system, schemaName string, schema map[string]any, maxTokens int, count func(string) int) *genResult {
	install := installFrom(r.Context())
	if !s.limiter.allow(install) {
		writeError(w, http.StatusTooManyRequests, "too many requests, slow down")
		return nil
	}
	tone := req.Tone
	if tone == "" {
		tone = "neutral"
	}
	if !validTone(tone) {
		writeError(w, http.StatusBadRequest, "tone must be neutral, formal or casual")
		return nil
	}
	if req.Language == "" {
		req.Language = "auto"
	}
	if req.ExplainIn == "" {
		req.ExplainIn = "en"
	}
	if !slices.Contains(textLanguages, req.Language) || !slices.Contains(explainLanguages, req.ExplainIn) {
		writeError(w, http.StatusBadRequest, "language must be en, pt-BR or auto; explain_in must be en or pt-BR")
		return nil
	}
	rt, err := s.resolveRoute(r.Context(), routeRequest{
		Provider: req.Provider, Model: strings.TrimSpace(req.Model), OwnKey: strings.TrimSpace(r.Header.Get(ownKeyHeader)),
	})
	if errors.Is(err, errUnknownProvider) {
		writeError(w, http.StatusBadRequest, "unknown provider")
		return nil
	}
	if err != nil {
		log.Printf("route install=%d: %v", install, err)
		writeError(w, http.StatusServiceUnavailable, err.Error())
		return nil
	}
	if !rt.byok {
		over, err := s.overDailyLimit(r.Context(), install)
		if err != nil {
			s.fail(w, err)
			return nil
		}
		if over {
			writeJSON(w, http.StatusTooManyRequests, map[string]string{
				"code":  "daily_limit",
				"error": "Today’s free checks are used up. They come back tomorrow, or add your own API key in Settings.",
			})
			return nil
		}
	}
	provider, err := providerFactory(rt.provider, rt.apiKey)
	if err != nil {
		writeError(w, http.StatusServiceUnavailable, rt.provider+": "+err.Error())
		return nil
	}

	start := time.Now()
	out, usage, err := provider.Generate(r.Context(), GenRequest{
		Model: rt.model, System: system, User: userMessage(req.Language, req.ExplainIn, tone, req.App, req.Text),
		SchemaName: schemaName, Schema: schema, MaxTokens: maxTokens,
	})
	elapsed := time.Since(start).Milliseconds()
	if err != nil && !errors.Is(err, errRefused) {
		if errors.Is(err, r.Context().Err()) {
			return nil // the client gave up (the user kept typing)
		}
		log.Printf("%s install=%d provider=%s model=%s byok=%v: %v", kind, install, rt.provider, rt.model, rt.byok, err)
		writeError(w, http.StatusBadGateway, providerErrorMessage(rt.provider, err))
		return nil
	}
	if errors.Is(err, errRefused) {
		out = ""
	}
	s.recordUsage(r.Context(), install, kind, rt, req.App, usage, elapsed, count(out))
	return &genResult{route: rt, tone: tone, json: out, elapsed: elapsed}
}

func (s *server) recordUsage(ctx context.Context, installID int64, kind string, rt *route, app string, u Usage, elapsed int64, results int) {
	if _, err := s.db.Exec(ctx,
		`insert into usage_events (install_id, kind, provider, model, byok, app, input_tokens, output_tokens, cost_usd, latency_ms, suggestions)
		 values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)`,
		installID, kind, rt.provider, rt.model, rt.byok, truncateApp(app), u.InputTokens, u.OutputTokens,
		rt.cost(u), elapsed, results); err != nil {
		log.Printf("record usage: %v", err) // never fail the request for this
	}
}

// providerErrorMessage gives the user something actionable without leaking
// raw provider responses.
func providerErrorMessage(provider string, err error) string {
	msg := err.Error()
	switch {
	case strings.Contains(msg, "HTTP 401"), strings.Contains(msg, "HTTP 403"), strings.Contains(msg, "401 Unauthorized"):
		return provider + " rejected the API key"
	case strings.Contains(msg, "HTTP 404"), strings.Contains(msg, "not_found"):
		return provider + " does not know this model"
	case strings.Contains(msg, "HTTP 429"), strings.Contains(msg, "rate_limit"):
		return provider + " is rate limiting requests, try again shortly"
	}
	return provider + " returned an error"
}

func (s *server) handleCheck(w http.ResponseWriter, r *http.Request) {
	var req textRequest
	if !decode(w, r, &req) {
		return
	}
	req.Text = truncate(req.Text)
	if strings.TrimSpace(req.Text) == "" {
		writeJSON(w, http.StatusOK, checkResponse{Suggestions: []Suggestion{}})
		return
	}
	var raw []RawSuggestion
	res := s.generate(w, r, "check", req, checkPrompt, "suggestions", suggestionSchema, 4096, func(out string) int {
		raw = parseSuggestions(out)
		return len(raw)
	})
	if res == nil {
		return
	}
	writeJSON(w, http.StatusOK, checkResponse{
		Provider: res.route.provider, Model: res.route.model, Tone: res.tone,
		Suggestions: resolveOffsets(req.Text, raw), ElapsedMs: res.elapsed,
	})
}

type rewriteResponse struct {
	Provider  string `json:"provider"`
	Model     string `json:"model"`
	Tone      string `json:"tone"`
	Rewrite   string `json:"rewrite"`
	Summary   string `json:"summary"`
	ElapsedMs int64  `json:"elapsed_ms"`
}

func (s *server) handleRewrite(w http.ResponseWriter, r *http.Request) {
	var req textRequest
	if !decode(w, r, &req) {
		return
	}
	req.Text = truncate(req.Text)
	if strings.TrimSpace(req.Text) == "" {
		writeError(w, http.StatusBadRequest, "nothing to rewrite")
		return
	}
	var out struct {
		Rewrite string `json:"rewrite"`
		Summary string `json:"summary"`
	}
	// Room for the whole text plus JSON overhead.
	maxTokens := 1024 + len(req.Text)
	res := s.generate(w, r, "rewrite", req, rewritePrompt, "rewrite", rewriteSchema, maxTokens, func(raw string) int {
		if json.Unmarshal([]byte(raw), &out) != nil || out.Rewrite == "" {
			return 0
		}
		return 1
	})
	if res == nil {
		return
	}
	if out.Rewrite == "" {
		writeError(w, http.StatusBadGateway, res.route.provider+" did not return a rewrite")
		return
	}
	writeJSON(w, http.StatusOK, rewriteResponse{
		Provider: res.route.provider, Model: res.route.model, Tone: res.tone,
		Rewrite: out.Rewrite, Summary: out.Summary, ElapsedMs: res.elapsed,
	})
}

// parseSuggestions reads the check schema; bad or empty JSON yields none.
func parseSuggestions(raw string) []RawSuggestion {
	if raw == "" {
		return nil
	}
	var out struct {
		Suggestions []RawSuggestion `json:"suggestions"`
	}
	if err := json.Unmarshal([]byte(raw), &out); err != nil {
		log.Printf("bad suggestions JSON from model: %v", err)
		return nil
	}
	return out.Suggestions
}

func truncateApp(app string) string {
	if len(app) > 100 {
		return app[:100]
	}
	return app
}

// handleAdminTestProvider runs a real check through one provider with the
// service key (ignores users' own keys), so the admin can verify the setup.
func (s *server) handleAdminTestProvider(w http.ResponseWriter, r *http.Request) {
	name := r.PathValue("name")
	var model string
	var keyEnc []byte
	err := s.db.QueryRow(r.Context(), `select default_model, api_key_enc from providers where name = $1`, name).Scan(&model, &keyEnc)
	if err != nil {
		writeError(w, http.StatusNotFound, "unknown provider")
		return
	}
	key := getenv(envKeyFallback[name])
	if keyEnc != nil {
		if key, err = s.sealer.open(keyEnc); err != nil {
			s.fail(w, err)
			return
		}
	}
	provider, err := providerFactory(name, key)
	if err != nil {
		writeJSON(w, http.StatusOK, map[string]any{"ok": false, "error": name + ": " + err.Error()})
		return
	}
	const sample = "I has went to the meeting yesterday and we discused the new budjet. "
	ctx, cancel := context.WithTimeout(r.Context(), 45*time.Second)
	defer cancel()
	start := time.Now()
	out, usage, err := provider.Generate(ctx, GenRequest{
		Model: model, System: checkPrompt, User: userMessage("en", "en", "neutral", "", sample),
		SchemaName: "suggestions", Schema: suggestionSchema, MaxTokens: 4096,
	})
	elapsed := time.Since(start).Milliseconds()
	if err != nil {
		log.Printf("provider test %s/%s: %v", name, model, err)
		writeJSON(w, http.StatusOK, map[string]any{"ok": false, "model": model, "elapsed_ms": elapsed, "error": providerErrorMessage(name, err), "detail": truncateDetail(err.Error())})
		return
	}
	raw := parseSuggestions(out)
	suggestions := resolveOffsets(sample, raw)
	writeJSON(w, http.StatusOK, map[string]any{
		"ok": len(suggestions) > 0, "model": model, "elapsed_ms": elapsed,
		"input_tokens": usage.InputTokens, "output_tokens": usage.OutputTokens,
		"suggestions": suggestions,
		"error":       map[bool]string{true: "", false: fmt.Sprintf("%s answered but found no suggestions in a text with obvious errors", name)}[len(suggestions) > 0],
	})
}

func truncateDetail(s string) string {
	if len(s) > 300 {
		return s[:300] + "…"
	}
	return s
}
