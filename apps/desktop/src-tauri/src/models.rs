//! Lists the models a person's own key can use, straight from the provider,
//! so Settings can offer them in a select. The key goes only to its provider.

use serde_json::Value;
use std::time::Duration;

#[tauri::command]
pub async fn list_models(provider: String, key: String) -> Result<Vec<String>, String> {
    let key = key.trim();
    if key.is_empty() {
        return Err("No key.".into());
    }
    let http = reqwest::Client::builder().timeout(Duration::from_secs(15)).build().map_err(|e| e.to_string())?;
    let req = match provider.as_str() {
        "anthropic" => http
            .get("https://api.anthropic.com/v1/models?limit=100")
            .header("x-api-key", key)
            .header("anthropic-version", "2023-06-01"),
        "openai" => http.get("https://api.openai.com/v1/models").bearer_auth(key),
        "gemini" => http
            .get("https://generativelanguage.googleapis.com/v1beta/models?pageSize=200")
            .header("x-goog-api-key", key),
        _ => return Err("Unknown provider.".into()),
    };
    let resp = req.send().await.map_err(|e| format!("Couldn't reach the provider: {e}"))?;
    let status = resp.status();
    if status == reqwest::StatusCode::UNAUTHORIZED || status == reqwest::StatusCode::FORBIDDEN {
        return Err("The provider didn't accept this key.".into());
    }
    if !status.is_success() {
        return Err(format!("The provider answered {status}."));
    }
    let body: Value = resp.json().await.map_err(|e| e.to_string())?;
    Ok(pick_models(&provider, &body))
}

/// The chat models in a provider's list, newest names first.
fn pick_models(provider: &str, body: &Value) -> Vec<String> {
    let items = |field: &str| body[field].as_array().cloned().unwrap_or_default();
    let mut ids: Vec<String> = match provider {
        // Anthropic lists newest first already.
        "anthropic" => return items("data").iter().filter_map(|m| m["id"].as_str().map(String::from)).collect(),
        "openai" => items("data")
            .iter()
            .filter_map(|m| m["id"].as_str())
            .filter(|id| id.starts_with("gpt-") || id.starts_with('o'))
            .filter(|id| !["audio", "realtime", "tts", "transcribe", "image", "search", "embedding", "moderation"].iter().any(|w| id.contains(w)))
            .map(String::from)
            .collect(),
        "gemini" => items("models")
            .iter()
            .filter(|m| m["supportedGenerationMethods"].as_array().is_some_and(|a| a.iter().any(|x| x == "generateContent")))
            .filter_map(|m| m["name"].as_str())
            .map(|n| n.trim_start_matches("models/").to_string())
            .filter(|id| id.starts_with("gemini"))
            .collect(),
        _ => Vec::new(),
    };
    ids.sort_by(|a, b| b.cmp(a));
    ids.dedup();
    ids
}

#[cfg(test)]
mod tests {
    use super::pick_models;
    use serde_json::json;

    #[test]
    fn keeps_chat_models_only() {
        let openai = json!({"data": [{"id": "gpt-5"}, {"id": "gpt-4o-audio-preview"}, {"id": "text-embedding-3"}, {"id": "o4-mini"}, {"id": "dall-e-3"}]});
        assert_eq!(pick_models("openai", &openai), vec!["o4-mini", "gpt-5"]);
        let gemini = json!({"models": [
            {"name": "models/gemini-2.5-flash", "supportedGenerationMethods": ["generateContent"]},
            {"name": "models/text-embedding-004", "supportedGenerationMethods": ["embedContent"]}
        ]});
        assert_eq!(pick_models("gemini", &gemini), vec!["gemini-2.5-flash"]);
        let anthropic = json!({"data": [{"id": "claude-b"}, {"id": "claude-a"}]});
        assert_eq!(pick_models("anthropic", &anthropic), vec!["claude-b", "claude-a"]);
    }
}
