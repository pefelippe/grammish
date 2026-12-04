// Command api is the Grammish backend: accounts, provider settings, the
// /v1/check endpoint the desktop app calls, usage metering and admin.
package main

import (
	"context"
	"log"
	"net/http"
	"os"
	"strings"
	"time"

	"github.com/jackc/pgx/v5/pgxpool"
)

type config struct {
	addr        string
	databaseURL string
	webURL      string // public URL of the web dashboard, used in device links
	webOrigins  []string
	adminEmails map[string]bool
	encKey      string
}

type server struct {
	cfg     config
	db      *pgxpool.Pool
	sealer  *sealer
	limiter *limiter
}

func loadConfig() config {
	webURL := strings.TrimRight(env("GRAMMISH_WEB_URL", "http://localhost:3000"), "/")
	c := config{
		addr:        env("GRAMMISH_ADDR", ":8787"),
		databaseURL: env("DATABASE_URL", "postgres://grammish:grammish@localhost:5432/grammish?sslmode=disable"),
		webURL:      webURL,
		webOrigins:  splitList(env("GRAMMISH_WEB_ORIGINS", webURL)),
		adminEmails: map[string]bool{},
		encKey:      os.Getenv("GRAMMISH_ENCRYPTION_KEY"),
	}
	for _, e := range splitList(os.Getenv("GRAMMISH_ADMIN_EMAILS")) {
		c.adminEmails[strings.ToLower(e)] = true
	}
	return c
}

func main() {
	cfg := loadConfig()
	seal, err := newSealer(cfg.encKey)
	if err != nil {
		log.Fatal(err)
	}
	ctx := context.Background()
	db, err := openDB(ctx, cfg.databaseURL)
	if err != nil {
		log.Fatal(err)
	}
	defer db.Close()
	if err := migrate(ctx, db); err != nil {
		log.Fatalf("migrate: %v", err)
	}

	s := &server{cfg: cfg, db: db, sealer: seal, limiter: newLimiter(30, 10)}
	log.Printf("grammish api listening on %s (web %s)", cfg.addr, cfg.webURL)
	srv := &http.Server{Addr: cfg.addr, Handler: s.routes(), ReadHeaderTimeout: 10 * time.Second}
	log.Fatal(srv.ListenAndServe())
}

func (s *server) routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, _ *http.Request) { w.Write([]byte("ok")) })

	// Accounts
	mux.HandleFunc("POST /v1/auth/signup", s.handleSignup)
	mux.HandleFunc("POST /v1/auth/login", s.handleLogin)
	mux.HandleFunc("POST /v1/auth/logout", s.authed(s.handleLogout))

	// Desktop sign-in through the browser
	mux.HandleFunc("POST /v1/device/start", s.handleDeviceStart)
	mux.HandleFunc("POST /v1/device/token", s.handleDeviceToken)
	mux.HandleFunc("POST /v1/device/approve", s.authed(s.handleDeviceApprove))

	// Signed-in user
	mux.HandleFunc("GET /v1/me", s.authed(s.handleMe))
	mux.HandleFunc("PUT /v1/me/settings", s.authed(s.handlePutSettings))
	mux.HandleFunc("GET /v1/me/api-keys", s.authed(s.handleListKeys))
	mux.HandleFunc("PUT /v1/me/api-keys/{provider}", s.authed(s.handlePutKey))
	mux.HandleFunc("DELETE /v1/me/api-keys/{provider}", s.authed(s.handleDeleteKey))
	mux.HandleFunc("GET /v1/me/usage", s.authed(s.handleMyUsage))
	mux.HandleFunc("GET /v1/providers", s.authed(s.handleProviders))
	mux.HandleFunc("POST /v1/check", s.authed(s.handleCheck))

	// Admin
	mux.HandleFunc("GET /v1/admin/users", s.admin(s.handleAdminUsers))
	mux.HandleFunc("PUT /v1/admin/users/{id}/role", s.admin(s.handleAdminSetRole))
	mux.HandleFunc("GET /v1/admin/usage", s.admin(s.handleAdminUsage))
	mux.HandleFunc("GET /v1/admin/providers", s.admin(s.handleAdminProviders))
	mux.HandleFunc("PUT /v1/admin/providers/{name}", s.admin(s.handleAdminPutProvider))
	mux.HandleFunc("PUT /v1/admin/default-provider", s.admin(s.handleAdminSetDefaultProvider))

	return cors(s.cfg.webOrigins, mux)
}

func (s *server) fail(w http.ResponseWriter, err error) {
	log.Printf("internal error: %v", err)
	writeError(w, http.StatusInternalServerError, "internal error")
}

func env(key, def string) string {
	if v := os.Getenv(key); v != "" {
		return v
	}
	return def
}

func getenv(key string) string { return os.Getenv(key) }

func splitList(s string) []string {
	var out []string
	for _, p := range strings.Split(s, ",") {
		if p = strings.TrimSpace(p); p != "" {
			out = append(out, p)
		}
	}
	return out
}
