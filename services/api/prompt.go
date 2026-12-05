package main

import (
	"context"
	_ "embed"
	"errors"
	"fmt"
	"strings"
)

// The rules live in prompts/*.md so they can be read and edited as prose.

//go:embed prompts/check.md
var checkPrompt string

//go:embed prompts/rewrite.md
var rewritePrompt string

// Tones the author can pick.
var Tones = []string{"neutral", "formal", "casual"}

func validTone(t string) bool {
	for _, x := range Tones {
		if x == t {
			return true
		}
	}
	return false
}

// GenRequest is one structured-output call, provider-agnostic.
type GenRequest struct {
	Model      string
	System     string
	User       string
	SchemaName string
	Schema     map[string]any
	MaxTokens  int
}

// Usage is the token count of one provider call.
type Usage struct {
	InputTokens  int
	OutputTokens int
}

// Provider is one LLM backend (Anthropic, OpenAI, Gemini). Generate returns
// the model's JSON text, which matches req.Schema.
type Provider interface {
	Generate(ctx context.Context, req GenRequest) (string, Usage, error)
}

// errRefused means the provider declined to answer (safety filter).
var errRefused = errors.New("provider declined the request")

// userMessage wraps the author's text with its context. The system prompt
// stays identical across calls so it can be cached.
// Languages Grammish checks, and the ones it explains in.
var (
	textLanguages    = []string{"auto", "en", "pt-BR"}
	explainLanguages = []string{"en", "pt-BR"}
)

func userMessage(lang, explainIn, tone, app, text string) string {
	return fmt.Sprintf("<language>%s</language>\n<explain_in>%s</explain_in>\n<target_tone>%s</target_tone>\n<app>%s</app>\n<text>\n%s\n</text>",
		lang, explainIn, tone, escapeTags(app), escapeTags(text))
}

// escapeTags stops the author's text from closing our wrapper tags.
func escapeTags(s string) string {
	return strings.NewReplacer("</text>", "<\\/text>", "</app>", "<\\/app>", "</target_tone>", "<\\/target_tone>",
		"</language>", "<\\/language>", "</explain_in>", "<\\/explain_in>").Replace(s)
}

// suggestionSchema is the structured-output schema for checks.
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

// rewriteSchema is the structured-output schema for rewrites.
var rewriteSchema = map[string]any{
	"type":                 "object",
	"additionalProperties": false,
	"required":             []string{"rewrite", "summary"},
	"properties": map[string]any{
		"rewrite": map[string]any{"type": "string"},
		"summary": map[string]any{"type": "string"},
	},
}
