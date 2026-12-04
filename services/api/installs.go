package main

import (
	"context"
	"errors"
	"hash/fnv"
	"net"
	"net/http"

	"github.com/jackc/pgx/v5"
)

type installCtxKey struct{}

func installFrom(ctx context.Context) int64 { return ctx.Value(installCtxKey{}).(int64) }

// handleCreateInstall registers a new copy of the desktop app and returns
// the token it sends on every call. No account, no personal data: the
// token only lets the API meter and rate-limit that install.
func (s *server) handleCreateInstall(w http.ResponseWriter, r *http.Request) {
	if !s.installLimiter.allow(ipKey(r)) {
		writeError(w, http.StatusTooManyRequests, "too many new installs from this network, try again later")
		return
	}
	token, hash := newToken()
	if _, err := s.db.Exec(r.Context(), `insert into installs (token_hash) values ($1)`, hash); err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, map[string]string{"token": token})
}

// installed rejects calls without a known install token and puts the
// install id in the request context.
func (s *server) installed(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		token, ok := bearer(r)
		if !ok || token == "" {
			writeError(w, http.StatusUnauthorized, "install token required")
			return
		}
		var id int64
		err := s.db.QueryRow(r.Context(),
			`update installs set last_seen_at = now() where token_hash = $1 returning id`, hashToken(token)).Scan(&id)
		if errors.Is(err, pgx.ErrNoRows) {
			writeError(w, http.StatusUnauthorized, "unknown install, register again")
			return
		}
		if err != nil {
			s.fail(w, err)
			return
		}
		next(w, r.WithContext(context.WithValue(r.Context(), installCtxKey{}, id)))
	}
}

// overDailyLimit reports whether an install used up today's free checks on
// the service's keys. Calls made with the person's own key don't count.
func (s *server) overDailyLimit(ctx context.Context, installID int64) (bool, error) {
	if s.cfg.dailyLimit <= 0 {
		return false, nil
	}
	var n int
	err := s.db.QueryRow(ctx,
		`select count(*) from usage_events where install_id = $1 and not byok and created_at > now() - interval '1 day'`,
		installID).Scan(&n)
	return n >= s.cfg.dailyLimit, err
}

// ipKey turns the caller's IP into a limiter key. Behind a reverse proxy
// set GRAMMISH_TRUST_PROXY=1 so the X-Forwarded-For address is used.
func ipKey(r *http.Request) int64 {
	ip := r.RemoteAddr
	if host, _, err := net.SplitHostPort(ip); err == nil {
		ip = host
	}
	if trustProxy {
		if xff := r.Header.Get("X-Forwarded-For"); xff != "" {
			ip = xff
			if i := indexByte(xff, ','); i >= 0 {
				ip = xff[:i]
			}
		}
	}
	h := fnv.New64a()
	h.Write([]byte(ip))
	return int64(h.Sum64())
}

func indexByte(s string, c byte) int {
	for i := 0; i < len(s); i++ {
		if s[i] == c {
			return i
		}
	}
	return -1
}
