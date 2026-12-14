use anyhow::{bail, Context};
use brex_core::models::AiProviderKind;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiChatMessage {
    pub role: String,
    pub content: String,
}

#[derive(Debug, Clone)]
pub struct LocalModelOffer {
    pub name: &'static str,
    pub download_url: &'static str,
    pub expected_sha256: &'static str,
    pub expected_size_bytes: u64,
}

pub const DEFAULT_LOCAL_MODEL: LocalModelOffer = LocalModelOffer {
    name: "Qwen3-1.7B-Q4_K_M.gguf",
    download_url: "https://huggingface.co/unsloth/Qwen3-1.7B-GGUF/resolve/d7f544eead698dbd1f15126ef60b45a1e1933222/Qwen3-1.7B-Q4_K_M.gguf",
    expected_sha256: "b139949c5bd74937ad8ed8c8cf3d9ffb1e99c866c823204dc42c0d91fa181897",
    expected_size_bytes: 1_107_409_472,
};

pub struct AiClient {
    http: reqwest::Client,
}

impl Default for AiClient {
    fn default() -> Self {
        Self::new()
    }
}

impl AiClient {
    pub fn new() -> Self {
        let http = reqwest::Client::builder()
            .timeout(std::time::Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { http }
    }

    pub fn get_endpoint_base(provider: AiProviderKind, local_server_url: Option<&str>) -> String {
        match provider {
            AiProviderKind::Anthropic => "https://api.anthropic.com/v1/".to_string(),
            AiProviderKind::OpenAi => "https://api.openai.com/v1/".to_string(),
            AiProviderKind::Gemini => "https://generativelanguage.googleapis.com/v1beta/".to_string(),
            AiProviderKind::OpenRouter => "https://openrouter.ai/api/v1/".to_string(),
            AiProviderKind::Ollama => "http://127.0.0.1:11434/v1/".to_string(),
            AiProviderKind::LmStudio => "http://127.0.0.1:1234/v1/".to_string(),
            AiProviderKind::Local => local_server_url
                .map(str::trim)
                .filter(|s| {
                    let low = s.to_ascii_lowercase();
                    low.starts_with("http://") || low.starts_with("https://")
                })
                .unwrap_or("http://127.0.0.1:8090/v1/")
                .to_string(),
        }
    }

    pub fn get_default_model(provider: AiProviderKind) -> &'static str {
        match provider {
            AiProviderKind::Anthropic => "claude-haiku-4-5",
            AiProviderKind::OpenAi => "gpt-4o-mini",
            AiProviderKind::Gemini => "gemini-2.5-flash",
            AiProviderKind::OpenRouter => "google/gemini-2.5-flash",
            AiProviderKind::Ollama => "qwen3:1.7b",
            AiProviderKind::LmStudio => "local-model",
            AiProviderKind::Local => "qwen3-1.7b",
        }
    }

    fn sanitize_error_text(raw: &str) -> String {
        let mut out = String::with_capacity(raw.len());
        let bytes = raw.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            let rest = &raw[i..];
            let lower = rest.to_ascii_lowercase();
            let prefix_len = if lower.starts_with("bearer ") {
                Some(7usize)
            } else if rest.starts_with("sk-ant-") || rest.starts_with("sk-") || rest.starts_with("AIza") {
                Some(0usize)
            } else {
                None
            };
            if let Some(pfx) = prefix_len {
                if pfx > 0 {
                    out.push_str(&rest[..pfx]);
                    i += pfx;
                }
                while i < bytes.len() && !bytes[i].is_ascii_whitespace() && !matches!(bytes[i], b'"' | b'\'' | b',' | b'}' | b')') {
                    i += 1;
                }
                out.push_str("[REDACTED]");
                continue;
            }
            if let Some(ch) = rest.chars().next() {
                out.push(ch);
                i += ch.len_utf8();
            } else {
                break;
            }
        }
        out
    }

    fn format_provider_error(status: u16, raw_body: &str) -> String {
        if let Ok(val) = serde_json::from_str::<Value>(raw_body.trim()) {
            let err_obj = if let Some(arr) = val.as_array() {
                arr.first().unwrap_or(&val)
            } else {
                &val
            };
            if let Some(msg) = err_obj
                .get("error")
                .and_then(|e| e.get("message"))
                .and_then(|m| m.as_str())
                .or_else(|| err_obj.get("message").and_then(|m| m.as_str()))
            {
                return format!("Provider error ({status}): {}", Self::sanitize_error_text(msg.trim()));
            }
        }
        let snippet: String = Self::sanitize_error_text(raw_body.trim()).chars().take(240).collect();
        if snippet.is_empty() {
            format!("Provider returned HTTP {status}.")
        } else {
            format!("Provider returned HTTP {status}: {snippet}")
        }
    }

    pub async fn discover_local_models(
        &self,
        provider: AiProviderKind,
        local_server_url: Option<&str>,
    ) -> Vec<String> {
        let mut models = Vec::new();
        let probe_dur = std::time::Duration::from_millis(350);
        if provider == AiProviderKind::Ollama {
            let fut = self
                .http
                .get("http://127.0.0.1:11434/api/tags")
                .timeout(probe_dur)
                .send();
            if let Ok(Ok(resp)) = tokio::time::timeout(probe_dur, fut).await {
                if resp.status().is_success() {
                    if let Ok(doc) = resp.json::<Value>().await {
                        if let Some(arr) = doc.get("models").and_then(|v| v.as_array()) {
                            for m in arr {
                                if let Some(n) = m.get("name").and_then(|x| x.as_str()) {
                                    models.push(n.to_string());
                                }
                            }
                        }
                    }
                }
            }
        } else if matches!(provider, AiProviderKind::LmStudio | AiProviderKind::Local) {
            let base = Self::get_endpoint_base(provider, local_server_url);
            let url = format!("{}/models", base.trim_end_matches('/'));
            let fut = self.http.get(url).timeout(probe_dur).send();
            if let Ok(Ok(resp)) = tokio::time::timeout(probe_dur, fut).await {
                if resp.status().is_success() {
                    if let Ok(doc) = resp.json::<Value>().await {
                        if let Some(arr) = doc.get("data").and_then(|v| v.as_array()) {
                            for m in arr {
                                if let Some(id) = m.get("id").and_then(|x| x.as_str()) {
                                    models.push(id.to_string());
                                }
                            }
                        }
                    }
                }
            }
        }
        models
    }

    pub async fn test_connection(
        &self,
        provider: AiProviderKind,
        api_key: Option<&str>,
        model: &str,
        local_endpoint: Option<&str>,
    ) -> anyhow::Result<String> {
        if matches!(
            provider,
            AiProviderKind::Ollama | AiProviderKind::LmStudio | AiProviderKind::Local
        ) {
            let discovered = self.discover_local_models(provider, local_endpoint).await;
            if !discovered.is_empty() {
                return Ok(format!(
                    "Connected to {} ({} model{} ready: {}).",
                    provider.display_name(),
                    discovered.len(),
                    if discovered.len() == 1 { "" } else { "s" },
                    discovered[0]
                ));
            }
            if provider == AiProviderKind::Local {
                return Ok("Built-in Offline Analyzer ready (no local HTTP server running; offline page analysis active).".to_string());
            }
        }

        let effective_model = if model.trim().is_empty() {
            Self::get_default_model(provider)
        } else {
            model.trim()
        };
        let reply = self
            .stream_chat(
                provider,
                api_key,
                effective_model,
                "Reply briefly with OK.",
                &[AiChatMessage {
                    role: "user".to_string(),
                    content: "Reply OK.".to_string(),
                }],
                local_endpoint,
                |_| {},
            )
            .await?;
        if reply.trim().is_empty() {
            bail!("{} connected but returned an empty test reply.", provider.display_name());
        }
        Ok(format!(
            "{} connected cleanly (model: {effective_model}).",
            provider.display_name()
        ))
    }

    pub async fn stream_chat<F>(
        &self,
        provider: AiProviderKind,
        api_key: Option<&str>,
        model: &str,
        system_prompt: &str,
        messages: &[AiChatMessage],
        local_endpoint: Option<&str>,
        mut on_delta: F,
    ) -> anyhow::Result<String>
    where
        F: FnMut(&str) + Send,
    {
        if matches!(
            provider,
            AiProviderKind::Anthropic
                | AiProviderKind::OpenAi
                | AiProviderKind::Gemini
                | AiProviderKind::OpenRouter
        ) && api_key.map(str::trim).unwrap_or("").is_empty()
        {
            bail!(
                "No API key is saved for {}. Add one in Settings › AI.",
                provider.display_name()
            );
        }

        let req = self.build_request(
            provider,
            api_key,
            model,
            system_prompt,
            messages,
            local_endpoint,
        )?;
        let req = if provider == AiProviderKind::Local {
            req.timeout(std::time::Duration::from_millis(250))
        } else {
            req
        };
        let mut resp = if provider == AiProviderKind::Local {
            match tokio::time::timeout(std::time::Duration::from_millis(300), req.send()).await {
                Ok(Ok(r)) => r,
                _ => return Ok(Self::local_offline_reply(messages)),
            }
        } else {
            match req.send().await {
                Ok(r) => r,
                Err(e) => {
                    return Err(e).context("Failed to connect to AI provider");
                }
            }
        };
        if !resp.status().is_success() {
            let code = resp.status().as_u16();
            let err_body = resp.text().await.unwrap_or_default();
            bail!("{}", Self::format_provider_error(code, &err_body));
        }

        let is_sse = resp
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|ct| ct.to_ascii_lowercase().contains("text/event-stream"))
            .unwrap_or(true);

        if !is_sse {
            let raw_body = resp.text().await.unwrap_or_default();
            if let Some(parsed) = Self::extract_full_json_reply(provider, &raw_body) {
                on_delta(&parsed);
                return Ok(parsed);
            }
            let mut full = String::new();
            for line in raw_body.lines() {
                Self::process_sse_line(provider, line.trim_end_matches('\r'), &mut full, &mut on_delta);
            }
            return Ok(full);
        }

        let mut full = String::new();
        let mut raw_buf: Vec<u8> = Vec::new();
        while let Some(chunk) = resp.chunk().await? {
            raw_buf.extend_from_slice(&chunk);
            while let Some(pos) = raw_buf.iter().position(|&b| b == b'\n') {
                let line_bytes: Vec<u8> = raw_buf.drain(..=pos).collect();
                let raw_line = String::from_utf8_lossy(&line_bytes)
                    .trim_end_matches(|c| c == '\r' || c == '\n')
                    .to_string();
                Self::process_sse_line(provider, &raw_line, &mut full, &mut on_delta);
            }
        }
        if !raw_buf.is_empty() {
            let tail = String::from_utf8_lossy(&raw_buf)
                .trim_end_matches(|c| c == '\r' || c == '\n')
                .to_string();
            if !tail.trim_start().starts_with("data:") && full.is_empty() {
                if let Some(parsed) = Self::extract_full_json_reply(provider, &tail) {
                    on_delta(&parsed);
                    return Ok(parsed);
                }
            }
            Self::process_sse_line(provider, &tail, &mut full, &mut on_delta);
        }
        Ok(full)
    }

    fn process_sse_line<F>(provider: AiProviderKind, raw_line: &str, full: &mut String, on_delta: &mut F)
    where
        F: FnMut(&str),
    {
        if let Some(payload) = raw_line.strip_prefix("data:") {
            let trimmed = payload.trim();
            if trimmed.is_empty() || trimmed == "[DONE]" {
                return;
            }
            if let Some(delta) = Self::extract_sse_delta(provider, trimmed) {
                if !delta.is_empty() {
                    on_delta(&delta);
                    full.push_str(&delta);
                }
            }
        }
    }

    pub fn local_offline_reply(messages: &[AiChatMessage]) -> String {
        let last_user = messages
            .iter()
            .rev()
            .find(|m| m.role == "user")
            .map(|m| m.content.as_str())
            .unwrap_or("");
        let (page_body, user_question) = if let Some(idx) = last_user.find("<PAGE_CONTENT>") {
            let after_start = &last_user[idx + "<PAGE_CONTENT>".len()..];
            if let Some(end_idx) = after_start.find("</PAGE_CONTENT>") {
                let body = after_start[..end_idx].trim();
                let q = after_start[end_idx + "</PAGE_CONTENT>".len()..].trim();
                (body, q)
            } else {
                (after_start.trim(), last_user)
            }
        } else if let Some(idx) = last_user.find("<PAGE_") {
            if let Some(gt) = last_user[idx..].find('>') {
                let tag = &last_user[idx + 1..idx + gt];
                let close_tag = format!("</{tag}>");
                let after_start = &last_user[idx + gt + 1..];
                if let Some(end_idx) = after_start.find(&close_tag) {
                    let body = after_start[..end_idx].trim();
                    let rest = &after_start[end_idx + close_tag.len()..];
                    let q = rest
                        .split("My request is:")
                        .nth(1)
                        .unwrap_or(rest)
                        .trim();
                    (body, q)
                } else {
                    (after_start.trim(), last_user)
                }
            } else {
                ("", last_user)
            }
        } else {
            ("", last_user)
        };

        let clean_lines: Vec<&str> = page_body
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && l.len() > 4)
            .take(12)
            .collect();

        if clean_lines.is_empty() {
            return format!(
                "Built-in Workspace Assistant ready (no remote API server needed).\n\nPrompt received: \"{}\"\n• Tip: Open any webpage tab to summarize or query its live text, or configure Gemini / OpenAI / Anthropic / Ollama in the provider bar above.",
                user_question.lines().last().unwrap_or("Hello").trim()
            );
        }

        let words: usize = page_body.split_whitespace().count();
        let preview = clean_lines
            .iter()
            .take(5)
            .map(|l| format!("• {}", l.chars().take(160).collect::<String>()))
            .collect::<Vec<_>>()
            .join("\n");
        let q_lower = user_question.to_ascii_lowercase();
        let relevant: Vec<String> = if q_lower.contains("summarize") || q_lower.trim().is_empty() {
            Vec::new()
        } else {
            let terms: Vec<&str> = q_lower
                .split(|c: char| !c.is_alphanumeric())
                .filter(|w| w.len() >= 3)
                .collect();
            page_body
                .split(|c| c == '.' || c == '\n')
                .map(str::trim)
                .filter(|s| s.len() > 16 && terms.iter().any(|t| s.to_ascii_lowercase().contains(t)))
                .take(4)
                .map(|s| format!("• {}", s.chars().take(180).collect::<String>()))
                .collect()
        };

        if !relevant.is_empty() {
            format!(
                "Matches from current page ({words} words analyzed on-device):\n{}\n\nTip: Switch to Gemini, OpenAI, Anthropic, or Ollama above for generative reasoning.",
                relevant.join("\n")
            )
        } else {
            format!(
                "Page Summary ({words} words extracted):\n{preview}\n\n(Running built-in on-device analyzer — add a Gemini/OpenAI/Anthropic key above or start Ollama/LM Studio for generative answers.)"
            )
        }
    }

    pub fn extract_full_json_reply(provider: AiProviderKind, raw_json: &str) -> Option<String> {
        let root: Value = serde_json::from_str(raw_json.trim()).ok()?;
        match provider {
            AiProviderKind::Anthropic => root
                .get("content")?
                .as_array()?
                .iter()
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
                .into_non_empty(),
            AiProviderKind::Gemini => root
                .get("candidates")?
                .as_array()?
                .first()?
                .get("content")?
                .get("parts")?
                .as_array()?
                .iter()
                .filter(|p| p.get("thought").and_then(|t| t.as_bool()) != Some(true))
                .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                .collect::<Vec<_>>()
                .join("")
                .into_non_empty(),
            _ => root
                .get("choices")?
                .as_array()?
                .first()?
                .get("message")?
                .get("content")?
                .as_str()
                .map(str::to_string)
                .and_then(|s| s.into_non_empty()),
        }
    }

    fn build_request(
        &self,
        provider: AiProviderKind,
        api_key: Option<&str>,
        model: &str,
        system_prompt: &str,
        messages: &[AiChatMessage],
        local_endpoint: Option<&str>,
    ) -> anyhow::Result<reqwest::RequestBuilder> {
        let base = Self::get_endpoint_base(provider, local_endpoint);
        let base_trimmed = base.trim_end_matches('/');

        match provider {
            AiProviderKind::Anthropic => {
                let body = json!({
                    "model": model,
                    "max_tokens": 2048,
                    "stream": true,
                    "system": system_prompt,
                    "messages": messages,
                });
                Ok(self
                    .http
                    .post(format!("{base_trimmed}/messages"))
                    .header("x-api-key", api_key.unwrap_or(""))
                    .header("anthropic-version", "2023-06-01")
                    .json(&body))
            }
            AiProviderKind::Gemini => {
                let normalized_model = model.trim().strip_prefix("models/").unwrap_or(model.trim());
                let encoded_model: String =
                    url::form_urlencoded::byte_serialize(normalized_model.as_bytes()).collect();
                let encoded_key: String =
                    url::form_urlencoded::byte_serialize(api_key.unwrap_or("").trim().as_bytes())
                        .collect();
                let url = format!(
                    "{base_trimmed}/models/{encoded_model}:streamGenerateContent?alt=sse&key={encoded_key}"
                );
                let contents: Vec<Value> = messages
                    .iter()
                    .map(|m| {
                        json!({
                            "role": if m.role == "assistant" { "model" } else { "user" },
                            "parts": [{ "text": m.content }],
                        })
                    })
                    .collect();
                let body = json!({
                    "systemInstruction": { "parts": [{ "text": system_prompt }] },
                    "contents": contents,
                    "generationConfig": { "temperature": 0.2 },
                });
                Ok(self.http.post(url).json(&body))
            }
            _ => {
                let mut chat_msgs = vec![json!({ "role": "system", "content": system_prompt })];
                for m in messages {
                    chat_msgs.push(json!({ "role": m.role, "content": m.content }));
                }
                let body = json!({
                    "model": model,
                    "stream": true,
                    "max_tokens": 2048,
                    "messages": chat_msgs,
                });
                let mut req = self
                    .http
                    .post(format!("{base_trimmed}/chat/completions"))
                    .json(&body);
                if let Some(k) = api_key.filter(|s| !s.trim().is_empty()) {
                    req = req.bearer_auth(k.trim());
                }
                if provider == AiProviderKind::OpenRouter {
                    req = req
                        .header("HTTP-Referer", "https://searchbrowser.app")
                        .header("X-Title", "Brexzen Search");
                }
                Ok(req)
            }
        }
    }

    pub fn extract_sse_delta(provider: AiProviderKind, json_payload: &str) -> Option<String> {
        let root: Value = serde_json::from_str(json_payload).ok()?;
        match provider {
            AiProviderKind::Anthropic => {
                if root.get("type")?.as_str()? == "content_block_delta" {
                    return root
                        .get("delta")?
                        .get("text")?
                        .as_str()
                        .map(str::to_string);
                }
                None
            }
            AiProviderKind::Gemini => {
                let cands = root.get("candidates")?.as_array()?;
                let parts = cands.first()?.get("content")?.get("parts")?.as_array()?;
                let combined: String = parts
                    .iter()
                    .filter(|p| p.get("thought").and_then(|t| t.as_bool()) != Some(true))
                    .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
                    .collect();
                combined.into_non_empty()
            }
            _ => {
                let choices = root.get("choices")?.as_array()?;
                choices
                    .first()?
                    .get("delta")?
                    .get("content")?
                    .as_str()
                    .map(str::to_string)
            }
        }
    }
}

trait IntoNonEmpty {
    fn into_non_empty(self) -> Option<String>;
}

impl IntoNonEmpty for String {
    fn into_non_empty(self) -> Option<String> {
        if self.trim().is_empty() {
            None
        } else {
            Some(self)
        }
    }
}
