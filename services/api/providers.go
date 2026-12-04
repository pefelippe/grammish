package main

import (
	"context"
	"errors"
	"fmt"
	"os"

	"github.com/jackc/pgx/v5"
)

// ProviderNames lists the providers the API knows how to call.
var ProviderNames = []string{"anthropic", "openai", "gemini"}

// envKeyFallback is used when the admin has not stored a house key.
var envKeyFallback = map[string]string{
	"anthropic": "ANTHROPIC_API_KEY",
	"openai":    "OPENAI_API_KEY",
	"gemini":    "GEMINI_API_KEY",
}

func newProvider(name, apiKey string) (Provider, error) {
	switch name {
	case "anthropic":
		// With no key, the Anthropic SDK falls back to its own credential
		// chain (e.g. an `ant auth login` profile), which is handy in dev.
		return NewAnthropicProvider(apiKey), nil
	case "openai":
		if apiKey == "" {
			return nil, errNoKey
		}
		return &OpenAIProvider{apiKey: apiKey}, nil
	case "gemini":
		if apiKey == "" {
			return nil, errNoKey
		}
		return &GeminiProvider{apiKey: apiKey}, nil
	}
	return nil, fmt.Errorf("unknown provider %q", name)
}

// providerFactory is swapped out in tests.
var providerFactory = newProvider

var errNoKey = errors.New("provider has no API key configured")

// route is everything needed to run one call.
type route struct {
	provider    string
	model       string
	apiKey      string
	byok        bool // the person's own key, sent with the request and never stored
	inputPrice  float64
	outputPrice float64
}

// routeRequest is what the desktop app asks for: all optional.
type routeRequest struct {
	Provider string // "" = the admin's default provider
	Model    string // "" = that provider's default model
	OwnKey   string // the person's own API key for that provider
}

// resolveRoute picks the provider and model the app asked for (or the
// defaults) and the key to use: the person's own key if sent, else the
// service key saved in the admin panel, else the environment variable.
func (s *server) resolveRoute(ctx context.Context, req routeRequest) (*route, error) {
	name := req.Provider
	if name == "" {
		if err := s.db.QueryRow(ctx, `select value from app_settings where key = 'default_provider'`).Scan(&name); err != nil {
			return nil, err
		}
	}
	rt := &route{provider: name}
	var enabled bool
	var houseKey []byte
	err := s.db.QueryRow(ctx,
		`select enabled, default_model, api_key_enc, input_price, output_price from providers where name = $1`, name,
	).Scan(&enabled, &rt.model, &houseKey, &rt.inputPrice, &rt.outputPrice)
	if errors.Is(err, pgx.ErrNoRows) {
		return nil, errUnknownProvider
	}
	if err != nil {
		return nil, fmt.Errorf("load provider %s: %w", name, err)
	}
	if req.Model != "" {
		rt.model = req.Model
	}
	if req.OwnKey != "" {
		rt.apiKey, rt.byok = req.OwnKey, true
		return rt, nil // the person pays: allowed even if the admin disabled the provider
	}
	if !enabled {
		return nil, fmt.Errorf("%s is not available without your own API key", name)
	}
	if houseKey != nil {
		if rt.apiKey, err = s.sealer.open(houseKey); err != nil {
			return nil, fmt.Errorf("decrypt house key: %w", err)
		}
	} else {
		rt.apiKey = os.Getenv(envKeyFallback[name])
	}
	return rt, nil
}

var errUnknownProvider = errors.New("unknown provider")

// cost estimates the USD cost of one call; zero when the user's key paid.
func (rt *route) cost(u Usage) float64 {
	if rt.byok {
		return 0
	}
	return (float64(u.InputTokens)*rt.inputPrice + float64(u.OutputTokens)*rt.outputPrice) / 1e6
}
