package main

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
