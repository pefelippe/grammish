package main

import (
	"context"
	"encoding/json"
	"fmt"

	"github.com/anthropics/anthropic-sdk-go/v2"
	"github.com/anthropics/anthropic-sdk-go/v2/option"
)

type AnthropicProvider struct {
	client anthropic.Client
}

// NewAnthropicProvider uses apiKey when given, otherwise the SDK's default
// credential chain (ANTHROPIC_API_KEY, `ant auth login` profile...).
func NewAnthropicProvider(apiKey string) *AnthropicProvider {
	var opts []option.RequestOption
	if apiKey != "" {
		opts = append(opts, option.WithAPIKey(apiKey))
	}
	return &AnthropicProvider{client: anthropic.NewClient(opts...)}
}

func (p *AnthropicProvider) Check(ctx context.Context, model, text string) ([]RawSuggestion, Usage, error) {
	resp, err := p.client.Beta.Messages.New(ctx, anthropic.BetaMessageNewParams{
		Model:     model,
		MaxTokens: 4096,
		System: []anthropic.BetaTextBlockParam{{
			Text:         systemPrompt,
			CacheControl: anthropic.NewBetaCacheControlEphemeralParam(),
		}},
		Messages: []anthropic.BetaMessageParam{
			anthropic.NewBetaUserMessage(anthropic.NewBetaTextBlock(text)),
		},
		OutputConfig: anthropic.BetaOutputConfigParam{
			// Low effort keeps latency down while the user types.
			Effort: anthropic.BetaOutputConfigEffortLow,
			Format: anthropic.BetaJSONOutputFormatParam{Schema: suggestionSchema},
		},
		// If a safety classifier declines, the server retries on a fallback
		// model inside the same call.
		Fallbacks: anthropic.BetaFallbacksParamOfDefault(),
		Betas:     []anthropic.AnthropicBeta{anthropic.AnthropicBetaServerSideFallback2026_07_01},
	})
	if err != nil {
		return nil, Usage{}, fmt.Errorf("anthropic: %w", err)
	}
	usage := Usage{
		InputTokens:  int(resp.Usage.InputTokens + resp.Usage.CacheReadInputTokens + resp.Usage.CacheCreationInputTokens),
		OutputTokens: int(resp.Usage.OutputTokens),
	}
	switch resp.StopReason {
	case anthropic.BetaStopReasonRefusal:
		return nil, usage, nil
	case anthropic.BetaStopReasonMaxTokens:
		return nil, usage, fmt.Errorf("anthropic: response hit max_tokens")
	}
	for _, block := range resp.Content {
		if b, ok := block.AsAny().(anthropic.BetaTextBlock); ok {
			s, err := parseSuggestions(b.Text)
			return s, usage, err
		}
	}
	return nil, usage, fmt.Errorf("anthropic: no text block in response")
}

func parseSuggestions(raw string) ([]RawSuggestion, error) {
	var out struct {
		Suggestions []RawSuggestion `json:"suggestions"`
	}
	if err := json.Unmarshal([]byte(raw), &out); err != nil {
		return nil, fmt.Errorf("bad JSON from model: %w", err)
	}
	return out.Suggestions, nil
}
