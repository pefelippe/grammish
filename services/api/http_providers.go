package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"time"
)

var llmHTTP = &http.Client{Timeout: 60 * time.Second}

// OpenAIProvider calls the Chat Completions API with a strict JSON schema.
type OpenAIProvider struct{ apiKey string }

func (p *OpenAIProvider) Check(ctx context.Context, model, text string) ([]RawSuggestion, Usage, error) {
	body := map[string]any{
		"model": model,
		"messages": []map[string]string{
			{"role": "system", "content": systemPrompt},
			{"role": "user", "content": text},
		},
		"response_format": map[string]any{
			"type": "json_schema",
			"json_schema": map[string]any{
				"name":   "suggestions",
				"strict": true,
				"schema": suggestionSchema,
			},
		},
	}
	var resp struct {
		Choices []struct {
			Message struct {
				Content string `json:"content"`
				Refusal string `json:"refusal"`
			} `json:"message"`
		} `json:"choices"`
		Usage struct {
			PromptTokens     int `json:"prompt_tokens"`
			CompletionTokens int `json:"completion_tokens"`
		} `json:"usage"`
	}
	headers := map[string]string{"Authorization": "Bearer " + p.apiKey}
	if err := postJSON(ctx, "https://api.openai.com/v1/chat/completions", headers, body, &resp); err != nil {
		return nil, Usage{}, fmt.Errorf("openai: %w", err)
	}
	usage := Usage{InputTokens: resp.Usage.PromptTokens, OutputTokens: resp.Usage.CompletionTokens}
	if len(resp.Choices) == 0 {
		return nil, usage, fmt.Errorf("openai: no choices")
	}
	msg := resp.Choices[0].Message
	if msg.Refusal != "" {
		return nil, usage, nil
	}
	s, err := parseSuggestions(msg.Content)
	return s, usage, err
}

// GeminiProvider calls generateContent with a JSON response schema.
type GeminiProvider struct{ apiKey string }

func (p *GeminiProvider) Check(ctx context.Context, model, text string) ([]RawSuggestion, Usage, error) {
	body := map[string]any{
		"systemInstruction": map[string]any{"parts": []map[string]string{{"text": systemPrompt}}},
		"contents":          []map[string]any{{"role": "user", "parts": []map[string]string{{"text": text}}}},
		"generationConfig": map[string]any{
			"responseMimeType":   "application/json",
			"responseJsonSchema": suggestionSchema,
		},
	}
	var resp struct {
		Candidates []struct {
			Content struct {
				Parts []struct {
					Text string `json:"text"`
				} `json:"parts"`
			} `json:"content"`
			FinishReason string `json:"finishReason"`
		} `json:"candidates"`
		UsageMetadata struct {
			PromptTokenCount     int `json:"promptTokenCount"`
			CandidatesTokenCount int `json:"candidatesTokenCount"`
		} `json:"usageMetadata"`
	}
	url := "https://generativelanguage.googleapis.com/v1beta/models/" + model + ":generateContent"
	if err := postJSON(ctx, url, map[string]string{"x-goog-api-key": p.apiKey}, body, &resp); err != nil {
		return nil, Usage{}, fmt.Errorf("gemini: %w", err)
	}
	usage := Usage{InputTokens: resp.UsageMetadata.PromptTokenCount, OutputTokens: resp.UsageMetadata.CandidatesTokenCount}
	if len(resp.Candidates) == 0 || len(resp.Candidates[0].Content.Parts) == 0 {
		return nil, usage, nil // blocked by safety settings or empty
	}
	s, err := parseSuggestions(resp.Candidates[0].Content.Parts[0].Text)
	return s, usage, err
}

func postJSON(ctx context.Context, url string, headers map[string]string, body, out any) error {
	b, err := json.Marshal(body)
	if err != nil {
		return err
	}
	req, err := http.NewRequestWithContext(ctx, http.MethodPost, url, bytes.NewReader(b))
	if err != nil {
		return err
	}
	req.Header.Set("Content-Type", "application/json")
	for k, v := range headers {
		req.Header.Set(k, v)
	}
	resp, err := llmHTTP.Do(req)
	if err != nil {
		return err
	}
	defer resp.Body.Close()
	data, _ := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
	if resp.StatusCode >= 300 {
		return fmt.Errorf("HTTP %d: %.300s", resp.StatusCode, data)
	}
	return json.Unmarshal(data, out)
}
