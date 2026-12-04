package main

import (
	"context"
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

func (p *AnthropicProvider) Generate(ctx context.Context, req GenRequest) (string, Usage, error) {
	resp, err := p.client.Beta.Messages.New(ctx, anthropic.BetaMessageNewParams{
		Model:     req.Model,
		MaxTokens: int64(req.MaxTokens),
		System: []anthropic.BetaTextBlockParam{{
			Text:         req.System,
			CacheControl: anthropic.NewBetaCacheControlEphemeralParam(),
		}},
		Messages: []anthropic.BetaMessageParam{
			anthropic.NewBetaUserMessage(anthropic.NewBetaTextBlock(req.User)),
		},
		OutputConfig: anthropic.BetaOutputConfigParam{
			// Low effort keeps latency down while the user types.
			Effort: anthropic.BetaOutputConfigEffortLow,
			Format: anthropic.BetaJSONOutputFormatParam{Schema: req.Schema},
		},
		// If a safety classifier declines, the server retries on a fallback
		// model inside the same call.
		Fallbacks: anthropic.BetaFallbacksParamOfDefault(),
		Betas:     []anthropic.AnthropicBeta{anthropic.AnthropicBetaServerSideFallback2026_07_01},
	})
	if err != nil {
		return "", Usage{}, fmt.Errorf("anthropic: %w", err)
	}
	usage := Usage{
		InputTokens:  int(resp.Usage.InputTokens + resp.Usage.CacheReadInputTokens + resp.Usage.CacheCreationInputTokens),
		OutputTokens: int(resp.Usage.OutputTokens),
	}
	switch resp.StopReason {
	case anthropic.BetaStopReasonRefusal:
		return "", usage, errRefused
	case anthropic.BetaStopReasonMaxTokens:
		return "", usage, fmt.Errorf("anthropic: response hit max_tokens")
	}
	for _, block := range resp.Content {
		if b, ok := block.AsAny().(anthropic.BetaTextBlock); ok {
			return b.Text, usage, nil
		}
	}
	return "", usage, fmt.Errorf("anthropic: no text block in response")
}
