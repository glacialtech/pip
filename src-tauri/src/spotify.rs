// Spotify integration — two ways to connect, simplest first:
//
// 1. Desktop (default, one click, no account setup): pip links to the Spotify
//    desktop app through Windows' media session API (GSMTC). Play / pause /
//    skip / loop, the current track and its album art all work silently in the
//    background, with no developer app, Client ID or Premium needed.
// 2. Account (optional upgrade): OAuth 2.0 PKCE sign-in with the Spotify Web
//    API, which adds "play any song by name" without touching the window.
//    Spotify caps developer-mode apps at a handful of allowlisted users, so this
//    path needs a Client ID (DEFAULT_CLIENT_ID or one the user pastes).

use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};
use tauri::{AppHandle, Manager};
use tauri_plugin_opener::OpenerExt;

// A default Spotify app Client ID shipped with pip so users can connect with a
// single click (just sign in). Fill this once with pip's own registered app
// (developer.spotify.com â†’ add redirect URI http://127.0.0.1:8899/callback).
// When empty, pip falls back to a Client ID the user pastes under "advanced".
const DEFAULT_CLIENT_ID: &str = "";

const REDIRECT: &str = "http://127.0.0.1:8899/callback";
const SCOPES: &str = "user-modify-playback-state user-read-playback-state user-read-currently-playing";
const AUTH_PORT: u16 = 8899;

fn unix_now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs() as i64).unwrap_or(0)
}

// Percent-encode everything outside the unreserved set (safe for every URL param).
fn enc(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => out.push(b as char),
            _ => out.push_str(&format!("%{:02X}", b)),
        }
    }
    out
}

fn new_verifier() -> String {
    // Three v4 UUIDs (96 hex chars) â†’ take 64 for a high-entropy PKCE verifier.
    let s = format!(
        "{}{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    );
    s.chars().take(64).collect()
}

fn challenge(verifier: &str) -> String {
    use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
    use sha2::{Digest, Sha256};
    let mut h = Sha256::new();
    h.update(verifier.as_bytes());
    URL_SAFE_NO_PAD.encode(h.finalize())
}

fn sp_cfg(app: &AppHandle) -> Value {
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .raw()
        .get("integrations")
        .and_then(|i| i.get("spotify"))
        .cloned()
        .unwrap_or_else(|| json!({}))
}

fn str_field(cfg: &Value, key: &str) -> String {
    cfg.get(key).and_then(|v| v.as_str()).unwrap_or("").trim().to_string()
}

// The Client ID to use: the user's saved one, else the shipped default.
fn client_id_for(cfg: &Value) -> String {
    let saved = str_field(cfg, "clientId");
    if saved.is_empty() { DEFAULT_CLIENT_ID.trim().to_string() } else { saved }
}

fn save(app: &AppHandle, patch: Value) {
    app.state::<crate::state::AppState>()
        .config
        .lock()
        .set(json!({ "integrations": { "spotify": patch } }));
}

// "account" when signed in through the Web API, "desktop" when linked to the
// local Spotify app, "" when not connected.
fn mode_of(cfg: &Value) -> String {
    if !cfg.get("connected").and_then(|v| v.as_bool()).unwrap_or(false) {
        return String::new();
    }
    let m = str_field(cfg, "mode");
    if m == "desktop" || m == "account" || m == "headless" {
        return m;
    }
    if str_field(cfg, "refreshToken").is_empty() { "desktop".into() } else { "account".into() }
}

fn is_headless(cfg: &Value) -> bool {
    mode_of(cfg) == "headless"
}

// True when pip talks to Spotify's Web API: a signed-in account, or the headless
// player (whose logged-in session mints Web API tokens itself).
fn is_account(cfg: &Value) -> bool {
    is_headless(cfg)
        || (mode_of(cfg) == "account"
            && (!str_field(cfg, "accessToken").is_empty() || !str_field(cfg, "refreshToken").is_empty()))
}

/// Start pip's hidden Spotify device in the background at launch when it's the chosen mode.
pub fn warm_up(app: &AppHandle) {
    if is_headless(&sp_cfg(app)) {
        tauri::async_runtime::spawn(async {
            if let Err(e) = crate::spotify_headless::ensure_started().await {
                log::warn!("headless Spotify didn't start: {}", e);
            }
        });
    }
}

// Spotify desktop installed (classic installer or Microsoft Store build)?
fn desktop_installed() -> bool {
    let mut cands: Vec<std::path::PathBuf> = Vec::new();
    if let Some(roaming) = dirs::config_dir() {
        cands.push(roaming.join("Spotify").join("Spotify.exe"));
    }
    if let Some(local) = dirs::data_local_dir() {
        cands.push(local.join("Microsoft").join("WindowsApps").join("Spotify.exe"));
        cands.push(local.join("Microsoft").join("WindowsApps").join("SpotifyAB.SpotifyMusic_zpdnekdrzrea0"));
    }
    cands.iter().any(|p| p.exists())
}

// Public connection status, safe to hand the renderer (no tokens).
pub fn status(app: &AppHandle) -> Value {
    let cfg = sp_cfg(app);
    let mode = mode_of(&cfg);
    json!({
        "connected": !mode.is_empty(),
        "mode": mode,
        "name": str_field(&cfg, "name"),
        "hasClientId": !str_field(&cfg, "clientId").is_empty(),
        "canSignIn": !client_id_for(&cfg).is_empty(),
        "desktopInstalled": desktop_installed(),
        "headlessAvailable": cfg!(feature = "headless-spotify"),
        "headlessLinked": crate::spotify_headless::is_linked(),
    })
}

// Block on a one-shot loopback server to catch Spotify's OAuth redirect.
fn wait_for_code(expected_state: String) -> Result<String, String> {
    use std::io::{Read, Write};
    use std::net::TcpListener;

    let listener = TcpListener::bind(("127.0.0.1", AUTH_PORT))
        .map_err(|e| format!("Couldn't open the local sign-in port {}: {}", AUTH_PORT, e))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| e.to_string())?;

    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(180);
    loop {
        if std::time::Instant::now() > deadline {
            return Err("Spotify sign-in timed out. Try connecting again.".into());
        }
        let mut stream = match listener.accept() {
            Ok((s, _)) => s,
            Err(ref e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(std::time::Duration::from_millis(150));
                continue;
            }
            Err(e) => return Err(e.to_string()),
        };
        let mut buf = [0u8; 4096];
        let n = stream.read(&mut buf).unwrap_or(0);
        let req = String::from_utf8_lossy(&buf[..n]);
        let path = req.lines().next().unwrap_or("").split_whitespace().nth(1).unwrap_or("").to_string();

        let body = "<!doctype html><html><body style=\"font-family:system-ui,sans-serif;background:#0d0f14;color:#eceef2;text-align:center;padding-top:16vh\"><h2>pip is connected to Spotify</h2><p style=\"color:#9aa0a6\">You can close this tab and go back to pip.</p></body></html>";
        let resp = format!(
            "HTTP/1.1 200 OK\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
            body.len(),
            body
        );
        let _ = stream.write_all(resp.as_bytes());

        let query = match path.split_once('?') {
            Some((_, q)) => q.to_string(),
            None => continue,
        };
        let (mut code, mut got_state) = (None, None);
        for pair in query.split('&') {
            let mut it = pair.splitn(2, '=');
            let k = it.next().unwrap_or("");
            let v = it.next().unwrap_or("");
            match k {
                "code" => code = Some(v.to_string()),
                "state" => got_state = Some(v.to_string()),
                "error" => return Err(format!("Spotify sign-in was denied ({}).", v)),
                _ => {}
            }
        }
        if got_state.as_deref() != Some(expected_state.as_str()) {
            return Err("Spotify sign-in failed a security check (state mismatch).".into());
        }
        return code.ok_or_else(|| "No authorization code came back from Spotify.".into());
    }
}

async fn post_token(params: &[(&str, &str)]) -> Result<Value, String> {
    let res = reqwest::Client::new()
        .post("https://accounts.spotify.com/api/token")
        .form(params)
        .send()
        .await
        .map_err(|_| "Couldn't reach Spotify to sign in. Check your connection.".to_string())?;
    if !res.status().is_success() {
        let detail: String = res.text().await.unwrap_or_default().chars().take(300).collect();
        return Err(format!("Spotify sign-in failed: {}", detail));
    }
    res.json::<Value>().await.map_err(|e| e.to_string())
}

fn store_tokens(app: &AppHandle, tok: &Value) {
    let access = tok.get("access_token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let expires_in = tok.get("expires_in").and_then(|v| v.as_i64()).unwrap_or(3600);
    let mut patch = json!({
        "accessToken": access,
        "expiresAt": unix_now() + expires_in - 60,
    });
    // Refresh responses may omit refresh_token — keep the existing one then.
    if let Some(r) = tok.get("refresh_token").and_then(|v| v.as_str()) {
        patch["refreshToken"] = json!(r);
    }
    save(app, patch);
}

// One-click connect. mode "desktop" (default) links the local Spotify app;
// mode "account" runs the Web API sign-in.
pub async fn connect(app: &AppHandle, mode: &str) -> Result<Value, String> {
    if mode == "account" {
        return connect_account(app).await;
    }
    if mode == "headless" {
        let user = crate::spotify_headless::link().await?;
        let name = if user.is_empty() { "Spotify (pip player)".to_string() } else { user };
        save(app, json!({ "connected": true, "mode": "headless", "name": name }));
        return Ok(status(app));
    }
    connect_desktop(app).await
}

async fn connect_desktop(app: &AppHandle) -> Result<Value, String> {
    let running = local::find_session_blocking().await;
    if !running {
        if !desktop_installed() {
            let _ = app
                .opener()
                .open_url("https://www.spotify.com/download/windows/", None::<&str>);
            return Err("Spotify isn't installed yet. pip opened the download page. Install it, then click Connect again.".into());
        }
        // Launch Spotify quietly via its URI handler so the media session exists.
        let _ = app.opener().open_url("spotify:", None::<&str>);
    }
    save(app, json!({ "connected": true, "mode": "desktop", "name": "Spotify app" }));
    Ok(status(app))
}

async fn connect_account(app: &AppHandle) -> Result<Value, String> {
    let cfg = sp_cfg(app);
    let client_id = client_id_for(&cfg);
    if client_id.is_empty() {
        return Err("NO_CLIENT_ID: paste a Spotify Client ID below to sign in with your account.".into());
    }

    let verifier = new_verifier();
    let state = uuid::Uuid::new_v4().simple().to_string();
    let auth_url = format!(
        "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        enc(&client_id),
        enc(REDIRECT),
        enc(&challenge(&verifier)),
        enc(&state),
        enc(SCOPES),
    );

    let waiter = tokio::task::spawn_blocking(move || wait_for_code(state));
    // Give the listener a moment to bind before the browser hits the redirect.
    tokio::time::sleep(std::time::Duration::from_millis(250)).await;
    app.opener()
        .open_url(auth_url, None::<&str>)
        .map_err(|e| format!("Couldn't open the Spotify sign-in page: {}", e))?;

    let code = waiter.await.map_err(|e| e.to_string())??;

    let tok = post_token(&[
        ("grant_type", "authorization_code"),
        ("code", &code),
        ("redirect_uri", REDIRECT),
        ("client_id", &client_id),
        ("code_verifier", &verifier),
    ])
    .await?;
    store_tokens(app, &tok);

    let access = tok.get("access_token").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let name = profile_name(&access).await.unwrap_or_default();
    save(app, json!({ "connected": true, "mode": "account", "name": name }));
    Ok(status(app))
}

pub fn disconnect(app: &AppHandle) -> Value {
    if is_headless(&sp_cfg(app)) {
        tauri::async_runtime::spawn(crate::spotify_headless::unlink());
    }
    save(app, json!({ "connected": false, "mode": "", "name": "", "accessToken": "", "refreshToken": "", "expiresAt": 0 }));
    status(app)
}

async fn ensure_token(app: &AppHandle) -> Result<String, String> {
    let cfg = sp_cfg(app);
    if is_headless(&cfg) {
        return crate::spotify_headless::web_token().await;
    }
    let access = str_field(&cfg, "accessToken");
    let expires_at = cfg.get("expiresAt").and_then(|v| v.as_i64()).unwrap_or(0);
    if !access.is_empty() && unix_now() < expires_at {
        return Ok(access);
    }
    let refresh = str_field(&cfg, "refreshToken");
    let client_id = client_id_for(&cfg);
    if refresh.is_empty() || client_id.is_empty() {
        return Err("Connect pip to Spotify first (Integrations).".into());
    }
    let tok = post_token(&[
        ("grant_type", "refresh_token"),
        ("refresh_token", &refresh),
        ("client_id", &client_id),
    ])
    .await
    .map_err(|_| "Spotify sign-in expired — reconnect in Integrations.".to_string())?;
    store_tokens(app, &tok);
    Ok(tok.get("access_token").and_then(|v| v.as_str()).unwrap_or("").to_string())
}

async fn profile_name(token: &str) -> Result<String, String> {
    let res = reqwest::Client::new()
        .get("https://api.spotify.com/v1/me")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let j: Value = res.json().await.unwrap_or(json!({}));
    Ok(j.get("display_name").and_then(|v| v.as_str()).unwrap_or("Spotify").to_string())
}

// (track uri, "Song — Artist", album uri)
async fn search_track(token: &str, query: &str) -> Result<Option<(String, String, String)>, String> {
    let url = format!("https://api.spotify.com/v1/search?q={}&type=track&limit=1", enc(query));
    let res = reqwest::Client::new()
        .get(&url)
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let j: Value = res.json().await.unwrap_or(json!({}));
    let item = j.pointer("/tracks/items/0");
    match item {
        Some(t) => {
            let uri = t.get("uri").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let name = t.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let artist = t.pointer("/artists/0/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let album = t.pointer("/album/uri").and_then(|v| v.as_str()).unwrap_or("").to_string();
            if uri.is_empty() {
                Ok(None)
            } else {
                Ok(Some((uri, format!("{} — {}", name, artist), album)))
            }
        }
        None => Ok(None),
    }
}

// Translate the common "no active device" case into a clear, actionable message.
fn device_hint(status: u16, detail: &str) -> String {
    if status == 404 {
        "No active Spotify device. Open Spotify (it can stay minimized in the background), start any track once, then try again.".to_string()
    } else if status == 403 {
        "Spotify refused the request — this usually needs Spotify Premium for remote playback control.".to_string()
    } else {
        format!("Spotify playback error ({}). {}", status, detail)
    }
}

async fn player_put(app: &AppHandle, path: &str, body: Option<Value>) -> Result<(), String> {
    let token = ensure_token(app).await?;
    let mut req = reqwest::Client::new()
        .put(format!("https://api.spotify.com/v1/me/player{}", path))
        .bearer_auth(token);
    req = match body {
        Some(b) => req.json(&b),
        None => req.header("Content-Length", "0"),
    };
    let res = req.send().await.map_err(|e| e.to_string())?;
    let st = res.status().as_u16();
    if (200..300).contains(&st) {
        Ok(())
    } else {
        let detail: String = res.text().await.unwrap_or_default().chars().take(200).collect();
        Err(device_hint(st, &detail))
    }
}

async fn player_post(app: &AppHandle, path: &str) -> Result<(), String> {
    let token = ensure_token(app).await?;
    let res = reqwest::Client::new()
        .post(format!("https://api.spotify.com/v1/me/player{}", path))
        .bearer_auth(token)
        .header("Content-Length", "0")
        .send()
        .await
        .map_err(|e| e.to_string())?;
    let st = res.status().as_u16();
    if (200..300).contains(&st) {
        Ok(())
    } else {
        let detail: String = res.text().await.unwrap_or_default().chars().take(200).collect();
        Err(device_hint(st, &detail))
    }
}

// ── Playback: account (Web API) when signed in, else the desktop app ──────

fn local_note(v: Value) -> Value {
    let mut v = v;
    v["via"] = json!("desktop");
    v
}

// Play a specific song by name, or resume playback when the query is empty.
pub async fn play(app: &AppHandle, query: &str) -> Result<Value, String> {
    let q = query.trim();
    let cfg = sp_cfg(app);
    if is_headless(&cfg) {
        if q.is_empty() {
            // Resume wherever playback lives (phone, pip…); if nothing is active,
            // wake pip's own device and resume there.
            if player_put(app, "/play", None).await.is_ok() {
                return Ok(json!({ "ok": true, "action": "resume", "via": "headless" }));
            }
            crate::spotify_headless::control("activate").await?;
            crate::spotify_headless::control("play").await?;
            return Ok(json!({ "ok": true, "action": "resume", "via": "headless" }));
        }
        let token = ensure_token(app).await?;
        return match search_track(&token, q).await? {
            Some((uri, label, album)) => {
                crate::spotify_headless::play_uri(&uri, Some(&album)).await?;
                Ok(json!({ "ok": true, "action": "play", "track": label, "via": "headless", "note": "Playing through pip's own hidden Spotify player — no Spotify window needed." }))
            }
            None => Err(format!("Couldn't find \"{}\" on Spotify.", q)),
        };
    }
    if is_account(&cfg) {
        if q.is_empty() {
            match player_put(app, "/play", None).await {
                Ok(()) => return Ok(json!({ "ok": true, "action": "resume" })),
                Err(e) => return local::control("play").await.map(local_note).map_err(|_| e),
            }
        }
        let token = ensure_token(app).await?;
        return match search_track(&token, q).await? {
            Some((uri, label, _album)) => {
                player_put(app, "/play", Some(json!({ "uris": [uri] }))).await?;
                Ok(json!({ "ok": true, "action": "play", "track": label }))
            }
            None => Err(format!("Couldn't find \"{}\" on Spotify.", q)),
        };
    }
    if q.is_empty() {
        return local::control("play").await.map(local_note);
    }
    // Desktop mode can't search the catalog silently. Open Spotify's own search
    // for the song so the agent (or user) can start the top result.
    let uri = format!("spotify:search:{}", enc(q));
    app.opener()
        .open_url(uri, None::<&str>)
        .map_err(|e| format!("Couldn't open Spotify: {}", e))?;
    Ok(json!({
        "ok": true,
        "action": "search",
        "via": "desktop",
        "query": q,
        "note": "Spotify is showing search results for this song. Click the top song result (click_text with the song title) to start it. Signing in with a Spotify account in Integrations lets pip play songs directly without the window."
    }))
}

async fn account_or_local<F, Fut>(app: &AppHandle, local_action: &str, web: F) -> Result<Value, String>
where
    F: FnOnce() -> Fut,
    Fut: std::future::Future<Output = Result<Value, String>>,
{
    let cfg = sp_cfg(app);
    if is_headless(&cfg) {
        return match web().await {
            Ok(v) => Ok(v),
            Err(e) => match local_action {
                a if matches!(a, "pause" | "next" | "previous") || a.starts_with("seek:") => crate::spotify_headless::control(local_action)
                    .await
                    .map(|_| json!({ "ok": true, "action": local_action, "via": "headless" }))
                    .map_err(|_| e),
                _ => Err(e),
            },
        };
    }
    if is_account(&cfg) {
        match web().await {
            Ok(v) => return Ok(v),
            Err(e) => return local::control(local_action).await.map(local_note).map_err(|_| e),
        }
    }
    local::control(local_action).await.map(local_note)
}

pub async fn pause(app: &AppHandle) -> Result<Value, String> {
    account_or_local(app, "pause", || async {
        player_put(app, "/pause", None).await?;
        Ok(json!({ "ok": true, "action": "pause" }))
    })
    .await
}

pub async fn next(app: &AppHandle) -> Result<Value, String> {
    account_or_local(app, "next", || async {
        player_post(app, "/next").await?;
        Ok(json!({ "ok": true, "action": "next" }))
    })
    .await
}

pub async fn previous(app: &AppHandle) -> Result<Value, String> {
    account_or_local(app, "previous", || async {
        player_post(app, "/previous").await?;
        Ok(json!({ "ok": true, "action": "previous" }))
    })
    .await
}

/// Jump to a position in the current track (milliseconds).
pub async fn seek(app: &AppHandle, position_ms: u64) -> Result<Value, String> {
    let local_action = format!("seek:{}", position_ms);
    account_or_local(app, &local_action, || async move {
        player_put(app, &format!("/seek?position_ms={}", position_ms), None).await?;
        Ok(json!({ "ok": true, "action": "seek", "position_ms": position_ms }))
    })
    .await
}

// state = "track" | "context" | "off"
pub async fn set_repeat(app: &AppHandle, state: &str) -> Result<Value, String> {
    let s = match state {
        "track" | "context" | "off" => state,
        _ => "off",
    };
    let local_action = format!("repeat:{}", s);
    account_or_local(app, &local_action, || async move {
        player_put(app, &format!("/repeat?state={}", s), None).await?;
        Ok(json!({ "ok": true, "repeat": s }))
    })
    .await
}

async fn web_now_playing(app: &AppHandle) -> Result<Value, String> {
    let token = ensure_token(app).await?;
    // /me/player carries playback state (repeat/shuffle) plus the current item.
    let res = reqwest::Client::new()
        .get("https://api.spotify.com/v1/me/player")
        .bearer_auth(token)
        .send()
        .await
        .map_err(|e| e.to_string())?;
    if res.status().as_u16() == 204 || !res.status().is_success() {
        return Ok(json!({ "playing": false, "hasDevice": false }));
    }
    let j: Value = res.json().await.unwrap_or(json!({}));
    let name = j.pointer("/item/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let artist = j.pointer("/item/artists/0/name").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let art = j.pointer("/item/album/images/0/url").and_then(|v| v.as_str()).unwrap_or("").to_string();
    let is_playing = j.get("is_playing").and_then(|v| v.as_bool()).unwrap_or(false);
    let repeat = j.get("repeat_state").and_then(|v| v.as_str()).unwrap_or("off").to_string();
    let shuffle = j.get("shuffle_state").and_then(|v| v.as_bool()).unwrap_or(false);
    let progress = j.get("progress_ms").and_then(|v| v.as_i64()).unwrap_or(0);
    let duration = j.pointer("/item/duration_ms").and_then(|v| v.as_i64()).unwrap_or(0);
    Ok(json!({
        "playing": is_playing,
        "hasDevice": true,
        "track": name,
        "artist": artist,
        "art": art,
        "repeat": repeat,
        "shuffle": shuffle,
        "progress": progress,
        "duration": duration,
        "via": "account",
    }))
}

pub async fn now_playing(app: &AppHandle) -> Result<Value, String> {
    let cfg = sp_cfg(app);
    let mode = mode_of(&cfg);
    let connected = !mode.is_empty();
    let account_name = str_field(&cfg, "name");
    let mut out = if is_account(&cfg) {
        match web_now_playing(app).await {
            Ok(v) if v.get("hasDevice").and_then(|x| x.as_bool()).unwrap_or(false) => v,
            _ => local::now_playing().await.unwrap_or_else(|_| json!({ "playing": false, "hasDevice": false })),
        }
    } else {
        local::now_playing().await?
    };
    if let Some(obj) = out.as_object_mut() {
        obj.insert("connected".into(), json!(connected));
        obj.insert("mode".into(), json!(mode));
        if !account_name.is_empty() {
            obj.insert("accountName".into(), json!(account_name));
        }
    }
    Ok(out)
}

// ── Windows media session (GSMTC) bridge for the Spotify desktop app ──────
mod local {
    use serde_json::Value;

    #[cfg(windows)]
    mod imp {
        use base64::{engine::general_purpose::STANDARD, Engine};
        use once_cell::sync::Lazy;
        use parking_lot::Mutex;
        use serde_json::{json, Value};
        use windows::Media::Control::{
            GlobalSystemMediaTransportControlsSession as Session,
            GlobalSystemMediaTransportControlsSessionManager as Manager,
            GlobalSystemMediaTransportControlsSessionPlaybackStatus as PlaybackStatus,
        };
        use windows::Media::MediaPlaybackAutoRepeatMode as Repeat;
        use windows::Storage::Streams::DataReader;
        use windows::Win32::System::Com::{CoInitializeEx, COINIT_MULTITHREADED};

        // (track key, data URL) so the 4.5s poll doesn't re-encode the same cover.
        static ART_CACHE: Lazy<Mutex<(String, String)>> = Lazy::new(|| Mutex::new((String::new(), String::new())));

        fn init() {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
        }

        // Prefer Spotify's session; fall back to nothing (never hijack other players).
        pub fn spotify_session() -> Option<Session> {
            init();
            let mgr = Manager::RequestAsync().ok()?.get().ok()?;
            let sessions = mgr.GetSessions().ok()?;
            let n = sessions.Size().ok()?;
            for i in 0..n {
                if let Ok(s) = sessions.GetAt(i) {
                    let id = s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
                    if id.to_ascii_lowercase().contains("spotify") {
                        return Some(s);
                    }
                }
            }
            None
        }

        fn art_data_url(s: &Session, key: &str) -> String {
            {
                let cache = ART_CACHE.lock();
                if !key.is_empty() && cache.0 == key {
                    return cache.1.clone();
                }
            }
            let url = (|| -> windows::core::Result<String> {
                let props = s.TryGetMediaPropertiesAsync()?.get()?;
                let thumb = props.Thumbnail()?;
                let stream = thumb.OpenReadAsync()?.get()?;
                let size = stream.Size()? as u32;
                if size == 0 || size > 4 * 1024 * 1024 {
                    return Ok(String::new());
                }
                let mime = stream.ContentType().map(|h| h.to_string()).unwrap_or_default();
                let input = stream.GetInputStreamAt(0)?;
                let reader = DataReader::CreateDataReader(&input)?;
                reader.LoadAsync(size)?.get()?;
                let mut buf = vec![0u8; size as usize];
                reader.ReadBytes(&mut buf)?;
                let mime = if mime.starts_with("image/") { mime } else { "image/png".to_string() };
                Ok(format!("data:{};base64,{}", mime, STANDARD.encode(&buf)))
            })()
            .unwrap_or_default();
            if !url.is_empty() {
                *ART_CACHE.lock() = (key.to_string(), url.clone());
            }
            url
        }

        pub fn now_playing() -> Value {
            let Some(s) = spotify_session() else {
                return json!({ "playing": false, "hasDevice": false, "via": "desktop" });
            };
            let (track, artist) = s
                .TryGetMediaPropertiesAsync()
                .and_then(|op| op.get())
                .map(|p| {
                    (
                        p.Title().map(|h| h.to_string()).unwrap_or_default(),
                        p.Artist().map(|h| h.to_string()).unwrap_or_default(),
                    )
                })
                .unwrap_or_default();
            let (playing, repeat) = s
                .GetPlaybackInfo()
                .map(|info| {
                    let playing = info.PlaybackStatus().map(|st| st == PlaybackStatus::Playing).unwrap_or(false);
                    let repeat = info
                        .AutoRepeatMode()
                        .and_then(|r| r.Value())
                        .map(|r| {
                            if r == Repeat::Track {
                                "track"
                            } else if r == Repeat::List {
                                "context"
                            } else {
                                "off"
                            }
                        })
                        .unwrap_or("off");
                    (playing, repeat)
                })
                .unwrap_or((false, "off"));
            let (progress, duration) = s
                .GetTimelineProperties()
                .map(|t| {
                    let pos = t.Position().map(|d| d.Duration / 10_000).unwrap_or(0);
                    let end = t.EndTime().map(|d| d.Duration / 10_000).unwrap_or(0);
                    (pos, end)
                })
                .unwrap_or((0, 0));
            let key = format!("{}\u{1f}{}", track, artist);
            let art = if track.is_empty() { String::new() } else { art_data_url(&s, &key) };
            json!({
                "playing": playing,
                "hasDevice": true,
                "track": track,
                "artist": artist,
                "art": art,
                "repeat": repeat,
                "shuffle": false,
                "progress": progress,
                "duration": duration,
                "via": "desktop",
            })
        }

        pub fn control(action: &str) -> Result<Value, String> {
            let s = spotify_session().ok_or_else(|| {
                "Spotify isn't running. Open the Spotify app (it can stay minimized) and try again.".to_string()
            })?;
            let done = match action {
                "play" => s.TryPlayAsync().and_then(|op| op.get()),
                "pause" => s.TryPauseAsync().and_then(|op| op.get()),
                "toggle" => s.TryTogglePlayPauseAsync().and_then(|op| op.get()),
                "next" => s.TrySkipNextAsync().and_then(|op| op.get()),
                "previous" => s.TrySkipPreviousAsync().and_then(|op| op.get()),
                a if a.starts_with("repeat:") => {
                    let mode = match &a[7..] {
                        "track" => Repeat::Track,
                        "context" => Repeat::List,
                        _ => Repeat::None,
                    };
                    s.TryChangeAutoRepeatModeAsync(mode).and_then(|op| op.get())
                }
                a if a.starts_with("seek:") => {
                    let ms: i64 = a[5..].parse().map_err(|_| "Bad seek position.".to_string())?;
                    // SMTC positions are in 100ns ticks.
                    s.TryChangePlaybackPositionAsync(ms.max(0) * 10_000).and_then(|op| op.get())
                }
                other => return Err(format!("Unknown Spotify action: {}", other)),
            }
            .map_err(|e| format!("Spotify didn't respond: {}", e))?;
            if !done {
                return Err("Spotify ignored that control. Try again in a moment.".into());
            }
            Ok(json!({ "ok": true, "action": action }))
        }
    }

    pub async fn find_session_blocking() -> bool {
        #[cfg(windows)]
        {
            tokio::task::spawn_blocking(|| imp::spotify_session().is_some())
                .await
                .unwrap_or(false)
        }
        #[cfg(not(windows))]
        {
            false
        }
    }

    pub async fn now_playing() -> Result<Value, String> {
        #[cfg(windows)]
        {
            tokio::task::spawn_blocking(imp::now_playing)
                .await
                .map_err(|e| e.to_string())
        }
        #[cfg(not(windows))]
        {
            Ok(serde_json::json!({ "playing": false, "hasDevice": false }))
        }
    }

    pub async fn control(action: &str) -> Result<Value, String> {
        #[cfg(windows)]
        {
            let a = action.to_string();
            tokio::task::spawn_blocking(move || imp::control(&a))
                .await
                .map_err(|e| e.to_string())?
        }
        #[cfg(not(windows))]
        {
            let _ = action;
            Err("Spotify desktop control is only available on Windows.".into())
        }
    }
}
