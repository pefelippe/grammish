package main

import (
	"context"
	"errors"
	"net/http"
	"net/mail"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
	"github.com/jackc/pgx/v5/pgconn"
)

const webSessionTTL = 30 * 24 * time.Hour

type User struct {
	ID        int64     `json:"id"`
	Email     string    `json:"email"`
	Name      string    `json:"name"`
	Role      string    `json:"role"`
	CreatedAt time.Time `json:"created_at"`
}

func (u *User) IsAdmin() bool { return u.Role == "admin" }

type ctxKey struct{}

func userFrom(ctx context.Context) *User { return ctx.Value(ctxKey{}).(*User) }

type authResponse struct {
	Token string `json:"token"`
	User  *User  `json:"user"`
}

func (s *server) handleSignup(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Email    string `json:"email"`
		Name     string `json:"name"`
		Password string `json:"password"`
	}
	if !decode(w, r, &req) {
		return
	}
	email := strings.ToLower(strings.TrimSpace(req.Email))
	if _, err := mail.ParseAddress(email); err != nil {
		writeError(w, http.StatusBadRequest, "invalid email")
		return
	}
	if len(req.Password) < 8 {
		writeError(w, http.StatusBadRequest, "password must have at least 8 characters")
		return
	}
	hash, err := hashPassword(req.Password)
	if err != nil {
		s.fail(w, err)
		return
	}
	// Only the people listed in GRAMMISH_ADMIN_EMAILS can create an account.
	if !s.cfg.adminEmails[email] {
		writeError(w, http.StatusForbidden, "accounts are only for Grammish admins")
		return
	}
	role := "admin"
	u := &User{}
	err = s.db.QueryRow(r.Context(),
		`insert into users (email, name, password_hash, role) values ($1, $2, $3, $4)
		 returning id, email, name, role, created_at`,
		email, strings.TrimSpace(req.Name), hash, role,
	).Scan(&u.ID, &u.Email, &u.Name, &u.Role, &u.CreatedAt)
	var pgErr *pgconn.PgError
	if errors.As(err, &pgErr) && pgErr.Code == "23505" {
		writeError(w, http.StatusConflict, "an account with this email already exists")
		return
	}
	if err != nil {
		s.fail(w, err)
		return
	}
	token, err := s.createSession(r.Context(), u.ID, "web", webSessionTTL)
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusCreated, authResponse{Token: token, User: u})
}

func (s *server) handleLogin(w http.ResponseWriter, r *http.Request) {
	var req struct {
		Email    string `json:"email"`
		Password string `json:"password"`
	}
	if !decode(w, r, &req) {
		return
	}
	u := &User{}
	var hash string
	err := s.db.QueryRow(r.Context(),
		`select id, email, name, role, created_at, password_hash from users where email = $1`,
		strings.ToLower(strings.TrimSpace(req.Email)),
	).Scan(&u.ID, &u.Email, &u.Name, &u.Role, &u.CreatedAt, &hash)
	if errors.Is(err, pgx.ErrNoRows) || (err == nil && !verifyPassword(req.Password, hash)) {
		writeError(w, http.StatusUnauthorized, "wrong email or password")
		return
	}
	if err != nil {
		s.fail(w, err)
		return
	}
	token, err := s.createSession(r.Context(), u.ID, "web", webSessionTTL)
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, authResponse{Token: token, User: u})
}

func (s *server) handleLogout(w http.ResponseWriter, r *http.Request) {
	token, _ := bearer(r)
	if _, err := s.db.Exec(r.Context(), `delete from sessions where token_hash = $1`, hashToken(token)); err != nil {
		s.fail(w, err)
		return
	}
	w.WriteHeader(http.StatusNoContent)
}

func (s *server) createSession(ctx context.Context, userID int64, client string, ttl time.Duration) (string, error) {
	token, hash := newToken()
	_, err := s.db.Exec(ctx,
		`insert into sessions (token_hash, user_id, client, expires_at) values ($1, $2, $3, $4)`,
		hash, userID, client, time.Now().Add(ttl))
	return token, err
}

func bearer(r *http.Request) (string, bool) {
	return strings.CutPrefix(r.Header.Get("Authorization"), "Bearer ")
}

// authed rejects requests without a valid session and puts the user in the
// request context.
func (s *server) authed(next http.HandlerFunc) http.HandlerFunc {
	return func(w http.ResponseWriter, r *http.Request) {
		token, ok := bearer(r)
		if !ok || token == "" {
			writeError(w, http.StatusUnauthorized, "sign in required")
			return
		}
		u := &User{}
		err := s.db.QueryRow(r.Context(),
			`select u.id, u.email, u.name, u.role, u.created_at
			   from sessions s join users u on u.id = s.user_id
			  where s.token_hash = $1 and s.expires_at > now()`,
			hashToken(token),
		).Scan(&u.ID, &u.Email, &u.Name, &u.Role, &u.CreatedAt)
		if errors.Is(err, pgx.ErrNoRows) {
			writeError(w, http.StatusUnauthorized, "session expired, sign in again")
			return
		}
		if err != nil {
			s.fail(w, err)
			return
		}
		next(w, r.WithContext(context.WithValue(r.Context(), ctxKey{}, u)))
	}
}

func (s *server) admin(next http.HandlerFunc) http.HandlerFunc {
	return s.authed(func(w http.ResponseWriter, r *http.Request) {
		if !userFrom(r.Context()).IsAdmin() {
			writeError(w, http.StatusForbidden, "admin only")
			return
		}
		next(w, r)
	})
}
