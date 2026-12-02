// Zero-setup automatic app integrations backend:
// 1. Direct First-Party Official Remote MCP OAuth 2.1 (RFC 9728 + RFC 8414 + RFC 7591 DCR + PKCE)
//    for 32 major apps (Notion, Linear, Jira, Confluence, Stripe, Canva, Supabase, Vercel, Sentry,
//    Intercom, PayPal, Square, Webflow, Monday.com, Miro, ClickUp, Zapier, Dropbox, Todoist,
//    Airtable, GitLab, Hugging Face, Klaviyo, Brevo, Mailchimp, Basecamp, Contentful, Fireflies,
//    Attio, Coda, Wix, PostHog) — 1 click opens the app's own OAuth screen with ZERO API keys.
// 2. Instant Local Native connectors:
//    - Spotify (1-click local desktop GSMTC + optional account sign-in)
//    - Obsidian (1-click local Markdown vault folder picker)
// 3. Automatic Zero-Key Connect Bridge (https://connect.composio.dev/mcp via OAuth 2.1 DCR + PKCE)
//    for all remaining 110+ apps (Gmail, Google Calendar/Drive/Docs/Sheets, Slack, GitHub, Discord,
//    Figma, Zoom, HubSpot, Salesforce, Microsoft Teams/Outlook, Apaleo, Zoho, WhatsApp, YouTube…)
//    — no API key copying or setup banners; clicking Connect sends the user straight into browser
//    sign-in and handles refresh + tool execution automatically.
// 4. Optional manual fallback (direct API tokens, webhooks, custom MCP URLs, or legacy API key).

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

const COMPOSIO_BASE: &str = "https://backend.composio.dev/api/v3";
const CONNECT_MCP_URL: &str = "https://connect.composio.dev/mcp";

static CONNECT_SESSION_ID: Lazy<Mutex<Option<String>>> = Lazy::new(|| Mutex::new(None));

pub fn slugify(name_or_slug: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in name_or_slug.trim().to_lowercase().chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch);
            prev_dash = false;
        } else if !prev_dash && !out.is_empty() {
            out.push('-');
            prev_dash = true;
        }
    }
    out.trim_end_matches('-').to_string()
}

// Verified first-party official remote MCP servers supporting open OAuth 2.1 DCR + PKCE.
// Clicking Connect on any of these goes 100% directly to the app itself — zero middleman.
pub fn direct_mcp_url(slug: &str) -> Option<&'static str> {
    match slug {
        "notion" => Some("https://mcp.notion.com/mcp"),
        "linear" => Some("https://mcp.linear.app/mcp"),
        "jira" | "confluence" => Some("https://mcp.atlassian.com/v1/mcp"),
        "stripe" => Some("https://mcp.stripe.com"),
        "canva" => Some("https://mcp.canva.com/mcp"),
        "supabase" => Some("https://mcp.supabase.com/mcp"),
        "vercel" => Some("https://mcp.vercel.com"),
        "sentry" => Some("https://mcp.sentry.dev/mcp"),
        "intercom" => Some("https://mcp.intercom.com/mcp"),
        "paypal" => Some("https://mcp.paypal.com/mcp"),
        "square" => Some("https://mcp.squareup.com/sse"),
        "webflow" => Some("https://mcp.webflow.com/mcp"),
        "monday-com" => Some("https://mcp.monday.com/mcp"),
        "miro" => Some("https://mcp.miro.com/"),
        "clickup" => Some("https://mcp.clickup.com/mcp"),
        "zapier" => Some("https://mcp.zapier.com/api/v1/connect"),
        "dropbox" => Some("https://mcp.dropbox.com/mcp"),
        "todoist" => Some("https://ai.todoist.net/mcp"),
        "airtable" => Some("https://mcp.airtable.com/mcp"),
        "gitlab" => Some("https://gitlab.com/api/v4/mcp"),
        "hugging-face" => Some("https://huggingface.co/mcp"),
        "klaviyo" => Some("https://mcp.klaviyo.com/mcp"),
        "brevo" => Some("https://mcp.brevo.com/mcp"),
        "mailchimp" => Some("https://mcp.mailchimp.com/mcp"),
        "basecamp" => Some("https://mcp.basecamp.com/mcp"),
        "contentful" => Some("https://mcp.contentful.com/mcp"),
        "fireflies" => Some("https://api.fireflies.ai/mcp"),
        "attio" => Some("https://mcp.attio.com/mcp"),
        "coda" => Some("https://coda.io/apis/mcp"),
        "wix" => Some("https://mcp.wix.com/mcp"),
        "posthog" => Some("https://mcp.posthog.com/mcp"),
        _ => None,
    }
}

// Map Pip's display slug to Composio Connect's exact toolkit slug.
pub fn composio_toolkit_slug(slug: &str) -> String {
    match slug {
        "cal-com" => "cal".into(),
        "capsule-crm" => "capsule".into(),
        "discord-bot" => "discordbot".into(),
        "dynamics-365" => "dynamics365".into(),
        "google-ads" => "googleads".into(),
        "google-adsense" => "googleadsense".into(),
        "google-analytics" => "googleanalytics".into(),
        "google-bigquery" => "bigquery".into(),
        "google-business-profile" => "google_business_profile".into(),
        "google-calendar" => "googlecalendar".into(),
        "google-classroom" => "googleclassroom".into(),
        "google-docs" => "googledocs".into(),
        "google-drive" => "googledrive".into(),
        "google-sheets" => "googlesheets".into(),
        "hugging-face" => "huggingface".into(),
        "meta-ads" => "metaads".into(),
        "microsoft-365" => "microsoft_365".into(),
        "microsoft-bookings" => "microsoft_bookings".into(),
        "microsoft-excel" => "excel".into(),
        "microsoft-fabric" => "microsoft_fabric".into(),
        "microsoft-onenote" => "onenote".into(),
        "microsoft-outlook" => "outlook".into(),
        "microsoft-planner" => "microsoft_planner".into(),
        "microsoft-power-bi" => "powerbi".into(),
        "microsoft-powerpoint" => "powerpoint".into(),
        "microsoft-teams" => "microsoft_teams".into(),
        "microsoft-to-do" => "microsoft_todo".into(),
        "microsoft-word" => "microsoft_word".into(),
        "monday-com" => "monday".into(),
        "tiktok-ads" => "tiktok".into(),
        "zoho-bigin" => "zoho_bigin".into(),
        "zoho-desk" => "zoho_desk".into(),
        "zoho-inventory" => "zoho_inventory".into(),
        "zoho-invoice" => "zoho_invoice".into(),
        "zoho-mail" => "zoho_mail".into(),
        "zoho-sign" => "zoho_sign".into(),
        "zoho-workdrive" => "zoho_workdrive".into(),
        other => other.replace('-', ""),
    }
}

fn unix_now() -> i64 {
    chrono::Utc::now().timestamp()
}

fn intg_cfg(app: &AppHandle) -> Value {
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .raw()
        .get("integrations")
        .cloned()
        .unwrap_or_else(|| json!({}))
}

fn composio_key(app: &AppHandle) -> String {
    intg_cfg(app)
        .get("composioApiKey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string()
}

fn ensure_composio_user_id(app: &AppHandle) -> String {
    let existing = intg_cfg(app)
        .get("composioUserId")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if !existing.is_empty() {
        return existing;
    }
    let uid = format!("pip-{}", uuid::Uuid::new_v4().simple());
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .set(json!({ "integrations": { "composioUserId": uid } }));
    uid
}

fn save_app_entry(app: &AppHandle, slug: &str, entry: Value) {
    let mut map = Map::new();
    map.insert(slug.to_string(), entry);
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .set(json!({ "integrations": { "apps": Value::Object(map) } }));
}

fn get_app_entry(app: &AppHandle, slug: &str) -> Option<Value> {
    intg_cfg(app)
        .pointer(&format!("/apps/{}", slug))
        .cloned()
}

fn save_connect_bridge(app: &AppHandle, bundle: Value) {
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .set(json!({ "integrations": { "connectBridge": bundle } }));
}

fn get_connect_bridge(app: &AppHandle) -> Value {
    intg_cfg(app)
        .get("connectBridge")
        .cloned()
        .unwrap_or_else(|| json!({}))
}

fn http_client() -> reqwest::Client {
    reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(25))
        .user_agent("Pip-Desktop/0.1")
        .build()
        .unwrap_or_else(|_| reqwest::Client::new())
}

// Public safe status for renderer (never exposes keys/tokens).
pub fn status(app: &AppHandle) -> Value {
    let cfg = intg_cfg(app);
    let has_key = !cfg
        .get("composioApiKey")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .trim()
        .is_empty();
    let bridge_ready = cfg
        .pointer("/connectBridge/accessToken")
        .and_then(|v| v.as_str())
        .map(|s| !s.is_empty())
        .unwrap_or(false);
    let mut apps_out = Map::new();
    if let Some(obj) = cfg.get("apps").and_then(|v| v.as_object()) {
        for (slug, v) in obj {
            let connected = v.get("connected").and_then(|x| x.as_bool()).unwrap_or(false);
            if !connected {
                continue;
            }
            apps_out.insert(
                slug.clone(),
                json!({
                    "connected": true,
                    "name": v.get("name").and_then(|x| x.as_str()).unwrap_or(slug),
                    "mode": v.get("mode").and_then(|x| x.as_str()).unwrap_or("direct"),
                    "label": v.get("label").and_then(|x| x.as_str()).unwrap_or("Connected"),
                    "toolkit": v.get("toolkit").and_then(|x| x.as_str()).unwrap_or(""),
                    "actions": v.get("actions").cloned().unwrap_or(Value::Null),
                    "checkedAt": v.get("checkedAt").cloned().unwrap_or(Value::Null),
                    "checkError": v.get("checkError").cloned().unwrap_or(Value::Null),
                }),
            );
        }
    }
    json!({
        "hasComposioKey": has_key,
        "bridgeReady": bridge_ready,
        "apps": Value::Object(apps_out),
    })
}

pub fn connected_summary(app: &AppHandle) -> Vec<String> {
    let mut out = Vec::new();
    let sp = crate::spotify::status(app);
    if sp.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) {
        out.push("Spotify".to_string());
    }
    if let Some(obj) = intg_cfg(app).get("apps").and_then(|v| v.as_object()) {
        for (slug, v) in obj {
            if v.get("connected").and_then(|x| x.as_bool()).unwrap_or(false) {
                let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(slug);
                out.push(name.to_string());
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

pub fn prompt_block(app: &AppHandle) -> String {
    let mut lines: Vec<String> = Vec::new();
    let sp = crate::spotify::status(app);
    let sp_on = sp.get("connected").and_then(|v| v.as_bool()).unwrap_or(false);
    if sp_on {
        let mode = sp.get("mode").and_then(|v| v.as_str()).unwrap_or("desktop");
        let acct = sp.get("name").and_then(|v| v.as_str()).unwrap_or("");
        let extra = if mode == "account" && !acct.is_empty() {
            format!("account: {}", acct)
        } else {
            mode.to_string()
        };
        lines.push(format!("- Spotify ({}) — use the `spotify` tool directly", extra));
    }
    let mut app_rows: Vec<(String, String, String)> = Vec::new();
    if let Some(obj) = intg_cfg(app).get("apps").and_then(|v| v.as_object()) {
        for (slug, v) in obj {
            if !v.get("connected").and_then(|x| x.as_bool()).unwrap_or(false) {
                continue;
            }
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(slug).to_string();
            let label = v.get("label").and_then(|x| x.as_str()).unwrap_or("Connected").to_string();
            app_rows.push((name, slug.clone(), label));
        }
    }
    app_rows.sort_by(|a, b| a.0.to_lowercase().cmp(&b.0.to_lowercase()));
    let has_non_spotify = !app_rows.is_empty();
    for (name, slug, label) in app_rows {
        lines.push(format!("- {} (`app: \"{}\"` — {})", name, slug, label));
    }
    if lines.is_empty() {
        return String::new();
    }
    let mut out = format!(
        "\n\nConnected integrations (linked — background API access via the `integration` tool when the connection covers the request):\n{}",
        lines.join("\n")
    );
    if has_non_spotify {
        out.push_str(
            "\nEach connection exposes a SPECIFIC, often narrow set of actions — usually narrower than the app's full feature set — so VERIFY before you promise or claim anything:\n\
            1. Call `integration` with `{\"action\":\"list_actions\",\"app\":\"<slug>\",\"arguments\":{\"query\":\"<what you need to do>\"}}` to see the exact tools and schemas this connection actually offers.\n\
            2. If a tool that does what the user asked exists, call `integration` with `{\"action\":\"run\",\"app\":\"<slug>\",\"tool_action\":\"<exact tool name from step 1>\",\"arguments\":{...}}`.\n\
            3. If NO listed tool covers the request, do NOT claim success and do NOT say you lack access to the app — use the desktop app instead (the `discord` tool for Discord, `office` for Word/Excel/PowerPoint/Outlook) and say briefly why. Known scope limits: a Discord connection is a BOT toolkit (read/post server channels as the bot, manage guild resources) and CANNOT read the user's DMs or post as the user — for messages as the user ALWAYS use the `discord` desktop tool; a read-only token cannot create or send; Gmail/Slack/etc. scopes depend on what you granted at sign-in. Being upfront about a limit is correct behavior, not a failure.\n\
            Work ACROSS apps like an assistant would: read in one and act in another in the same turn (\"turn that email into a Linear issue\", \"put my meetings in a Notion page\", \"send the PR list to Slack\"). For \"catch me up\" / \"what's new\" / \"brief me\", check each relevant connected app (unread mail, today's calendar, assigned issues/PRs, mentions) and give one short combined summary with the important items first. Before anything that sends, posts, deletes, or pays, say exactly what you'll do and to whom, then do it only if the user asked for that action."
        );
    }
    out
}

/// Ask a connected app which actions it really exposes, the same way the AI does
/// (`list_actions`), and remember the count so Integrations can show "N actions ready".
pub async fn check(app: &AppHandle, raw_slug: &str) -> Value {
    let Some((slug, mut entry)) = find_connected_app_entry(app, raw_slug) else {
        return json!({ "ok": false, "error": "Not connected." });
    };
    let res = run_tool(app, "list_actions", &slug, "", &json!({})).await;
    fn count(v: &Value) -> Option<usize> {
        for k in ["actions", "tools", "items"] {
            if let Some(a) = v.get(k).and_then(|x| x.as_array()) {
                return Some(a.len());
            }
        }
        match v {
            Value::Array(a) => Some(a.len()),
            Value::Object(o) => o.values().filter_map(count).next(),
            _ => None,
        }
    }
    let out = match &res {
        Ok(v) => {
            let n = count(v);
            entry["actions"] = n.map(|n| json!(n)).unwrap_or(json!("ready"));
            entry["checkError"] = Value::Null;
            json!({ "ok": true, "slug": slug, "actions": entry["actions"].clone() })
        }
        Err(e) => {
            let short: String = e.chars().take(160).collect();
            entry["checkError"] = json!(short);
            json!({ "ok": false, "slug": slug, "error": short })
        }
    };
    entry["checkedAt"] = json!(unix_now());
    save_app_entry(app, &slug, entry);
    out
}

pub fn matches_connected_app(app: &AppHandle, text: &str) -> bool {
    let low = text.to_lowercase();
    for kw in [
        "integration",
        "integrations",
        "connected app",
        "connected apps",
        "what's connected",
        "what is connected",
        "my apps",
        "recent message",
        "recent messages",
        "unread message",
        "my messages",
        "my dms",
    ] {
        if low.contains(kw) {
            return true;
        }
    }
    let sp = crate::spotify::status(app);
    if sp.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) && low.contains("spotify") {
        return true;
    }
    if let Some(obj) = intg_cfg(app).get("apps").and_then(|v| v.as_object()) {
        for (slug, v) in obj {
            if !v.get("connected").and_then(|x| x.as_bool()).unwrap_or(false) {
                continue;
            }
            let name = v.get("name").and_then(|x| x.as_str()).unwrap_or(slug).to_lowercase();
            let slug_sp = slug.replace('-', " ");
            if (!name.is_empty() && low.contains(&name))
                || (!slug.is_empty() && low.contains(slug.as_str()))
                || (!slug_sp.is_empty() && low.contains(&slug_sp))
            {
                return true;
            }
            if let Some(first_word) = name.split_whitespace().next() {
                if first_word.len() >= 4 && low.contains(first_word) {
                    return true;
                }
            }
        }
    }
    false
}

fn find_connected_app_entry(app: &AppHandle, raw_target: &str) -> Option<(String, Value)> {
    let slug = slugify(raw_target);
    if let Some(e) = get_app_entry(app, &slug) {
        if e.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) {
            return Some((slug, e));
        }
    }
    // Fuzzy alias match (e.g. "discord" <-> "discord-bot", "slack" <-> "slackbot", or display name).
    if let Some(obj) = intg_cfg(app).get("apps").and_then(|v| v.as_object()) {
        for (k, v) in obj {
            if !v.get("connected").and_then(|x| x.as_bool()).unwrap_or(false) {
                continue;
            }
            let name_slug = slugify(v.get("name").and_then(|x| x.as_str()).unwrap_or(k));
            if k == &slug
                || name_slug == slug
                || k.starts_with(&format!("{}-", slug))
                || slug.starts_with(&format!("{}-", k))
                || (slug.len() >= 4 && (k.contains(&slug) || name_slug.contains(&slug)))
            {
                return Some((k.clone(), v.clone()));
            }
        }
    }
    None
}

// ── OAuth 2.1 Dynamic Client Registration (RFC 9728 + RFC 8414 + RFC 7591 + PKCE) ──

#[derive(Clone, Debug)]
struct OAuthServerMeta {
    authorization_endpoint: String,
    token_endpoint: String,
    registration_endpoint: String,
    resource: Option<String>,
    scope: Option<String>,
    token_auth_method: String,
}

#[derive(Clone, Debug)]
struct OAuthTokenBundle {
    access_token: String,
    refresh_token: String,
    expires_at: i64,
    token_endpoint: String,
    client_id: String,
    client_secret: String,
    token_auth_method: String,
    resource: String,
}

fn new_pkce_verifier() -> String {
    let mut bytes = Vec::with_capacity(48);
    for _ in 0..3 {
        bytes.extend_from_slice(uuid::Uuid::new_v4().as_bytes());
    }
    URL_SAFE_NO_PAD.encode(bytes)
}

fn pkce_challenge(verifier: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(hasher.finalize())
}

fn percent_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                if let (Some(hi), Some(lo)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                    out.push((hi << 4) | lo);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b => {
                out.push(b);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}

fn url_origin(u: &reqwest::Url) -> String {
    let host = u.host_str().unwrap_or("");
    match u.port() {
        Some(p) => format!("{}://{}:{}", u.scheme(), host, p),
        None => format!("{}://{}", u.scheme(), host),
    }
}

fn extract_www_param(header: &str, key: &str) -> Option<String> {
    let needle = format!("{}=", key.to_lowercase());
    let lower = header.to_lowercase();
    let idx = lower.find(&needle)?;
    let rest = &header[idx + needle.len()..];
    if let Some(stripped) = rest.strip_prefix('"') {
        let end = stripped.find('"')?;
        Some(stripped[..end].to_string())
    } else {
        let end = rest.find(|c: char| c == ',' || c.is_whitespace()).unwrap_or(rest.len());
        Some(rest[..end].to_string())
    }
}

async fn discover_oauth_meta(mcp_url: &str) -> Result<OAuthServerMeta, String> {
    let client = http_client();
    let parsed = reqwest::Url::parse(mcp_url)
        .map_err(|e| format!("Invalid server URL {}: {}", mcp_url, e))?;
    let origin = url_origin(&parsed);
    let path = parsed.path().trim_end_matches('/');

    // 1. Probe MCP endpoint to grab WWW-Authenticate hints (RFC 9728).
    let mut prm_hint: Option<String> = None;
    let mut www_scope: Option<String> = None;
    if let Ok(res) = client
        .post(mcp_url)
        .header("Accept", "application/json, text/event-stream")
        .header("Content-Type", "application/json")
        .json(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": {
                "protocolVersion": "2025-03-26",
                "capabilities": {},
                "clientInfo": { "name": "pip", "version": "0.1.7" }
            }
        }))
        .send()
        .await
    {
        if let Some(www) = res.headers().get("www-authenticate").and_then(|v| v.to_str().ok()) {
            prm_hint = extract_www_param(www, "resource_metadata");
            www_scope = extract_www_param(www, "scope");
        }
    }

    // 2. Fetch Protected Resource Metadata (PRM).
    let mut prm_candidates = Vec::new();
    if let Some(h) = prm_hint {
        prm_candidates.push(h);
    }
    if !path.is_empty() && path != "/" {
        prm_candidates.push(format!("{}/.well-known/oauth-protected-resource{}", origin, path));
    }
    prm_candidates.push(format!("{}/.well-known/oauth-protected-resource", origin));

    let mut prm: Option<Value> = None;
    for url in prm_candidates {
        if let Ok(r) = client.get(&url).send().await {
            if r.status().is_success() {
                if let Ok(j) = r.json::<Value>().await {
                    if j.is_object() {
                        prm = Some(j);
                        break;
                    }
                }
            }
        }
    }

    let resource = prm
        .as_ref()
        .and_then(|p| p.get("resource"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());
    let prm_scopes: Vec<String> = prm
        .as_ref()
        .and_then(|p| p.get("scopes_supported"))
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();
    let auth_server = prm
        .as_ref()
        .and_then(|p| p.get("authorization_servers"))
        .and_then(|v| v.as_array())
        .and_then(|arr| arr.first())
        .and_then(|v| v.as_str())
        .map(|s| s.trim_end_matches('/').to_string())
        .unwrap_or_else(|| origin.clone());

    // 3. Fetch Authorization Server Metadata (RFC 8414 + OIDC fallback).
    let mut as_candidates = Vec::new();
    if let Ok(as_u) = reqwest::Url::parse(&auth_server) {
        let as_origin = url_origin(&as_u);
        let as_path = as_u.path().trim_end_matches('/');
        if !as_path.is_empty() && as_path != "/" {
            as_candidates.push(format!("{}/.well-known/oauth-authorization-server{}", as_origin, as_path));
            as_candidates.push(format!("{}/.well-known/oauth-authorization-server", auth_server));
            as_candidates.push(format!("{}/.well-known/openid-configuration{}", as_origin, as_path));
            as_candidates.push(format!("{}/.well-known/openid-configuration", auth_server));
        } else {
            as_candidates.push(format!("{}/.well-known/oauth-authorization-server", as_origin));
            as_candidates.push(format!("{}/.well-known/openid-configuration", as_origin));
        }
    }
    as_candidates.push(format!("{}/.well-known/oauth-authorization-server", origin));

    let mut as_meta: Option<Value> = None;
    for url in as_candidates {
        if let Ok(r) = client.get(&url).send().await {
            if r.status().is_success() {
                if let Ok(j) = r.json::<Value>().await {
                    if j.get("authorization_endpoint").and_then(|v| v.as_str()).is_some() {
                        as_meta = Some(j);
                        break;
                    }
                }
            }
        }
    }
    let meta = as_meta.ok_or_else(|| format!("Could not discover OAuth sign-in metadata for {}.", mcp_url))?;

    let authorization_endpoint = meta
        .get("authorization_endpoint")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let token_endpoint = meta
        .get("token_endpoint")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let registration_endpoint = meta
        .get("registration_endpoint")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if authorization_endpoint.is_empty() || token_endpoint.is_empty() || registration_endpoint.is_empty() {
        return Err("This integration does not support automatic OAuth registration.".into());
    }

    let methods: Vec<String> = meta
        .get("token_endpoint_auth_methods_supported")
        .and_then(|v| v.as_array())
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(|s| s.to_string()))
                .collect()
        })
        .unwrap_or_default();

    let token_auth_method = if methods.is_empty() || methods.iter().any(|m| m == "none") {
        "none".to_string()
    } else if methods.iter().any(|m| m == "client_secret_post") {
        "client_secret_post".to_string()
    } else {
        "client_secret_basic".to_string()
    };

    let scope = if let Some(s) = www_scope.filter(|s| !s.trim().is_empty()) {
        Some(s)
    } else if mcp_url == CONNECT_MCP_URL {
        Some("openid profile email offline_access".to_string())
    } else if !prm_scopes.is_empty() && prm_scopes.len() <= 12 {
        Some(prm_scopes.join(" "))
    } else {
        None
    };

    Ok(OAuthServerMeta {
        authorization_endpoint,
        token_endpoint,
        registration_endpoint,
        resource,
        scope,
        token_auth_method,
    })
}

fn wait_for_oauth_callback(
    listener: std::net::TcpListener,
    expected_state: String,
    app_label: String,
) -> Result<String, String> {
    use std::io::{Read, Write};

    listener
        .set_nonblocking(true)
        .map_err(|e| format!("Local sign-in listener error: {}", e))?;

    let safe_label = app_label
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);

    loop {
        if std::time::Instant::now() > deadline {
            return Err(format!("{} sign-in timed out. Click Connect to try again.", app_label));
        }
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(120));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let _ = stream.set_read_timeout(Some(std::time::Duration::from_secs(3)));
        let mut buf = [0u8; 8192];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req
            .lines()
            .next()
            .unwrap_or("")
            .split_whitespace()
            .nth(1)
            .unwrap_or("")
            .to_string();

        if !path.starts_with("/callback") {
            let resp = "HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
            let _ = stream.write_all(resp.as_bytes());
            continue;
        }

        let query = match path.split_once('?') {
            Some((_, q)) => q.to_string(),
            None => {
                let resp = "HTTP/1.1 400 Bad Request\r\nContent-Length: 0\r\nConnection: close\r\n\r\n";
                let _ = stream.write_all(resp.as_bytes());
                continue;
            }
        };

        let (mut code, mut got_state, mut err, mut err_desc) = (None, None, None, None);
        for pair in query.split('&') {
            let mut it = pair.splitn(2, '=');
            let k = it.next().unwrap_or("");
            let v = percent_decode(it.next().unwrap_or(""));
            match k {
                "code" => code = Some(v),
                "state" => got_state = Some(v),
                "error" => err = Some(v),
                "error_description" => err_desc = Some(v),
                _ => {}
            }
        }

        let ok_html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"/><title>Pip</title></head>\
             <body style=\"font-family:system-ui,-apple-system,sans-serif;background:#0a0b10;color:#eef1f6;\
             display:grid;place-items:center;min-height:100vh;margin:0;text-align:center\">\
             <div style=\"padding:28px 34px;border-radius:18px;background:#14161e;border:1px solid rgba(255,255,255,.09);max-width:400px\">\
             <div style=\"font-size:28px;margin-bottom:8px;color:#35c759\">&#10003;</div>\
             <h2 style=\"margin:0 0 8px;font-size:18px;font-weight:650\">Connected to {}</h2>\
             <p style=\"margin:0;color:#9aa1ae;font-size:13px\">You can close this tab and return to Pip.</p>\
             </div></body></html>",
            safe_label
        );
        let fail_html = format!(
            "<!doctype html><html><head><meta charset=\"utf-8\"/><title>Pip</title></head>\
             <body style=\"font-family:system-ui,-apple-system,sans-serif;background:#0a0b10;color:#eef1f6;\
             display:grid;place-items:center;min-height:100vh;margin:0;text-align:center\">\
             <div style=\"padding:28px 34px;border-radius:18px;background:#14161e;border:1px solid rgba(255,255,255,.09);max-width:400px\">\
             <h2 style=\"margin:0 0 8px;font-size:18px;font-weight:650\">Sign-in cancelled</h2>\
             <p style=\"margin:0;color:#9aa1ae;font-size:13px\">You can close this tab and try again in Pip.</p>\
             </div></body></html>"
        );
        let body = if err.is_some() { fail_html } else { ok_html };
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());

        if let Some(e) = err {
            let detail = err_desc.filter(|s| !s.is_empty()).unwrap_or(e);
            return Err(format!("{} sign-in was cancelled ({}).", app_label, detail));
        }
        if got_state.as_deref() != Some(expected_state.as_str()) {
            return Err(format!("{} sign-in failed state verification.", app_label));
        }
        return code.ok_or_else(|| format!("No authorization code returned from {}.", app_label));
    }
}

async fn oauth2_dcr_authorize(
    app: &AppHandle,
    mcp_url: &str,
    display_name: &str,
) -> Result<OAuthTokenBundle, String> {
    let listener = std::net::TcpListener::bind(("127.0.0.1", 0))
        .map_err(|e| format!("Could not bind local sign-in callback port: {}", e))?;
    let port = listener
        .local_addr()
        .map_err(|e| e.to_string())?
        .port();
    let redirect_uri = format!("http://127.0.0.1:{}/callback", port);

    let meta = discover_oauth_meta(mcp_url).await?;
    let client = http_client();

    // Dynamic Client Registration (RFC 7591).
    let reg_res = client
        .post(&meta.registration_endpoint)
        .header("Accept", "application/json")
        .json(&json!({
            "client_name": "Pip",
            "redirect_uris": [redirect_uri],
            "grant_types": ["authorization_code", "refresh_token"],
            "response_types": ["code"],
            "token_endpoint_auth_method": meta.token_auth_method,
        }))
        .send()
        .await
        .map_err(|e| format!("Could not register OAuth client for {}: {}", display_name, e))?;

    if !reg_res.status().is_success() {
        let st = reg_res.status().as_u16();
        let detail: String = reg_res.text().await.unwrap_or_default().chars().take(180).collect();
        return Err(format!(
            "{} rejected automatic OAuth registration (HTTP {}): {}",
            display_name, st, detail
        ));
    }
    let reg_body: Value = reg_res.json().await.unwrap_or(json!({}));
    let client_id = reg_body
        .get("client_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let client_secret = reg_body
        .get("client_secret")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let effective_auth_method = reg_body
        .get("token_endpoint_auth_method")
        .and_then(|v| v.as_str())
        .unwrap_or(&meta.token_auth_method)
        .to_string();

    if client_id.is_empty() {
        return Err(format!("{} did not return an OAuth client_id.", display_name));
    }

    let verifier = new_pkce_verifier();
    let challenge = pkce_challenge(&verifier);
    let state = uuid::Uuid::new_v4().simple().to_string();

    let mut auth_url = reqwest::Url::parse(&meta.authorization_endpoint)
        .map_err(|e| format!("Invalid authorization URL: {}", e))?;
    {
        let mut qp = auth_url.query_pairs_mut();
        qp.append_pair("response_type", "code");
        qp.append_pair("client_id", &client_id);
        qp.append_pair("redirect_uri", &redirect_uri);
        qp.append_pair("code_challenge", &challenge);
        qp.append_pair("code_challenge_method", "S256");
        qp.append_pair("state", &state);
        if let Some(ref s) = meta.scope {
            if !s.is_empty() {
                qp.append_pair("scope", s);
            }
        }
        if let Some(ref r) = meta.resource {
            if !r.is_empty() {
                qp.append_pair("resource", r);
            }
        }
    }

    app.opener()
        .open_url(auth_url.as_str(), None::<&str>)
        .map_err(|e| format!("Could not open browser for {} sign-in: {}", display_name, e))?;

    let expected_state = state.clone();
    let label_owned = display_name.to_string();
    let code = tokio::task::spawn_blocking(move || {
        wait_for_oauth_callback(listener, expected_state, label_owned)
    })
    .await
    .map_err(|e| e.to_string())??;

    // Exchange authorization code for tokens.
    let mut form: Vec<(String, String)> = vec![
        ("grant_type".into(), "authorization_code".into()),
        ("code".into(), code),
        ("redirect_uri".into(), redirect_uri),
        ("code_verifier".into(), verifier),
    ];
    if let Some(ref r) = meta.resource {
        if !r.is_empty() {
            form.push(("resource".into(), r.clone()));
        }
    }

    let mut tok_req = client
        .post(&meta.token_endpoint)
        .header("Accept", "application/json");
    if effective_auth_method == "client_secret_basic" && !client_secret.is_empty() {
        tok_req = tok_req.basic_auth(&client_id, Some(&client_secret));
    } else {
        form.push(("client_id".into(), client_id.clone()));
        if !client_secret.is_empty() {
            form.push(("client_secret".into(), client_secret.clone()));
        }
    }

    let tok_res = tok_req
        .form(&form)
        .send()
        .await
        .map_err(|e| format!("Could not complete {} token exchange: {}", display_name, e))?;
    if !tok_res.status().is_success() {
        let st = tok_res.status().as_u16();
        let detail: String = tok_res.text().await.unwrap_or_default().chars().take(220).collect();
        return Err(format!("{} token exchange failed (HTTP {}): {}", display_name, st, detail));
    }
    let tok: Value = tok_res.json().await.unwrap_or(json!({}));
    let access_token = tok
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if access_token.is_empty() {
        return Err(format!("{} did not return an access token.", display_name));
    }
    let refresh_token = tok
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_in = tok.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);

    Ok(OAuthTokenBundle {
        access_token,
        refresh_token,
        expires_at: unix_now() + expires_in - 60,
        token_endpoint: meta.token_endpoint,
        client_id,
        client_secret,
        token_auth_method: effective_auth_method,
        resource: meta.resource.unwrap_or_default(),
    })
}

async fn refresh_oauth_bundle(stored: &Value) -> Result<(String, String, i64), String> {
    let token_endpoint = stored.get("tokenEndpoint").and_then(|v| v.as_str()).unwrap_or("");
    let refresh_token = stored.get("refreshToken").and_then(|v| v.as_str()).unwrap_or("");
    let client_id = stored.get("clientId").and_then(|v| v.as_str()).unwrap_or("");
    let client_secret = stored.get("clientSecret").and_then(|v| v.as_str()).unwrap_or("");
    let method = stored
        .get("tokenAuthMethod")
        .and_then(|v| v.as_str())
        .unwrap_or("none");
    let resource = stored.get("resource").and_then(|v| v.as_str()).unwrap_or("");

    if token_endpoint.is_empty() || refresh_token.is_empty() || client_id.is_empty() {
        return Err("No refresh token available.".into());
    }

    let mut form: Vec<(String, String)> = vec![
        ("grant_type".into(), "refresh_token".into()),
        ("refresh_token".into(), refresh_token.to_string()),
    ];
    if !resource.is_empty() {
        form.push(("resource".into(), resource.to_string()));
    }

    let mut req = http_client()
        .post(token_endpoint)
        .header("Accept", "application/json");
    if method == "client_secret_basic" && !client_secret.is_empty() {
        req = req.basic_auth(client_id, Some(client_secret));
    } else {
        form.push(("client_id".into(), client_id.to_string()));
        if !client_secret.is_empty() {
            form.push(("client_secret".into(), client_secret.to_string()));
        }
    }

    let res = req.form(&form).send().await.map_err(|e| e.to_string())?;
    if !res.status().is_success() {
        return Err(format!("Token refresh failed (HTTP {}).", res.status().as_u16()));
    }
    let j: Value = res.json().await.unwrap_or(json!({}));
    let access = j
        .get("access_token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if access.is_empty() {
        return Err("Token refresh returned no access_token.".into());
    }
    let new_refresh = j
        .get("refresh_token")
        .and_then(|v| v.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(refresh_token)
        .to_string();
    let expires_in = j.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    Ok((access, new_refresh, unix_now() + expires_in - 60))
}

// ── Streamable HTTP MCP Client (JSON + SSE framing + Mcp-Session-Id) ────

fn parse_mcp_response(raw: &str) -> Result<Value, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Ok(json!({}));
    }
    if trimmed.starts_with('{') || trimmed.starts_with('[') {
        if let Ok(v) = serde_json::from_str::<Value>(trimmed) {
            return Ok(v);
        }
    }
    // Parse text/event-stream (SSE) frames: collect `data:` payloads and pick the last JSON-RPC message.
    let mut last_json: Option<Value> = None;
    let mut data_buf = String::new();
    for line in trimmed.lines() {
        let l = line.trim_end_matches('\r');
        if let Some(rest) = l.strip_prefix("data:") {
            let chunk = rest.trim();
            if !chunk.is_empty() && chunk != "[DONE]" {
                if !data_buf.is_empty() {
                    data_buf.push('\n');
                }
                data_buf.push_str(chunk);
            }
        } else if l.is_empty() && !data_buf.is_empty() {
            if let Ok(v) = serde_json::from_str::<Value>(&data_buf) {
                if v.get("result").is_some() || v.get("error").is_some() || last_json.is_none() {
                    last_json = Some(v);
                }
            }
            data_buf.clear();
        }
    }
    if !data_buf.is_empty() {
        if let Ok(v) = serde_json::from_str::<Value>(&data_buf) {
            if v.get("result").is_some() || v.get("error").is_some() || last_json.is_none() {
                last_json = Some(v);
            }
        }
    }
    last_json.ok_or_else(|| {
        let preview: String = trimmed.chars().take(180).collect();
        format!("Unexpected MCP response: {}", preview)
    })
}

struct McpSession {
    client: reqwest::Client,
    url: String,
    token: String,
    session_id: Option<String>,
    next_id: u64,
}

impl McpSession {
    async fn connect(url: &str, token: &str) -> Result<Self, String> {
        let client = http_client();
        let mut req = client
            .post(url)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-03-26")
            .json(&json!({
                "jsonrpc": "2.0",
                "id": 1,
                "method": "initialize",
                "params": {
                    "protocolVersion": "2025-03-26",
                    "capabilities": {},
                    "clientInfo": { "name": "pip", "version": "0.1.7" }
                }
            }));
        if !token.is_empty() {
            req = req.bearer_auth(token);
        }
        let res = req
            .send()
            .await
            .map_err(|e| format!("Could not reach MCP server: {}", e))?;
        let st = res.status().as_u16();
        if st == 401 || st == 403 {
            return Err("MCP_UNAUTHORIZED".into());
        }
        let session_id = res
            .headers()
            .get("mcp-session-id")
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let _ = res.text().await;

        let sess = Self {
            client,
            url: url.to_string(),
            token: token.to_string(),
            session_id,
            next_id: 2,
        };
        // Best-effort initialized notification per MCP spec.
        let _ = sess
            .send_raw(json!({ "jsonrpc": "2.0", "method": "notifications/initialized" }))
            .await;
        Ok(sess)
    }

    async fn send_raw(&self, payload: Value) -> Result<(u16, String), String> {
        let mut req = self
            .client
            .post(&self.url)
            .header("Accept", "application/json, text/event-stream")
            .header("Content-Type", "application/json")
            .header("MCP-Protocol-Version", "2025-03-26")
            .json(&payload);
        if !self.token.is_empty() {
            req = req.bearer_auth(&self.token);
        }
        if let Some(ref sid) = self.session_id {
            req = req.header("Mcp-Session-Id", sid);
        }
        let res = req.send().await.map_err(|e| e.to_string())?;
        let st = res.status().as_u16();
        let text = res.text().await.unwrap_or_default();
        Ok((st, text))
    }

    async fn rpc(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.next_id;
        self.next_id += 1;
        let (st, text) = self
            .send_raw(json!({
                "jsonrpc": "2.0",
                "id": id,
                "method": method,
                "params": params,
            }))
            .await?;
        if st == 401 || st == 403 {
            return Err("MCP_UNAUTHORIZED".into());
        }
        if st >= 400 {
            let detail: String = text.chars().take(200).collect();
            return Err(format!("MCP server returned HTTP {}: {}", st, detail));
        }
        let v = parse_mcp_response(&text)?;
        if let Some(err) = v.get("error") {
            let msg = err
                .get("message")
                .and_then(|m| m.as_str())
                .map(|s| s.to_string())
                .unwrap_or_else(|| err.to_string());
            return Err(msg);
        }
        Ok(v.get("result").cloned().unwrap_or(v))
    }

    async fn list_tools(&mut self) -> Result<Vec<Value>, String> {
        let res = self.rpc("tools/list", json!({})).await?;
        Ok(res
            .get("tools")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default())
    }

    async fn call_tool(&mut self, name: &str, arguments: Value) -> Result<Value, String> {
        self.rpc(
            "tools/call",
            json!({ "name": name, "arguments": arguments }),
        )
        .await
    }
}

// ── Direct First-Party Official MCP OAuth 2.1 Connection ────────────────

async fn connect_direct_mcp_oauth(
    app: &AppHandle,
    slug: &str,
    display_name: &str,
    mcp_url: &str,
) -> Result<Value, String> {
    let nice_name = if display_name.trim().is_empty() {
        slug.to_string()
    } else {
        display_name.trim().to_string()
    };
    let bundle = oauth2_dcr_authorize(app, mcp_url, &nice_name).await?;

    // Discover official tools right after authorization (best-effort for SSE-only endpoints).
    let mut tool_count = 0usize;
    if let Ok(mut sess) = McpSession::connect(mcp_url, &bundle.access_token).await {
        if let Ok(tools) = sess.list_tools().await {
            tool_count = tools.len();
        }
    }
    let label = if tool_count > 0 {
        format!("Connected · {} tools", tool_count)
    } else {
        "Connected".to_string()
    };

    save_app_entry(
        app,
        slug,
        json!({
            "connected": true,
            "name": nice_name,
            "mode": "mcp_oauth",
            "label": label,
            "mcpUrl": mcp_url,
            "accessToken": bundle.access_token,
            "refreshToken": bundle.refresh_token,
            "expiresAt": bundle.expires_at,
            "tokenEndpoint": bundle.token_endpoint,
            "clientId": bundle.client_id,
            "clientSecret": bundle.client_secret,
            "tokenAuthMethod": bundle.token_auth_method,
            "resource": bundle.resource,
        }),
    );
    Ok(status(app))
}

async fn get_fresh_mcp_oauth_token(app: &AppHandle, slug: &str, entry: &Value) -> Result<String, String> {
    let access = entry
        .get("accessToken")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let expires_at = entry.get("expiresAt").and_then(|v| v.as_i64()).unwrap_or(0);
    if !access.is_empty() && (expires_at == 0 || unix_now() < expires_at) {
        return Ok(access);
    }
    let (new_access, new_refresh, new_exp) = refresh_oauth_bundle(entry).await?;
    let mut updated = entry.clone();
    if let Some(o) = updated.as_object_mut() {
        o.insert("accessToken".into(), json!(new_access));
        o.insert("refreshToken".into(), json!(new_refresh));
        o.insert("expiresAt".into(), json!(new_exp));
    }
    save_app_entry(app, slug, updated);
    Ok(new_access)
}

// ── Automatic Zero-Key Connect Bridge (https://connect.composio.dev/mcp) ──

async fn ensure_connect_bridge_token(app: &AppHandle, force_reauth: bool) -> Result<String, String> {
    if !force_reauth {
        let cb = get_connect_bridge(app);
        let access = cb
            .get("accessToken")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let expires_at = cb.get("expiresAt").and_then(|v| v.as_i64()).unwrap_or(0);
        if !access.is_empty() && (expires_at == 0 || unix_now() < expires_at) {
            return Ok(access);
        }
        if !access.is_empty() {
            if let Ok((new_access, new_refresh, new_exp)) = refresh_oauth_bundle(&cb).await {
                let mut updated = cb.clone();
                if let Some(o) = updated.as_object_mut() {
                    o.insert("accessToken".into(), json!(new_access));
                    o.insert("refreshToken".into(), json!(new_refresh));
                    o.insert("expiresAt".into(), json!(new_exp));
                }
                save_connect_bridge(app, updated);
                return Ok(new_access);
            }
        }
    }

    let bundle = oauth2_dcr_authorize(app, CONNECT_MCP_URL, "Pip Integrations").await?;
    save_connect_bridge(
        app,
        json!({
            "accessToken": bundle.access_token,
            "refreshToken": bundle.refresh_token,
            "expiresAt": bundle.expires_at,
            "tokenEndpoint": bundle.token_endpoint,
            "clientId": bundle.client_id,
            "clientSecret": bundle.client_secret,
            "tokenAuthMethod": bundle.token_auth_method,
            "resource": bundle.resource,
        }),
    );
    Ok(bundle.access_token)
}

async fn open_connect_bridge_session(app: &AppHandle) -> Result<McpSession, String> {
    let tok = ensure_connect_bridge_token(app, false).await?;
    match McpSession::connect(CONNECT_MCP_URL, &tok).await {
        Ok(s) => Ok(s),
        Err(ref e) if e == "MCP_UNAUTHORIZED" => {
            let fresh = ensure_connect_bridge_token(app, true).await?;
            McpSession::connect(CONNECT_MCP_URL, &fresh).await
        }
        Err(e) => Err(e),
    }
}

fn collect_json_candidates(val: &Value, out: &mut Vec<Value>) {
    out.push(val.clone());
    match val {
        Value::String(s) => {
            let t = s.trim();
            if (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')) {
                if let Ok(parsed) = serde_json::from_str::<Value>(t) {
                    collect_json_candidates(&parsed, out);
                }
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_json_candidates(item, out);
            }
        }
        Value::Object(map) => {
            for v in map.values() {
                collect_json_candidates(v, out);
            }
        }
        _ => {}
    }
}

fn extract_redirect_url(val: &Value) -> Option<String> {
    let mut nodes = Vec::new();
    collect_json_candidates(val, &mut nodes);

    // 1. Check explicit redirect/connect URL keys first.
    for node in &nodes {
        if let Some(obj) = node.as_object() {
            for key in [
                "redirect_url",
                "redirectUrl",
                "connection_url",
                "connect_url",
                "auth_url",
                "authUrl",
                "oauth_url",
                "url",
            ] {
                if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
                    let t = s.trim();
                    if t.starts_with("https://") || t.starts_with("http://") {
                        return Some(t.to_string());
                    }
                }
            }
        }
    }

    // 2. Fallback: find an https:// URL inside any returned text message.
    let re = regex::Regex::new(r#"https://[^\s"'<>)\]]+"#).ok()?;
    for node in &nodes {
        if let Some(s) = node.as_str() {
            for m in re.find_iter(s) {
                let u = m.as_str().trim_end_matches(&['.', ',', ';', ')', ']'][..]);
                if u.contains("oauth")
                    || u.contains("connect")
                    || u.contains("auth")
                    || u.contains("composio")
                    || u.contains("login")
                {
                    return Some(u.to_string());
                }
            }
        }
    }
    None
}

fn response_is_active(val: &Value) -> bool {
    let mut nodes = Vec::new();
    collect_json_candidates(val, &mut nodes);
    for node in &nodes {
        if let Some(obj) = node.as_object() {
            if let Some(st) = obj.get("status").and_then(|v| v.as_str()) {
                let up = st.to_uppercase();
                if up == "ACTIVE" || up == "CONNECTED" || up == "ALREADY_CONNECTED" {
                    return true;
                }
            }
            if obj.get("connected").and_then(|v| v.as_bool()) == Some(true)
                || obj.get("is_active").and_then(|v| v.as_bool()) == Some(true)
                || obj.get("already_connected").and_then(|v| v.as_bool()) == Some(true)
            {
                return true;
            }
        }
    }
    false
}

fn build_manage_connections_args(tool: &Value, toolkit: &str) -> Value {
    if let Some(props) = tool
        .pointer("/inputSchema/properties")
        .and_then(|v| v.as_object())
    {
        if let Some(p) = props.get("toolkits") {
            let is_arr = p.get("type").and_then(|v| v.as_str()) == Some("array");
            if is_arr {
                return json!({ "toolkits": [toolkit] });
            }
            return json!({ "toolkits": toolkit });
        }
        if props.contains_key("toolkit") {
            return json!({ "toolkit": toolkit });
        }
        if props.contains_key("apps") {
            return json!({ "apps": [toolkit] });
        }
        if props.contains_key("app") {
            return json!({ "app": toolkit });
        }
    }
    json!({ "toolkits": [toolkit] })
}

async fn connect_via_connect_mcp(
    app: &AppHandle,
    slug: &str,
    display_name: &str,
) -> Result<Value, String> {
    let nice_name = if display_name.trim().is_empty() {
        slug.to_string()
    } else {
        display_name.trim().to_string()
    };
    let toolkit = composio_toolkit_slug(slug);
    let mut sess = open_connect_bridge_session(app).await?;
    let tools = sess.list_tools().await?;

    let manage_tool = tools
        .iter()
        .find(|t| {
            let n = t.get("name").and_then(|v| v.as_str()).unwrap_or("").to_uppercase();
            n == "COMPOSIO_MANAGE_CONNECTIONS"
                || n.contains("MANAGE_CONNECTION")
                || n.contains("INITIATE_CONNECTION")
        })
        .cloned()
        .ok_or_else(|| "Could not find connection manager on Pip Integrations bridge.".to_string())?;

    let manage_name = manage_tool
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or("COMPOSIO_MANAGE_CONNECTIONS")
        .to_string();
    let args = build_manage_connections_args(&manage_tool, &toolkit);

    let first = sess.call_tool(&manage_name, args.clone()).await?;
    if response_is_active(&first) && extract_redirect_url(&first).is_none() {
        save_app_entry(
            app,
            slug,
            json!({
                "connected": true,
                "name": nice_name,
                "mode": "connect_mcp",
                "label": "Connected",
                "toolkit": toolkit,
            }),
        );
        return Ok(status(app));
    }

    let redirect_url = extract_redirect_url(&first).ok_or_else(|| {
        format!(
            "{} requires an API key or custom MCP URL to connect.",
            nice_name
        )
    })?;

    app.opener()
        .open_url(&redirect_url, None::<&str>)
        .map_err(|e| format!("Could not open browser for {} sign-in: {}", nice_name, e))?;

    // Poll until the user finishes authorizing the app in their browser (up to 180s).
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    while std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_millis(2500)).await;
        if let Ok(poll) = sess.call_tool(&manage_name, args.clone()).await {
            if response_is_active(&poll) {
                save_app_entry(
                    app,
                    slug,
                    json!({
                        "connected": true,
                        "name": nice_name,
                        "mode": "connect_mcp",
                        "label": "Connected",
                        "toolkit": toolkit,
                    }),
                );
                return Ok(status(app));
            }
        }
    }

    Err(format!("Timed out waiting for {} sign-in. Try connecting again.", nice_name))
}

// ── Legacy Composio v3 API key support (kept backwards-compatible) ──────

pub async fn set_composio_key(app: &AppHandle, raw_key: &str) -> Result<Value, String> {
    let key = raw_key.trim();
    if key.is_empty() {
        app.state::<crate::state::AppState>()
            .config
            .lock()
            .set(json!({ "integrations": { "composioApiKey": "" } }));
        return Ok(status(app));
    }
    let res = http_client()
        .get(format!("{}/connected_accounts?limit=25", COMPOSIO_BASE))
        .header("x-api-key", key)
        .send()
        .await
        .map_err(|_| "Could not reach Composio (backend.composio.dev). Check your internet connection.".to_string())?;
    let st = res.status().as_u16();
    if st == 401 || st == 403 {
        return Err("Invalid Composio API key.".into());
    }
    if !res.status().is_success() {
        let detail: String = res.text().await.unwrap_or_default().chars().take(180).collect();
        return Err(format!("Composio returned HTTP {}: {}", st, detail));
    }
    let body: Value = res.json().await.unwrap_or(json!({}));
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .set(json!({ "integrations": { "composioApiKey": key } }));
    let _ = ensure_composio_user_id(app);
    ingest_composio_accounts(app, &body);
    Ok(status(app))
}

fn ingest_composio_accounts(app: &AppHandle, body: &Value) {
    let Some(items) = body.get("items").and_then(|v| v.as_array()) else {
        return;
    };
    for item in items {
        let active = item
            .get("status")
            .and_then(|v| v.as_str())
            .map(|s| s.eq_ignore_ascii_case("ACTIVE"))
            .unwrap_or(false);
        if !active {
            continue;
        }
        let ca_id = item.get("id").and_then(|v| v.as_str()).unwrap_or("");
        let tk = item
            .pointer("/toolkit/slug")
            .or_else(|| item.get("toolkit_slug"))
            .and_then(|v| v.as_str())
            .unwrap_or("");
        if ca_id.is_empty() || tk.is_empty() {
            continue;
        }
        let slug = slugify(tk);
        save_app_entry(
            app,
            &slug,
            json!({
                "connected": true,
                "name": tk,
                "mode": "composio",
                "label": "Connected via OAuth",
                "connectedAccountId": ca_id,
                "toolkit": tk,
            }),
        );
    }
}

pub async fn sync_composio(app: &AppHandle) -> Result<Value, String> {
    let key = composio_key(app);
    if key.is_empty() {
        return Ok(status(app));
    }
    let res = http_client()
        .get(format!("{}/connected_accounts?limit=50", COMPOSIO_BASE))
        .header("x-api-key", &key)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if res.status().is_success() {
        let body: Value = res.json().await.unwrap_or(json!({}));
        ingest_composio_accounts(app, &body);
    }
    Ok(status(app))
}

async fn find_or_create_auth_config(key: &str, toolkit: &str) -> Result<String, String> {
    let client = http_client();
    let list_url = format!("{}/auth_configs?toolkit_slug={}", COMPOSIO_BASE, toolkit);
    if let Ok(res) = client.get(&list_url).header("x-api-key", key).send().await {
        if res.status().is_success() {
            if let Ok(v) = res.json::<Value>().await {
                if let Some(items) = v.get("items").and_then(|x| x.as_array()) {
                    for it in items {
                        if let Some(id) = it.get("id").and_then(|x| x.as_str()) {
                            if !id.is_empty() {
                                return Ok(id.to_string());
                            }
                        }
                    }
                }
            }
        }
    }

    let res = client
        .post(format!("{}/auth_configs", COMPOSIO_BASE))
        .header("x-api-key", key)
        .json(&json!({
            "toolkit": { "slug": toolkit },
            "auth_config": {
                "type": "use_composio_managed_auth",
                "name": format!("pip-{}", toolkit)
            }
        }))
        .send()
        .await
        .map_err(|e| format!("Failed reaching Composio: {}", e))?;
    if !res.status().is_success() {
        let st = res.status().as_u16();
        let txt: String = res.text().await.unwrap_or_default().chars().take(240).collect();
        return Err(format!("Could not auto-create OAuth for \"{}\" (HTTP {}): {}", toolkit, st, txt));
    }
    let v: Value = res.json().await.unwrap_or(json!({}));
    v.pointer("/auth_config/id")
        .or_else(|| v.get("id"))
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .ok_or_else(|| "No auth_config id returned.".to_string())
}

async fn connect_via_composio_key(
    app: &AppHandle,
    slug: &str,
    display_name: &str,
    key: &str,
) -> Result<Value, String> {
    let toolkit = composio_toolkit_slug(slug);
    let user_id = ensure_composio_user_id(app);
    let auth_config_id = find_or_create_auth_config(key, &toolkit).await?;

    let client = http_client();
    let res = client
        .post(format!("{}/connected_accounts/link", COMPOSIO_BASE))
        .header("x-api-key", key)
        .json(&json!({
            "auth_config_id": auth_config_id,
            "user_id": user_id
        }))
        .send()
        .await
        .map_err(|e| format!("Could not start OAuth link: {}", e))?;

    if !res.status().is_success() {
        let st = res.status().as_u16();
        let txt: String = res.text().await.unwrap_or_default().chars().take(220).collect();
        return Err(format!("Could not create sign-in link (HTTP {}): {}", st, txt));
    }
    let body: Value = res.json().await.unwrap_or(json!({}));
    let redirect_url = body
        .get("redirect_url")
        .or_else(|| body.get("redirectUrl"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let ca_id = body
        .get("connected_account_id")
        .or_else(|| body.get("connectedAccountId"))
        .or_else(|| body.get("id"))
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    if redirect_url.is_empty() || ca_id.is_empty() {
        return Err("No OAuth sign-in URL returned.".into());
    }

    app.opener()
        .open_url(&redirect_url, None::<&str>)
        .map_err(|e| format!("Could not open browser for sign-in: {}", e))?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    let check_url = format!("{}/connected_accounts/{}", COMPOSIO_BASE, ca_id);
    while std::time::Instant::now() < deadline {
        tokio::time::sleep(std::time::Duration::from_secs(2)).await;
        if let Ok(r) = client.get(&check_url).header("x-api-key", key).send().await {
            if r.status().is_success() {
                if let Ok(v) = r.json::<Value>().await {
                    let st = v.get("status").and_then(|x| x.as_str()).unwrap_or("").to_uppercase();
                    if st == "ACTIVE" {
                        let nice_name = if display_name.trim().is_empty() {
                            slug.to_string()
                        } else {
                            display_name.trim().to_string()
                        };
                        save_app_entry(
                            app,
                            slug,
                            json!({
                                "connected": true,
                                "name": nice_name,
                                "mode": "composio",
                                "label": "Connected",
                                "connectedAccountId": ca_id,
                                "toolkit": toolkit,
                            }),
                        );
                        return Ok(status(app));
                    }
                    if st == "FAILED" || st == "EXPIRED" {
                        return Err(format!("{} sign-in was cancelled or expired.", display_name));
                    }
                }
            }
        }
    }
    Err(format!("Timed out waiting for {} sign-in. Try connecting again.", display_name))
}

// ── Unified 1-Click Automatic Connect Entry Point ───────────────────────

pub async fn connect_oauth(app: &AppHandle, raw_slug: &str, display_name: &str) -> Result<Value, String> {
    let slug = slugify(if raw_slug.is_empty() { display_name } else { raw_slug });
    if slug == "spotify" {
        return crate::spotify::connect(app, "desktop").await;
    }

    // 1. Direct first-party official remote MCP OAuth 2.1 DCR (32 major apps — zero middleman!).
    if let Some(mcp_url) = direct_mcp_url(&slug) {
        return connect_direct_mcp_oauth(app, &slug, display_name, mcp_url).await;
    }

    // 2. If the user already configured a custom Composio API key, honor it seamlessly.
    let key = composio_key(app);
    if !key.is_empty() {
        return connect_via_composio_key(app, &slug, display_name, &key).await;
    }

    // 3. Automatic zero-key browser OAuth via Pip's Connect MCP bridge (all remaining 110+ apps!).
    connect_via_connect_mcp(app, &slug, display_name).await
}

// ── Direct Manual / Local Connectors (Obsidian vault + optional token/MCP fallback) ──

fn count_markdown_files(dir: &Path, depth: usize) -> usize {
    if depth > 4 {
        return 0;
    }
    let Ok(rd) = std::fs::read_dir(dir) else {
        return 0;
    };
    let mut n = 0usize;
    for entry in rd.flatten() {
        let p = entry.path();
        let fname = entry.file_name();
        let s = fname.to_string_lossy();
        if s.starts_with('.') {
            continue;
        }
        if p.is_dir() {
            n += count_markdown_files(&p, depth + 1);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| e.eq_ignore_ascii_case("md"))
            .unwrap_or(false)
        {
            n += 1;
        }
        if n > 2000 {
            break;
        }
    }
    n
}

pub async fn connect_direct(
    app: &AppHandle,
    raw_slug: &str,
    display_name: &str,
    secret: &str,
    extra: &str,
) -> Result<Value, String> {
    let slug = slugify(if raw_slug.is_empty() { display_name } else { raw_slug });
    let name = if display_name.trim().is_empty() {
        slug.clone()
    } else {
        display_name.trim().to_string()
    };
    let val = secret.trim();
    if val.is_empty() {
        return Err("Enter a token, vault path, or MCP URL to connect.".into());
    }

    // Custom MCP URL works for ANY app — verifies live via MCP session or triggers OAuth 2.1 DCR if 401!
    if (val.starts_with("http://") || val.starts_with("https://"))
        && !slug.starts_with("discord")
        && slug != "supabase"
    {
        match McpSession::connect(val, extra.trim()).await {
            Ok(mut sess) => {
                let count = sess.list_tools().await.map(|t| t.len()).unwrap_or(0);
                save_app_entry(
                    app,
                    &slug,
                    json!({
                        "connected": true,
                        "name": name,
                        "mode": "mcp",
                        "label": format!("MCP · {} tools", count),
                        "url": val,
                        "token": extra.trim(),
                    }),
                );
                return Ok(status(app));
            }
            Err(ref e) if e == "MCP_UNAUTHORIZED" && extra.trim().is_empty() => {
                return connect_direct_mcp_oauth(app, &slug, &name, val).await;
            }
            Err(e) => return Err(format!("Could not connect to MCP endpoint: {}", e)),
        }
    }

    let client = http_client();
    let label = match slug.as_str() {
        "obsidian" => {
            let p = PathBuf::from(val);
            if !p.exists() || !p.is_dir() {
                return Err("That folder does not exist. Pick your Obsidian vault folder.".into());
            }
            let count = count_markdown_files(&p, 0);
            let folder_name = p.file_name().and_then(|n| n.to_str()).unwrap_or("Vault");
            let lbl = format!("{} · {} notes", folder_name, count);
            save_app_entry(
                app,
                "obsidian",
                json!({
                    "connected": true,
                    "name": "Obsidian",
                    "mode": "vault",
                    "label": lbl,
                    "vaultPath": val,
                }),
            );
            return Ok(status(app));
        }
        "github" => {
            let r = client
                .get("https://api.github.com/user")
                .bearer_auth(val)
                .header("Accept", "application/vnd.github+json")
                .send()
                .await
                .map_err(|e| format!("Could not reach GitHub: {}", e))?;
            if !r.status().is_success() {
                return Err("GitHub rejected that token. Create a Personal Access Token at github.com/settings/tokens.".into());
            }
            let j: Value = r.json().await.unwrap_or(json!({}));
            let login = j.get("login").and_then(|v| v.as_str()).unwrap_or("GitHub");
            format!("@{}", login)
        }
        "notion" => {
            let r = client
                .get("https://api.notion.com/v1/users/me")
                .bearer_auth(val)
                .header("Notion-Version", "2022-06-28")
                .send()
                .await
                .map_err(|e| format!("Could not reach Notion: {}", e))?;
            if !r.status().is_success() {
                return Err("Notion rejected that token.".into());
            }
            let j: Value = r.json().await.unwrap_or(json!({}));
            j.get("name").and_then(|v| v.as_str()).unwrap_or("Notion").to_string()
        }
        "linear" => {
            let r = client
                .post("https://api.linear.app/graphql")
                .header("Authorization", val)
                .json(&json!({ "query": "{ viewer { name } }" }))
                .send()
                .await
                .map_err(|e| format!("Could not reach Linear: {}", e))?;
            let ok = r.status().is_success();
            let j: Value = r.json().await.unwrap_or(json!({}));
            let who = j.pointer("/data/viewer/name").and_then(|v| v.as_str()).unwrap_or("");
            if !ok || who.is_empty() {
                return Err("Linear rejected that API key.".into());
            }
            who.to_string()
        }
        "slack" | "slackbot" => {
            let r = client
                .post("https://slack.com/api/auth.test")
                .bearer_auth(val)
                .send()
                .await
                .map_err(|e| format!("Could not reach Slack: {}", e))?;
            let j: Value = r.json().await.unwrap_or(json!({}));
            if !j.get("ok").and_then(|v| v.as_bool()).unwrap_or(false) {
                return Err("Slack rejected that token.".into());
            }
            j.get("team").and_then(|v| v.as_str()).unwrap_or("Slack").to_string()
        }
        "todoist" => {
            let r = client
                .get("https://api.todoist.com/rest/v2/projects")
                .bearer_auth(val)
                .send()
                .await
                .map_err(|e| format!("Could not reach Todoist: {}", e))?;
            if !r.status().is_success() {
                return Err("Todoist rejected that API token.".into());
            }
            let arr: Value = r.json().await.unwrap_or(json!([]));
            let count = arr.as_array().map(|a| a.len()).unwrap_or(0);
            format!("{} projects", count)
        }
        "discord" | "discord-bot" => {
            if val.starts_with("https://discord.com/api/webhooks/")
                || val.starts_with("https://discordapp.com/api/webhooks/")
            {
                let r = client.get(val).send().await.map_err(|e| format!("Could not verify webhook: {}", e))?;
                if !r.status().is_success() {
                    return Err("Discord webhook URL is invalid or deleted.".into());
                }
                let j: Value = r.json().await.unwrap_or(json!({}));
                format!("Webhook · {}", j.get("name").and_then(|v| v.as_str()).unwrap_or("Channel"))
            } else {
                let auth = if val.starts_with("Bot ") { val.to_string() } else { format!("Bot {}", val) };
                let r = client
                    .get("https://discord.com/api/v10/users/@me")
                    .header("Authorization", &auth)
                    .send()
                    .await
                    .map_err(|e| format!("Could not reach Discord: {}", e))?;
                if !r.status().is_success() {
                    return Err("Discord rejected that token.".into());
                }
                let j: Value = r.json().await.unwrap_or(json!({}));
                format!("Bot · {}", j.get("username").and_then(|v| v.as_str()).unwrap_or("Discord"))
            }
        }
        "gitlab" => {
            let r = client
                .get("https://gitlab.com/api/v4/user")
                .header("PRIVATE-TOKEN", val)
                .send()
                .await
                .map_err(|e| format!("Could not reach GitLab: {}", e))?;
            if !r.status().is_success() {
                return Err("GitLab rejected that Personal Access Token.".into());
            }
            let j: Value = r.json().await.unwrap_or(json!({}));
            format!("@{}", j.get("username").and_then(|v| v.as_str()).unwrap_or("GitLab"))
        }
        "vercel" => {
            let r = client
                .get("https://api.vercel.com/v2/user")
                .bearer_auth(val)
                .send()
                .await
                .map_err(|e| format!("Could not reach Vercel: {}", e))?;
            if !r.status().is_success() {
                return Err("Vercel rejected that token.".into());
            }
            let j: Value = r.json().await.unwrap_or(json!({}));
            j.pointer("/user/username").and_then(|v| v.as_str()).unwrap_or("Vercel").to_string()
        }
        "hugging-face" => {
            let r = client
                .get("https://huggingface.co/api/whoami-v2")
                .bearer_auth(val)
                .send()
                .await
                .map_err(|e| format!("Could not reach Hugging Face: {}", e))?;
            if !r.status().is_success() {
                return Err("Hugging Face rejected that access token.".into());
            }
            let j: Value = r.json().await.unwrap_or(json!({}));
            format!("@{}", j.get("name").and_then(|v| v.as_str()).unwrap_or("Hugging Face"))
        }
        "openai" => {
            let r = client
                .get("https://api.openai.com/v1/models")
                .bearer_auth(val)
                .send()
                .await
                .map_err(|e| format!("Could not reach OpenAI: {}", e))?;
            if !r.status().is_success() {
                return Err("OpenAI rejected that API key.".into());
            }
            "API key verified".to_string()
        }
        _ => "API token saved".to_string(),
    };

    save_app_entry(
        app,
        &slug,
        json!({
            "connected": true,
            "name": name,
            "mode": "direct",
            "label": label,
            "token": val,
            "extra": extra.trim(),
        }),
    );
    Ok(status(app))
}

pub async fn disconnect(app: &AppHandle, raw_slug: &str) -> Value {
    let slug = slugify(raw_slug);
    if slug == "spotify" {
        return crate::spotify::disconnect(app);
    }
    if let Some(entry) = get_app_entry(app, &slug) {
        if entry.get("mode").and_then(|v| v.as_str()) == Some("composio") {
            let key = composio_key(app);
            let ca_id = entry.get("connectedAccountId").and_then(|v| v.as_str()).unwrap_or("");
            if !key.is_empty() && !ca_id.is_empty() {
                let _ = http_client()
                    .delete(format!("{}/connected_accounts/{}", COMPOSIO_BASE, ca_id))
                    .header("x-api-key", &key)
                    .send()
                    .await;
            }
        }
    }
    save_app_entry(
        app,
        &slug,
        json!({
            "connected": false,
            "mode": "",
            "label": "",
            "token": "",
            "accessToken": "",
            "refreshToken": "",
            "clientSecret": "",
            "mcpUrl": "",
            "vaultPath": "",
            "connectedAccountId": "",
            "url": ""
        }),
    );
    status(app)
}

// ── Agent Tool Execution (`integration` tool in tools.rs) ───────────────

async fn open_mcp_oauth_session(
    app: &AppHandle,
    slug: &str,
    entry: &Value,
) -> Result<McpSession, String> {
    let mcp_url = entry.get("mcpUrl").and_then(|v| v.as_str()).unwrap_or("");
    let token = get_fresh_mcp_oauth_token(app, slug, entry).await?;
    match McpSession::connect(mcp_url, &token).await {
        Ok(sess) => Ok(sess),
        Err(ref e) if e == "MCP_UNAUTHORIZED" => {
            let (new_access, new_refresh, new_exp) = refresh_oauth_bundle(entry).await?;
            let mut updated = entry.clone();
            if let Some(o) = updated.as_object_mut() {
                o.insert("accessToken".into(), json!(new_access));
                o.insert("refreshToken".into(), json!(new_refresh));
                o.insert("expiresAt".into(), json!(new_exp));
            }
            save_app_entry(app, slug, updated);
            McpSession::connect(mcp_url, &new_access).await
        }
        Err(e) => Err(e),
    }
}

fn compact_schema(schema: &Value) -> Value {
    let mut props_out = Map::new();
    if let Some(props) = schema.get("properties").and_then(|v| v.as_object()) {
        for (k, v) in props.iter().take(16) {
            let ty = v.get("type").and_then(|x| x.as_str()).unwrap_or("any");
            let desc: String = v
                .get("description")
                .and_then(|x| x.as_str())
                .unwrap_or("")
                .chars()
                .take(100)
                .collect();
            let mut entry = json!({ "type": ty });
            if !desc.is_empty() {
                entry["desc"] = json!(desc);
            }
            if let Some(en) = v.get("enum") {
                entry["enum"] = en.clone();
            }
            if ty == "array" {
                if let Some(item_props) = v.pointer("/items/properties").and_then(|x| x.as_object()) {
                    let keys: Vec<String> = item_props.keys().take(10).cloned().collect();
                    entry["itemKeys"] = json!(keys);
                } else if let Some(it) = v.pointer("/items/type").and_then(|x| x.as_str()) {
                    entry["items"] = json!(it);
                }
            } else if ty == "object" {
                if let Some(sub_props) = v.get("properties").and_then(|x| x.as_object()) {
                    let keys: Vec<String> = sub_props.keys().take(10).cloned().collect();
                    entry["keys"] = json!(keys);
                }
            }
            props_out.insert(k.clone(), entry);
        }
    }
    let req = schema.get("required").cloned().unwrap_or_else(|| json!([]));
    json!({ "required": req, "properties": Value::Object(props_out) })
}

fn unwrap_mcp_tool_result(val: &Value) -> Value {
    if let Some(arr) = val.get("content").and_then(|v| v.as_array()) {
        let mut parsed_parts: Vec<Value> = Vec::new();
        for part in arr {
            if let Some(txt) = part.get("text").and_then(|v| v.as_str()) {
                let t = txt.trim();
                if (t.starts_with('{') && t.ends_with('}')) || (t.starts_with('[') && t.ends_with(']')) {
                    if let Ok(j) = serde_json::from_str::<Value>(t) {
                        parsed_parts.push(j);
                        continue;
                    }
                }
                parsed_parts.push(Value::String(txt.to_string()));
            } else {
                parsed_parts.push(part.clone());
            }
        }
        if parsed_parts.len() == 1 {
            return parsed_parts.remove(0);
        }
        if !parsed_parts.is_empty() {
            return Value::Array(parsed_parts);
        }
    }
    val.clone()
}

fn extract_session_id(val: &Value) -> Option<String> {
    let mut nodes = Vec::new();
    collect_json_candidates(val, &mut nodes);
    for node in &nodes {
        if let Some(obj) = node.as_object() {
            for key in ["session_id", "sessionId"] {
                if let Some(s) = obj.get(key).and_then(|v| v.as_str()) {
                    if !s.trim().is_empty() {
                        return Some(s.trim().to_string());
                    }
                }
            }
            if let Some(s) = node.pointer("/session/id").and_then(|v| v.as_str()) {
                if !s.trim().is_empty() {
                    return Some(s.trim().to_string());
                }
            }
        }
    }
    None
}

fn build_search_tools_args(search_tool: Option<&Value>, tk: &str, q: &str, sid: Option<&str>) -> Value {
    let use_case = if q.trim().is_empty() {
        format!("list, read, search, and create actions in {}", tk)
    } else {
        format!("{} in {}", q.trim(), tk)
    };
    let props = search_tool.and_then(|t| t.pointer("/inputSchema/properties")).and_then(|v| v.as_object());
    let mut body = Map::new();
    if let Some(p) = props {
        if p.contains_key("queries") {
            body.insert(
                "queries".into(),
                json!([{ "use_case": use_case, "known_fields": format!("toolkit: {}", tk) }]),
            );
        } else if p.contains_key("use_case") {
            body.insert("use_case".into(), json!(use_case));
        } else if p.contains_key("query") {
            body.insert("query".into(), json!(use_case));
        } else {
            body.insert(
                "queries".into(),
                json!([{ "use_case": use_case, "known_fields": format!("toolkit: {}", tk) }]),
            );
        }
        if p.contains_key("session_id") {
            if let Some(s) = sid {
                body.insert("session_id".into(), json!(s));
            }
        }
    } else {
        body.insert(
            "queries".into(),
            json!([{ "use_case": use_case, "known_fields": format!("toolkit: {}", tk) }]),
        );
        if let Some(s) = sid {
            body.insert("session_id".into(), json!(s));
        }
    }
    Value::Object(body)
}

fn trim_json_value(v: Value, max_chars: usize) -> Value {
    let s = v.to_string();
    if s.len() <= max_chars {
        return v;
    }
    let cut: String = s.chars().take(max_chars).collect();
    json!({ "truncated": true, "preview": cut })
}

pub async fn run_tool(
    app: &AppHandle,
    action: &str,
    target_app: &str,
    tool_action: &str,
    arguments: &Value,
) -> Result<Value, String> {
    match action {
        "list_connected" | "status" => Ok(json!({
            "connected": connected_summary(app),
            "details": status(app)
        })),
        "list_actions" => {
            let Some((slug, entry)) = find_connected_app_entry(app, target_app) else {
                let connected = connected_summary(app);
                return Err(format!(
                    "{} is not connected yet. Currently connected apps: {}. Ask the user to click Connect in Pip Integrations.",
                    target_app,
                    if connected.is_empty() { "none".to_string() } else { connected.join(", ") }
                ));
            };
            let mode = entry.get("mode").and_then(|v| v.as_str()).unwrap_or("");

            if mode == "mcp_oauth" {
                let mut sess = open_mcp_oauth_session(app, &slug, &entry).await?;
                let tools = sess.list_tools().await?;
                let q_words: Vec<String> = arguments
                    .get("query")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_lowercase()
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|w| w.len() >= 2)
                    .map(|s| s.to_string())
                    .collect();
                let mut scored: Vec<(usize, &Value)> = tools
                    .iter()
                    .map(|t| {
                        let hay = format!(
                            "{} {}",
                            t.get("name").and_then(|x| x.as_str()).unwrap_or(""),
                            t.get("description").and_then(|x| x.as_str()).unwrap_or("")
                        )
                        .to_lowercase();
                        let score = q_words.iter().filter(|w| hay.contains(w.as_str())).count();
                        (score, t)
                    })
                    .collect();
                if !q_words.is_empty() {
                    scored.sort_by(|a, b| b.0.cmp(&a.0));
                }
                let items: Vec<Value> = scored
                    .into_iter()
                    .take(15)
                    .map(|(_, t)| {
                        json!({
                            "slug": t.get("name").and_then(|x| x.as_str()).unwrap_or(""),
                            "description": t.get("description").and_then(|x| x.as_str()).unwrap_or("").chars().take(160).collect::<String>(),
                            "schema": compact_schema(t.get("inputSchema").unwrap_or(&json!({})))
                        })
                    })
                    .collect();
                return Ok(json!({ "app": slug, "mode": "mcp_oauth", "actions": items }));
            }

            if mode == "connect_mcp" {
                let tk = entry.get("toolkit").and_then(|v| v.as_str()).unwrap_or(&slug);
                let q = arguments.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let mut sess = open_connect_bridge_session(app).await?;
                let tools = sess.list_tools().await?;
                let search_tool = tools.iter().find(|t| {
                    t.get("name")
                        .and_then(|v| v.as_str())
                        .map(|n| n.to_uppercase().contains("SEARCH_TOOLS"))
                        .unwrap_or(false)
                });
                let search_name = search_tool
                    .and_then(|t| t.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("COMPOSIO_SEARCH_TOOLS")
                    .to_string();
                let cached_sid = CONNECT_SESSION_ID.lock().clone();
                let search_args = build_search_tools_args(search_tool, tk, q, cached_sid.as_deref());
                let raw_res = sess.call_tool(&search_name, search_args).await?;
                if let Some(sid) = extract_session_id(&raw_res) {
                    *CONNECT_SESSION_ID.lock() = Some(sid);
                }
                let clean = trim_json_value(unwrap_mcp_tool_result(&raw_res), 9000);
                return Ok(json!({ "app": slug, "mode": "connect_mcp", "result": clean }));
            }

            if mode == "composio" {
                let key = composio_key(app);
                let tk = entry.get("toolkit").and_then(|v| v.as_str()).unwrap_or(&slug);
                let q = arguments.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let mut url = format!("{}/tools?toolkit_slug={}&limit=20", COMPOSIO_BASE, tk);
                if !q.is_empty() {
                    url.push_str(&format!("&search={}", q.replace(' ', "+")));
                }
                let r = http_client()
                    .get(&url)
                    .header("x-api-key", &key)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                let j: Value = r.json().await.unwrap_or(json!({}));
                let items: Vec<Value> = j
                    .get("items")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .take(20)
                            .map(|t| {
                                json!({
                                    "slug": t.get("slug").and_then(|x| x.as_str()).unwrap_or(""),
                                    "name": t.get("name").and_then(|x| x.as_str()).unwrap_or(""),
                                    "description": t.get("description").and_then(|x| x.as_str()).unwrap_or("").chars().take(120).collect::<String>(),
                                    "schema": compact_schema(t.get("input_parameters").unwrap_or(&json!({})))
                                })
                            })
                            .collect()
                    })
                    .unwrap_or_default();
                return Ok(json!({ "app": slug, "mode": "composio", "actions": items }));
            }

            if mode == "mcp" {
                let url = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let token = entry.get("token").and_then(|v| v.as_str()).unwrap_or("");
                let mut sess = McpSession::connect(url, token).await?;
                let tools = sess.list_tools().await?;
                let items: Vec<Value> = tools
                    .iter()
                    .take(20)
                    .map(|t| {
                        json!({
                            "slug": t.get("name").and_then(|x| x.as_str()).unwrap_or(""),
                            "description": t.get("description").and_then(|x| x.as_str()).unwrap_or("").chars().take(140).collect::<String>(),
                            "schema": compact_schema(t.get("inputSchema").unwrap_or(&json!({})))
                        })
                    })
                    .collect();
                return Ok(json!({ "app": slug, "mode": "mcp", "actions": items }));
            }

            let actions = match slug.as_str() {
                "obsidian" => vec!["list", "search", "read", "write"],
                "github" => vec!["repos", "issues", "search", "create_issue"],
                "notion" => vec!["search", "read_page"],
                "linear" => vec!["issues", "create_issue"],
                "slack" | "slackbot" => vec!["channels", "send"],
                "todoist" => vec!["tasks", "create_task", "complete_task"],
                "discord" | "discord-bot" => vec!["send"],
                _ => vec!["request"],
            };
            Ok(json!({ "app": slug, "mode": mode, "actions": actions }))
        }
        _ => {
            let req_slug = slugify(target_app);
            if req_slug == "spotify" {
                let q = arguments.get("query").and_then(|v| v.as_str()).unwrap_or("");
                return match tool_action {
                    "pause" | "stop" => crate::spotify::pause(app).await,
                    "next" | "skip" => crate::spotify::next(app).await,
                    "previous" | "prev" => crate::spotify::previous(app).await,
                    "now" => crate::spotify::now_playing(app).await,
                    _ => crate::spotify::play(app, q).await,
                };
            }
            let Some((slug, entry)) = find_connected_app_entry(app, target_app) else {
                let connected = connected_summary(app);
                return Err(format!(
                    "{} is not connected. Currently connected apps: {}. Open Pip Integrations and click Connect.",
                    target_app,
                    if connected.is_empty() { "none".to_string() } else { connected.join(", ") }
                ));
            };
            let mode = entry.get("mode").and_then(|v| v.as_str()).unwrap_or("");

            if mode == "mcp_oauth" {
                if tool_action.trim().is_empty() {
                    return Err("Pass `tool_action` (call `list_actions` first to see available tools).".into());
                }
                let mut sess = open_mcp_oauth_session(app, &slug, &entry).await?;
                let raw = sess.call_tool(tool_action.trim(), arguments.clone()).await?;
                return Ok(trim_json_value(unwrap_mcp_tool_result(&raw), 10000));
            }

            if mode == "connect_mcp" {
                if tool_action.trim().is_empty() {
                    return Err("Pass `tool_action` (call `list_actions` first to see available tools).".into());
                }
                let tk = entry.get("toolkit").and_then(|v| v.as_str()).unwrap_or(&slug);
                let mut sess = open_connect_bridge_session(app).await?;
                let tools = sess.list_tools().await?;
                let exec_tool = tools.iter().find(|t| {
                    t.get("name")
                        .and_then(|v| v.as_str())
                        .map(|n| {
                            let up = n.to_uppercase();
                            up == "COMPOSIO_MULTI_EXECUTE_TOOL" || up.contains("EXECUTE_TOOL")
                        })
                        .unwrap_or(false)
                });
                let exec_name = exec_tool
                    .and_then(|t| t.get("name").and_then(|v| v.as_str()))
                    .unwrap_or("COMPOSIO_MULTI_EXECUTE_TOOL")
                    .to_string();

                let mut clean_args = arguments.clone();
                let mut sid = clean_args
                    .as_object_mut()
                    .and_then(|o| o.remove("session_id"))
                    .and_then(|v| v.as_str().map(|s| s.to_string()))
                    .or_else(|| CONNECT_SESSION_ID.lock().clone());

                let wants_sid = exec_tool
                    .and_then(|t| t.pointer("/inputSchema/properties/session_id"))
                    .is_some();
                if wants_sid && sid.is_none() {
                    // Initialize a Composio session automatically if list_actions wasn't called first.
                    let search_tool = tools.iter().find(|t| {
                        t.get("name")
                            .and_then(|v| v.as_str())
                            .map(|n| n.to_uppercase().contains("SEARCH_TOOLS"))
                            .unwrap_or(false)
                    });
                    if let Some(st) = search_tool {
                        let sname = st.get("name").and_then(|v| v.as_str()).unwrap_or("COMPOSIO_SEARCH_TOOLS");
                        let sargs = build_search_tools_args(Some(st), tk, tool_action, None);
                        if let Ok(sr) = sess.call_tool(sname, sargs).await {
                            if let Some(found) = extract_session_id(&sr) {
                                *CONNECT_SESSION_ID.lock() = Some(found.clone());
                                sid = Some(found);
                            }
                        }
                    }
                }

                let mut payload = if exec_name.to_uppercase().contains("MULTI_EXECUTE") {
                    json!({
                        "tools": [{
                            "tool_slug": tool_action.trim(),
                            "arguments": clean_args
                        }]
                    })
                } else {
                    json!({
                        "tool_slug": tool_action.trim(),
                        "arguments": clean_args
                    })
                };
                if let Some(obj) = payload.as_object_mut() {
                    if let Some(ref s) = sid {
                        if wants_sid {
                            obj.insert("session_id".into(), json!(s));
                        }
                    }
                    if let Some(props) = exec_tool
                        .and_then(|t| t.pointer("/inputSchema/properties"))
                        .and_then(|v| v.as_object())
                    {
                        if props.contains_key("thought") {
                            obj.insert("thought".into(), json!(format!("Run {} on {}", tool_action.trim(), slug)));
                        }
                        if props.contains_key("current_step") {
                            obj.insert("current_step".into(), json!("EXECUTE"));
                        }
                        if props.contains_key("sync_response_to_workbench") {
                            obj.insert("sync_response_to_workbench".into(), json!(false));
                        }
                    }
                }
                let raw = sess.call_tool(&exec_name, payload).await?;
                if let Some(new_sid) = extract_session_id(&raw) {
                    *CONNECT_SESSION_ID.lock() = Some(new_sid);
                }
                return Ok(trim_json_value(unwrap_mcp_tool_result(&raw), 10000));
            }

            if mode == "composio" {
                let key = composio_key(app);
                let ca_id = entry.get("connectedAccountId").and_then(|v| v.as_str()).unwrap_or("");
                let uid = ensure_composio_user_id(app);
                if tool_action.trim().is_empty() {
                    return Err("Pass `tool_action` (call `list_actions` first to see the exact tool slug).".into());
                }
                let r = http_client()
                    .post(format!("{}/tools/execute/{}", COMPOSIO_BASE, tool_action.trim()))
                    .header("x-api-key", &key)
                    .json(&json!({
                        "connected_account_id": ca_id,
                        "user_id": uid,
                        "arguments": arguments
                    }))
                    .send()
                    .await
                    .map_err(|e| format!("Action execution failed: {}", e))?;
                let st = r.status().as_u16();
                let j: Value = r.json().await.unwrap_or(json!({}));
                if st >= 400 {
                    return Err(format!("Action failed ({}): {}", st, j));
                }
                return Ok(trim_json_value(j, 10000));
            }

            if mode == "vault" && slug == "obsidian" {
                return run_obsidian_vault(&entry, tool_action, arguments);
            }
            if mode == "mcp" {
                let url = entry.get("url").and_then(|v| v.as_str()).unwrap_or("");
                let token = entry.get("token").and_then(|v| v.as_str()).unwrap_or("");
                let mut sess = McpSession::connect(url, token).await?;
                let raw = sess.call_tool(tool_action.trim(), arguments.clone()).await?;
                return Ok(trim_json_value(unwrap_mcp_tool_result(&raw), 10000));
            }
            let token = entry.get("token").and_then(|v| v.as_str()).unwrap_or("");
            run_direct_api(&slug, token, tool_action, arguments).await
        }
    }
}

fn run_obsidian_vault(entry: &Value, tool_action: &str, args: &Value) -> Result<Value, String> {
    let root = PathBuf::from(entry.get("vaultPath").and_then(|v| v.as_str()).unwrap_or(""));
    if !root.exists() {
        return Err("Obsidian vault folder no longer exists.".into());
    }
    let mut notes = Vec::new();
    fn walk(base: &Path, dir: &Path, out: &mut Vec<String>, depth: usize) {
        if depth > 4 || out.len() >= 120 {
            return;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return; };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_name().to_string_lossy().starts_with('.') {
                continue;
            }
            if p.is_dir() {
                walk(base, &p, out, depth + 1);
            } else if p
                .extension()
                .and_then(|x| x.to_str())
                .map(|x| x.eq_ignore_ascii_case("md"))
                .unwrap_or(false)
            {
                if let Ok(rel) = p.strip_prefix(base) {
                    out.push(rel.to_string_lossy().replace('\\', "/"));
                }
            }
        }
    }
    match tool_action {
        "list" | "" => {
            walk(&root, &root, &mut notes, 0);
            Ok(json!({ "notes": notes }))
        }
        "search" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("").to_lowercase();
            walk(&root, &root, &mut notes, 0);
            let mut hits = Vec::new();
            for rel in notes {
                let p = root.join(&rel);
                if rel.to_lowercase().contains(&q) {
                    hits.push(json!({ "path": rel, "match": "filename" }));
                } else if let Ok(txt) = std::fs::read_to_string(&p) {
                    if let Some(pos) = txt.to_lowercase().find(&q) {
                        let start = pos.saturating_sub(40);
                        let snip: String = txt.chars().skip(start).take(160).collect();
                        hits.push(json!({ "path": rel, "snippet": snip }));
                    }
                }
                if hits.len() >= 15 {
                    break;
                }
            }
            Ok(json!({ "hits": hits }))
        }
        "read" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('/');
            let p = root.join(rel);
            let txt = std::fs::read_to_string(&p).map_err(|e| format!("Could not read note: {}", e))?;
            Ok(json!({ "path": rel, "content": txt.chars().take(6000).collect::<String>() }))
        }
        "write" => {
            let rel = args.get("path").and_then(|v| v.as_str()).unwrap_or("").trim_start_matches('/');
            let content = args.get("content").and_then(|v| v.as_str()).unwrap_or("");
            if rel.is_empty() || rel.contains("..") {
                return Err("Invalid note path.".into());
            }
            let mut p = root.join(rel);
            if p.extension().is_none() {
                p.set_extension("md");
            }
            if let Some(par) = p.parent() {
                let _ = std::fs::create_dir_all(par);
            }
            std::fs::write(&p, content).map_err(|e| format!("Could not write note: {}", e))?;
            Ok(json!({ "ok": true, "path": p.to_string_lossy() }))
        }
        other => Err(format!("Unknown Obsidian action '{}'. Use list, search, read, or write.", other)),
    }
}

async fn run_direct_api(slug: &str, token: &str, action: &str, args: &Value) -> Result<Value, String> {
    let client = http_client();
    match slug {
        "github" => match action {
            "repos" | "" => {
                let r = client.get("https://api.github.com/user/repos?sort=updated&per_page=15").bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                let arr: Value = r.json().await.unwrap_or(json!([]));
                let list: Vec<Value> = arr.as_array().map(|a| a.iter().map(|x| json!({ "name": x["full_name"], "private": x["private"], "url": x["html_url"], "desc": x["description"] })).collect()).unwrap_or_default();
                Ok(json!({ "repos": list }))
            }
            "issues" => {
                let repo = args.get("repo").and_then(|v| v.as_str()).unwrap_or("");
                let url = if repo.is_empty() { "https://api.github.com/issues?per_page=15".to_string() } else { format!("https://api.github.com/repos/{}/issues?per_page=15", repo) };
                let r = client.get(&url).bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                let arr: Value = r.json().await.unwrap_or(json!([]));
                let list: Vec<Value> = arr.as_array().map(|a| a.iter().map(|x| json!({ "number": x["number"], "title": x["title"], "state": x["state"], "url": x["html_url"] })).collect()).unwrap_or_default();
                Ok(json!({ "issues": list }))
            }
            "create_issue" => {
                let repo = args.get("repo").and_then(|v| v.as_str()).ok_or("Missing `repo` (owner/name)")?;
                let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing `title`")?;
                let body = args.get("body").and_then(|v| v.as_str()).unwrap_or("");
                let r = client.post(format!("https://api.github.com/repos/{}/issues", repo)).bearer_auth(token).json(&json!({ "title": title, "body": body })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({ "ok": true })))
            }
            _ => {
                let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
                let r = client.get(format!("https://api.github.com/search/repositories?q={}&per_page=10", q.replace(' ', "+"))).bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
        },
        "notion" => {
            let q = args.get("query").and_then(|v| v.as_str()).unwrap_or("");
            let r = client
                .post("https://api.notion.com/v1/search")
                .bearer_auth(token)
                .header("Notion-Version", "2022-06-28")
                .json(&json!({ "query": q, "page_size": 12 }))
                .send()
                .await
                .map_err(|e| e.to_string())?;
            Ok(r.json().await.unwrap_or(json!({})))
        }
        "linear" => match action {
            "create_issue" => {
                let title = args.get("title").and_then(|v| v.as_str()).ok_or("Missing `title`")?;
                let team_id = args.get("teamId").and_then(|v| v.as_str()).ok_or("Missing `teamId`")?;
                let r = client.post("https://api.linear.app/graphql").header("Authorization", token).json(&json!({ "query": "mutation($t:String!,$team:String!){ issueCreate(input:{title:$t,teamId:$team}){ success issue{ identifier title url } } }", "variables": { "t": title, "team": team_id } })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
            _ => {
                let r = client.post("https://api.linear.app/graphql").header("Authorization", token).json(&json!({ "query": "{ issues(first: 15) { nodes { identifier title state { name } url } } }" })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
        },
        "slack" | "slackbot" => match action {
            "send" => {
                let channel = args.get("channel").and_then(|v| v.as_str()).ok_or("Missing `channel`")?;
                let text = args.get("text").and_then(|v| v.as_str()).ok_or("Missing `text`")?;
                let r = client.post("https://slack.com/api/chat.postMessage").bearer_auth(token).json(&json!({ "channel": channel, "text": text })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
            _ => {
                let r = client.get("https://slack.com/api/conversations.list?limit=25").bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
        },
        "todoist" => match action {
            "create_task" => {
                let content = args.get("content").or_else(|| args.get("title")).and_then(|v| v.as_str()).ok_or("Missing `content`")?;
                let r = client.post("https://api.todoist.com/rest/v2/tasks").bearer_auth(token).json(&json!({ "content": content })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
            "complete_task" => {
                let id = args.get("id").and_then(|v| v.as_str()).ok_or("Missing `id`")?;
                let r = client.post(format!("https://api.todoist.com/rest/v2/tasks/{}/close", id)).bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                Ok(json!({ "ok": r.status().is_success() }))
            }
            _ => {
                let r = client.get("https://api.todoist.com/rest/v2/tasks").bearer_auth(token).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!([])))
            }
        },
        "discord" | "discord-bot" => {
            let text = args.get("content").or_else(|| args.get("text")).and_then(|v| v.as_str()).ok_or("Missing `content`")?;
            if token.starts_with("http") {
                let r = client.post(token).json(&json!({ "content": text })).send().await.map_err(|e| e.to_string())?;
                Ok(json!({ "ok": r.status().is_success() }))
            } else {
                let channel = args.get("channel_id").or_else(|| args.get("channel")).and_then(|v| v.as_str()).ok_or("Missing `channel_id`")?;
                let auth = if token.starts_with("Bot ") { token.to_string() } else { format!("Bot {}", token) };
                let r = client.post(format!("https://discord.com/api/v10/channels/{}/messages", channel)).header("Authorization", auth).json(&json!({ "content": text })).send().await.map_err(|e| e.to_string())?;
                Ok(r.json().await.unwrap_or(json!({})))
            }
        }
        _ => Err(format!("Direct execution for '{}' requires OAuth sign-in or a custom MCP server URL.", slug)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn direct_mcp_dcr_catalog_covers_major_apps() {
        assert_eq!(direct_mcp_url("notion"), Some("https://mcp.notion.com/mcp"));
        assert_eq!(direct_mcp_url("linear"), Some("https://mcp.linear.app/mcp"));
        assert_eq!(direct_mcp_url("jira"), Some("https://mcp.atlassian.com/v1/mcp"));
        assert_eq!(direct_mcp_url("confluence"), Some("https://mcp.atlassian.com/v1/mcp"));
        assert_eq!(direct_mcp_url("dropbox"), Some("https://mcp.dropbox.com/mcp"));
        assert_eq!(direct_mcp_url("todoist"), Some("https://ai.todoist.net/mcp"));
    }

    #[test]
    fn parses_json_and_sse_mcp_responses() {
        let j = parse_mcp_response(r#"{"jsonrpc":"2.0","id":1,"result":{"tools":[{"name":"search"}]}}"#).unwrap();
        assert_eq!(j["result"]["tools"][0]["name"], "search");

        let sse = "event: message\ndata: {\"jsonrpc\":\"2.0\",\"id\":2,\"result\":{\"ok\":true}}\n\n";
        let s = parse_mcp_response(sse).unwrap();
        assert_eq!(s["result"]["ok"], true);
    }

    #[test]
    fn extracts_redirect_url_and_active_status_from_nested_mcp_text() {
        let payload = json!({
            "content": [{
                "type": "text",
                "text": "{\"results\":{\"gmail\":{\"status\":\"INITIATED\",\"redirect_url\":\"https://connect.composio.dev/link/abc123\"}}}"
            }]
        });
        assert_eq!(
            extract_redirect_url(&payload).as_deref(),
            Some("https://connect.composio.dev/link/abc123")
        );
        assert!(!response_is_active(&payload));

        let active = json!({
            "content": [{
                "type": "text",
                "text": "{\"results\":{\"gmail\":{\"status\":\"ACTIVE\"}}}"
            }]
        });
        assert!(response_is_active(&active));
    }

    #[test]
    fn pkce_and_percent_decode_work() {
        // RFC 7636 Appendix B test vector
        assert_eq!(
            pkce_challenge("dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk"),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(percent_decode("abc%2F123%3D+ok"), "abc/123= ok");
    }

    #[test]
    fn unwraps_mcp_content_and_extracts_session_id_and_compact_schema() {
        let wrapped = json!({
            "content": [{
                "type": "text",
                "text": "{\"session_id\":\"sess_42\",\"tools\":[{\"slug\":\"DISCORD_LIST_MESSAGES\"}]}"
            }]
        });
        assert_eq!(extract_session_id(&wrapped).as_deref(), Some("sess_42"));
        let unwrapped = unwrap_mcp_tool_result(&wrapped);
        assert_eq!(unwrapped["session_id"], "sess_42");
        assert_eq!(unwrapped["tools"][0]["slug"], "DISCORD_LIST_MESSAGES");

        let schema = json!({
            "type": "object",
            "required": ["pages"],
            "properties": {
                "pages": {
                    "type": "array",
                    "description": "Pages to create in Notion",
                    "items": { "type": "object", "properties": { "properties": {}, "content": {} } }
                }
            }
        });
        let compact = compact_schema(&schema);
        assert_eq!(compact["required"][0], "pages");
        assert_eq!(compact["properties"]["pages"]["type"], "array");
    }
}
