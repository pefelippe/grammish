package main

import (
	"context"
	"encoding/json"
	"fmt"

	"github.com/anthropics/anthropic-sdk-go/v2"
	"github.com/anthropics/anthropic-sdk-go/v2/option"
)

const systemPrompt = `You are the checking engine of an English writing assistant that runs while the user types in any app (chat, email, documents).

You receive the text of the field the user is typing in. Return the corrections worth showing, as JSON matching the schema.

Rules:
- Only check English text. If the text is not English, return no suggestions.
- "original" must be copied exactly, character for character, from the input, and be as short as possible while still unambiguous (usually the wrong word or a short phrase, not the whole sentence).
- List suggestions in the order they appear in the text. Never overlap two suggestions.
- "type": spelling (typos), grammar (agreement, tense, articles, prepositions, punctuation), clarity (wordy or confusing phrasing), tone (too blunt, too casual or too stiff for the context).
- Keep the author's voice. Do not rewrite text that is already correct, and do not flag informal style that fits a chat message.
- The last word may still be in progress: do not flag an incomplete final word.
- "explanation": one short sentence, plain language, addressed to the author.
- Return at most 15 suggestions, most important first if you must choose.`

// suggestionSchema is the structured-output schema the model must follow.
var suggestionSchema = map[string]any{
	"type":                 "object",
	"additionalProperties": false,
	"required":             []string{"suggestions"},
	"properties": map[string]any{
		"suggestions": map[string]any{
			"type": "array",
			"items": map[string]any{
				"type":                 "object",
				"additionalProperties": false,
				"required":             []string{"original", "replacement", "type", "explanation"},
				"properties": map[string]any{
					"original":    map[string]any{"type": "string"},
					"replacement": map[string]any{"type": "string"},
					"type":        map[string]any{"type": "string", "enum": []string{"spelling", "grammar", "clarity", "tone"}},
					"explanation": map[string]any{"type": "string"},
				},
			},
		},
	},
}

type AnthropicProvider struct {
	client anthropic.Client
	model  string
}

// NewAnthropicProvider uses apiKey when given, otherwise the SDK's default
// credential chain (ANTHROPIC_API_KEY, `ant auth login` profile...).
func NewAnthropicProvider(apiKey, model string) *AnthropicProvider {
	var opts []option.RequestOption
	if apiKey != "" {
		opts = append(opts, option.WithAPIKey(apiKey))
	}
	return &AnthropicProvider{client: anthropic.NewClient(opts...), model: model}
}

func (p *AnthropicProvider) Name() string { return "anthropic" }

func (p *AnthropicProvider) Check(ctx context.Context, text string) ([]RawSuggestion, error) {
	resp, err := p.client.Beta.Messages.New(ctx, anthropic.BetaMessageNewParams{
		Model:     p.model,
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
		return nil, fmt.Errorf("anthropic: %w", err)
	}
	switch resp.StopReason {
	case anthropic.BetaStopReasonRefusal:
		return nil, nil
	case anthropic.BetaStopReasonMaxTokens:
		return nil, fmt.Errorf("anthropic: response hit max_tokens")
	}
	for _, block := range resp.Content {
		if b, ok := block.AsAny().(anthropic.BetaTextBlock); ok {
			var out struct {
				Suggestions []RawSuggestion `json:"suggestions"`
			}
			if err := json.Unmarshal([]byte(b.Text), &out); err != nil {
				return nil, fmt.Errorf("anthropic: bad JSON: %w", err)
			}
			return out.Suggestions, nil
		}
	}
	return nil, fmt.Errorf("anthropic: no text block in response")
}
