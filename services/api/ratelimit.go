package main

import (
	"sync"
	"time"

	"golang.org/x/time/rate"
)

// limiter is a per-user token bucket, so a runaway client cannot burn
// through the LLM budget. In-memory: fine for a single API instance.
type limiter struct {
	mu      sync.Mutex
	perUser map[int64]*entry
	every   time.Duration
	burst   int
}

type entry struct {
	lim  *rate.Limiter
	seen time.Time
}

func newLimiter(perMinute, burst int) *limiter {
	l := &limiter{perUser: map[int64]*entry{}, every: time.Minute / time.Duration(perMinute), burst: burst}
	go l.gc()
	return l
}

func (l *limiter) allow(userID int64) bool {
	l.mu.Lock()
	defer l.mu.Unlock()
	e, ok := l.perUser[userID]
	if !ok {
		e = &entry{lim: rate.NewLimiter(rate.Every(l.every), l.burst)}
		l.perUser[userID] = e
	}
	e.seen = time.Now()
	return e.lim.Allow()
}

func (l *limiter) gc() {
	for range time.Tick(10 * time.Minute) {
		l.mu.Lock()
		for id, e := range l.perUser {
			if time.Since(e.seen) > 10*time.Minute {
				delete(l.perUser, id)
			}
		}
		l.mu.Unlock()
	}
}
