package main

import (
	"errors"
	"net/http"
	"slices"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

type userSettings struct {
	Provider string `json:"provider"` // "" = use the default provider
	Model    string `json:"model"`    // "" = the provider's default model
}

func (s *server) handleMe(w http.ResponseWriter, r *http.Request) {
	u := userFrom(r.Context())
	st, err := s.loadSettings(r, u.ID)
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"user": u, "settings": st})
}

func (s *server) loadSettings(r *http.Request, userID int64) (userSettings, error) {
	var st userSettings
	var p *string
	err := s.db.QueryRow(r.Context(), `select provider, model from user_settings where user_id = $1`, userID).Scan(&p, &st.Model)
	if errors.Is(err, pgx.ErrNoRows) {
		return st, nil
	}
	if p != nil {
		st.Provider = *p
	}
	return st, err
}

func (s *server) handlePutSettings(w http.ResponseWriter, r *http.Request) {
	u := userFrom(r.Context())
	var req userSettings
	if !decode(w, r, &req) {
		return
	}
	req.Model = strings.TrimSpace(req.Model)
	var provider *string
	if req.Provider != "" {
		var enabled bool
		err := s.db.QueryRow(r.Context(), `select enabled from providers where name = $1`, req.Provider).Scan(&enabled)
		if errors.Is(err, pgx.ErrNoRows) || (err == nil && !enabled) {
			writeError(w, http.StatusBadRequest, "provider not available")
			return
		}
		if err != nil {
			s.fail(w, err)
			return
		}
		provider = &req.Provider
	} else {
		req.Model = "" // a model only makes sense with an explicit provider
	}
	if _, err := s.db.Exec(r.Context(),
		`insert into user_settings (user_id, provider, model) values ($1, $2, $3)
		 on conflict (user_id) do update set provider = excluded.provider, model = excluded.model, updated_at = now()`,
		u.ID, provider, req.Model); err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, req)
}

type providerInfo struct {
	Name         string `json:"name"`
	DefaultModel string `json:"default_model"`
}

// handleProviders lists the enabled providers for the dashboard's picker.
func (s *server) handleProviders(w http.ResponseWriter, r *http.Request) {
	rows, err := s.db.Query(r.Context(), `select name, default_model from providers where enabled order by name`)
	if err != nil {
		s.fail(w, err)
		return
	}
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (providerInfo, error) {
		var p providerInfo
		return p, row.Scan(&p.Name, &p.DefaultModel)
	})
	if err != nil {
		s.fail(w, err)
		return
	}
	var def string
	if err := s.db.QueryRow(r.Context(), `select value from app_settings where key = 'default_provider'`).Scan(&def); err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"providers": list, "default_provider": def})
}

type apiKeyInfo struct {
	Provider  string    `json:"provider"`
	Last4     string    `json:"last4"`
	CreatedAt time.Time `json:"created_at"`
}

func (s *server) handleListKeys(w http.ResponseWriter, r *http.Request) {
	rows, err := s.db.Query(r.Context(),
		`select provider, key_last4, created_at from user_api_keys where user_id = $1 order by provider`, userFrom(r.Context()).ID)
	if err != nil {
		s.fail(w, err)
		return
	}
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (apiKeyInfo, error) {
		var k apiKeyInfo
		return k, row.Scan(&k.Provider, &k.Last4, &k.CreatedAt)
	})
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"keys": list})
}

func (s *server) handlePutKey(w http.ResponseWriter, r *http.Request) {
	provider := r.PathValue("provider")
	if !slices.Contains(ProviderNames, provider) {
		writeError(w, http.StatusNotFound, "unknown provider")
		return
	}
	var req struct {
		Key string `json:"key"`
	}
	if !decode(w, r, &req) {
		return
	}
	key := strings.TrimSpace(req.Key)
	if len(key) < 10 {
		writeError(w, http.StatusBadRequest, "that does not look like an API key")
		return
	}
	if _, err := s.db.Exec(r.Context(),
		`insert into user_api_keys (user_id, provider, key_enc, key_last4) values ($1, $2, $3, $4)
		 on conflict (user_id, provider) do update set key_enc = excluded.key_enc, key_last4 = excluded.key_last4, created_at = now()`,
		userFrom(r.Context()).ID, provider, s.sealer.seal(key), last4(key)); err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, apiKeyInfo{Provider: provider, Last4: last4(key), CreatedAt: time.Now()})
}

func (s *server) handleDeleteKey(w http.ResponseWriter, r *http.Request) {
	if _, err := s.db.Exec(r.Context(), `delete from user_api_keys where user_id = $1 and provider = $2`,
		userFrom(r.Context()).ID, r.PathValue("provider")); err != nil {
		s.fail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

type usageDay struct {
	Day          string  `json:"day"`
	Checks       int     `json:"checks"`
	InputTokens  int64   `json:"input_tokens"`
	OutputTokens int64   `json:"output_tokens"`
	CostUSD      float64 `json:"cost_usd"`
}

// handleMyUsage returns the signed-in user's last 30 days, per day.
func (s *server) handleMyUsage(w http.ResponseWriter, r *http.Request) {
	days, err := s.usageByDay(r, "where user_id = $1 and created_at > now() - interval '30 days'", userFrom(r.Context()).ID)
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"days": days, "total": sumDays(days)})
}

func (s *server) usageByDay(r *http.Request, where string, args ...any) ([]usageDay, error) {
	rows, err := s.db.Query(r.Context(),
		`select to_char(date_trunc('day', created_at), 'YYYY-MM-DD'), count(*)::int,
		        coalesce(sum(input_tokens), 0)::bigint, coalesce(sum(output_tokens), 0)::bigint, coalesce(sum(cost_usd), 0)
		   from usage_events `+where+`
		  group by 1 order by 1`, args...)
	if err != nil {
		return nil, err
	}
	return pgx.CollectRows(rows, func(row pgx.CollectableRow) (usageDay, error) {
		var d usageDay
		return d, row.Scan(&d.Day, &d.Checks, &d.InputTokens, &d.OutputTokens, &d.CostUSD)
	})
}

func sumDays(days []usageDay) usageDay {
	t := usageDay{Day: "total"}
	for _, d := range days {
		t.Checks += d.Checks
		t.InputTokens += d.InputTokens
		t.OutputTokens += d.OutputTokens
		t.CostUSD += d.CostUSD
	}
	return t
}
