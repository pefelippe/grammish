package main

import (
	"net/http"

	"github.com/jackc/pgx/v5"
)

// handleMe returns the signed-in admin.
func (s *server) handleMe(w http.ResponseWriter, r *http.Request) {
	writeJSON(w, http.StatusOK, map[string]any{"user": userFrom(r.Context())})
}

type providerInfo struct {
	Name         string `json:"name"`
	DefaultModel string `json:"default_model"`
}

// handleProviders lists the enabled providers for the app's settings. Public.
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

type usageDay struct {
	Day          string  `json:"day"`
	Checks       int     `json:"checks"`
	InputTokens  int64   `json:"input_tokens"`
	OutputTokens int64   `json:"output_tokens"`
	CostUSD      float64 `json:"cost_usd"`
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
