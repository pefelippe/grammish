package main

import (
	"context"
	"strings"
	"unicode/utf8"
)

// MaxTextChars caps how much text one check may send to a provider.
const MaxTextChars = 6000

// Kind classifies a suggestion. Values match the provider JSON schema enum.
type Kind string

const (
	KindSpelling Kind = "spelling"
	KindGrammar  Kind = "grammar"
	KindClarity  Kind = "clarity"
	KindTone     Kind = "tone"
)

// RawSuggestion is what a provider returns: no offsets, because models are
// unreliable at counting characters. Offsets are resolved server-side.
type RawSuggestion struct {
	Original    string `json:"original"`
	Replacement string `json:"replacement"`
	Kind        Kind   `json:"type"`
	Explanation string `json:"explanation"`
}

// Suggestion is what the API returns to clients. Start and End are offsets in
// UTF-16 code units, the unit Windows UI Automation and JavaScript strings use.
type Suggestion struct {
	ID          int    `json:"id"`
	Start       int    `json:"start"`
	End         int    `json:"end"`
	Original    string `json:"original"`
	Replacement string `json:"replacement"`
	Kind        Kind   `json:"type"`
	Explanation string `json:"explanation"`
}

// Usage is the token count of one provider call.
type Usage struct {
	InputTokens  int
	OutputTokens int
}

// Provider is one LLM backend (Anthropic, OpenAI, Gemini).
type Provider interface {
	Check(ctx context.Context, model, text string) ([]RawSuggestion, Usage, error)
}

// resolveOffsets locates each raw suggestion in text. Providers are told to
// list suggestions in order of appearance, so each search starts where the
// previous match ended; if that fails it falls back to searching from the
// start. Suggestions whose original text is not found, or that change
// nothing, are dropped.
func resolveOffsets(text string, raw []RawSuggestion) []Suggestion {
	out := make([]Suggestion, 0, len(raw))
	cursor := 0 // byte offset
	for _, r := range raw {
		if r.Original == "" || r.Original == r.Replacement {
			continue
		}
		idx := strings.Index(text[cursor:], r.Original)
		if idx >= 0 {
			idx += cursor
		} else if idx = strings.Index(text, r.Original); idx < 0 {
			continue
		}
		end := idx + len(r.Original)
		if overlaps(out, text, idx, end) {
			continue
		}
		out = append(out, Suggestion{
			ID:          len(out),
			Start:       utf16Len(text[:idx]),
			End:         utf16Len(text[:end]),
			Original:    r.Original,
			Replacement: r.Replacement,
			Kind:        r.Kind,
			Explanation: r.Explanation,
		})
		cursor = end
	}
	return out
}

func overlaps(existing []Suggestion, text string, start, end int) bool {
	s, e := utf16Len(text[:start]), utf16Len(text[:end])
	for _, x := range existing {
		if s < x.End && x.Start < e {
			return true
		}
	}
	return false
}

func utf16Len(s string) int {
	n := 0
	for _, r := range s {
		if r >= 0x10000 {
			n += 2
		} else {
			n++
		}
	}
	return n
}

// truncate keeps at most MaxTextChars runes, cut at a rune boundary.
func truncate(s string) string {
	if utf8.RuneCountInString(s) <= MaxTextChars {
		return s
	}
	i, n := 0, 0
	for i < len(s) && n < MaxTextChars {
		_, size := utf8.DecodeRuneInString(s[i:])
		i += size
		n++
	}
	return s[:i]
}
