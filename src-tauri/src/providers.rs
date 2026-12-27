use once_cell::sync::Lazy;
use parking_lot::Mutex;
use regex::Regex;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;

pub struct Provider {
    pub id: &'static str,
    pub name: &'static str,
    pub tag: &'static str,
    pub hue: &'static str,
    pub keyless: bool,
    pub key_optional: bool,
    pub key_hint: &'static str,
    pub base_url: &'static str,
    pub model: &'static str,
    pub vision_model: &'static str,
    pub control_model: &'static str,
    pub no_vision: bool,
    pub models: &'static [&'static str],
    pub kind: &'static str,
}

macro_rules! p {
    ($id:literal, $name:literal, $tag:literal, $hue:literal, { $($field:ident : $val:expr),* $(,)? }) => {{
        #[allow(unused_mut)]
        let mut prov = Provider {
            id: $id, name: $name, tag: $tag, hue: $hue,
            keyless: false, key_optional: false, key_hint: "",
            base_url: "", model: "", vision_model: "", control_model: "",
            no_vision: false, models: &[], kind: "openai",
        };
        $( prov.$field = $val; )*
        prov
    }};
}

pub static PROVIDERS: Lazy<Vec<Provider>> = Lazy::new(|| {
    vec![
        p!("local", "Ollama", "On your PC · no key", "#35c759", { keyless: true, base_url: "http://localhost:11434/v1", model: "qwen2.5vl:7b", vision_model: "qwen2.5vl:7b", models: &["qwen2.5vl:7b", "llama3.2", "qwen2.5:14b", "gemma3:12b", "deepseek-r1:8b"] }),
        p!("anthropic", "Claude", "Anthropic", "#d97757", { kind: "anthropic", base_url: "https://api.anthropic.com", model: "claude-sonnet-5-6", key_hint: "sk-ant-…", models: &["claude-sonnet-5-6", "claude-opus-5-6", "claude-haiku-5-5"] }),
        p!("openai", "OpenAI", "GPT models", "#e8eaed", { base_url: "https://api.openai.com/v1", model: "gpt-4o-mini", control_model: "gpt-6.1-terra", key_hint: "sk-…", models: &["gpt-6.1-terra", "gpt-6.2-sol", "gpt-4.1", "gpt-4o", "gpt-4o-mini"] }),
        p!("deepseek", "DeepSeek", "Chat & reasoner", "#4c8dff", { no_vision: true, base_url: "https://api.deepseek.com/v1", model: "deepseek-flash", key_hint: "sk-…", models: &["deepseek-flash", "deepseek-v4-pro"] }),
        p!("kimi", "Kimi", "Moonshot AI", "#a78bfa", { base_url: "https://api.moonshot.ai/v1", model: "kimi-k3.1-pro", vision_model: "kimi-k3.1-pro", key_hint: "sk-…", models: &["kimi-k3.1-pro", "kimi-k3"] }),
        p!("gemini", "Gemini", "Google", "#f9cc21", { base_url: "https://generativelanguage.googleapis.com/v1beta/openai", model: "gemini-3.8-flash", key_hint: "AIza…", models: &["gemini-3.8-flash", "gemini-pro-latest", "gemini-3.5-flash-lite"] }),
        p!("xai", "Grok", "xAI", "#c9ced6", { base_url: "https://api.x.ai/v1", model: "grok-4.5", vision_model: "grok-4.5", key_hint: "xai-…", models: &["grok-4.5"] }),
        p!("qwen", "Qwen", "Alibaba Cloud", "#7c6cff", { base_url: "https://dashscope-intl.aliyuncs.com/compatible-mode/v1", model: "qwen-plus", vision_model: "qwen-vl-max", key_hint: "sk-…", models: &["qwen-plus", "qwen-max", "qwen-turbo", "qwen-vl-max"] }),
        p!("mistral", "Mistral", "Le Chat models", "#ff8a3d", { base_url: "https://api.mistral.ai/v1", model: "mistral-large-latest", vision_model: "pixtral-large-latest", key_hint: "…", models: &["mistral-large-latest", "mistral-medium-latest", "pixtral-large-latest"] }),
        p!("groq", "Groq", "Very fast inference", "#f55036", { no_vision: true, base_url: "https://api.groq.com/openai/v1", model: "openai/gpt-oss-120b", key_hint: "gsk_…", models: &["openai/gpt-oss-120b", "openai/gpt-oss-20b", "qwen/qwen3.8-27b"] }),
        p!("openrouter", "OpenRouter", "Hundreds of models", "#38ab36", { base_url: "https://openrouter.ai/api/v1", model: "openrouter/auto", key_hint: "sk-or-…", models: &["openrouter/auto", "deepseek/deepseek-v4.1-flash", "moonshotai/kimi-k3.1-pro"] }),
        p!("custom", "Custom", "Any OpenAI-compatible API", "#8a93a6", { key_optional: true, key_hint: "(optional)" }),
    ]
});

pub fn by_id(id: &str) -> Option<&'static Provider> {
    PROVIDERS.iter().find(|p| p.id == id)
}

pub fn needs_key(id: &str) -> bool {
    by_id(id).map(|p| !p.keyless && !p.key_optional).unwrap_or(false)
}

pub fn normalize_model_id(provider_id: &str, model: &str) -> String {
    let raw = model.trim();
    if raw.is_empty() {
        return String::new();
    }
    let m = if provider_id == "gemini" {
        Regex::new(r"(?i)^models/").unwrap().replace(raw, "").to_string()
    } else {
        raw.to_string()
    };
    m
}

pub fn provider_defaults() -> Value {
    let mut out = Map::new();
    for p in PROVIDERS.iter() {
        let mut slot = json!({
            "baseUrl": p.base_url,
            "apiKey": "",
            "model": p.model,
            "visionModel": p.vision_model,
            "controlModel": "",
        });
        if p.kind == "anthropic" {
            slot["version"] = json!("2023-06-01");
            slot["maxTokens"] = json!(1024);
        } else {
            slot["chatPath"] = json!("/chat/completions");
        }
        out.insert(p.id.to_string(), slot);
    }
    Value::Object(out)
}

pub fn public_catalog() -> Value {
    Value::Array(
        PROVIDERS
            .iter()
            .map(|p| {
                json!({
                    "id": p.id, "name": p.name, "tag": p.tag, "hue": p.hue,
                    "keyless": p.keyless, "keyOptional": p.key_optional, "keyHint": p.key_hint,
                    "baseUrl": p.base_url, "model": p.model, "visionModel": p.vision_model,
                    "controlModel": p.control_model, "noVision": p.no_vision,
                    "models": p.models, "kind": p.kind,
                })
            })
            .collect(),
    )
}

struct Cooldown {
    until: i64,
    #[allow(dead_code)]
    reason: String,
    #[allow(dead_code)]
    hard: bool,
}

static COOLDOWNS: Lazy<Mutex<HashMap<String, Cooldown>>> = Lazy::new(|| Mutex::new(HashMap::new()));

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

pub fn mark_provider_error(id: &str, msg: &str) {
    if id.is_empty() {
        return;
    }
    let hard = Regex::new(r"(?i)out of credits|insufficient balance|exceeded.*quota|rejected your API key|suspended|402|401")
        .unwrap()
        .is_match(msg);
    let ttl = if hard { 15 * 60 * 1000 } else { 60 * 1000 };
    COOLDOWNS.lock().insert(
        id.to_string(),
        Cooldown { until: now_ms() + ttl, reason: msg.chars().take(160).collect(), hard },
    );
    record_provider_usage(id, "", 0, 0, false);
}

pub fn clear_provider_error(id: &str) {
    COOLDOWNS.lock().remove(id);
}

pub fn is_provider_cooling_down(id: &str) -> bool {
    let mut map = COOLDOWNS.lock();
    if let Some(entry) = map.get(id) {
        if now_ms() > entry.until {
            map.remove(id);
            return false;
        }
        return true;
    }
    false
}

/// Whether a model takes pictures, as far as its name tells. An unknown name of a
/// provider that hosts all kinds of models counts as blind.
fn sees(provider: &str, model: &str) -> bool {
    static BLIND: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"gpt-oss|gpt-3\.5|o1-mini|o3-mini|deepseek|llama-?3|grok-(?:2|3)|kimi-k2(?:-|$)|moonshot-v1|qwen|mixtral|codestral|(?:^|/)phi").unwrap()
    });
    static SEEING: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"vision|vl(?:\b|[-:0-9])|deepseek-flash|llama-?4|llava|gemma-?[34]|minicpm-v|pixtral").unwrap()
    });
    let model = model.to_ascii_lowercase();
    if model.is_empty() {
        return false;
    }
    let mixed = provider == "local" || by_id(provider).is_some_and(|p| p.no_vision);
    SEEING.is_match(&model) || (!mixed && !BLIND.is_match(&model))
}

/// The model of a provider that looks at pictures: the one the user set for that,
/// else the chosen model if it sees, else the provider's own. A weaker model set
/// for pictures only helps out a blind one, it never replaces one that sees better.
pub fn vision_model_for(cfg: &Value, id: &str, current: &str) -> Result<String, String> {
    let slot = |key: &str| cfg.pointer(&format!("/api/{}/{}", id, key)).and_then(|v| v.as_str()).map(str::trim).unwrap_or("");
    let own = by_id(id).map(|p| p.vision_model).unwrap_or("");
    let set = slot("visionModel");
    // The settings store the provider's own model too, so that one is no choice.
    let chosen = if set == own { "" } else { set };
    let mixed = id == "local";
    let current = if current.trim().is_empty() {
        Some(slot("model")).filter(|m| !m.is_empty()).or(by_id(id).map(|p| p.model)).unwrap_or("")
    } else {
        current
    };
    if mixed && !chosen.is_empty() {
        return Ok(normalize_model_id(id, chosen));
    }
    let weaker = sees(id, current) && eye_strength(chosen) < eye_strength(current);
    let order = if weaker { [current, chosen, own] } else { [chosen, current, own] };
    order
        .into_iter()
        .map(|m| normalize_model_id(id, m))
        .find(|m| sees(id, m))
        .ok_or_else(|| "This provider cannot read screenshots with this model. Select a vision model in Settings → Model → Screen vision.".to_string())
}

/// Whether a model reasons on its own before it answers, as far as its name tells.
pub fn thinks(provider: &str, model: &str) -> bool {
    static PLAIN: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"gpt-[34]|chat-latest|llama|gemma|mistral|pixtral|llava|minicpm|moonshot|-vl|2\.5vl|grok-2|gemini-[12]\.0").unwrap()
    });
    let model = if model.is_empty() { by_id(provider).map(|p| p.model).unwrap_or("") } else { model };
    !PLAIN.is_match(&model.to_ascii_lowercase()) && !crate::llm::cannot_think(model)
}

fn is_small(model: &str) -> bool {
    static SMALL: Lazy<Regex> = Lazy::new(|| {
        Regex::new(r"\b(?:nano|mini|lite|flash|haiku|small|tiny|luna|turbo|highspeed|\d{1,2}b|8k)\b").unwrap()
    });
    SMALL.is_match(&model.to_ascii_lowercase())
}

/// How well a model probably reads a screen, from what its name says about its
/// family, size and generation. Only the order counts.
fn eye_strength(model: &str) -> f64 {
    static LARGE: Lazy<Regex> = Lazy::new(|| Regex::new(r"\b(?:opus|fable|pro|max|large|ultra)\b").unwrap());
    static GENERATION: Lazy<Regex> = Lazy::new(|| Regex::new(r"(\d{1,2})(?:[.-](\d{1,2})(?:\D|$))?").unwrap());
    let model = model.to_ascii_lowercase();
    let has = |names: &[&str]| names.iter().any(|n| model.contains(n));
    let family = if has(&["gpt-4", "gpt-3"]) {
        // From before models learned to work on a screen.
        15.0
    } else if has(&["claude", "gpt-", "gemini"]) {
        30.0
    } else if has(&["grok", "kimi", "qwen"]) {
        20.0
    } else if has(&["pixtral", "mistral", "llama", "gemma", "moonshot"]) {
        10.0
    } else {
        0.0
    };
    let size = if is_small(&model) { 0.0 } else if LARGE.is_match(&model) { 30.0 } else { 22.0 };
    let generation = GENERATION
        .captures(&model)
        .map(|c| {
            let part = |i: usize| c.get(i).and_then(|m| m.as_str().parse::<f64>().ok()).unwrap_or(0.0);
            (part(1) + part(2).min(9.0) / 10.0).min(9.0)
        })
        .unwrap_or(0.0);
    family + size + generation * 2.0
}

/// Tells the user that accounts failed and who works instead. Every account is
/// named once, until it works again. Errors that pass by themselves say nothing.
pub fn switch_notice(cfg: &Value, failed: &[(String, String)], now: &str, model: &str, pictures: bool) -> Option<String> {
    static TOLD: Lazy<Mutex<std::collections::HashSet<String>>> = Lazy::new(Default::default);
    let name = |id: &str| by_id(id).map(|p| p.name.to_string()).unwrap_or_else(|| id.to_string());
    let mut told = TOLD.lock();
    told.remove(now);
    let news: Vec<String> = failed
        .iter()
        .filter_map(|(id, error)| Some((id, lasting_problem(error)?)))
        .filter(|(id, _)| id.as_str() != now && told.insert(id.to_string()))
        .map(|(id, problem)| format!("{} {}", name(id), problem))
        .collect();
    if news.is_empty() {
        return None;
    }
    let model = if pictures { vision_model_for(cfg, now, model).unwrap_or_else(|_| model.to_string()) } else { model.to_string() };
    let small = if pictures && is_small(&model) { " That is a small model, so expect mistakes on the screen." } else { "" };
    let used = if model.is_empty() { name(now) } else { format!("{} ({})", name(now), model) };
    Some(format!("{}. I'm using {} instead.{}", news.join(", "), used, small))
}

/// What is wrong with an account, if only the user can mend it.
fn lasting_problem(error: &str) -> Option<&'static str> {
    let error = error.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| error.contains(w));
    if has(&["out of credits"]) {
        Some("has no credit left")
    } else if has(&["rejected your api key"]) {
        Some("rejected the API key")
    } else if has(&["model_not_found", "does not exist", "no longer available", "returned 404"]) {
        Some("no longer has the chosen model")
    } else {
        None
    }
}

/// The providers of a request with pictures, the best eyes first. The first of
/// the list is the one in use: it stays first when it sees, unless pip picks the
/// models itself.
pub fn order_for_pictures(cfg: &Value, mut list: Vec<(String, Option<String>)>) -> Vec<(String, Option<String>)> {
    let in_use = list.first().map(|(id, _)| id.clone()).filter(|_| !is_dynamic_mode(cfg));
    let rank = |(id, model): &(String, Option<String>)| -> f64 {
        match vision_model_for(cfg, id, model.as_deref().unwrap_or("")) {
            Err(_) => 1000.0,
            Ok(_) if in_use.as_deref() == Some(id) => -1000.0,
            Ok(eyes) => (if is_provider_cooling_down(id) { 500.0 } else { 0.0 }) - eye_strength(&eyes),
        }
    };
    list.sort_by(|a, b| rank(a).total_cmp(&rank(b)));
    list
}

pub fn configured_providers(cfg: &Value) -> Vec<Value> {
    let api = cfg.get("api").cloned().unwrap_or(json!({}));
    let ollama_ok = crate::ollama::is_available(cfg);
    let provider = api.get("provider").and_then(|v| v.as_str()).unwrap_or("");
    let raw_prov = if !provider.is_empty() && provider != "dynamic" && by_id(provider).is_some() {
        provider
    } else {
        ""
    };
    let primary_id = if !raw_prov.is_empty() {
        raw_prov
    } else if ollama_ok {
        "local"
    } else {
        "openai"
    };

    let mut result: Vec<Value> = Vec::new();
    let mut seen: Vec<String> = Vec::new();

    let add_if_ready = |id: &str, force_primary: bool, result: &mut Vec<Value>, seen: &mut Vec<String>| {
        if id.is_empty() || id == "dynamic" || seen.iter().any(|s| s == id) {
            return;
        }
        if id == "local" && !ollama_ok {
            return;
        }
        let p = match by_id(id) {
            Some(p) => p,
            None => return,
        };
        let slot = api.get(id).cloned().unwrap_or(json!({}));
        let has_key = slot.get("apiKey").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
        let has_custom_base = p.key_optional && slot.get("baseUrl").and_then(|v| v.as_str()).map(|s| !s.trim().is_empty()).unwrap_or(false);
        let explicitly_enabled = slot.get("explicitlyEnabled").and_then(|v| v.as_bool()).unwrap_or(false);
        let is_local_ready = p.keyless && (force_primary || explicitly_enabled);
        if force_primary || has_key || has_custom_base || is_local_ready {
            seen.push(id.to_string());
            let model = slot.get("model").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(p.model);
            let control = slot.get("controlModel").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(p.control_model);
            let vision = slot.get("visionModel").and_then(|v| v.as_str()).filter(|s| !s.is_empty()).unwrap_or(p.vision_model);
            result.push(json!({
                "id": p.id,
                "name": p.name,
                "model": normalize_model_id(p.id, model),
                "controlModel": normalize_model_id(p.id, control),
                "visionModel": normalize_model_id(p.id, vision),
                "hue": p.hue,
                "isPrimary": id == primary_id,
                "coolingDown": is_provider_cooling_down(p.id),
            }));
        }
    };

    if !raw_prov.is_empty() {
        add_if_ready(primary_id, true, &mut result, &mut seen);
    }
    for p in PROVIDERS.iter() {
        if p.id != primary_id || raw_prov.is_empty() {
            add_if_ready(p.id, false, &mut result, &mut seen);
        }
    }
    if result.is_empty() {
        add_if_ready(if ollama_ok { "local" } else { "openai" }, true, &mut result, &mut seen);
    }
    result
}

pub fn is_dynamic_mode(cfg: &Value) -> bool {
    let api = cfg.get("api").cloned().unwrap_or(json!({}));
    api.get("routingMode").and_then(|v| v.as_str()) == Some("dynamic")
        || api.get("provider").and_then(|v| v.as_str()) == Some("dynamic")
}

struct Pat {
    re: Regex,
    weight: i32,
    label: &'static str,
}
fn pats(src: &[(&str, i32, &'static str)]) -> Vec<Pat> {
    src.iter()
        .map(|(re, w, l)| Pat { re: Regex::new(re).unwrap(), weight: *w, label: l })
        .collect()
}
static HARD: Lazy<Vec<Pat>> = Lazy::new(|| pats(&[
    (r"(?i)\b(video\s*game|game\s*engine|platformer|rpg|arcade|shooter|tetris|snake\s*game|chess|playable\s*game|3d\s*game|canvas\s*game|phaser|three\.?js|webgl)\b", 48, "video game / interactive engine"),
    (r"(?i)\b(website|web\s*app|webapp|landing\s*page|full[- ]?stack|frontend|backend|react|next\.?js|vue|svelte|tailwind|dashboard\s*app|portfolio\s*site|e-?commerce)\b", 44, "website / web application"),
    (r"(?i)\b(build|create|develop|code|implement|architect|rewrite)\b[\s\S]{0,40}\b(app|application|system|compiler|interpreter|engine|clone|platform|server|database|gui|ui)\b", 40, "complex application build"),
    (r"(?i)\b(extensive|comprehensive|architectural\s*audit|security\s*audit|deep\s*benchmark|multi[- ]?module|refactor\s*entire|full\s*rewrite|algorithm|neural\s*network|machine\s*learning)\b", 34, "deep engineering / architecture"),
]));
static EASY: Lazy<Vec<Pat>> = Lazy::new(|| pats(&[
    (r"(?i)\b([a-z0-9_-]+\.(?:txt|md)|txt\s*file|md\s*file|markdown\s*file|text\s*file|note\s*file)\b", -26, "simple .txt / .md text file"),
    (r"(?i)\b(predictions?|man\s*utd|manchester\s*united|premier\s*league|match\s*score|lineup|standings|trivia|quiz|facts?|jokes?|poem|haiku|quote|checklist|to-?do\s*list|grocery|recipe)\b", -24, "predictions / trivia / list"),
    (r"(?i)\b(statistics|stats|summary|recap|short\s*note|brief\s*overview|bullet\s*points|tldr|tl;dr|define|translate|spell|grammar|what\s+is|who\s+is|when\s+is)\b", -18, "statistics summary / quick lookup"),
    (r"(?i)^(?:hi|hey|hello|yo|good\s*(?:morning|afternoon|evening)|thanks|thank\s*you|how\s*are\s*you|what\s*can\s*you\s*do)\b", -30, "casual greeting"),
]));
static MEDIUM: Lazy<Vec<Pat>> = Lazy::new(|| pats(&[
    (r"(?i)\b(compare|research|analyze|script|python|powershell|bash|csv|json|regex|debug|fix\s*bug|open\s+notepad|open\s+calculator|click|type)\b", 14, "analysis / automation"),
]));

pub fn is_computer_use_task(text: &str) -> bool {
    static CU_RE: Lazy<Regex> = Lazy::new(|| {
        Regex::new(
            r"(?i)(?:\b(?:open|launch|go\s+to|visit|navigate|browse|switch\s+to|focus)\b[\s\S]{1,80}\b(?:and|then|find|check|look|search|click|saved|listings?|bookmarks?|favorites?|profile|account|orders?|cart|messages?|inbox|notifications?|settings|tab|menu|button|type|write|fill|play|download)\b)|(?:\b[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.[a-z]{2,24}\b[\s\S]{0,60}\b(?:find|saved|listings?|check|click|login|sign\s+in|profile|account|search|open)\b)|(?:\b(?:check|find|show|read|view|saved|listings?|bookmarks?|favorites?|profile|account|orders?|cart|login|sign\s+in)\b[\s\S]{1,70}\b[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?\.[a-z]{2,24}\b)|(?:\b(?:click|double[- ]click|right[- ]click|hover|drag|scroll)\b[\s\S]{1,40}\b(?:on|the|button|icon|link|menu|tab|field|bar|screen)\b)"
        )
        .unwrap()
    });
    CU_RE.is_match(text.trim())
}

pub struct Complexity {
    pub tier: String,
    pub score: i32,
    pub reason: String,
}

pub fn evaluate_task_complexity(text: &str, step_title: &str, plan_len: usize) -> Complexity {
    let raw = text.trim();
    let combined = format!("{} {}", raw, step_title.trim()).trim().to_lowercase();
    let mut score = 35i32;
    let mut reasons: Vec<String> = Vec::new();

    let mut matched_hard = false;
    for p in HARD.iter() {
        if p.re.is_match(&combined) {
            score += p.weight;
            reasons.push(p.label.to_string());
            matched_hard = true;
        }
    }
    for p in EASY.iter() {
        if p.re.is_match(&combined) {
            score += if matched_hard { (p.weight as f64 * 0.25).round() as i32 } else { p.weight };
            if !matched_hard {
                reasons.push(p.label.to_string());
            }
        }
    }
    for p in MEDIUM.iter() {
        if p.re.is_match(&combined) && !matched_hard {
            score += p.weight;
            reasons.push(p.label.to_string());
        }
    }
    let cu_task = is_computer_use_task(&combined);
    if cu_task {
        score += 34;
        reasons.insert(0, "interactive computer / browser control".to_string());
    }

    if raw.len() > 500 {
        score += 15;
    } else if raw.len() < 75 && !matched_hard && !cu_task {
        score -= 10;
    }
    if plan_len >= 4 && !EASY[0].re.is_match(&combined) {
        score += 12;
    }

    score = score.clamp(0, 100);
    let tier = if score >= 62 { "hard" } else if score <= 32 { "easy" } else { "medium" };
    let reason = reasons.into_iter().next().unwrap_or_else(|| {
        match tier {
            "hard" => "complex build / reasoning",
            "easy" => "lightweight text / quick task",
            _ => "standard task",
        }
        .to_string()
    });
    Complexity { tier: tier.to_string(), score, reason }
}

struct CostProfile {
    easy: f64,
    medium: f64,
    hard: f64,
}
fn cost_profile(id: &str) -> CostProfile {
    let (e, m, h) = match id {
        "openrouter" => (1.0, 5.0, 7.0),
        "groq" => (2.0, 3.0, 6.0),
        "local" => (3.0, 8.0, 8.0),
        "gemini" => (3.0, 2.0, 5.0),
        "deepseek" => (4.0, 1.0, 3.0),
        "qwen" => (4.0, 4.0, 6.0),
        "kimi" => (5.0, 4.0, 5.0),
        "mistral" => (5.0, 4.0, 5.0),
        "openai" => (7.0, 2.0, 2.0),
        "xai" => (8.0, 3.0, 3.0),
        "anthropic" => (9.0, 4.0, 1.0),
        _ => (6.0, 5.0, 5.0),
    };
    CostProfile { easy: e, medium: m, hard: h }
}

fn score_provider_for_tier(prov: &Value, tier: &str) -> f64 {
    let id = prov.get("id").and_then(|v| v.as_str()).unwrap_or("custom");
    let base = cost_profile(id);
    let m = prov.get("model").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
    let mut rank = match tier {
        "easy" => base.easy,
        "hard" => base.hard,
        _ => base.medium,
    };
    let lite = Regex::new(r"\b(free|lite|mini|flash|haiku|turbo|20b|8b|7b|small)\b").unwrap().is_match(&m);
    let frontier = Regex::new(r"\b(opus|sonnet-5|gpt-4\.1|gpt-5|grok-4|deepseek-v4|pro|reasoner|o1|o3|o4|large)\b").unwrap().is_match(&m);
    if tier == "easy" {
        if lite { rank -= 1.5; }
        if frontier && id != "groq" { rank += 1.5; }
    } else if tier == "hard" {
        if frontier { rank -= 1.5; }
        if lite { rank += 2.0; }
    } else if lite && Regex::new(r"\bfree\b").unwrap().is_match(&m) {
        rank += 1.0;
    }
    let cooling = prov.get("coolingDown").and_then(|v| v.as_bool()).unwrap_or(false);
    if cooling || is_provider_cooling_down(id) {
        rank += 50.0;
    }
    rank
}

pub fn rank_providers_for_tier(cfg: &Value, tier: &str, exclude: &[String]) -> Vec<Value> {
    let mut candidates: Vec<Value> = configured_providers(cfg)
        .into_iter()
        .filter(|p| {
            let id = p.get("id").and_then(|v| v.as_str()).unwrap_or("");
            !exclude.iter().any(|e| e == id)
        })
        .collect();
    if candidates.len() > 1 {
        let non_implicit: Vec<Value> = candidates
            .iter()
            .filter(|p| {
                let id = p.get("id").and_then(|v| v.as_str()).unwrap_or("");
                if id != "local" {
                    return true;
                }
                cfg.pointer("/api/local/explicitlyEnabled").and_then(|v| v.as_bool()).unwrap_or(false)
                    || cfg.pointer("/api/provider").and_then(|v| v.as_str()) == Some("local")
            })
            .cloned()
            .collect();
        if !non_implicit.is_empty() {
            candidates = non_implicit;
        }
    }
    candidates.sort_by(|a, b| {
        score_provider_for_tier(a, tier)
            .partial_cmp(&score_provider_for_tier(b, tier))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    candidates
}

pub fn select_provider_for_task(cfg: &Value, text: &str) -> Value {
    select_provider(cfg, text, false)
}

/// `on_screen` says that this goes on with a task on the screen. Its words say
/// little then, so they do not decide.
pub fn select_provider(cfg: &Value, text: &str, on_screen: bool) -> Value {
    let mut complexity = evaluate_task_complexity(text, "", 0);
    let cu_task = on_screen || is_computer_use_task(text);
    if on_screen {
        complexity.tier = "hard".into();
    }
    let dynamic = is_dynamic_mode(cfg);
    let mut ranked = rank_providers_for_tier(cfg, &complexity.tier, &[]);
    if cu_task && ranked.len() > 1 {
        // Computer-use loops attach post-action screenshots, so keep vision-capable providers ahead of text-only ones.
        let mut vis_capable = Vec::new();
        let mut text_only = Vec::new();
        for p in ranked {
            let pid = p.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let pmod = p.get("model").and_then(|v| v.as_str()).unwrap_or("");
            if vision_model_for(cfg, pid, pmod).is_ok() {
                vis_capable.push(p);
            } else {
                text_only.push(p);
            }
        }
        if !vis_capable.is_empty() {
            vis_capable.extend(text_only);
            ranked = vis_capable;
        } else {
            ranked = text_only;
        }
    }
    let provider = cfg.pointer("/api/provider").and_then(|v| v.as_str()).unwrap_or("");

    let pick_control_override = |chosen: &Value| -> Option<String> {
        if !cu_task {
            return None;
        }
        let id = chosen.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let ctrl = chosen
            .get("controlModel")
            .and_then(|v| v.as_str())
            .map(|s| s.trim())
            .filter(|s| !s.is_empty())?;
        let cur_m = chosen.get("model").and_then(|v| v.as_str()).unwrap_or("");
        let default_m = by_id(id).map(|p| p.model).unwrap_or("");
        let explicit_ctrl = cfg
            .pointer(&format!("/api/{}/controlModel", id))
            .and_then(|v| v.as_str())
            .map(|s| !s.trim().is_empty())
            .unwrap_or(false);
        if explicit_ctrl || cur_m.is_empty() || cur_m == default_m {
            Some(normalize_model_id(id, ctrl))
        } else {
            None
        }
    };

    let build = |chosen: Value, dynamic: bool, model_override: Option<String>| {
        let id = chosen.get("id").and_then(|v| v.as_str()).unwrap_or("local").to_string();
        let ctrl_override = pick_control_override(&chosen);
        let mut out = chosen.clone();
        if let Some(m) = ctrl_override.or(model_override) {
            if !m.is_empty() {
                out["model"] = json!(m);
            }
        }
        out["dynamic"] = json!(dynamic);
        out["tier"] = json!(complexity.tier);
        out["score"] = json!(complexity.score);
        out["reason"] = json!(complexity.reason);
        let fallbacks: Vec<Value> = ranked
            .iter()
            .filter(|p| p.get("id").and_then(|v| v.as_str()) != Some(id.as_str()))
            .cloned()
            .map(|mut p| {
                // Whoever takes over works on the screen too.
                if let Some(m) = pick_control_override(&p).filter(|m| !m.is_empty()) {
                    p["model"] = json!(m);
                }
                p
            })
            .collect();
        out["fallbacks"] = json!(fallbacks);
        out
    };

    if !dynamic {
        let chosen_id = if !provider.is_empty() && provider != "dynamic" {
            provider.to_string()
        } else {
            ranked.first().and_then(|p| p.get("id").and_then(|v| v.as_str())).unwrap_or("local").to_string()
        };
        let chosen = configured_providers(cfg)
            .into_iter()
            .find(|p| p.get("id").and_then(|v| v.as_str()) == Some(chosen_id.as_str()))
            .or_else(|| ranked.first().cloned())
            .unwrap_or_else(|| {
                let model = cfg.pointer(&format!("/api/{}/model", chosen_id)).and_then(|v| v.as_str())
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| by_id(&chosen_id).map(|p| p.model.to_string()).unwrap_or_default());
                json!({ "id": chosen_id, "name": by_id(&chosen_id).map(|p| p.name).unwrap_or(&chosen_id), "model": normalize_model_id(&chosen_id, &model) })
            });
        return build(chosen, false, None);
    }

    let best = ranked.first().cloned()
        .or_else(|| configured_providers(cfg).into_iter().next())
        .unwrap_or_else(|| json!({ "id": "local", "name": "Ollama", "model": "qwen2.5vl:7b" }));
    let best_id = best.get("id").and_then(|v| v.as_str()).unwrap_or("local");
    let mut model = best.get("model").and_then(|v| v.as_str()).unwrap_or("").to_string();
    if best_id == "gemini"
        && (model.is_empty() || Regex::new(r"(?i)^gemini-[23]\.[058]-flash$").unwrap().is_match(&model))
        && complexity.tier == "easy"
    {
        model = "gemini-3.5-flash-lite".to_string();
    }
    build(best.clone(), true, Some(model))
}

pub async fn list_models(id: &str, slot: &Value) -> Result<Vec<String>, String> {
    let p = by_id(id).ok_or("Unknown provider.")?;
    let base = slot.get("baseUrl").and_then(|v| v.as_str()).filter(|s| !s.is_empty())
        .unwrap_or(p.base_url)
        .trim_end_matches('/')
        .to_string();
    if base.is_empty() {
        return Err("Set a base URL first.".into());
    }
    let api_key = slot.get("apiKey").and_then(|v| v.as_str()).unwrap_or("");
    if needs_key(id) && api_key.is_empty() {
        return Err("Add your API key first, then fetch models.".into());
    }
    let client = reqwest::Client::new();
    let (url, mut req);
    if p.kind == "anthropic" {
        url = format!("{}/v1/models", base);
        req = client.get(&url)
            .header("x-api-key", api_key)
            .header("anthropic-version", slot.get("version").and_then(|v| v.as_str()).unwrap_or("2023-06-01"));
    } else {
        url = format!("{}/models", base);
        req = client.get(&url);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }
    }
    let res = req
        .timeout(std::time::Duration::from_secs(8))
        .send()
        .await
        .map_err(|_| if id == "local" { "Can't reach Ollama. Is it running?".to_string() } else { format!("Can't reach {}.", p.name) })?;
    if !res.status().is_success() {
        return Err(format!("{} returned {}.", p.name, res.status().as_u16()));
    }
    let json: Value = res.json().await.unwrap_or(json!({}));
    let list = json.get("data").or_else(|| json.get("models")).and_then(|v| v.as_array()).cloned().unwrap_or_default();
    let mut ids: Vec<String> = list
        .iter()
        .filter_map(|m| m.get("id").or_else(|| m.get("name")).and_then(|v| v.as_str()))
        .map(|s| normalize_model_id(id, s))
        .filter(|s| !s.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    Ok(ids)
}

struct UsageStore {
    file: Option<PathBuf>,
    data: Map<String, Value>,
}
static USAGE: Lazy<Mutex<UsageStore>> = Lazy::new(|| Mutex::new(UsageStore { file: None, data: Map::new() }));

pub fn init_usage_store(user_data_dir: &std::path::Path) {
    let file = user_data_dir.join("ai-usage.json");
    let mut store = USAGE.lock();
    if let Ok(raw) = std::fs::read_to_string(&file) {
        if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&raw) {
            store.data = m;
        }
    }
    store.file = Some(file);
}

fn save_usage(store: &UsageStore) {
    if let Some(file) = &store.file {
        if let Ok(text) = serde_json::to_string_pretty(&Value::Object(store.data.clone())) {
            let _ = std::fs::write(file, text);
        }
    }
}

pub fn record_provider_usage(provider_id: &str, model: &str, input_chars: usize, output_chars: usize, ok: bool) {
    let id = if provider_id.is_empty() { "local" } else { provider_id };
    let mut store = USAGE.lock();
    let prev = store.data.get(id).cloned().unwrap_or(json!({}));
    let in_tok = ((input_chars as f64 / 4.0).round() as i64).max(1);
    let out_tok = ((output_chars as f64 / 4.0).round() as i64).max(0);
    let g = |k: &str| prev.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
    let last_model = if !model.is_empty() {
        model.to_string()
    } else {
        prev.get("lastModel").and_then(|v| v.as_str()).map(|s| s.to_string())
            .unwrap_or_else(|| by_id(id).map(|p| p.model.to_string()).unwrap_or_default())
    };
    let next = json!({
        "requests": g("requests") + if ok { 1 } else { 0 },
        "inputTokens": g("inputTokens") + if ok { in_tok } else { 0 },
        "outputTokens": g("outputTokens") + if ok { out_tok } else { 0 },
        "totalTokens": g("totalTokens") + if ok { in_tok + out_tok } else { 0 },
        "errors": g("errors") + if ok { 0 } else { 1 },
        "lastModel": last_model,
        "lastUsedAt": now_ms(),
    });
    store.data.insert(id.to_string(), next);
    save_usage(&store);
}

pub fn get_provider_usage() -> Value {
    let store = USAGE.lock();
    let mut providers = Map::new();
    let mut total_requests = 0i64;
    let mut total_tokens = 0i64;
    for p in PROVIDERS.iter() {
        let row = store.data.get(p.id).cloned().unwrap_or(json!({}));
        let g = |k: &str| row.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
        let requests = g("requests");
        let total = g("totalTokens");
        providers.insert(p.id.to_string(), json!({
            "id": p.id, "name": p.name, "hue": p.hue,
            "requests": requests,
            "inputTokens": g("inputTokens"),
            "outputTokens": g("outputTokens"),
            "totalTokens": total,
            "errors": g("errors"),
            "lastModel": row.get("lastModel").and_then(|v| v.as_str()).unwrap_or(p.model),
            "lastUsedAt": g("lastUsedAt"),
        }));
        total_requests += requests;
        total_tokens += total;
    }
    json!({ "providers": providers, "totals": { "requests": total_requests, "totalTokens": total_tokens } })
}

pub fn reset_provider_usage() -> Value {
    {
        let mut store = USAGE.lock();
        store.data = Map::new();
        save_usage(&store);
    }
    get_provider_usage()
}

#[cfg(test)]
mod provider_tests {
    use super::*;

    #[test]
    fn normalizes_legacy_model_ids_and_rejects_text_only_vision_overrides() {
        assert_eq!(normalize_model_id("anthropic", "claude-sonnet-5-5"), "claude-sonnet-5-5");
        assert_eq!(normalize_model_id("gemini", "models/gemini-3.5-flash"), "gemini-3.5-flash");
        assert_eq!(normalize_model_id("deepseek", "deepseek-v4-pro"), "deepseek-v4-pro");
        assert_eq!(normalize_model_id("xai", "grok-4.5"), "grok-4.5");

        let bad_groq_cfg = json!({ "api": { "groq": { "visionModel": "openai/gpt-oss-120b" } } });
        assert!(vision_model_for(&bad_groq_cfg, "groq", "openai/gpt-oss-120b").is_err());
    }

    #[test]
    fn computer_use_tasks_upgrade_to_control_model_and_prefer_vision_providers() {
        assert!(is_computer_use_task("Open olx.ba find my saved listings"));
        assert!(is_computer_use_task("Check my saved listings on olx.ba"));
        let comp = evaluate_task_complexity("Open olx.ba find my saved listings", "", 0);
        assert_ne!(comp.tier, "easy");
        assert!(comp.score >= 60);

        let openai_cfg = json!({
            "api": {
                "provider": "openai",
                "routingMode": "manual",
                "openai": { "apiKey": "sk-test", "model": "gpt-4o-mini", "controlModel": "gpt-4.1" }
            }
        });
        let route = select_provider_for_task(&openai_cfg, "Open olx.ba find my saved listings");
        assert_eq!(route["id"], "openai");
        assert_eq!(route["model"], "gpt-4.1");
        // A message that goes on with a task on the screen gets the same model, whatever it says.
        assert!(!is_computer_use_task("a bit further left"));
        assert_eq!(select_provider(&openai_cfg, "a bit further left", true)["model"], "gpt-4.1");
        assert_eq!(select_provider(&openai_cfg, "a bit further left", false)["model"], "gpt-4o-mini");

        let dyn_cfg = json!({
            "api": {
                "provider": "dynamic",
                "routingMode": "dynamic",
                "groq": { "apiKey": "gsk-test", "model": "openai/gpt-oss-120b" },
                "deepseek": { "apiKey": "sk-ds", "model": "deepseek-chat" },
                "openai": { "apiKey": "sk-oa", "model": "gpt-4o-mini", "controlModel": "gpt-4.1" }
            }
        });
        let dyn_route = select_provider_for_task(&dyn_cfg, "Open olx.ba find my saved listings");
        assert_eq!(dyn_route["id"], "openai");
        assert_eq!(dyn_route["model"], "gpt-4.1");
    }

    fn order(cfg: &Value, ids: &[&str]) -> Vec<String> {
        let list = ids.iter().map(|id| (id.to_string(), None)).collect();
        order_for_pictures(cfg, list).into_iter().map(|(id, _)| id).collect()
    }

    #[test]
    fn a_blind_model_hands_pictures_to_the_strongest_one_that_sees() {
        let cfg = json!({ "api": {
            "provider": "deepseek",
            "deepseek": { "apiKey": "k", "model": "deepseek-v4-pro" },
            "openai": { "apiKey": "k", "model": "gpt-4o-mini" },
            "gemini": { "apiKey": "k", "model": "gemini-2.5-flash" },
            "anthropic": { "apiKey": "k", "model": "claude-sonnet-5-5" },
            "groq": { "apiKey": "k", "model": "openai/gpt-oss-120b" },
        }});
        let got = order(&cfg, &["deepseek", "openai", "groq", "gemini", "anthropic"]);
        assert_eq!(got[0], "anthropic");
        assert!(got.iter().position(|id| id == "openai").unwrap() < got.iter().position(|id| id == "deepseek").unwrap());
        assert_eq!(order(&cfg, &["deepseek", "groq"]), ["deepseek", "groq"]);
    }

    #[test]
    fn a_chosen_model_that_sees_stays() {
        let cfg = json!({ "api": {
            "provider": "openai",
            "openai": { "apiKey": "k", "model": "gpt-4o-mini" },
            "anthropic": { "apiKey": "k", "model": "claude-opus-5-6" },
            "kimi": { "apiKey": "k", "model": "kimi-k3.1-pro", "visionModel": "moonshot-v1-8k-vision-preview" },
        }});
        assert_eq!(order(&cfg, &["openai", "kimi", "anthropic"]), ["openai", "anthropic", "kimi"]);
        assert_eq!(vision_model_for(&cfg, "openai", "gpt-4o-mini").unwrap(), "gpt-4o-mini");
        // The stored default is not a choice, the model itself is.
        assert_eq!(vision_model_for(&cfg, "kimi", "kimi-k3.1-pro").unwrap(), "kimi-k3.1-pro");
        assert_eq!(vision_model_for(&cfg, "kimi", "kimi-k2-0905-preview").unwrap(), "moonshot-v1-8k-vision-preview");

        // Without a chosen provider the strongest one looks.
        let free = json!({ "api": { "provider": "dynamic", "routingMode": "dynamic" } });
        assert_eq!(order(&free, &["openai", "anthropic"])[0], "anthropic");
    }

    #[test]
    fn a_weak_vision_setting_does_not_replace_better_eyes() {
        let cfg = json!({ "api": {
            "openai": { "apiKey": "k", "model": "gpt-4.1", "visionModel": "gpt-4o-mini" },
            "deepseek": { "apiKey": "k", "model": "deepseek-chat", "visionModel": "deepseek-flash" },
        }});
        assert_eq!(vision_model_for(&cfg, "openai", "gpt-4.1").unwrap(), "gpt-4.1");
        assert_eq!(vision_model_for(&cfg, "openai", "").unwrap(), "gpt-4.1");
        // A better one that was set for pictures is still used, and a blind model still gets help.
        let better = json!({ "api": { "openai": { "model": "gpt-4o-mini", "visionModel": "gpt-4.1" } } });
        assert_eq!(vision_model_for(&better, "openai", "gpt-4o-mini").unwrap(), "gpt-4.1");
        assert_eq!(vision_model_for(&cfg, "deepseek", "deepseek-chat").unwrap(), "deepseek-flash");
    }

    #[test]
    fn a_switch_of_the_model_is_told_once() {
        let cfg = json!({ "api": { "openai": { "model": "gpt-4.1" } } });
        let failed = |id: &str, e: &str| vec![(id.to_string(), e.to_string())];
        let credit = "Your Grok account is out of credits. Add credits with the provider.";
        let told = switch_notice(&cfg, &failed("xai", credit), "openai", "gpt-4.1", true).unwrap();
        assert_eq!(told, "Grok has no credit left. I'm using OpenAI (gpt-4.1) instead.");
        assert_eq!(switch_notice(&cfg, &failed("xai", credit), "openai", "gpt-4.1", true), None);
        // It worked again in between, so the next failure is news.
        switch_notice(&cfg, &[], "xai", "grok-4.5", true);
        let small = switch_notice(&cfg, &failed("xai", credit), "openai", "gpt-4o-mini", true).unwrap();
        assert!(small.contains("small model"), "{small}");
        assert_eq!(switch_notice(&cfg, &failed("qwen", "Your model API returned 503. busy"), "openai", "gpt-4.1", true), None);
    }

    #[test]
    fn strength_follows_size_and_generation() {
        let order = ["claude-opus-5-6", "claude-sonnet-5-6", "claude-sonnet-5-5", "gpt-4o", "gemini-2.5-flash", "moonshot-v1-8k-vision-preview"];
        for pair in order.windows(2) {
            assert!(eye_strength(pair[0]) > eye_strength(pair[1]), "{} > {}", pair[0], pair[1]);
        }
        assert!(eye_strength("claude-sonnet-5-5") > eye_strength("kimi-k3.1-pro"));
        assert!(eye_strength("claude-sonnet-5-5") > eye_strength("grok-4.5"));
        assert!(eye_strength("claude-sonnet-5-5") > eye_strength("gpt-4o-mini"));
        assert!(eye_strength("grok-4.5") > eye_strength("gpt-4.1"));
        assert!(eye_strength("gpt-4.1") > eye_strength("gpt-4o-mini"));
    }
}
