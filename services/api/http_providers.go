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

func (p *OpenAIProvider) Generate(ctx context.Context, req GenRequest) (string, Usage, error) {
	body := map[string]any{
		"model": req.Model,
		"messages": []map[string]string{
			{"role": "system", "content": req.System},
			{"role": "user", "content": req.User},
		},
		"max_completion_tokens": req.MaxTokens,
		"response_format": map[string]any{
			"type": "json_schema",
			"json_schema": map[string]any{
				"name":   req.SchemaName,
				"strict": true,
				"schema": req.Schema,
			},
		},
	}
	var resp struct {
		Choices []struct {
			Message struct {
				Content string `json:"content"`
				Refusal string `json:"refusal"`
			} `json:"message"`
			FinishReason string `json:"finish_reason"`
		} `json:"choices"`
		Usage struct {
			PromptTokens     int `json:"prompt_tokens"`
			CompletionTokens int `json:"completion_tokens"`
		} `json:"usage"`
	}
	headers := map[string]string{"Authorization": "Bearer " + p.apiKey}
	if err := postJSON(ctx, "https://api.openai.com/v1/chat/completions", headers, body, &resp); err != nil {
		return "", Usage{}, fmt.Errorf("openai: %w", err)
	}
	usage := Usage{InputTokens: resp.Usage.PromptTokens, OutputTokens: resp.Usage.CompletionTokens}
	if len(resp.Choices) == 0 {
		return "", usage, fmt.Errorf("openai: no choices")
	}
	c := resp.Choices[0]
	if c.Message.Refusal != "" {
		return "", usage, errRefused
	}
	if c.FinishReason == "length" {
		return "", usage, fmt.Errorf("openai: response hit max tokens")
	}
	return c.Message.Content, usage, nil
}

// GeminiProvider calls generateContent with a JSON response schema.
type GeminiProvider struct{ apiKey string }

func (p *GeminiProvider) Generate(ctx context.Context, req GenRequest) (string, Usage, error) {
	body := map[string]any{
		"systemInstruction": map[string]any{"parts": []map[string]string{{"text": req.System}}},
		"contents":          []map[string]any{{"role": "user", "parts": []map[string]string{{"text": req.User}}}},
		"generationConfig": map[string]any{
			"responseMimeType":   "application/json",
			"responseJsonSchema": req.Schema,
			"maxOutputTokens":    req.MaxTokens,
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
		PromptFeedback struct {
			BlockReason string `json:"blockReason"`
		} `json:"promptFeedback"`
		UsageMetadata struct {
			PromptTokenCount     int `json:"promptTokenCount"`
			CandidatesTokenCount int `json:"candidatesTokenCount"`
		} `json:"usageMetadata"`
	}
	url := "https://generativelanguage.googleapis.com/v1beta/models/" + req.Model + ":generateContent"
	if err := postJSON(ctx, url, map[string]string{"x-goog-api-key": p.apiKey}, body, &resp); err != nil {
		return "", Usage{}, fmt.Errorf("gemini: %w", err)
	}
	usage := Usage{InputTokens: resp.UsageMetadata.PromptTokenCount, OutputTokens: resp.UsageMetadata.CandidatesTokenCount}
	if resp.PromptFeedback.BlockReason != "" || len(resp.Candidates) == 0 {
		return "", usage, errRefused
	}
	c := resp.Candidates[0]
	if c.FinishReason == "MAX_TOKENS" {
		return "", usage, fmt.Errorf("gemini: response hit max tokens")
	}
	if c.FinishReason == "SAFETY" || len(c.Content.Parts) == 0 {
		return "", usage, errRefused
	}
	return c.Content.Parts[0].Text, usage, nil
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
