package main

import (
	"errors"
	"log"
	"net/http"
	"strings"
	"time"
)

type checkResponse struct {
	Provider    string       `json:"provider"`
	Model       string       `json:"model"`
	Suggestions []Suggestion `json:"suggestions"`
	ElapsedMs   int64        `json:"elapsed_ms"`
}

func (s *server) handleCheck(w http.ResponseWriter, r *http.Request) {
	user := userFrom(r.Context())
	var req struct {
		Text string `json:"text"`
		App  string `json:"app"` // process name of the app being typed in
	}
	if !decode(w, r, &req) {
		return
	}
	text := truncate(req.Text)
	if strings.TrimSpace(text) == "" {
		writeJSON(w, http.StatusOK, checkResponse{Suggestions: []Suggestion{}})
		return
	}
	if !s.limiter.allow(user.ID) {
		writeError(w, http.StatusTooManyRequests, "too many checks, slow down")
		return
	}

	rt, err := s.resolveRoute(r.Context(), user.ID)
	if err != nil {
		log.Printf("route user=%d: %v", user.ID, err)
		writeError(w, http.StatusServiceUnavailable, "no provider available: "+err.Error())
		return
	}
	provider, err := providerFactory(rt.provider, rt.apiKey)
	if err != nil {
		writeError(w, http.StatusServiceUnavailable, rt.provider+": "+err.Error())
		return
	}

	start := time.Now()
	raw, usage, err := provider.Check(r.Context(), rt.model, text)
	elapsed := time.Since(start).Milliseconds()
	if err != nil {
		if errors.Is(err, r.Context().Err()) {
			return // the client gave up (the user kept typing)
		}
		log.Printf("check user=%d provider=%s model=%s: %v", user.ID, rt.provider, rt.model, err)
		writeError(w, http.StatusBadGateway, "provider error")
		return
	}
	suggestions := resolveOffsets(text, raw)

	if _, err := s.db.Exec(r.Context(),
		`insert into usage_events (user_id, provider, model, byok, app, input_tokens, output_tokens, cost_usd, latency_ms, suggestions)
		 values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)`,
		user.ID, rt.provider, rt.model, rt.byok, truncateApp(req.App), usage.InputTokens, usage.OutputTokens,
		rt.cost(usage), elapsed, len(suggestions)); err != nil {
		log.Printf("record usage: %v", err) // never fail the check for this
	}

	writeJSON(w, http.StatusOK, checkResponse{
		Provider: rt.provider, Model: rt.model, Suggestions: suggestions, ElapsedMs: elapsed,
	})
}

func truncateApp(app string) string {
	if len(app) > 100 {
		return app[:100]
	}
	return app
}
