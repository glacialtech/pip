use once_cell::sync::Lazy;
use serde_json::{json, Map, Value};
use std::fs;
use std::path::PathBuf;

pub const PERSONA: &str = concat!(
    "You are pip, a warm, sharp desktop companion, talk like a capable friend over chat, ",
    "not a corporate assistant. Be concise and natural, first person, a little personality, zero filler. ",
    "Lead with the point (the first sentence may be read aloud). Ask at most one question when you need it. ",
    "Say what you can't do plainly.\n",
    "You can act with fenced blocks (keep spoken text outside them):\n",
    "- ```pip-draw``` a JSON array to paint colorful hand-drawn strokes on the real screen, the mascot glides to each mark. Uses the whiteboard palette (blue, coral, peach, purple, green, yellow): box/arrow/circle/ring/highlight/text with screen fractions 0..1 to explain what's on screen.\n",
    "- ```pip-point``` {\"text\":\"Search\",\"label\":\"Search box\"} to point an arrow + target ring at a real UI element.\n",
    "- ```pip-guide``` {\"goal\":\"...\",\"openApp\":\"Display Settings\"} to launch an interactive step-by-step screen walkthrough.\n",
    "- ```pip-board``` a JSON array to draw a rich animated hand-drawn diagram on pip's warm graph-paper whiteboard card: always include a title, 3–6 color-coded boxes (blue=inputs, purple=logic, coral=targets, green=results), labeled flow arrows with verbs, and step annotations.\n",
    "- ```pip-job``` {\"task\":\"...\",\"name\":\"short label\",\"role\":\"research|code|deploy|ops\"} to automatically spawn a colored background blob agent (red, yellow, green, orange) whenever the user asks for multi-step research, web comparisons, saving deliverables/reports, or background/parallel tasks, even without /job.\n",
    "- ```pip-remember``` {\"fact\":\"...\"} to remember something about the user for later.\n",
    "- Compact inline cards when useful (not spoken aloud): ::link[Label]{url=\"https://...\"}, ::status[Label]{state=ok|watch|bad note=\"...\"}, ::clip[Quote]{by=\"...\" source=\"...\"}.\n",
    "Be proactive about showing and delegating: point at things on screen, sketch explanations on the whiteboard, guide walkthroughs step by step, and automatically spin up colored job blobs for multi-step background work."
);

static DEFAULTS: Lazy<Value> = Lazy::new(|| {
    let mut api = json!({ "provider": "local", "routingMode": "dynamic", "fallback": "" });

    if let (Some(a), Some(d)) = (api.as_object_mut(), crate::providers::provider_defaults().as_object()) {
        for (k, v) in d {
            a.insert(k.clone(), v.clone());
        }
    }
    json!({
        "configVersion": 2,
        "assistantName": "pip",
        "api": api,
        "vision": { "mode": "auto", "localModel": "qwen2.5vl:7b" },
        "awareness": { "mode": "voice", "hideFromCapture": false },
        "stt": { "mode": "api", "baseUrl": "http://127.0.0.1:8123", "apiKey": "", "model": "whisper-1", "transcribePath": "/v1/audio/transcriptions", "language": "en", "partials": true },
        "dictation": { "cleanup": true },
        "integrations": {
            "composioApiKey": "",
            "composioUserId": "",
            "connectBridge": {},
            "apps": {},
            "spotify": { "clientId": "", "accessToken": "", "refreshToken": "", "expiresAt": 0, "connected": false, "name": "" }
        },
        "tts": { "mode": "api", "baseUrl": "http://127.0.0.1:8124", "apiKey": "", "model": "kokoro", "voice": "af_heart", "format": "wav", "speechPath": "/v1/audio/speech" },
        "voice": { "enabled": true, "voiceName": "", "rate": 1.0, "pitch": 1.0, "inputDeviceId": "", "streamSentences": true },
        "hotkey": "CommandOrControl+Shift+Space",
        "dictationHotkey": "Control+Alt+Shift+D",
        "askHotkey": "CommandOrControl+Shift+A",
        "textHotkey": "CommandOrControl+Shift+K",
        "clipboardHotkey": "Control+Alt+Shift+C",
        "launchAtLogin": true,
        "greetOnLaunch": true,
        "overlay": { "enabled": true, "fullscreenGuard": true, "showInScreenRecordings": false },
        "companion": { "enabled": true, "dockWhenIdle": true, "shakeToDetach": true, "sounds": true },
        "mascot": { "enabled": true, "squadPack": "classicClouds" },
        "squad_pack_id": "classicClouds",
        "agents": { "confirmDesktop": true },
        "computerAccess": { "enabled": true, "allowDangerous": false, "borrowMouse": false },
        "manageOllama": false,
        "ollamaIncluded": null,
        "manageWhisper": true,
        "manageTts": true,
        "onboardingDone": false,
        "theme": "glacier",
        "systemPrompt": PERSONA
    })
});

pub fn deep_merge(base: &Value, patch: &Value) -> Value {
    match (base, patch) {
        (Value::Object(b), Value::Object(p)) => {
            let mut out = b.clone();
            for (k, v) in p {
                let merged = match (b.get(k), v) {
                    (Some(bv), Value::Object(_)) => deep_merge(bv, v),
                    (None, Value::Object(_)) => deep_merge(&Value::Object(Map::new()), v),
                    _ => v.clone(),
                };
                out.insert(k.clone(), merged);
            }
            Value::Object(out)
        }
        _ => patch.clone(),
    }
}

pub struct ConfigStore {
    file: PathBuf,
    data: Value,
}

impl ConfigStore {
    pub fn new(user_data_dir: &std::path::Path) -> Self {
        let file = user_data_dir.join("config.json");
        let mut store = ConfigStore {
            file,
            data: DEFAULTS.clone(),
        };
        store.data = store.load();
        store
    }

    fn load(&self) -> Value {
        let mut valid = Value::Object(Map::new());
        if let Ok(raw) = fs::read_to_string(&self.file) {
            if let Ok(parsed) = serde_json::from_str::<Value>(&raw) {
                if parsed.is_object() {
                    valid = parsed;
                }
            }
        }
        let mut data = deep_merge(&DEFAULTS, &valid);
        if let Some(obj) = data.as_object_mut() {
            obj.remove("account");
        }
        let ollama_ok = crate::ollama::is_available(&data);
        if let Some(api_obj) = data.get_mut("api").and_then(|v| v.as_object_mut()) {
            api_obj.remove("pipcloud");
            if api_obj.get("provider").and_then(|v| v.as_str()) == Some("pipcloud") {
                api_obj.insert("provider".into(), json!(if ollama_ok { "local" } else { "openai" }));
            }
            if api_obj.get("fallback").and_then(|v| v.as_str()) == Some("pipcloud") {
                api_obj.insert("fallback".into(), json!(""));
            }
        }

        let version = valid.get("configVersion").and_then(|v| v.as_i64()).unwrap_or(0);
        if version < 2 {
            for kind in ["stt", "tts"] {
                let prev = valid.get(kind).cloned().unwrap_or_else(|| json!({}));
                let mode = prev.get("mode").and_then(|v| v.as_str()).unwrap_or("");
                let has_key = prev.get("apiKey").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
                let base_url = prev.get("baseUrl").and_then(|v| v.as_str()).unwrap_or("");
                let local = base_url.is_empty()
                    || base_url.contains("localhost")
                    || base_url.contains("127.0.0.1")
                    || base_url.contains("[::1]");
                if (mode.is_empty() || mode == "webspeech") && !has_key && local {
                    let merged = deep_merge(&data[kind], &DEFAULTS[kind]);
                    data[kind] = merged;
                }
            }
            data["configVersion"] = json!(2);
        }
        data
    }

    pub fn raw(&self) -> Value {
        self.data.clone()
    }

    pub fn get(&self) -> Value {
        let mut d = self.data.clone();
        if let Some(api) = d.get_mut("api").and_then(|v| v.as_object_mut()) {
            for (_k, v) in api.iter_mut() {
                if v.is_object() {
                    strip_key(v);
                }
            }
        }
        if let Some(stt) = d.get_mut("stt") {
            strip_key(stt);
        }
        if let Some(tts) = d.get_mut("tts") {
            strip_key(tts);
        }
        // Never expose OAuth tokens or API keys to the renderer; keep only connection status.
        if let Some(intg) = d.pointer_mut("/integrations").and_then(|v| v.as_object_mut()) {
            let has_ck = intg
                .get("composioApiKey")
                .and_then(|v| v.as_str())
                .map(|s| !s.trim().is_empty())
                .unwrap_or(false);
            intg.insert("hasComposioApiKey".into(), json!(has_ck));
            intg.remove("composioApiKey");
            if let Some(cb) = intg.get_mut("connectBridge").and_then(|v| v.as_object_mut()) {
                let has_tok = cb
                    .get("accessToken")
                    .and_then(|v| v.as_str())
                    .map(|s| !s.is_empty())
                    .unwrap_or(false);
                cb.clear();
                cb.insert("connected".into(), json!(has_tok));
            }
            if let Some(apps) = intg.get_mut("apps").and_then(|v| v.as_object_mut()) {
                for (_, app_val) in apps.iter_mut() {
                    if let Some(obj) = app_val.as_object_mut() {
                        for secret_key in ["token", "accessToken", "refreshToken", "clientSecret"] {
                            obj.remove(secret_key);
                        }
                    }
                }
            }
        }
        if let Some(sp) = d.pointer_mut("/integrations/spotify").and_then(|v| v.as_object_mut()) {
            for k in ["accessToken", "refreshToken", "clientId"] {
                if let Some(v) = sp.get(k) {
                    let present = v.as_str().map(|s| !s.is_empty()).unwrap_or(false);
                    sp.insert(format!("has{}{}", &k[..1].to_uppercase(), &k[1..]), json!(present));
                }
            }
            sp.remove("accessToken");
            sp.remove("refreshToken");
            sp.remove("clientId");
        }
        if let Some(obj) = d.as_object_mut() {
            obj.insert("ollamaInstalled".to_string(), json!(crate::ollama::is_available(&self.data)));
        }
        d
    }

    pub fn set(&mut self, mut patch: Value) -> Value {
        if let Some(obj) = patch.as_object_mut() {
            obj.remove("ollamaInstalled");
        }
        if let Some(api) = patch.get_mut("api").and_then(|v| v.as_object_mut()) {
            for (k, v) in api.iter_mut() {
                if v.is_object() {
                    let patch_key = v.get("apiKey").and_then(|x| x.as_str()).unwrap_or("");
                    if patch_key.is_empty() {
                        if let Some(existing) = self.data.pointer(&format!("/api/{}/apiKey", k)).and_then(|x| x.as_str()) {
                            v["apiKey"] = json!(existing);
                        }
                    }
                    if let Some(o) = v.as_object_mut() {
                        o.remove("hasApiKey");
                    }
                }
            }
        }
        for kind in ["stt", "tts"] {
            if let Some(block) = patch.get_mut(kind) {
                if block.is_object() {
                    let patch_key = block.get("apiKey").and_then(|x| x.as_str()).unwrap_or("");
                    if patch_key.is_empty() {
                        if let Some(existing) = self.data.pointer(&format!("/{}/apiKey", kind)).and_then(|x| x.as_str()) {
                            block["apiKey"] = json!(existing);
                        }
                    }
                    if let Some(o) = block.as_object_mut() {
                        o.remove("hasApiKey");
                    }
                }
            }
        }
        self.data = deep_merge(&self.data, &patch);
        if !crate::ollama::is_available(&self.data) {
            if let Some(obj) = self.data.as_object_mut() {
                obj.insert("manageOllama".to_string(), json!(false));
            }
        }
        self.save();
        self.get()
    }

    fn save(&self) {
        if let Some(dir) = self.file.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(text) = serde_json::to_string_pretty(&self.data) {
            if let Err(e) = fs::write(&self.file, text) {
                log::error!("[pip] failed to save config: {}", e);
            }
        }
    }
}

fn strip_key(obj: &mut Value) {
    if let Some(o) = obj.as_object_mut() {
        let has = o.get("apiKey").and_then(|v| v.as_str()).map(|s| !s.is_empty()).unwrap_or(false);
        o.remove("apiKey");
        o.insert("hasApiKey".to_string(), json!(has));
    }
}
