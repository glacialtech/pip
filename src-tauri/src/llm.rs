use crate::providers::{
    by_id, clear_provider_error, mark_provider_error, needs_key, normalize_model_id,
    record_provider_usage,
};
use futures_util::StreamExt;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

fn join_url(base: &str, path: &str) -> String {
    if base.is_empty() {
        return String::new();
    }
    format!(
        "{}/{}",
        base.trim_end_matches('/'),
        path.trim_start_matches('/')
    )
}

fn text_of(content: &Value) -> String {
    match content {
        Value::String(s) => s.clone(),
        Value::Array(parts) => parts
            .iter()
            .filter(|p| p.get("type").and_then(|v| v.as_str()) == Some("text"))
            .filter_map(|p| p.get("text").and_then(|v| v.as_str()))
            .collect::<Vec<_>>()
            .join(" "),
        other => other.as_str().unwrap_or("").to_string(),
    }
}

fn image_model(
    cfg: &Value,
    provider: &str,
    model: &str,
    messages: &[Value],
) -> Result<String, String> {
    let has_images = messages.iter().any(|m| {
        m.get("content")
            .and_then(|v| v.as_array())
            .map(|parts| parts.iter().any(|p| p["type"] == "image_url"))
            .unwrap_or(false)
    });
    if has_images {
        crate::providers::vision_model_for(cfg, provider, model)
    } else {
        Ok(normalize_model_id(provider, model))
    }
}

#[cfg(test)]
mod thinking_tests {
    use super::wants_no_thinking;

    #[test]
    fn only_the_clash_of_tools_and_thinking_turns_it_off() {
        assert!(wants_no_thinking("On this model, function tools conflict with the default 'reasoning_effort' in Chat Completions. To disable reasoning in Chat, set 'reasoning_effort' to 'none'."));
        assert!(!wants_no_thinking("Unknown parameter: 'reasoning_effort'."));
        assert!(!wants_no_thinking("Invalid image."));
    }
}

#[cfg(test)]
mod vision_tests {
    use super::*;
    #[test]
    fn the_cache_ends_before_the_looks_that_still_change() {
        let look = |n: u8| json!({ "role": "user", "content": [
            { "type": "text", "text": format!("look {n}") },
            { "type": "image_url", "image_url": { "url": "data:image/jpeg;base64,AAAA" } } ]});
        let mut convo = vec![
            json!({ "role": "system", "content": "s" }), json!({ "role": "user", "content": "play" }),
            look(1), json!({ "role": "assistant", "content": "a" }), look(2),
        ];
        assert_eq!(settled_until(&convo), Some(1));
        convo.push(json!({ "role": "assistant", "content": "b" }));
        convo.push(look(3));
        assert_eq!(settled_until(&convo), Some(3));
        let sent = to_claude_messages(&convo);
        let marked: Vec<&Value> = sent.iter().flat_map(|m| m["content"].as_array().unwrap())
            .filter(|block| block.get("cache_control").is_some()).collect();
        assert_eq!(marked.len(), 1);
        assert_eq!(marked[0]["text"], "a");
        assert_eq!(settled_until(&[json!({ "role": "system", "content": "s" }), look(1)]), None);
        assert_eq!(settled_until(&[json!({ "role": "user", "content": "hi" })]), None);
    }

    #[test]
    fn only_models_that_can_are_told_to_think_less() {
        assert!(brief("xai", "grok-4.5").is_some());
        assert!(brief("openai", "gpt-5").is_some());
        for (provider, model) in [("openai", "gpt-4.1"), ("openai", "gpt-4o"), ("groq", "openai/gpt-oss-120b"), ("local", "x")] {
            assert!(brief(provider, model).is_none(), "{model}");
        }
        NO_EFFORT.lock().push("grok-old".into());
        assert!(brief("xai", "grok-old").is_none());
    }

    #[test]
    fn images_select_vision_without_changing_text_only_turns() {
        let cfg = json!({"api":{"local":{"visionModel":"vision-test"}}});
        let frames = [crate::game::image_message(
            &["data:image/png;base64,one".into()],
            "Look",
        )];
        assert_eq!(
            image_model(&cfg, "local", "text-test", &frames).unwrap(),
            "vision-test"
        );
        assert_eq!(
            image_model(
                &cfg,
                "local",
                "text-test",
                &[json!({"role":"user","content":"hello"})]
            )
            .unwrap(),
            "text-test"
        );
        assert!(
            image_model(&json!({}), "deepseek", "deepseek-chat", &frames)
                .unwrap_err()
                .contains("cannot read screenshots")
        );
    }

    #[test]
    fn assistant_tool_message_uses_null_content_when_empty_and_fallback_catches_400() {
        let call = ToolCall {
            id: "c1".into(),
            name: "windows".into(),
            args: json!({}),
        };
        let msg = assistant_tool_message(&ToolTurn { calls: vec![call], ..Default::default() });
        assert!(msg["content"].is_null());
        assert!(fallback_worthy(
            "Your model API returned 400. Invalid argument"
        ));
        assert!(fallback_worthy("This provider cannot read screenshots."));
    }
}

pub async fn stream_chat(
    cfg: &Value,
    messages: &[Value],
    model: Option<&str>,
    provider_override: Option<&str>,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<String, String> {
    let api = cfg.get("api").cloned().unwrap_or(json!({}));
    let provider = match provider_override {
        Some(p) if by_id(p).is_some() => p.to_string(),
        _ => {
            let pr = api
                .get("provider")
                .and_then(|v| v.as_str())
                .unwrap_or("local");
            if pr != "dynamic" {
                pr.to_string()
            } else {
                "local".to_string()
            }
        }
    };
    let slot = api.get(&provider).cloned().unwrap_or(json!({}));
    let base_url = slot
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            by_id(&provider)
                .map(|p| p.base_url.to_string())
                .unwrap_or_default()
        });
    let api_key = slot
        .get("apiKey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let raw_model = model
        .map(|s| s.to_string())
        .or_else(|| {
            slot.get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
        .or_else(|| by_id(&provider).map(|p| p.model.to_string()))
        .unwrap_or_default();
    let use_model = image_model(cfg, &provider, &raw_model, messages)?;

    if base_url.is_empty() || (needs_key(&provider) && api_key.is_empty()) {
        return mock_stream(messages, cancel, on_delta).await;
    }
    if by_id(&provider).map(|p| p.kind) == Some("anthropic") {
        return stream_anthropic(
            &slot, &base_url, &api_key, messages, &use_model, cancel, on_delta,
        )
        .await;
    }
    stream_openai(
        &slot, &provider, &base_url, &api_key, messages, &use_model, cancel, on_delta,
    )
    .await
}

async fn stream_openai(
    slot: &Value,
    provider: &str,
    base_url: &str,
    api_key: &str,
    messages: &[Value],
    model: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<String, String> {
    let chat_path = slot
        .get("chatPath")
        .and_then(|v| v.as_str())
        .unwrap_or("/chat/completions");
    let endpoint = join_url(base_url, chat_path);
    let use_model = if model.is_empty() {
        "gpt-4o-mini"
    } else {
        model
    };
    let client = reqwest::Client::new();
    let body = json!({ "model": use_model, "stream": true, "messages": messages });

    let mut req = client.post(&endpoint).json(&body);
    if !api_key.is_empty() {
        req = req.bearer_auth(api_key);
    }
    let res = match req.send().await {
        Ok(r) => r,
        Err(err) => {
            if provider == "local" {
                return Err("Can't reach your local model. Is Ollama running? Install it from ollama.com, then run: ollama pull llama3.2".into());
            }
            mark_provider_error(provider, &err.to_string());
            return Err(err.to_string());
        }
    };
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let detail: String = res
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        if provider == "local" && status == 404 {
            return Err(format!(
                "Ollama is up but the model \"{}\" isn't pulled. Run: ollama pull {}",
                use_model, use_model
            ));
        }
        let name = by_id(provider).map(|p| p.name).unwrap_or(provider);
        let credit_re =
            regex::Regex::new(r"(?i)quota|credit|billing|balance|suspended|insufficient").unwrap();
        let err = if (status == 429 || status == 402 || status == 403)
            && credit_re.is_match(&detail)
        {
            format!("Your {} account is out of credits. Add credits with the provider, or pick another model in Settings → Model.", name)
        } else if status == 401 {
            format!(
                "{} rejected your API key. Paste it again in Settings → Model.",
                name
            )
        } else {
            format!("Your model API returned {}. {}", status, detail)
        };
        mark_provider_error(provider, &err);
        return Err(err);
    }
    clear_provider_error(provider);
    let full = read_sse(res, cancel, on_delta, |j| {
        j.pointer("/choices/0/delta/content")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string()
    })
    .await?;
    record_provider_usage(
        provider,
        use_model,
        estimate_chars(messages),
        full.len(),
        true,
    );
    Ok(full)
}

fn to_anthropic_content(content: &Value) -> Value {
    match content {
        Value::String(_) => content.clone(),
        Value::Array(parts) => Value::Array(
            parts
                .iter()
                .map(|part| match part.get("type").and_then(|v| v.as_str()) {
                    Some("text") => json!({ "type": "text", "text": part.get("text").and_then(|v| v.as_str()).unwrap_or("") }),
                    Some("image_url") => {
                        let url = part.pointer("/image_url/url").and_then(|v| v.as_str()).unwrap_or("");
                        if let Some(caps) = regex::Regex::new(r"(?s)^data:(.+?);base64,(.*)$").unwrap().captures(url) {
                            json!({ "type": "image", "source": { "type": "base64", "media_type": caps[1].to_string(), "data": caps[2].to_string() } })
                        } else {
                            json!({ "type": "text", "text": "[image]" })
                        }
                    }
                    _ => json!({ "type": "text", "text": "" }),
                })
                .collect(),
        ),
        other => json!(other.as_str().unwrap_or("")),
    }
}

async fn stream_anthropic(
    slot: &Value,
    base_url: &str,
    api_key: &str,
    messages: &[Value],
    model: &str,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<String, String> {
    let system = messages
        .iter()
        .filter(|m| m.get("role").and_then(|v| v.as_str()) == Some("system"))
        .filter_map(|m| m.get("content").and_then(|v| v.as_str()))
        .collect::<Vec<_>>()
        .join("\n\n");
    let convo: Vec<Value> = messages
        .iter()
        .filter(|m| matches!(m.get("role").and_then(|v| v.as_str()), Some("user" | "assistant")))
        .map(|m| json!({ "role": m.get("role").and_then(|v| v.as_str()).unwrap_or("user"), "content": to_anthropic_content(m.get("content").unwrap_or(&Value::Null)) }))
        .collect();
    let use_model = if model.is_empty() {
        "claude-sonnet-5-6"
    } else {
        model
    };
    let max_tokens = slot
        .get("maxTokens")
        .and_then(|v| v.as_i64())
        .unwrap_or(1024)
        .max(8192);
    let version = slot
        .get("version")
        .and_then(|v| v.as_str())
        .unwrap_or("2023-06-01");
    let mut body =
        json!({ "model": use_model, "max_tokens": max_tokens, "stream": true, "messages": convo });
    if !system.is_empty() {
        body["system"] =
            json!([{ "type": "text", "text": system, "cache_control": { "type": "ephemeral" } }]);
    }
    let base = if base_url.is_empty() {
        "https://api.anthropic.com"
    } else {
        base_url
    };
    let client = reqwest::Client::new();
    let res = client
        .post(join_url(base, "/v1/messages"))
        .header("x-api-key", api_key)
        .header("anthropic-version", version)
        .json(&body)
        .send()
        .await
        .map_err(|e| {
            mark_provider_error("anthropic", &e.to_string());
            e.to_string()
        })?;
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let detail: String = res
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(300)
            .collect();
        let credit_re =
            regex::Regex::new(r"(?i)credit balance|billing|quota|insufficient|suspended").unwrap();
        let err = if credit_re.is_match(&detail) {
            "Your Claude account is out of credits. Add credits at console.anthropic.com, or pick another model in Settings → Model.".to_string()
        } else if status == 401 {
            "Claude rejected your API key. Paste it again in Settings → Model.".to_string()
        } else {
            format!("Claude API returned {}. {}", status, detail)
        };
        mark_provider_error("anthropic", &err);
        return Err(err);
    }
    clear_provider_error("anthropic");
    let full = read_sse(res, cancel, on_delta, |j| {
        if j.get("type").and_then(|v| v.as_str()) == Some("content_block_delta")
            && j.pointer("/delta/type").and_then(|v| v.as_str()) == Some("text_delta")
        {
            j.pointer("/delta/text")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string()
        } else {
            String::new()
        }
    })
    .await?;
    record_provider_usage(
        "anthropic",
        use_model,
        estimate_chars(messages),
        full.len(),
        true,
    );
    Ok(full)
}

async fn read_sse<F>(
    res: reqwest::Response,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
    pick: F,
) -> Result<String, String>
where
    F: Fn(&Value) -> String,
{
    let mut full = String::new();
    read_sse_events(res, cancel, |j| {
        let piece = pick(j);
        if !piece.is_empty() {
            full.push_str(&piece);
            on_delta(&piece);
        }
    })
    .await?;
    Ok(full)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SseEnd {
    Done,
    Eof,
    Cancelled,
}

async fn read_sse_events<F>(
    res: reqwest::Response,
    cancel: &AtomicBool,
    mut on_json: F,
) -> Result<SseEnd, String>
where
    F: FnMut(&Value),
{
    let mut stream = res.bytes_stream();
    let mut decoder = SseDecoder::default();
    loop {
        let next = tokio::select! {
            chunk = stream.next() => chunk,
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(SseEnd::Cancelled);
                }
                continue;
            }
        };
        let Some(chunk) = next else {
            decoder.finish(&mut on_json);
            return Ok(SseEnd::Eof);
        };
        let bytes = chunk.map_err(|e| e.to_string())?;
        if decoder.push(&bytes, &mut on_json) {
            return Ok(SseEnd::Done);
        }
    }
}

#[derive(Default)]
struct SseDecoder {
    buffer: Vec<u8>,
}

impl SseDecoder {
    fn push<F>(&mut self, chunk: &[u8], on_json: &mut F) -> bool
    where
        F: FnMut(&Value),
    {
        self.buffer.extend_from_slice(chunk);
        while let Some(end) = self.buffer.iter().position(|b| *b == b'\n') {
            let mut line: Vec<u8> = self.buffer.drain(..=end).collect();
            line.pop();
            if line.last() == Some(&b'\r') {
                line.pop();
            }
            if process_sse_data_line(&line, on_json) {
                return true;
            }
        }
        false
    }

    fn finish<F>(&mut self, on_json: &mut F) -> bool
    where
        F: FnMut(&Value),
    {
        if self.buffer.is_empty() {
            return false;
        }
        let mut line = std::mem::take(&mut self.buffer);
        if line.last() == Some(&b'\r') {
            line.pop();
        }
        process_sse_data_line(&line, on_json)
    }
}

async fn mock_stream(
    messages: &[Value],
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
) -> Result<String, String> {
    let last_user = messages
        .iter()
        .rev()
        .find(|m| m.get("role").and_then(|v| v.as_str()) == Some("user"));
    let q = last_user
        .and_then(|m| m.get("content"))
        .map(text_of)
        .unwrap_or_default();
    let q = q.trim();
    let reply = format!(
        "Hey. I'm running in demo mode right now, so this reply is canned. Open Settings → Model and add a key for your provider (or pick Ollama) and I'll actually think. {}",
        if q.is_empty() { "Try saying or typing something.".to_string() } else { format!("You said: \"{}\".", &q.chars().take(160).collect::<String>()) }
    );
    let mut full = String::new();
    for word in reply.split(' ') {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let chunk = if full.is_empty() {
            word.to_string()
        } else {
            format!(" {}", word)
        };
        full.push_str(&chunk);
        on_delta(&chunk);
        tokio::time::sleep(Duration::from_millis(26)).await;
    }
    Ok(full)
}

/// Claude counts the input when an answer starts and the output when it ends.
fn note_claude_usage(kind: &str, event: &Value) {
    let count = |at: &str| event.pointer(at).and_then(Value::as_u64).unwrap_or(0);
    match kind {
        "message_start" => crate::timing::tokens(
            count("/message/usage/input_tokens") + count("/message/usage/cache_creation_input_tokens"),
            count("/message/usage/cache_read_input_tokens"),
            0,
        ),
        "message_delta" => crate::timing::tokens(0, 0, count("/usage/output_tokens")),
        _ => {}
    }
}

/// How long the model may think before it answers. It is always the same model.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Thinking {
    /// As the provider has it.
    Usual,
    /// For the next small step on a screen that did what was expected.
    Brief,
}

/// Models that refused to be told how long to think.
static NO_EFFORT: parking_lot::Mutex<Vec<String>> = parking_lot::const_mutex(Vec::new());

/// Models that only take tools here when they do not think first.
static NO_THINKING: parking_lot::Mutex<Vec<String>> = parking_lot::const_mutex(Vec::new());

pub fn cannot_think(model: &str) -> bool {
    NO_THINKING.lock().iter().any(|known| known == model)
}

/// Whether the error says that tools need the thinking to be off.
fn wants_no_thinking(detail: &str) -> bool {
    detail.contains("reasoning_effort") && detail.contains("'none'") && detail.contains("tools")
}

/// The setting that makes this model think less, as a field of the request.
fn brief(provider: &str, model: &str) -> Option<(&'static str, Value)> {
    if NO_EFFORT.lock().iter().any(|known| known == model) {
        return None;
    }
    let name = model.to_lowercase();
    if cannot_think(model) {
        return None;
    }
    match provider {
        "anthropic" => Some(("output_config", json!({ "effort": "medium" }))),
        "xai" => Some(("reasoning_effort", json!("low"))),
        "openai" if regex::Regex::new(r"^(gpt-[5-9]|o\d)").unwrap().is_match(&name) && !name.contains("chat") => {
            Some(("reasoning_effort", json!("low")))
        }
        _ => None,
    }
}

/// Sends the request. A model that does not know the thinking setting gets it
/// once more without.
async fn send_body(
    request: impl Fn(&Value) -> reqwest::RequestBuilder,
    body: &mut Value,
    setting: Option<&str>,
    cancel: &AtomicBool,
) -> Result<Option<reqwest::Response>, String> {
    let model = body["model"].as_str().unwrap_or("").to_string();
    let has_tools = body.get("tools").is_some();
    if has_tools && cannot_think(&model) {
        body["reasoning_effort"] = json!("none");
    }
    let res = send_cancellable(request(body), cancel).await?;
    let new_openai = has_tools && model.starts_with("gpt-") && !cannot_think(&model);
    match (res, setting) {
        (Some(res), setting) if res.status().as_u16() == 400 && (setting.is_some() || new_openai) => {
            let detail = res.text().await.unwrap_or_default();
            if wants_no_thinking(&detail) {
                NO_THINKING.lock().push(model);
                body["reasoning_effort"] = json!("none");
                return send_cancellable(request(body), cancel).await;
            }
            // Without a setting the same request once more brings the error back to read.
            let Some(key) = setting else { return send_cancellable(request(body), cancel).await };
            // Whatever the reason was, the same request without it gives the true answer.
            if detail.contains("effort") || detail.contains(key) {
                NO_EFFORT.lock().push(body["model"].as_str().unwrap_or("").to_string());
            }
            if let Some(fields) = body.as_object_mut() {
                fields.remove(key);
            }
            send_cancellable(request(body), cancel).await
        }
        (res, _) => Ok(res),
    }
}

/// The message up to which nothing changes any more. Newer looks at the screen are
/// shortened later, so a cache may only end before the last but one.
fn settled_until(messages: &[Value]) -> Option<usize> {
    let mut looks = (0..messages.len()).rev().filter(|&i| crate::computer::has_image(&messages[i]));
    let newest = looks.next()?;
    looks.next().unwrap_or(newest).checked_sub(1).filter(|&i| messages[i]["role"] != "system")
}

/// Names the conversation, so that a provider finds what it has cached. It says
/// nothing about the user.
fn cache_name() -> &'static str {
    static NAME: once_cell::sync::Lazy<String> = once_cell::sync::Lazy::new(|| uuid::Uuid::new_v4().to_string());
    &NAME
}

fn estimate_chars(messages: &[Value]) -> usize {
    messages
        .iter()
        .map(|m| m.get("content").map(|c| text_of(c).len()).unwrap_or(0))
        .sum()
}

pub fn fallback_worthy(msg: &str) -> bool {
    regex::Regex::new(r"(?i)out of credits|insufficient balance|exceeded.*quota|suspended|rejected your API key|can't reach|cannot reach|cannot read screenshots|model_not_found|does not exist|not supported|invalid.*model|returned (5\d\d|429|400|401|402|403|404|413)|fetch failed|ECONN|timed out")
        .unwrap()
        .is_match(msg)
}

#[derive(Debug, Clone)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub args: Value,
}

#[derive(Debug, Clone, Default)]
pub struct ToolTurn {
    pub text: String,
    pub calls: Vec<ToolCall>,
    /// What the provider wants back with this answer on the next request, such
    /// as its reasoning. Nobody else reads it.
    pub carry: Option<Value>,
}

/// Where `ToolTurn::carry` is kept inside a message of the history. It never
/// goes out under this name.
pub const CARRY: &str = "_carry";

pub fn assistant_tool_message(turn: &ToolTurn) -> Value {
    let (text, calls) = (turn.text.as_str(), &turn.calls);
    let tcs: Vec<Value> = calls
        .iter()
        .map(|c| {
            json!({
                "id": c.id,
                "type": "function",
                "function": {
                    "name": c.name,
                    "arguments": c.args.to_string()
                }
            })
        })
        .collect();
    let content = if text.is_empty() && !tcs.is_empty() {
        Value::Null
    } else {
        json!(text)
    };
    let mut message = json!({
        "role": "assistant",
        "content": content,
        "tool_calls": tcs
    });
    if let Some(carry) = &turn.carry {
        message[CARRY] = carry.clone();
    }
    message
}

pub fn tool_result_message(call_id: &str, content: &str) -> Value {
    let clipped: String = content.chars().take(16000).collect();
    json!({
        "role": "tool",
        "tool_call_id": call_id,
        "content": clipped
    })
}

/// One client for all requests, so a step does not start with a new connection.
static CLIENT: once_cell::sync::Lazy<reqwest::Client> = once_cell::sync::Lazy::new(reqwest::Client::new);

async fn send_cancellable(
    req: reqwest::RequestBuilder,
    cancel: &AtomicBool,
) -> Result<Option<reqwest::Response>, String> {
    if cancel.load(Ordering::Relaxed) {
        return Ok(None);
    }
    let send = req.send();
    tokio::pin!(send);
    loop {
        tokio::select! {
            result = &mut send => return result.map(Some).map_err(|e| e.to_string()),
            _ = tokio::time::sleep(Duration::from_millis(50)) => {
                if cancel.load(Ordering::Relaxed) {
                    return Ok(None);
                }
            }
        }
    }
}

fn parse_tool_args(raw: &str) -> Value {
    if raw.trim().is_empty() {
        return json!({});
    }
    serde_json::from_str::<Value>(raw)
        .unwrap_or_else(|_| json!({ "_raw": raw.chars().take(2000).collect::<String>() }))
}

fn tool_call_from_parts(idx: i64, id: &str, name: &str, raw: &str, now_ts: i64) -> ToolCall {
    ToolCall {
        id: if id.is_empty() {
            format!("call_{}_{}", now_ts, idx)
        } else {
            id.to_string()
        },
        name: name.to_string(),
        args: parse_tool_args(raw),
    }
}

fn notify_complete_tool_call(
    idx: i64,
    acc: &std::collections::BTreeMap<i64, (String, String, String)>,
    notified: &mut std::collections::HashSet<i64>,
    now_ts: i64,
    on_call: &mut (dyn FnMut(&ToolCall) + Send),
) {
    if notified.contains(&idx) {
        return;
    }
    let Some((id, name, raw)) = acc.get(&idx) else {
        return;
    };
    let Ok(args) = serde_json::from_str::<Value>(raw) else {
        return;
    };
    if !args.is_object() || name.is_empty() {
        return;
    }
    let call = tool_call_from_parts(idx, id, name, raw, now_ts);
    on_call(&call);
    notified.insert(idx);
}

fn choose_tool_call_index(
    explicit: Option<i64>,
    id: Option<&str>,
    acc: &std::collections::BTreeMap<i64, (String, String, String)>,
    last_unindexed: Option<i64>,
) -> i64 {
    if let Some(idx) = explicit {
        return idx;
    }
    let next_idx = || acc.keys().next_back().map(|idx| idx + 1).unwrap_or(0);
    match id {
        Some(id) => acc
            .iter()
            .find(|(_, (call_id, _, _))| call_id == id)
            .map(|(idx, _)| *idx)
            .unwrap_or_else(next_idx),
        None => last_unindexed.unwrap_or_else(next_idx),
    }
}

fn is_tool_unsupported_status(status: u16, detail: &str) -> bool {
    if status < 400 || status >= 500 {
        return false;
    }
    let re_tool = regex::Regex::new(r"(?i)tool|function").unwrap();
    let re_unsup =
        regex::Regex::new(r"(?i)support|not allowed|unknown|invalid|does not exist").unwrap();
    re_tool.is_match(detail) && re_unsup.is_match(detail)
}

/// Process one complete SSE line. Returns true when the stream's [DONE] marker
/// was received.
fn process_sse_data_line<F>(line: &[u8], on_json: &mut F) -> bool
where
    F: FnMut(&Value),
{
    let line = String::from_utf8_lossy(line);
    let t = line.trim();
    let Some(payload) = t.strip_prefix("data:") else {
        return false;
    };
    let payload = payload.trim();
    if payload == "[DONE]" {
        return true;
    }
    if let Ok(j) = serde_json::from_str::<Value>(payload) {
        on_json(&j);
    }
    false
}

fn to_claude_messages(messages: &[Value]) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let push_blocks = |out: &mut Vec<Value>, role: &str, mut blocks: Vec<Value>| {
        if blocks.is_empty() {
            return;
        }
        if let Some(last) = out.last_mut() {
            if last.get("role").and_then(|v| v.as_str()) == Some(role) {
                if let Some(arr) = last.get_mut("content").and_then(|v| v.as_array_mut()) {
                    arr.append(&mut blocks);
                    return;
                }
            }
        }
        out.push(json!({ "role": role, "content": blocks }));
    };

    let content_to_blocks = |val: &Value| -> Vec<Value> {
        match to_anthropic_content(val) {
            Value::String(s) => {
                if s.is_empty() {
                    Vec::new()
                } else {
                    vec![json!({ "type": "text", "text": s })]
                }
            }
            Value::Array(arr) => arr,
            _ => Vec::new(),
        }
    };

    let settled = settled_until(messages);
    for (index, m) in messages.iter().enumerate() {
        if index > 0 && settled == Some(index - 1) {
            let block = out.last_mut().and_then(|m| m["content"].as_array_mut()).and_then(|blocks| blocks.last_mut());
            if let Some(block) = block {
                block["cache_control"] = json!({ "type": "ephemeral" });
            }
        }
        let role = m.get("role").and_then(|v| v.as_str()).unwrap_or("");
        if role == "system" {
            continue;
        }
        if role == "tool" {
            let tid = m.get("tool_call_id").and_then(|v| v.as_str()).unwrap_or("");
            let content = m.get("content").and_then(|v| v.as_str()).unwrap_or("");
            push_blocks(
                &mut out,
                "user",
                vec![json!({ "type": "tool_result", "tool_use_id": tid, "content": content })],
            );
            continue;
        }
        if role == "assistant" {
            if let Some(tcs) = m.get("tool_calls").and_then(|v| v.as_array()) {
                if !tcs.is_empty() {
                    let mut blks = content_to_blocks(m.get("content").unwrap_or(&Value::Null));
                    for tc in tcs {
                        let id = tc.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        let name = tc
                            .pointer("/function/name")
                            .and_then(|v| v.as_str())
                            .unwrap_or("");
                        let raw_args = tc
                            .pointer("/function/arguments")
                            .and_then(|v| v.as_str())
                            .unwrap_or("{}");
                        blks.push(json!({
                            "type": "tool_use",
                            "id": id,
                            "name": name,
                            "input": parse_tool_args(raw_args)
                        }));
                    }
                    push_blocks(&mut out, "assistant", blks);
                    continue;
                }
            }
        }
        let target_role = if role == "assistant" {
            "assistant"
        } else {
            "user"
        };
        let blks = content_to_blocks(m.get("content").unwrap_or(&Value::Null));
        push_blocks(&mut out, target_role, blks);
    }
    out
}

pub async fn stream_chat_tools_live(
    cfg: &Value,
    messages: &[Value],
    model: Option<&str>,
    provider_override: Option<&str>,
    kit: &crate::tools::Kit,
    thinking: Thinking,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
    on_call: &mut (dyn FnMut(&ToolCall) + Send),
) -> Result<ToolTurn, String> {
    let since = std::time::Instant::now();
    let first = parking_lot::Mutex::new(None);
    let begun = || {
        first.lock().get_or_insert_with(std::time::Instant::now);
    };
    crate::timing::sent(estimate_chars(messages), messages.iter().filter(|m| crate::computer::has_image(m)).count());
    let turn = stream_tools(
        cfg, messages, model, provider_override, kit, thinking, cancel,
        &mut |delta| {
            begun();
            on_delta(delta);
        },
        &mut |call| {
            begun();
            on_call(call);
        },
    )
    .await;
    crate::timing::answered(since, first.into_inner());
    turn
}

#[allow(clippy::too_many_arguments)]
async fn stream_tools(
    cfg: &Value,
    messages: &[Value],
    model: Option<&str>,
    provider_override: Option<&str>,
    kit: &crate::tools::Kit,
    thinking: Thinking,
    cancel: &AtomicBool,
    on_delta: &mut (dyn FnMut(&str) + Send),
    on_call: &mut (dyn FnMut(&ToolCall) + Send),
) -> Result<ToolTurn, String> {
    let api = cfg.get("api").cloned().unwrap_or(json!({}));
    let provider = match provider_override {
        Some(p) if by_id(p).is_some() => p.to_string(),
        _ => {
            let pr = api
                .get("provider")
                .and_then(|v| v.as_str())
                .unwrap_or("local");
            if pr != "dynamic" {
                pr.to_string()
            } else {
                "local".to_string()
            }
        }
    };
    let slot = api.get(&provider).cloned().unwrap_or(json!({}));
    let base_url = slot
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .unwrap_or_else(|| {
            by_id(&provider)
                .map(|p| p.base_url.to_string())
                .unwrap_or_default()
        });
    let api_key = slot
        .get("apiKey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if base_url.is_empty() || (needs_key(&provider) && api_key.is_empty()) {
        return Err("NO_TOOLS: No model is configured for tools".into());
    }
    let raw_model = model
        .map(|s| s.to_string())
        .or_else(|| {
            slot.get("model")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string())
        })
        .or_else(|| by_id(&provider).map(|p| p.model.to_string()))
        .unwrap_or_default();
    let use_model = image_model(cfg, &provider, &raw_model, messages)?;

    if by_id(&provider).map(|p| p.kind) == Some("anthropic") {
        let system = messages
            .iter()
            .filter(|m| m.get("role").and_then(|v| v.as_str()) == Some("system"))
            .filter_map(|m| m.get("content").and_then(|v| v.as_str()))
            .collect::<Vec<_>>()
            .join("\n\n");
        let tools = crate::tools::anthropic_tools(kit.defs());
        // Thinking counts too, and an answer that is cut off loses its call.
        let max_tokens = slot
            .get("maxTokens")
            .and_then(|v| v.as_i64())
            .unwrap_or(1024)
            .max(8192);
        let version = slot
            .get("version")
            .and_then(|v| v.as_str())
            .unwrap_or("2023-06-01");
        let mut body = json!({
            "model": if use_model.is_empty() { "claude-sonnet-5-6" } else { &use_model },
            "max_tokens": max_tokens,
            "stream": true,
            "tools": tools,
            "messages": to_claude_messages(messages)
        });
        if !system.is_empty() {
            body["system"] = json!([{ "type": "text", "text": system, "cache_control": { "type": "ephemeral" } }]);
        }
        let model_id = body["model"].as_str().unwrap_or("").to_string();
        let setting = (thinking == Thinking::Brief).then(|| brief(&provider, &model_id)).flatten();
        if let Some((key, value)) = &setting {
            body[*key] = value.clone();
        }
        let url = join_url(&base_url, "/v1/messages");
        let request = |body: &Value| {
            CLIENT.post(&url).header("x-api-key", &api_key).header("anthropic-version", version).json(body)
        };
        let res = send_body(request, &mut body, setting.map(|s| s.0), cancel).await.map_err(|e| {
            mark_provider_error(&provider, &e.to_string());
            e
        })?;
        let Some(res) = res else {
            return Ok(ToolTurn::default());
        };
        if !res.status().is_success() {
            let status = res.status().as_u16();
            let detail: String = res
                .text()
                .await
                .unwrap_or_default()
                .chars()
                .take(400)
                .collect();
            if is_tool_unsupported_status(status, &detail) {
                return Err(format!(
                    "NO_TOOLS: {} {} doesn't support tools",
                    provider, use_model
                ));
            }
            let err = format!("Claude API returned {}. {}", status, detail);
            mark_provider_error(&provider, &err);
            return Err(err);
        }
        clear_provider_error(&provider);
        let mut text = String::new();
        let mut calls = Vec::new();
        let mut blocks: std::collections::BTreeMap<i64, (String, String, String)> =
            std::collections::BTreeMap::new();
        let end = read_sse_events(res, cancel, |ev| {
            let et = ev.get("type").and_then(|v| v.as_str()).unwrap_or("");
            note_claude_usage(et, ev);
            if et == "content_block_start"
                && ev.pointer("/content_block/type").and_then(|v| v.as_str()) == Some("tool_use")
            {
                let idx = ev.get("index").and_then(|v| v.as_i64()).unwrap_or(0);
                let id = ev
                    .pointer("/content_block/id")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let name = ev
                    .pointer("/content_block/name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                blocks.insert(idx, (id, name, String::new()));
            } else if et == "content_block_delta" {
                let dt = ev
                    .pointer("/delta/type")
                    .and_then(|v| v.as_str())
                    .unwrap_or("");
                if dt == "text_delta" {
                    if let Some(d) = ev.pointer("/delta/text").and_then(|v| v.as_str()) {
                        text.push_str(d);
                        on_delta(d);
                    }
                } else if dt == "input_json_delta" {
                    let idx = ev.get("index").and_then(|v| v.as_i64()).unwrap_or(0);
                    if let Some(part) = ev.pointer("/delta/partial_json").and_then(|v| v.as_str()) {
                        if let Some(slot) = blocks.get_mut(&idx) {
                            slot.2.push_str(part);
                        }
                    }
                }
            } else if et == "content_block_stop" {
                let idx = ev.get("index").and_then(|v| v.as_i64()).unwrap_or(0);
                if let Some((id, name, raw)) = blocks.remove(&idx) {
                    if !name.is_empty() {
                        // A tool without arguments sends no JSON at all.
                        let whole = if raw.trim().is_empty() { "{}" } else { raw.as_str() };
                        if let Ok(args) = serde_json::from_str::<Value>(whole) {
                            if args.is_object() {
                                on_call(&ToolCall {
                                    id: id.clone(),
                                    name: name.clone(),
                                    args,
                                });
                            }
                        }
                        calls.push(ToolCall {
                            id,
                            name,
                            args: parse_tool_args(&raw),
                        });
                    }
                }
            }
        })
        .await?;
        for (id, name, raw) in blocks.into_values().filter(|(_, name, _)| !name.is_empty()) {
            calls.push(ToolCall {
                id,
                name,
                args: parse_tool_args(&raw),
            });
        }
        record_provider_usage(
            &provider,
            &use_model,
            estimate_chars(messages),
            text.len(),
            true,
        );
        let _ = end;
        return Ok(ToolTurn { text, calls, carry: None });
    }

    let chat_path = slot
        .get("chatPath")
        .and_then(|v| v.as_str())
        .unwrap_or("/chat/completions");
    let endpoint = join_url(&base_url, chat_path);
    let model_name = if use_model.is_empty() {
        "gpt-4o-mini"
    } else {
        &use_model
    };
    let tools = crate::tools::openai_tools(kit.defs());
    let mut body = json!({
        "model": model_name,
        "stream": true,
        "messages": messages,
        "tools": tools,
        "tool_choice": "auto"
    });
    if provider == "openai" {
        body["parallel_tool_calls"] = json!(true);
        body["prompt_cache_key"] = json!(cache_name());
    }
    if matches!(provider.as_str(), "openai" | "xai") {
        body["stream_options"] = json!({ "include_usage": true });
    }
    let setting = (thinking == Thinking::Brief).then(|| brief(&provider, model_name)).flatten();
    if let Some((key, value)) = &setting {
        body[*key] = value.clone();
    }
    let request = |body: &Value| {
        let mut req = CLIENT.post(&endpoint).json(body);
        if !api_key.is_empty() {
            req = req.bearer_auth(&api_key);
        }
        if provider == "xai" {
            req = req.header("x-grok-conv-id", cache_name());
        }
        req
    };
    let res = send_body(request, &mut body, setting.map(|s| s.0), cancel).await.map_err(|e| {
        mark_provider_error(&provider, &e.to_string());
        if provider == "local" {
            "Can't reach your local model. Is Ollama running?".to_string()
        } else {
            e.to_string()
        }
    })?;
    let Some(res) = res else {
        return Ok(ToolTurn::default());
    };
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let detail: String = res
            .text()
            .await
            .unwrap_or_default()
            .chars()
            .take(400)
            .collect();
        if is_tool_unsupported_status(status, &detail) {
            return Err(format!(
                "NO_TOOLS: {} {} doesn't support tools",
                provider, model_name
            ));
        }
        let name = by_id(&provider).map(|p| p.name).unwrap_or(&provider);
        let credit_re =
            regex::Regex::new(r"(?i)quota|credit|billing|balance|suspended|insufficient").unwrap();
        let err = if (status == 429 || status == 402 || status == 403)
            && credit_re.is_match(&detail)
        {
            format!("Your {} account is out of credits. Add credits with the provider, or pick another model in Settings → Model.", name)
        } else if status == 401 {
            format!(
                "{} rejected your API key. Paste it again in Settings → Model.",
                name
            )
        } else {
            format!("Your model API returned {}. {}", status, detail)
        };
        mark_provider_error(&provider, &err);
        return Err(err);
    }
    clear_provider_error(&provider);

    let mut text = String::new();
    let mut acc: std::collections::BTreeMap<i64, (String, String, String)> =
        std::collections::BTreeMap::new();
    let mut last_unindexed_call: Option<i64> = None;
    let mut active_idx = None;
    let mut notified = std::collections::HashSet::new();
    let mut token_limited = false;
    let now_ts = crate::db::now();
    let mut usage = Value::Null;
    let end = read_sse_events(res, cancel, |j| {
        if j["usage"].is_object() {
            usage = j["usage"].clone();
        }
        if let Some(d) = j
            .pointer("/choices/0/delta/content")
            .and_then(|v| v.as_str())
        {
            if !d.is_empty() {
                text.push_str(d);
                on_delta(d);
            }
        } else if text.is_empty() {
            if let Some(m) = j
                .pointer("/choices/0/message/content")
                .and_then(|v| v.as_str())
            {
                if !m.is_empty() {
                    text.push_str(m);
                    on_delta(m);
                }
            }
        }
        if let Some(tcs) = j
            .pointer("/choices/0/delta/tool_calls")
            .or_else(|| j.pointer("/choices/0/message/tool_calls"))
            .and_then(|v| v.as_array())
        {
            for tc in tcs {
                let explicit_idx = tc.get("index").and_then(|v| v.as_i64());
                let id = tc
                    .get("id")
                    .and_then(|v| v.as_str())
                    .filter(|s| !s.is_empty());
                // OpenAI streams include `index` on every tool delta, but some
                // compatible endpoints omit it. Keep fragments together by ID,
                // then fall back to the most recent unindexed call for deltas
                // that only carry argument text. Allocate after the largest key
                // instead of `len()`, which can collide with sparse indices.
                let idx = choose_tool_call_index(explicit_idx, id, &acc, last_unindexed_call);
                if explicit_idx.is_none() {
                    last_unindexed_call = Some(idx);
                }
                if !acc.contains_key(&idx) {
                    if let Some(previous) = active_idx {
                        notify_complete_tool_call(previous, &acc, &mut notified, now_ts, on_call);
                    }
                    active_idx = Some(idx);
                }
                let slot = acc
                    .entry(idx)
                    .or_insert_with(|| (String::new(), String::new(), String::new()));
                if let Some(id) = id {
                    slot.0 = id.to_string();
                }
                if let Some(name) = tc.pointer("/function/name").and_then(|v| v.as_str()) {
                    slot.1.push_str(name);
                }
                if let Some(args_val) = tc.pointer("/function/arguments") {
                    if let Some(args_str) = args_val.as_str() {
                        slot.2.push_str(args_str);
                    } else if args_val.is_object() {
                        slot.2 = args_val.to_string();
                    }
                }
                // A finished object cannot grow, so this call need not wait for the
                // next one. An empty one can: some endpoints send it as a start value.
                let finished = slot.2.trim_end().ends_with('}') && slot.2.trim() != "{}";
                if finished {
                    notify_complete_tool_call(idx, &acc, &mut notified, now_ts, on_call);
                }
            }
        }
        if let Some(reason) = j
            .pointer("/choices/0/finish_reason")
            .and_then(|v| v.as_str())
        {
            token_limited = reason == "length";
            if reason != "length" {
                for idx in acc.keys().copied().collect::<Vec<_>>() {
                    notify_complete_tool_call(idx, &acc, &mut notified, now_ts, on_call);
                }
            }
            active_idx = None;
        }
    })
    .await?;

    let count = |at: &str| usage.pointer(at).and_then(Value::as_u64).unwrap_or(0);
    let cached = count("/prompt_tokens_details/cached_tokens");
    let thought = if provider == "xai" { count("/completion_tokens_details/reasoning_tokens") } else { 0 };
    crate::timing::tokens(count("/prompt_tokens").saturating_sub(cached), cached, count("/completion_tokens") + thought);
    if end != SseEnd::Cancelled && !token_limited {
        for idx in acc.keys().copied() {
            notify_complete_tool_call(idx, &acc, &mut notified, now_ts, on_call);
        }
    }
    let calls: Vec<ToolCall> = acc
        .into_iter()
        .filter(|(_, (_, name, _))| !name.is_empty())
        .map(|(idx, (id, name, raw))| tool_call_from_parts(idx, &id, &name, &raw, now_ts))
        .collect();
    record_provider_usage(
        &provider,
        model_name,
        estimate_chars(messages),
        text.len(),
        true,
    );
    Ok(ToolTurn { text, calls, carry: None })
}

pub async fn transcribe(
    cfg: &Value,
    audio: &[u8],
    mime: &str,
    prompt: &str,
) -> Result<String, String> {
    let stt = cfg.get("stt").cloned().unwrap_or(json!({}));
    if stt.get("mode").and_then(|v| v.as_str()) != Some("api") {
        return Err("STT \"api\" mode is not configured.".into());
    }
    let base = stt
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:8123");
    let path = stt
        .get("transcribePath")
        .and_then(|v| v.as_str())
        .unwrap_or("/v1/audio/transcriptions");
    if audio.len() < 100 {
        return Err("No microphone audio was recorded. Hold the microphone button while speaking, then stop.".into());
    }
    let ext = if mime.contains("wav") { "wav" } else { "webm" };
    let part = reqwest::multipart::Part::bytes(audio.to_vec())
        .file_name(format!("audio.{}", ext))
        .mime_str(if mime.is_empty() { "audio/webm" } else { mime })
        .map_err(|e| e.to_string())?;
    let mut form = reqwest::multipart::Form::new().part("file", part).text(
        "model",
        stt.get("model")
            .and_then(|v| v.as_str())
            .unwrap_or("whisper-1")
            .to_string(),
    );
    if let Some(lang) = stt.get("language").and_then(|v| v.as_str()) {
        form = form.text("language", lang.chars().take(5).collect::<String>());
    }
    if !prompt.is_empty() {
        form = form.text("prompt", prompt.chars().take(800).collect::<String>());
    }
    let client = reqwest::Client::new();
    let mut req = client
        .post(join_url(base, path))
        .multipart(form)
        .timeout(Duration::from_secs(120));
    if let Some(key) = stt
        .get("apiKey")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        req = req.bearer_auth(key);
    }
    let res = req.send().await.map_err(|_| {
        "Cannot reach the transcriber. Check the voice status and STT URL in Settings.".to_string()
    })?;
    if !res.status().is_success() {
        let status = res.status().as_u16();
        let detail = res
            .json::<Value>()
            .await
            .ok()
            .and_then(|j| {
                j.get("error")
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            })
            .unwrap_or_default();
        if detail.is_empty() {
            return Err(format!("Transcription failed ({}).", status));
        }
        return Err(format!("Transcription failed ({}): {}", status, detail));
    }
    let json: Value = res.json().await.unwrap_or(json!({}));
    Ok(json
        .get("text")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string())
}

#[cfg(test)]
mod live_tool_stream_tests {
    use super::*;

    #[test]
    fn sse_decoder_preserves_split_utf8_and_accepts_crlf_and_final_line() {
        let mut decoder = SseDecoder::default();
        let mut values = Vec::new();
        let line = "data: {\"value\":\"Ž\"}\r\n".as_bytes();
        let split = line.iter().position(|b| *b == 0xC5).unwrap() + 1;
        assert!(!decoder.push(&line[..split], &mut |v| values.push(v.clone())));
        assert!(!decoder.push(&line[split..], &mut |v| values.push(v.clone())));
        assert_eq!(values[0]["value"], "Ž");

        let mut final_line = SseDecoder::default();
        assert!(!final_line.push(b"data: {\"last\":true}", &mut |v| values.push(v.clone())));
        assert!(!final_line.finish(&mut |v| values.push(v.clone())));
        assert_eq!(values[1]["last"], true);
    }

    #[test]
    fn tool_call_indices_handle_missing_ids_and_sparse_indices() {
        let mut calls = std::collections::BTreeMap::new();
        let first = choose_tool_call_index(None, Some("a"), &calls, None);
        assert_eq!(first, 0);
        calls.insert(first, ("a".into(), "type".into(), "{}".into()));
        assert_eq!(
            choose_tool_call_index(None, Some("a"), &calls, Some(first)),
            first
        );
        assert_eq!(
            choose_tool_call_index(None, None, &calls, Some(first)),
            first
        );
        calls.insert(8, ("sparse".into(), "key".into(), "{}".into()));
        assert_eq!(
            choose_tool_call_index(None, Some("next"), &calls, Some(first)),
            9
        );
        assert_eq!(choose_tool_call_index(Some(4), None, &calls, None), 4);
    }

    #[test]
    fn callbacks_follow_call_order_skip_cutoff_args_and_keep_generated_ids() {
        let mut acc = std::collections::BTreeMap::new();
        acc.insert(
            0,
            (
                String::new(),
                "key".to_string(),
                "{\"keys\":\"ctrl+l\"}".to_string(),
            ),
        );
        acc.insert(3, ("call-3".into(), "type".into(), "{\"text\":".into()));
        acc.insert(
            5,
            (
                "call-5".into(),
                "open".into(),
                "{\"target\":\"notepad\"}".into(),
            ),
        );
        let mut notified = std::collections::HashSet::new();
        let mut ids = Vec::new();
        for idx in [0, 3, 5] {
            notify_complete_tool_call(idx, &acc, &mut notified, 123, &mut |call| {
                ids.push(call.id.clone())
            });
        }
        assert_eq!(ids, ["call_123_0", "call-5"]);
        let generated = tool_call_from_parts(0, "", "key", "{\"keys\":\"ctrl+l\"}", 123);
        assert_eq!(ids[0], generated.id);
        assert_eq!(parse_tool_args("{\"text\":")["_raw"], "{\"text\":");
    }

    #[tokio::test]
    async fn a_finished_call_is_reported_while_the_answer_is_still_open() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let (seen, reported) = tokio::sync::oneshot::channel::<()>();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = vec![0u8; 256 * 1024];
            let _ = socket.read(&mut request).await;
            let event = |delta: Value, end: Value| {
                format!("data: {}\n\n", json!({"choices":[{"index":0,"delta":delta,"finish_reason":end}]}))
            };
            let part = |args: &str| event(json!({"tool_calls":[{"index":0,"id":"a","function":{"name":"","arguments":args}}]}), Value::Null);
            let mut head = String::from("HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n");
            head += &event(json!({"tool_calls":[{"index":0,"id":"a","function":{"name":"key","arguments":""}}]}), Value::Null);
            head += &part("{\"keys\":");
            head += &part("\"ctrl+l\"}");
            socket.write_all(head.as_bytes()).await.unwrap();
            let in_time = tokio::time::timeout(Duration::from_secs(3), reported).await.is_ok();
            socket.write_all((event(json!({}), json!("tool_calls")) + "data: [DONE]\n\n").as_bytes()).await.unwrap();
            in_time
        });
        let cfg = json!({"api":{"provider":"custom","custom":{"baseUrl":format!("http://{}/v1", addr),"model":"test"}}});
        let mut seen = Some(seen);
        let mut names = Vec::new();
        let turn = stream_chat_tools_live(
            &cfg,
            &[json!({"role":"user","content":"press ctrl+l"})],
            None,
            Some("custom"),
            &crate::tools::Kit::new("press ctrl+l", false),
            Thinking::Usual,
            &AtomicBool::new(false),
            &mut |_| {},
            &mut |call| {
                names.push(call.name.clone());
                if let Some(seen) = seen.take() {
                    let _ = seen.send(());
                }
            },
        )
        .await
        .unwrap();
        assert!(server.await.unwrap(), "the call was reported only after the answer ended");
        assert_eq!(names, ["key"]);
        assert_eq!(turn.calls.len(), 1);
    }

    #[tokio::test]
    async fn cancellation_is_checked_while_waiting_for_headers() {
        use std::sync::Arc;
        use tokio::io::AsyncReadExt;
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 512];
            let _ = socket.read(&mut request).await;
            tokio::time::sleep(Duration::from_millis(350)).await;
        });
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_later = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cancel_later.store(true, Ordering::Relaxed);
        });
        let started = std::time::Instant::now();
        let result = send_cancellable(
            reqwest::Client::new().get(format!("http://{}", addr)),
            &cancel,
        )
        .await
        .unwrap();
        assert!(result.is_none());
        assert!(started.elapsed() < Duration::from_millis(250));
        server.await.unwrap();
    }

    #[tokio::test]
    async fn cancellation_is_checked_while_stream_is_silent() {
        use std::sync::Arc;
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        use tokio::net::TcpListener;

        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.unwrap();
            let mut request = [0u8; 512];
            let _ = socket.read(&mut request).await;
            socket.write_all(b"HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nContent-Length: 100\r\n\r\n").await.unwrap();
            tokio::time::sleep(Duration::from_millis(350)).await;
        });
        let response = reqwest::Client::new()
            .get(format!("http://{}", addr))
            .send()
            .await
            .unwrap();
        let cancel = Arc::new(AtomicBool::new(false));
        let cancel_later = cancel.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(50)).await;
            cancel_later.store(true, Ordering::Relaxed);
        });
        let started = std::time::Instant::now();
        let end = read_sse_events(response, &cancel, |_| {}).await.unwrap();
        assert_eq!(end, SseEnd::Cancelled);
        assert!(started.elapsed() < Duration::from_millis(250));
        server.await.unwrap();
    }
}

pub async fn speak(cfg: &Value, text: &str) -> Result<(Vec<u8>, String), String> {
    let tts = cfg.get("tts").cloned().unwrap_or(json!({}));
    if tts.get("mode").and_then(|v| v.as_str()) != Some("api") {
        return Err("TTS \"api\" mode is not configured.".into());
    }
    let base = tts
        .get("baseUrl")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("http://127.0.0.1:8124");
    let path = tts
        .get("speechPath")
        .and_then(|v| v.as_str())
        .unwrap_or("/v1/audio/speech");
    let rate = cfg
        .pointer("/voice/rate")
        .and_then(|v| v.as_f64())
        .unwrap_or(1.0)
        .clamp(0.5, 2.0);
    let body = json!({
        "model": tts.get("model").and_then(|v| v.as_str()).unwrap_or("tts-1"),
        "input": text.chars().take(4000).collect::<String>(),
        "voice": tts.get("voice").and_then(|v| v.as_str()).unwrap_or("af_heart"),
        "response_format": "wav",
        "speed": rate,
    });
    let client = reqwest::Client::new();
    let mut req = client
        .post(join_url(base, path))
        .json(&body)
        .timeout(Duration::from_secs(120));
    if let Some(key) = tts
        .get("apiKey")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
    {
        req = req.bearer_auth(key);
    }
    let res = req.send().await.map_err(|_| {
        "Cannot reach the natural voice. Check the voice status and TTS URL in Settings."
            .to_string()
    })?;
    if !res.status().is_success() {
        return Err(format!("TTS endpoint returned {}.", res.status().as_u16()));
    }
    let ct = res
        .headers()
        .get("content-type")
        .and_then(|v| v.to_str().ok())
        .unwrap_or("")
        .split(';')
        .next()
        .unwrap_or("")
        .trim()
        .to_string();
    let bytes = res.bytes().await.map_err(|e| e.to_string())?.to_vec();
    if bytes.is_empty() {
        return Err("The voice service returned no audio.".into());
    }
    let mime = if ct.starts_with("audio/") {
        ct
    } else {
        "audio/wav".to_string()
    };
    Ok((bytes, mime))
}
