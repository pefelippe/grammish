// Command api is the Grammish backend: the /v1/check and /v1/rewrite
// endpoints the desktop app calls, provider routing, usage metering and the
// admin panel. The app needs no account: each install gets a token.
package main

import (
	"context"
	"log"
	"net/http"
	"os"
	"strconv"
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
	dailyLimit  int // free checks per install per day on the service's keys; 0 = no limit
}

var trustProxy = os.Getenv("GRAMMISH_TRUST_PROXY") == "1"

type server struct {
	cfg            config
	db             *pgxpool.Pool
	sealer         *sealer
	limiter        *limiter // checks per install
	installLimiter *limiter // new installs per IP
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
		dailyLimit:  500,
	}
	if v, err := strconv.Atoi(os.Getenv("GRAMMISH_DAILY_LIMIT")); err == nil {
		c.dailyLimit = v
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

	s := &server{cfg: cfg, db: db, sealer: seal, limiter: newLimiter(30, 10), installLimiter: newLimiter(1, 10)}
	log.Printf("grammish api listening on %s (web %s)", cfg.addr, cfg.webURL)
	srv := &http.Server{Addr: cfg.addr, Handler: s.routes(), ReadHeaderTimeout: 10 * time.Second}
	log.Fatal(srv.ListenAndServe())
}

func (s *server) routes() http.Handler {
	mux := http.NewServeMux()
	mux.HandleFunc("GET /healthz", func(w http.ResponseWriter, _ *http.Request) { w.Write([]byte("ok")) })

	// Desktop app: anonymous installs, no accounts
	mux.HandleFunc("POST /v1/installs", s.handleCreateInstall)
	mux.HandleFunc("GET /v1/providers", s.handleProviders)
	mux.HandleFunc("POST /v1/check", s.installed(s.handleCheck))
	mux.HandleFunc("POST /v1/rewrite", s.installed(s.handleRewrite))

	// Admin panel (the only accounts left)
	mux.HandleFunc("POST /v1/auth/signup", s.handleSignup)
	mux.HandleFunc("POST /v1/auth/login", s.handleLogin)
	mux.HandleFunc("POST /v1/auth/logout", s.authed(s.handleLogout))
	mux.HandleFunc("GET /v1/me", s.authed(s.handleMe))

	// Admin
	mux.HandleFunc("GET /v1/admin/usage", s.admin(s.handleAdminUsage))
	mux.HandleFunc("GET /v1/admin/providers", s.admin(s.handleAdminProviders))
	mux.HandleFunc("PUT /v1/admin/providers/{name}", s.admin(s.handleAdminPutProvider))
	mux.HandleFunc("POST /v1/admin/providers/{name}/test", s.admin(s.handleAdminTestProvider))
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
