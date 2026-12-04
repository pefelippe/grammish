package main

import (
	"errors"
	"net/http"
	"strings"
	"time"

	"github.com/jackc/pgx/v5"
)

const deviceCodeTTL = 10 * time.Minute

// handleDeviceStart is called by the desktop app (no auth). It returns a
// secret device code the app keeps, and a short user code shown in the
// browser page the app opens.
func (s *server) handleDeviceStart(w http.ResponseWriter, r *http.Request) {
	deviceCode, hash := newToken()
	userCode := newUserCode()
	if _, err := s.db.Exec(r.Context(),
		`insert into device_codes (device_code_hash, user_code, expires_at) values ($1, $2, $3)`,
		hash, userCode, time.Now().Add(deviceCodeTTL)); err != nil {
		s.fail(w, err)
		return
	}
	// Opportunistic cleanup of old codes.
	s.db.Exec(r.Context(), `delete from device_codes where expires_at < now() - interval '1 hour'`)

	writeJSON(w, http.StatusOK, map[string]any{
		"device_code":      deviceCode,
		"user_code":        userCode,
		"verification_url": s.cfg.webURL + "/device?code=" + userCode,
		"interval":         2,
		"expires_in":       int(deviceCodeTTL.Seconds()),
	})
}

// handleDeviceToken is polled by the desktop app until the user approves.
func (s *server) handleDeviceToken(w http.ResponseWriter, r *http.Request) {
	var req struct {
		DeviceCode string `json:"device_code"`
	}
	if !decode(w, r, &req) {
		return
	}
	hash := hashToken(req.DeviceCode)
	var userID *int64
	var expires time.Time
	err := s.db.QueryRow(r.Context(),
		`select user_id, expires_at from device_codes where device_code_hash = $1`, hash,
	).Scan(&userID, &expires)
	if errors.Is(err, pgx.ErrNoRows) || (err == nil && time.Now().After(expires)) {
		writeJSON(w, http.StatusOK, map[string]string{"status": "expired"})
		return
	}
	if err != nil {
		s.fail(w, err)
		return
	}
	if userID == nil {
		writeJSON(w, http.StatusOK, map[string]string{"status": "pending"})
		return
	}
	// Approved: the code is single-use.
	tag, err := s.db.Exec(r.Context(), `delete from device_codes where device_code_hash = $1`, hash)
	if err != nil {
		s.fail(w, err)
		return
	}
	if tag.RowsAffected() == 0 { // another poll won the race
		writeJSON(w, http.StatusOK, map[string]string{"status": "expired"})
		return
	}
	token, err := s.createSession(r.Context(), *userID, "desktop", desktopSessionTTL)
	if err != nil {
		s.fail(w, err)
		return
	}
	writeJSON(w, http.StatusOK, map[string]string{"status": "approved", "token": token})
}

// handleDeviceApprove is called by the signed-in web user on /device.
func (s *server) handleDeviceApprove(w http.ResponseWriter, r *http.Request) {
	var req struct {
		UserCode string `json:"user_code"`
	}
	if !decode(w, r, &req) {
		return
	}
	code := strings.ToUpper(strings.TrimSpace(req.UserCode))
	tag, err := s.db.Exec(r.Context(),
		`update device_codes set user_id = $1
		  where user_code = $2 and user_id is null and expires_at > now()`,
		userFrom(r.Context()).ID, code)
	if err != nil {
		s.fail(w, err)
		return
	}
	if tag.RowsAffected() == 0 {
		writeError(w, http.StatusNotFound, "code not found or expired; start the sign-in again from the app")
		return
	}
	w.WriteHeader(http.StatusNoContent)
}
