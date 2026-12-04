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

// route is everything needed to run one check for one user.
type route struct {
	provider    string
	model       string
	apiKey      string
	byok        bool
	inputPrice  float64
	outputPrice float64
}

// resolveRoute picks the user's provider and model (or the defaults) and the
// key to use: the user's own key if they stored one, else the house key.
func (s *server) resolveRoute(ctx context.Context, userID int64) (*route, error) {
	var userProvider *string
	var userModel string
	err := s.db.QueryRow(ctx, `select provider, model from user_settings where user_id = $1`, userID).
		Scan(&userProvider, &userModel)
	if err != nil && !errors.Is(err, pgx.ErrNoRows) {
		return nil, err
	}

	var defaultProvider string
	if err := s.db.QueryRow(ctx, `select value from app_settings where key = 'default_provider'`).Scan(&defaultProvider); err != nil {
		return nil, err
	}

	name := defaultProvider
	if userProvider != nil && *userProvider != "" {
		name = *userProvider
	}

	rt := &route{provider: name}
	var enabled bool
	var houseKey []byte
	err = s.db.QueryRow(ctx,
		`select enabled, default_model, api_key_enc, input_price, output_price from providers where name = $1`, name,
	).Scan(&enabled, &rt.model, &houseKey, &rt.inputPrice, &rt.outputPrice)
	if err != nil {
		return nil, fmt.Errorf("load provider %s: %w", name, err)
	}
	if !enabled {
		return nil, fmt.Errorf("provider %s is disabled", name)
	}
	if userProvider != nil && *userProvider == name && userModel != "" {
		rt.model = userModel
	}

	var userKey []byte
	err = s.db.QueryRow(ctx, `select key_enc from user_api_keys where user_id = $1 and provider = $2`, userID, name).Scan(&userKey)
	switch {
	case err == nil:
		rt.apiKey, err = s.sealer.open(userKey)
		if err != nil {
			return nil, fmt.Errorf("decrypt user key: %w", err)
		}
		rt.byok = true
	case errors.Is(err, pgx.ErrNoRows):
		if houseKey != nil {
			if rt.apiKey, err = s.sealer.open(houseKey); err != nil {
				return nil, fmt.Errorf("decrypt house key: %w", err)
			}
		} else {
			rt.apiKey = os.Getenv(envKeyFallback[name])
		}
	default:
		return nil, err
	}
	return rt, nil
}

// cost estimates the USD cost of one call; zero when the user's key paid.
func (rt *route) cost(u Usage) float64 {
	if rt.byok {
		return 0
	}
	return (float64(u.InputTokens)*rt.inputPrice + float64(u.OutputTokens)*rt.outputPrice) / 1e6
}
