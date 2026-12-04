package main

import (
	"errors"
	"net/http"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

type adminUser struct {
	User
	Checks30d int     `json:"checks_30d"`
	Cost30d   float64 `json:"cost_30d"`
}

func (s *server) handleAdminUsers(w http.ResponseWriter, r *http.Request) {
	rows, err := s.db.Query(r.Context(),
		`select u.id, u.email, u.name, u.role, u.created_at,
		        count(e.id)::int, coalesce(sum(e.cost_usd), 0)
		   from users u
		   left join usage_events e on e.user_id = u.id and e.created_at > now() - interval '30 days'
		  group by u.id
		  order by u.created_at desc
		  limit 1000`)
	if err != nil {
		s.fail(w, err)
		return
	}
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (adminUser, error) {
		var u adminUser
		return u, row.Scan(&u.ID, &u.Email, &u.Name, &u.Role, &u.CreatedAt, &u.Checks30d, &u.Cost30d)
	})
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"users": list})
}

func (s *server) handleAdminSetRole(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Role string `json:"role"`
	}
	if !decode(w, r, &req) {
		return
	}
	if req.Role != "user" && req.Role != "admin" {
		writeError(w, http.StatusBadRequest, "role must be user or admin")
		return
	}
	id := r.PathValue("id")
	if id == "" {
		writeError(w, http.StatusBadRequest, "missing user id")
		return
	}
	tag, err := s.db.Exec(r.Context(), `update users set role = $1 where id = $2::bigint`, req.Role, id)
	if err != nil {
		writeError(w, http.StatusBadRequest, "invalid user id")
		return
	}
	if tag.RowsAffected() == 0 {
		writeError(w, http.StatusNotFound, "user not found")
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

type providerBreakdown struct {
	Provider string  `json:"provider"`
	Model    string  `json:"model"`
	BYOK     bool    `json:"byok"`
	Checks   int     `json:"checks"`
	Input    int64   `json:"input_tokens"`
	Output   int64   `json:"output_tokens"`
	CostUSD  float64 `json:"cost_usd"`
	AvgMs    float64 `json:"avg_latency_ms"`
}

// handleAdminUsage: last 30 days, per day and per provider/model.
func (s *server) handleAdminUsage(w http.ResponseWriter, r *http.Request) {
	days, err := s.usageByDay(r, "where created_at > now() - interval '30 days'")
	if err != nil {
		s.fail(w, err)
		return
	}
	rows, err := s.db.Query(r.Context(),
		`select provider, model, byok, count(*)::int, sum(input_tokens)::bigint, sum(output_tokens)::bigint,
		        sum(cost_usd), avg(latency_ms)::float8
		   from usage_events where created_at > now() - interval '30 days'
		  group by 1, 2, 3 order by 4 desc`)
	if err != nil {
		s.fail(w, err)
		return
	}
	breakdown, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (providerBreakdown, error) {
		var b providerBreakdown
		return b, row.Scan(&b.Provider, &b.Model, &b.BYOK, &b.Checks, &b.Input, &b.Output, &b.CostUSD, &b.AvgMs)
	})
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]any{"days": days, "total": sumDays(days), "by_provider": breakdown})
}

type adminProvider struct {
	Name         string    `json:"name"`
	Enabled      bool      `json:"enabled"`
	DefaultModel string    `json:"default_model"`
	HasKey       bool      `json:"has_key"`
	KeyLast4     string    `json:"key_last4"`
	KeyFromEnv   bool      `json:"key_from_env"`
	InputPrice   float64   `json:"input_price"`
	OutputPrice  float64   `json:"output_price"`
	UpdatedAt    time.Time `json:"updated_at"`
}

func (s *server) handleAdminProviders(w http.ResponseWriter, r *http.Request) {
	rows, err := s.db.Query(r.Context(),
		`select name, enabled, default_model, api_key_enc is not null, key_last4, input_price, output_price, updated_at
		   from providers order by name`)
	if err != nil {
		s.fail(w, err)
		return
	}
	list, err := pgx.CollectRows(rows, func(row pgx.CollectableRow) (adminProvider, error) {
		var p adminProvider
		err := row.Scan(&p.Name, &p.Enabled, &p.DefaultModel, &p.HasKey, &p.KeyLast4, &p.InputPrice, &p.OutputPrice, &p.UpdatedAt)
		p.KeyFromEnv = !p.HasKey && getenv(envKeyFallback[p.Name]) != ""
		return p, err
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

func (s *server) handleAdminPutProvider(w http.ResponseWriter, r *http.Request) {
	name := r.PathValue("name")
	var req struct {
		Enabled      *bool    `json:"enabled"`
		DefaultModel *string  `json:"default_model"`
		InputPrice   *float64 `json:"input_price"`
		OutputPrice  *float64 `json:"output_price"`
		APIKey       *string  `json:"api_key"` // omitted = keep, "" = remove
	}
	if !decode(w, r, &req) {
		return
	}
	tx, err := s.db.Begin(r.Context())
	if err != nil {
		s.fail(w, err)
		return
	}
	defer tx.Rollback(r.Context())

	var exists bool
	if err := tx.QueryRow(r.Context(), `select exists(select 1 from providers where name = $1)`, name).Scan(&exists); err != nil {
		s.fail(w, err)
		return
	}
	if !exists {
		writeError(w, http.StatusNotFound, "unknown provider")
		return
	}
	if req.Enabled != nil {
		if !*req.Enabled {
			var def string
			tx.QueryRow(r.Context(), `select value from app_settings where key = 'default_provider'`).Scan(&def)
			if def == name {
				writeError(w, http.StatusBadRequest, "cannot disable the default provider; choose another default first")
				return
			}
		}
		tx.Exec(r.Context(), `update providers set enabled = $1 where name = $2`, *req.Enabled, name)
	}
	if req.DefaultModel != nil {
		m := strings.TrimSpace(*req.DefaultModel)
		if m == "" {
			writeError(w, http.StatusBadRequest, "default model cannot be empty")
			return
		}
		tx.Exec(r.Context(), `update providers set default_model = $1 where name = $2`, m, name)
	}
	if req.InputPrice != nil {
		tx.Exec(r.Context(), `update providers set input_price = $1 where name = $2`, *req.InputPrice, name)
	}
	if req.OutputPrice != nil {
		tx.Exec(r.Context(), `update providers set output_price = $1 where name = $2`, *req.OutputPrice, name)
	}
	if req.APIKey != nil {
		key := strings.TrimSpace(*req.APIKey)
		if key == "" {
			tx.Exec(r.Context(), `update providers set api_key_enc = null, key_last4 = '' where name = $1`, name)
		} else {
			tx.Exec(r.Context(), `update providers set api_key_enc = $1, key_last4 = $2 where name = $3`, s.sealer.seal(key), last4(key), name)
		}
	}
	if _, err := tx.Exec(r.Context(), `update providers set updated_at = now() where name = $1`, name); err != nil {
		s.fail(w, err)
		return
	}
	if err := tx.Commit(r.Context()); err != nil {
		s.fail(w, err)
		return
	}
	s.handleAdminProviders(w, r)
}

func (s *server) handleAdminSetDefaultProvider(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Provider string `json:"provider"`
	}
	if !decode(w, r, &req) {
		return
	}
	var enabled bool
	err := s.db.QueryRow(r.Context(), `select enabled from providers where name = $1`, req.Provider).Scan(&enabled)
	if errors.Is(err, pgx.ErrNoRows) || (err == nil && !enabled) {
		writeError(w, http.StatusBadRequest, "provider must exist and be enabled")
		return
	}
	if err != nil {
		s.fail(w, err)
		return
	}
	if _, err := s.db.Exec(r.Context(), `update app_settings set value = $1 where key = 'default_provider'`, req.Provider); err != nil {
		s.fail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
