use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::collections::{HashMap, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{oneshot, Notify};

const DEFAULT_PORT: u16 = 17374;
const HEARTBEAT_TTL_MS: i64 = 40_000;
const LONG_POLL_WAIT_MS: u64 = 20_000;
/// The version of the calls between pip and the extension. From 2 on, input is
/// bound to the control that was judged, and the extension claims a command
/// before it changes anything.
const PROTOCOL: u64 = 2;

struct PendingCommand {
    payload: Value,
    expires_at_ms: i64,
}

struct Waiter {
    tx: oneshot::Sender<Result<Value, Fault>>,
    delivered: bool,
    claimed: bool,
}

/// Why a call to the extension gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The page or the extension answered with an error.
    Page { code: String, message: String },
    /// No answer. `may_have_run` is false only when the extension cannot have
    /// started, and can no longer start.
    Lost { message: String, may_have_run: bool },
    /// The user stopped the run while pip was waiting.
    Stopped { may_have_run: bool },
}

impl Fault {
    fn lost(message: &str, may_have_run: bool) -> Self {
        Fault::Lost { message: message.into(), may_have_run }
    }
}

pub struct BridgeState {
    pub token: String,
    pub port: u16,
    pub listening: bool,
    pub ever_paired: bool,
    pub generation: u64,
    pub client_id: Option<String>,
    pub browser: Option<String>,
    pub protocol: u64,
    pub last_seen_ms: i64,
    pub active_polls: usize,
    pub active_tab: Option<Value>,
    queue: VecDeque<PendingCommand>,
    waiters: HashMap<String, Waiter>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            token: generate_hex_token(),
            port: DEFAULT_PORT,
            listening: false,
            ever_paired: false,
            generation: 1,
            client_id: None,
            browser: None,
            protocol: 0,
            last_seen_ms: 0,
            active_polls: 0,
            active_tab: None,
            queue: VecDeque::new(),
            waiters: HashMap::new(),
        }
    }
}

/// One bridge with its session. The app has a single one; every test makes its
/// own, so none of them sees the connection of another.
#[derive(Default)]
struct Bridge {
    state: Mutex<BridgeState>,
    commands: Notify,
}

static BRIDGE: Lazy<Arc<Bridge>> = Lazy::new(|| Arc::new(Bridge::default()));
static APP_HANDLE: Lazy<Mutex<Option<AppHandle>>> = Lazy::new(|| Mutex::new(None));
static CMD_SEQ: AtomicU64 = AtomicU64::new(1);
static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

fn now_ms() -> i64 {
    chrono::Utc::now().timestamp_millis()
}

fn is_valid_hex64(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

fn generate_hex_token() -> String {
    let mut hasher = Sha256::new();
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hasher.update(uuid::Uuid::new_v4().as_bytes());
    hasher.update(now_ms().to_le_bytes());
    hasher.update(std::process::id().to_le_bytes());
    let digest = hasher.finalize();
    let mut out = String::with_capacity(64);
    for b in digest {
        out.push_str(&format!("{:02x}", b));
    }
    out
}

pub fn pairing_file_path(user_data_dir: &Path) -> PathBuf {
    user_data_dir.join("browser").join("pairing.json")
}

fn load_or_create_token(user_data_dir: &Path) -> String {
    let file = pairing_file_path(user_data_dir);
    if let Ok(raw) = std::fs::read_to_string(&file) {
        if let Ok(v) = serde_json::from_str::<Value>(&raw) {
            if let Some(tok) = v.get("token").and_then(|t| t.as_str()) {
                if is_valid_hex64(tok) {
                    return tok.to_string();
                }
            }
        }
    }
    let tok = generate_hex_token();
    if let Some(parent) = file.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let _ = std::fs::write(
        &file,
        serde_json::to_string_pretty(&json!({ "token": tok })).unwrap_or_default(),
    );
    tok
}

fn is_live_locked(b: &BridgeState, now: i64) -> bool {
    b.listening
        && b.client_id.is_some()
        && (b.active_polls > 0 || (b.last_seen_ms > 0 && now - b.last_seen_ms <= HEARTBEAT_TTL_MS))
}

fn status_value_locked(b: &BridgeState) -> Value {
    let now = now_ms();
    let connected = is_live_locked(b, now);
    let url = format!("http://127.0.0.1:{}", b.port);
    json!({
        "connected": connected,
        "state": if connected { "connected" } else { "disconnected" },
        "paired": b.ever_paired || connected,
        "listening": b.listening,
        "port": b.port,
        "url": url,
        "browser": if connected { b.browser.clone().map(Value::from).unwrap_or(Value::Null) } else { Value::Null },
        "clientId": if connected { b.client_id.clone().map(Value::from).unwrap_or(Value::Null) } else { Value::Null },
        "lastSeenAt": if b.last_seen_ms > 0 { Value::from(b.last_seen_ms) } else { Value::Null },
        "activeTab": b.active_tab,
        "outdated": connected && b.protocol < PROTOCOL,
    })
}

fn emit_status_if_changed(bridge: &Bridge, prev_connected: bool) {
    let payload = {
        let b = bridge.state.lock();
        let cur = is_live_locked(&b, now_ms());
        if cur == prev_connected {
            return;
        }
        status_value_locked(&b)
    };
    if let Some(app) = APP_HANDLE.lock().clone() {
        let _ = app.emit("browser:status", payload);
    }
}

pub fn get_extension_path() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for cand in [
                dir.join("browser-extension"),
                dir.join("resources").join("browser-extension"),
            ] {
                if cand.exists() {
                    return cand;
                }
            }
            let mut anc = dir.parent();
            for _ in 0..4 {
                if let Some(p) = anc {
                    let cand = p.join("browser-extension");
                    if cand.exists() {
                        return cand;
                    }
                    anc = p.parent();
                }
            }
        }
    }
    let cur = std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."));
    if cur.join("browser-extension").exists() {
        return cur.join("browser-extension");
    }
    if let Some(p) = cur.parent() {
        if p.join("browser-extension").exists() {
            return p.join("browser-extension");
        }
    }
    if let Some(manifest_root) = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).parent() {
        let cand = manifest_root.join("browser-extension");
        if cand.exists() {
            return cand;
        }
    }
    cur.join("browser-extension")
}

pub fn is_connected() -> bool {
    BRIDGE.is_connected()
}

/// False for an extension from before input was bound to what was judged.
pub fn extension_is_current() -> bool {
    BRIDGE.state.lock().protocol >= PROTOCOL
}

pub fn get_status() -> Value {
    BRIDGE.status()
}

pub fn get_pairing() -> Value {
    BRIDGE.pairing()
}

fn pairing_value(b: &BridgeState) -> Value {
    let url = format!("http://127.0.0.1:{}", b.port);
    json!({
        "token": b.token,
        "port": b.port,
        "url": url,
        "baseUrl": url,
        "extensionPath": get_extension_path().to_string_lossy()
    })
}

pub fn start(app: AppHandle, user_data_dir: PathBuf) {
    if STARTED.swap(true, Ordering::SeqCst) {
        return;
    }
    let token = load_or_create_token(&user_data_dir);
    {
        let mut b = BRIDGE.state.lock();
        b.token = token;
    }
    *APP_HANDLE.lock() = Some(app);

    tauri::async_runtime::spawn(async move {
        let listener = match TcpListener::bind(("127.0.0.1", DEFAULT_PORT)).await {
            Ok(l) => l,
            Err(_) => match TcpListener::bind(("127.0.0.1", 0)).await {
                Ok(l) => l,
                Err(e) => {
                    crate::dlog!("[pip] browser bridge failed to bind loopback port: {}", e);
                    return;
                }
            },
        };
        let actual_port = listener.local_addr().map(|a| a.port()).unwrap_or(DEFAULT_PORT);
        {
            let mut b = BRIDGE.state.lock();
            b.port = actual_port;
            b.listening = true;
        }
        crate::dlog!("[pip] browser bridge listening on http://127.0.0.1:{}", actual_port);

        tauri::async_runtime::spawn(async {
            let mut last_conn = false;
            loop {
                tokio::time::sleep(Duration::from_secs(5)).await;
                let (cur_conn, payload_opt) = {
                    let b = BRIDGE.state.lock();
                    let c = is_live_locked(&b, now_ms());
                    let p = if c != last_conn { Some(status_value_locked(&b)) } else { None };
                    (c, p)
                };
                if let Some(payload) = payload_opt {
                    last_conn = cur_conn;
                    if let Some(app) = APP_HANDLE.lock().clone() {
                        let _ = app.emit("browser:status", payload);
                    }
                }
            }
        });

        loop {
            match listener.accept().await {
                Ok((stream, _addr)) => {
                    tauri::async_runtime::spawn(async move {
                        let _ = handle_conn(&BRIDGE, stream).await;
                    });
                }
                Err(e) => {
                    crate::dlog!("[pip] browser bridge accept error: {}", e);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
            }
        }
    });
}

/// Runs one call in the extension. It is sent once and never again: after a
/// `Fault` with `may_have_run` only a look at the page can tell what happened.
pub async fn call_extension(
    task_id: &str,
    task_title: &str,
    call: Value,
    timeout_ms: u64,
    cancelled: &(dyn Fn() -> bool + Send + Sync),
) -> Result<Value, Fault> {
    BRIDGE.call(task_id, task_title, call, timeout_ms, cancelled).await
}

/// Takes the command back when the wait ends, also when the caller is dropped.
struct Ticket<'a> {
    bridge: &'a Bridge,
    id: String,
}

impl Ticket<'_> {
    /// None when an answer is already there, otherwise whether it may have run.
    fn withdraw(&self) -> Option<bool> {
        let mut b = self.bridge.state.lock();
        b.queue.retain(|c| c.payload.get("id").and_then(Value::as_str) != Some(self.id.as_str()));
        let waiter = b.waiters.remove(&self.id)?;
        Some(may_have_run(&b, &waiter))
    }
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        self.withdraw();
    }
}

/// An older extension never claims, so there delivery already counts.
fn may_have_run(b: &BridgeState, waiter: &Waiter) -> bool {
    if b.protocol >= PROTOCOL { waiter.claimed } else { waiter.delivered }
}

/// Ends every open command, because the browser it was meant for is gone.
fn drop_commands(b: &mut BridgeState, why: &str) {
    let waiters: Vec<Waiter> = b.waiters.drain().map(|(_, w)| w).collect();
    for waiter in waiters {
        let ran = may_have_run(b, &waiter);
        let _ = waiter.tx.send(Err(Fault::lost(why, ran)));
    }
    b.queue.clear();
}

impl Bridge {
    fn is_connected(&self) -> bool {
        is_live_locked(&self.state.lock(), now_ms())
    }

    fn status(&self) -> Value {
        status_value_locked(&self.state.lock())
    }

    fn pairing(&self) -> Value {
        pairing_value(&self.state.lock())
    }

    async fn call(
        &self,
        task_id: &str,
        task_title: &str,
        call: Value,
        timeout_ms: u64,
        cancelled: &(dyn Fn() -> bool + Send + Sync),
    ) -> Result<Value, Fault> {
        let timeout_ms = timeout_ms.max(1000);
        let created = now_ms();
        let expires = created + timeout_ms as i64;
        let id = format!("bcmd_{}_{}", created, CMD_SEQ.fetch_add(1, Ordering::Relaxed));
        let tid = if task_id.trim().is_empty() { "chat" } else { task_id.trim() };
        let payload = json!({
            "id": id,
            "createdAt": created,
            "expiresAt": expires,
            "taskId": tid,
            "taskTitle": task_title,
            "call": call,
        });
        let (tx, mut rx) = oneshot::channel();
        {
            let mut b = self.state.lock();
            if !is_live_locked(&b, created) {
                return Err(Fault::lost("Browser extension is not connected.", false));
            }
            b.queue.push_back(PendingCommand { payload, expires_at_ms: expires });
            b.waiters.insert(id.clone(), Waiter { tx, delivered: false, claimed: false });
        }
        let ticket = Ticket { bridge: self, id };
        self.commands.notify_waiters();

        let deadline = Instant::now() + Duration::from_millis(timeout_ms);
        let answer = loop {
            if let Ok(answer) = tokio::time::timeout(Duration::from_millis(50), &mut rx).await {
                break answer;
            }
            let stopped = cancelled();
            if !stopped && Instant::now() < deadline {
                continue;
            }
            let Some(may_have_run) = ticket.withdraw() else {
                break rx.await;
            };
            return Err(if stopped {
                Fault::Stopped { may_have_run }
            } else {
                Fault::lost("The browser extension did not answer in time.", may_have_run)
            });
        };
        let res = answer.unwrap_or_else(|_| Err(Fault::lost("Browser command channel closed.", true)));
        if let Ok(val) = &res {
            if val.get("url").is_some() {
                self.state.lock().active_tab = Some(json!({
                    "tabId": val.get("tabId").cloned().unwrap_or(Value::Null),
                    "url": val.get("url").cloned().unwrap_or(Value::Null),
                    "title": val.get("title").cloned().unwrap_or(Value::Null),
                }));
            }
        }
        res
    }
}

struct HttpReq {
    method: String,
    path: String,
    headers: HashMap<String, String>,
    body: Vec<u8>,
}

async fn read_http_request(stream: &mut TcpStream) -> Result<Option<HttpReq>, String> {
    let mut buf = Vec::with_capacity(4096);
    let mut tmp = [0u8; 4096];
    let header_end;
    loop {
        let n = tokio::time::timeout(Duration::from_secs(10), stream.read(&mut tmp))
            .await
            .map_err(|_| "read timeout".to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 {
            if buf.is_empty() {
                return Ok(None);
            }
            return Err("unexpected EOF".into());
        }
        buf.extend_from_slice(&tmp[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            header_end = pos + 4;
            break;
        }
        if buf.len() > 65_536 {
            return Err("headers too large".into());
        }
    }

    let head_str = String::from_utf8_lossy(&buf[..header_end - 4]);
    let mut lines = head_str.split("\r\n");
    let req_line = lines.next().ok_or("empty request")?;
    let mut parts = req_line.split_whitespace();
    let method = parts.next().unwrap_or("").to_uppercase();
    let raw_path = parts.next().unwrap_or("/");
    let path = raw_path.split('?').next().unwrap_or("/").to_string();

    let mut headers = HashMap::new();
    for line in lines {
        if let Some((k, v)) = line.split_once(':') {
            headers.insert(k.trim().to_ascii_lowercase(), v.trim().to_string());
        }
    }

    let content_len: usize = headers
        .get("content-length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if content_len > 16 * 1024 * 1024 {
        return Err("body too large".into());
    }

    let mut body = buf[header_end..].to_vec();
    while body.len() < content_len {
        let n = tokio::time::timeout(Duration::from_secs(15), stream.read(&mut tmp))
            .await
            .map_err(|_| "body timeout".to_string())?
            .map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&tmp[..n]);
    }
    body.truncate(content_len);

    Ok(Some(HttpReq {
        method,
        path,
        headers,
        body,
    }))
}

fn validate_extension_origin(headers: &HashMap<String, String>) -> Result<Option<String>, &'static str> {
    let Some(raw) = headers.get("origin") else {
        return Ok(None);
    };
    let origin = raw.trim();
    if origin.is_empty() {
        return Ok(None);
    }
    let lower = origin.to_ascii_lowercase();
    if lower.starts_with("chrome-extension://") || lower.starts_with("moz-extension://") {
        let rest = origin.split_once("://").map(|(_, r)| r).unwrap_or("");
        if !rest.is_empty() && !rest.contains('/') && !rest.contains(' ') {
            return Ok(Some(origin.to_string()));
        }
    }
    Err("Web page origins are not allowed to access the Pip browser bridge.")
}

async fn write_http_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    allowed_origin: Option<&str>,
    body_opt: Option<&Value>,
) -> Result<(), String> {
    let body_bytes = body_opt
        .map(|v| serde_json::to_vec(v).unwrap_or_default())
        .unwrap_or_default();
    let content_type = if body_opt.is_some() {
        "Content-Type: application/json\r\n"
    } else {
        ""
    };
    let cors_headers = match allowed_origin {
        Some(orig) => format!(
            "Access-Control-Allow-Origin: {}\r\nVary: Origin\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: Authorization, Content-Type, X-Pip-Client\r\n",
            orig
        ),
        None => String::new(),
    };
    let head = format!(
        "HTTP/1.1 {} {}\r\n{}Content-Length: {}\r\n{}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        status,
        reason,
        content_type,
        body_bytes.len(),
        cors_headers
    );
    stream.write_all(head.as_bytes()).await.map_err(|e| e.to_string())?;
    if !body_bytes.is_empty() {
        stream.write_all(&body_bytes).await.map_err(|e| e.to_string())?;
    }
    let _ = stream.flush().await;
    Ok(())
}

fn check_bearer(bridge: &Bridge, headers: &HashMap<String, String>) -> bool {
    let Some(auth) = headers.get("authorization") else {
        return false;
    };
    let provided = auth
        .strip_prefix("Bearer ")
        .or_else(|| auth.strip_prefix("bearer "))
        .unwrap_or("")
        .trim();
    if provided.is_empty() {
        return false;
    }
    let expected = bridge.state.lock().token.clone();
    provided.len() == expected.len() && provided == expected
}

fn next_valid_command(b: &mut BridgeState) -> Option<Value> {
    let now = now_ms();
    while let Some(cmd) = b.queue.pop_front() {
        let id = cmd.payload.get("id").and_then(Value::as_str).unwrap_or("");
        if now >= cmd.expires_at_ms {
            if let Some(waiter) = b.waiters.remove(id) {
                let _ = waiter.tx.send(Err(Fault::lost("Browser command expired before poll.", false)));
            }
            continue;
        }
        // Without a waiter nobody wants it any more.
        let Some(waiter) = b.waiters.get_mut(id) else { continue };
        waiter.delivered = true;
        return Some(cmd.payload);
    }
    None
}

fn invalidate_session_locked(b: &mut BridgeState) {
    b.generation = b.generation.wrapping_add(1);
    b.active_polls = 0;
}

async fn handle_conn(bridge: &Bridge, mut stream: TcpStream) -> Result<(), String> {
    let Some(req) = read_http_request(&mut stream).await? else {
        return Ok(());
    };
    let allowed_origin = match validate_extension_origin(&req.headers) {
        Ok(orig) => orig,
        Err(msg) => {
            return write_http_response(
                &mut stream,
                403,
                "Forbidden",
                None,
                Some(&json!({ "ok": false, "error": msg })),
            )
            .await;
        }
    };
    let orig_ref = allowed_origin.as_deref();

    if req.method == "OPTIONS" {
        return write_http_response(&mut stream, 204, "No Content", orig_ref, None).await;
    }
    if !check_bearer(bridge, &req.headers) {
        return write_http_response(
            &mut stream,
            401,
            "Unauthorized",
            orig_ref,
            Some(&json!({ "ok": false, "error": "Invalid pairing token. Paste the current token from Pip Settings -> Browser." })),
        )
        .await;
    }

    let header_client = req
        .headers
        .get("x-pip-client")
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty());

    match (req.method.as_str(), req.path.as_str()) {
        ("POST", "/hello") => {
            let body_val: Value = serde_json::from_slice(&req.body).unwrap_or_else(|_| json!({}));
            let incoming_cid = body_val
                .get("clientId")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .or(header_client);
            let Some(cid) = incoming_cid else {
                return write_http_response(
                    &mut stream,
                    400,
                    "Bad Request",
                    orig_ref,
                    Some(&json!({ "ok": false, "error": "clientId or X-Pip-Client is required." })),
                )
                .await;
            };
            let prev = bridge.is_connected();
            let mut woke_old = false;
            {
                let mut b = bridge.state.lock();
                let switching_profile = b.client_id.is_some() && b.client_id.as_deref() != Some(cid.as_str());
                if switching_profile || !is_live_locked(&b, now_ms()) {
                    invalidate_session_locked(&mut b);
                    woke_old = true;
                }
                if switching_profile {
                    drop_commands(&mut b, "Browser profile switched during command.");
                    b.active_tab = None;
                }
                b.ever_paired = true;
                b.client_id = Some(cid);
                b.last_seen_ms = now_ms();
                b.protocol = body_val.get("protocol").and_then(Value::as_u64).unwrap_or(1);
                if let Some(br) = body_val.get("browser").and_then(|v| v.as_str()) {
                    if !br.is_empty() {
                        b.browser = Some(br.to_string());
                    }
                }
            }
            if woke_old {
                bridge.commands.notify_waiters();
            }
            emit_status_if_changed(bridge, prev);
            write_http_response(&mut stream, 200, "OK", orig_ref, Some(&json!({ "ok": true, "connected": true, "protocol": PROTOCOL }))).await
        }
        ("POST", "/disconnect") => {
            let prev = bridge.is_connected();
            let matched = {
                let mut b = bridge.state.lock();
                let ok_client = match (&b.client_id, &header_client) {
                    (Some(active), Some(req_cid)) => active == req_cid,
                    (Some(_), None) => false,
                    (None, _) => true,
                };
                if ok_client {
                    invalidate_session_locked(&mut b);
                    b.client_id = None;
                    b.last_seen_ms = 0;
                    drop_commands(&mut b, "Browser extension disconnected.");
                    true
                } else {
                    false
                }
            };
            if !matched {
                return write_http_response(
                    &mut stream,
                    409,
                    "Conflict",
                    orig_ref,
                    Some(&json!({ "ok": false, "error": "Another browser profile owns this bridge session." })),
                )
                .await;
            }
            bridge.commands.notify_waiters();
            emit_status_if_changed(bridge, prev);
            write_http_response(&mut stream, 200, "OK", orig_ref, Some(&json!({ "ok": true, "connected": false }))).await
        }
        ("GET", "/poll") => {
            let Some(req_cid) = header_client else {
                return write_http_response(
                    &mut stream,
                    400,
                    "Bad Request",
                    orig_ref,
                    Some(&json!({ "ok": false, "error": "X-Pip-Client header is required." })),
                )
                .await;
            };
            let prev = bridge.is_connected();
            // Made before the queue is read: a command that arrives in between
            // would otherwise wake nobody and lie there until the poll ends.
            let notified = bridge.commands.notified();
            let poll_setup = {
                let mut b = bridge.state.lock();
                match &b.client_id {
                    Some(active) if active != &req_cid => Err("Another browser profile is connected. Call /hello to switch profiles."),
                    None => Err("Call /hello before polling."),
                    Some(_) => {
                        b.ever_paired = true;
                        b.last_seen_ms = now_ms();
                        let gen = b.generation;
                        let cmd = next_valid_command(&mut b);
                        if cmd.is_none() {
                            b.active_polls += 1;
                        }
                        Ok((gen, cmd))
                    }
                }
            };
            let (poll_gen, immediate) = match poll_setup {
                Ok(v) => v,
                Err(msg) => {
                    return write_http_response(
                        &mut stream,
                        409,
                        "Conflict",
                        orig_ref,
                        Some(&json!({ "ok": false, "error": msg })),
                    )
                    .await;
                }
            };
            emit_status_if_changed(bridge, prev);

            if let Some(cmd) = immediate {
                return write_http_response(&mut stream, 200, "OK", orig_ref, Some(&cmd)).await;
            }

            struct PollGuard<'a> {
                bridge: &'a Bridge,
                gen: u64,
            }
            impl Drop for PollGuard<'_> {
                fn drop(&mut self) {
                    let mut b = self.bridge.state.lock();
                    if b.generation == self.gen {
                        b.active_polls = b.active_polls.saturating_sub(1);
                    }
                }
            }
            let _guard = PollGuard { bridge, gen: poll_gen };

            let mut close_probe = [0u8; 1];
            let client_closed = tokio::select! {
                _ = tokio::time::timeout(Duration::from_millis(LONG_POLL_WAIT_MS), notified) => false,
                read_res = stream.read(&mut close_probe) => matches!(read_res, Ok(0) | Err(_)),
            };
            if client_closed {
                return Ok(());
            }

            let next_cmd = {
                let mut b = bridge.state.lock();
                if b.generation != poll_gen || b.client_id.as_deref() != Some(req_cid.as_str()) {
                    None
                } else {
                    b.last_seen_ms = now_ms();
                    next_valid_command(&mut b)
                }
            };
            if let Some(cmd) = next_cmd {
                write_http_response(&mut stream, 200, "OK", orig_ref, Some(&cmd)).await
            } else {
                write_http_response(&mut stream, 204, "No Content", orig_ref, None).await
            }
        }
        // The extension asks right before it changes a page. Once pip has given
        // up on a command the answer is no, so nothing happens late.
        ("POST", "/claim") => {
            let body_val: Value = serde_json::from_slice(&req.body).unwrap_or_else(|_| json!({}));
            let cmd_id = body_val.get("id").and_then(Value::as_str).unwrap_or("");
            let claimed = {
                let mut b = bridge.state.lock();
                let same_client = b.client_id.is_some() && b.client_id == header_client;
                match b.waiters.get_mut(cmd_id).filter(|_| same_client) {
                    Some(waiter) => {
                        waiter.claimed = true;
                        true
                    }
                    None => false,
                }
            };
            if claimed {
                write_http_response(&mut stream, 200, "OK", orig_ref, Some(&json!({ "ok": true }))).await
            } else {
                write_http_response(&mut stream, 410, "Gone", orig_ref, Some(&json!({ "ok": false, "error": "command expired" }))).await
            }
        }
        ("POST", "/result") => {
            let body_val: Value = serde_json::from_slice(&req.body).unwrap_or_else(|_| json!({}));
            let cmd_id = body_val.get("id").and_then(|v| v.as_str()).unwrap_or("").to_string();
            let ok = body_val.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
            let waiter_res = {
                let mut b = bridge.state.lock();
                let valid_client = match (&b.client_id, &header_client) {
                    (Some(active), Some(req_cid)) => active == req_cid,
                    _ => false,
                };
                if !valid_client {
                    Err("Another browser profile owns this bridge session.")
                } else {
                    b.last_seen_ms = now_ms();
                    Ok(b.waiters.remove(&cmd_id))
                }
            };
            let waiter = match waiter_res {
                Ok(w) => w,
                Err(msg) => {
                    return write_http_response(
                        &mut stream,
                        409,
                        "Conflict",
                        orig_ref,
                        Some(&json!({ "ok": false, "error": msg })),
                    )
                    .await;
                }
            };
            let Some(waiter) = waiter else {
                return write_http_response(
                    &mut stream,
                    410,
                    "Gone",
                    orig_ref,
                    Some(&json!({ "ok": false, "error": "command expired" })),
                )
                .await;
            };
            if ok {
                let _ = waiter.tx.send(Ok(body_val.get("result").cloned().unwrap_or(Value::Null)));
            } else {
                let field = |key: &str| body_val.get(key).and_then(Value::as_str).unwrap_or("").to_string();
                let message = match field("error") {
                    said if said.is_empty() => "Browser action failed.".into(),
                    said => said,
                };
                let _ = waiter.tx.send(Err(Fault::Page { code: field("code"), message }));
            }
            write_http_response(&mut stream, 200, "OK", orig_ref, Some(&json!({ "ok": true }))).await
        }
        _ => write_http_response(
            &mut stream,
            404,
            "Not Found",
            orig_ref,
            Some(&json!({ "ok": false, "error": "Unknown bridge route" })),
        )
        .await,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn serve() -> (Arc<Bridge>, String, String, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind(("127.0.0.1", 0)).await.unwrap();
        let port = listener.local_addr().unwrap().port();
        let bridge = Arc::new(Bridge::default());
        let tok = bridge.state.lock().token.clone();
        {
            let mut b = bridge.state.lock();
            b.port = port;
            b.listening = true;
        }
        let served = bridge.clone();
        let srv = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let served = served.clone();
                tokio::spawn(async move {
                    let _ = handle_conn(&served, stream).await;
                });
            }
        });
        (bridge, format!("http://127.0.0.1:{}", port), tok, srv)
    }

    /// The extension's side of the bridge.
    struct Extension {
        http: reqwest::Client,
        base: String,
        tok: String,
    }

    impl Extension {
        async fn post(&self, route: &str, body: Value) -> u16 {
            let request = self.http.post(format!("{}{}", self.base, route));
            let sent = request.bearer_auth(&self.tok).header("X-Pip-Client", "a").json(&body).send().await.unwrap();
            sent.status().as_u16()
        }

        async fn poll(&self) -> Value {
            let request = self.http.get(format!("{}/poll", self.base));
            request.bearer_auth(&self.tok).header("X-Pip-Client", "a").send().await.unwrap().json().await.unwrap()
        }
    }

    async fn paired(protocol: Option<u64>) -> (Arc<Bridge>, Extension, tokio::task::JoinHandle<()>) {
        let (bridge, base, tok, srv) = serve().await;
        let ext = Extension { http: reqwest::Client::new(), base, tok };
        let mut hello = json!({ "clientId": "a", "browser": "Edge" });
        if let Some(protocol) = protocol {
            hello["protocol"] = json!(protocol);
        }
        assert_eq!(ext.post("/hello", hello).await, 200);
        (bridge, ext, srv)
    }

    fn go_on() -> bool {
        false
    }

    #[tokio::test]
    async fn an_extension_that_sends_no_version_counts_as_outdated() {
        let (bridge, _ext, srv) = paired(None).await;
        assert_eq!(bridge.status()["outdated"], json!(true));
        srv.abort();
        let (bridge, _ext, srv) = paired(Some(PROTOCOL)).await;
        assert_eq!(bridge.status()["outdated"], json!(false));
        srv.abort();
    }

    #[tokio::test]
    async fn answers_and_errors_reach_the_caller_with_their_code() {
        let (bridge, ext, srv) = paired(Some(PROTOCOL)).await;
        let work = async {
            let first = ext.poll().await;
            assert!(first["expiresAt"].as_i64().unwrap() > first["createdAt"].as_i64().unwrap());
            assert_eq!(ext.post("/claim", json!({ "id": first["id"] })).await, 200);
            assert_eq!(ext.post("/result", json!({ "id": first["id"], "ok": true, "result": { "tabId": 4 } })).await, 200);
            let second = ext.poll().await;
            ext.post("/result", json!({ "id": second["id"], "ok": false, "error": "changed", "code": "stale_target" })).await;
        };
        let calls = async {
            let good = bridge.call("chat", "Pip", json!({ "action": "click" }), 5000, &go_on).await;
            let bad = bridge.call("chat", "Pip", json!({ "action": "click" }), 5000, &go_on).await;
            (good, bad)
        };
        let ((good, bad), ()) = tokio::join!(calls, work);
        assert_eq!(good.unwrap()["tabId"], json!(4));
        assert_eq!(bad.unwrap_err(), Fault::Page { code: "stale_target".into(), message: "changed".into() });
        srv.abort();
    }

    #[tokio::test]
    async fn a_command_that_timed_out_cannot_run_later() {
        let (bridge, ext, srv) = paired(Some(PROTOCOL)).await;
        let (fault, command) = tokio::join!(bridge.call("chat", "Pip", json!({ "action": "click" }), 1000, &go_on), ext.poll());
        assert!(matches!(fault, Err(Fault::Lost { may_have_run: false, .. })), "{fault:?}");
        assert_eq!(ext.post("/claim", json!({ "id": command["id"] })).await, 410);

        let work = async {
            let command = ext.poll().await;
            ext.post("/claim", json!({ "id": command["id"] })).await
        };
        let (fault, claimed) = tokio::join!(bridge.call("chat", "Pip", json!({ "action": "click" }), 1000, &go_on), work);
        assert_eq!(claimed, 200);
        assert!(matches!(fault, Err(Fault::Lost { may_have_run: true, .. })), "{fault:?}");
        srv.abort();
    }

    #[tokio::test]
    async fn stopping_ends_the_wait_and_takes_the_command_back() {
        let (bridge, ext, srv) = paired(Some(PROTOCOL)).await;
        let stop = std::sync::atomic::AtomicBool::new(false);
        let stopped = || stop.load(Ordering::Relaxed);
        let work = async {
            let command = ext.poll().await;
            stop.store(true, Ordering::Relaxed);
            command
        };
        let started = Instant::now();
        let (fault, command) = tokio::join!(bridge.call("chat", "Pip", json!({ "action": "click" }), 20_000, &stopped), work);
        assert_eq!(fault.unwrap_err(), Fault::Stopped { may_have_run: false });
        assert!(started.elapsed() < Duration::from_secs(10));
        assert_eq!(ext.post("/claim", json!({ "id": command["id"] })).await, 410);
        assert!(bridge.state.lock().waiters.is_empty());
        srv.abort();
    }

    #[tokio::test]
    async fn a_dropped_call_leaves_nothing_in_the_queue() {
        let (bridge, _ext, srv) = paired(Some(PROTOCOL)).await;
        let call = bridge.call("chat", "Pip", json!({ "action": "click" }), 20_000, &go_on);
        assert!(tokio::time::timeout(Duration::from_millis(120), call).await.is_err());
        let b = bridge.state.lock();
        assert!(b.queue.is_empty() && b.waiters.is_empty());
        drop(b);
        srv.abort();
    }

    #[test]
    fn generates_64_char_lowercase_hex_pairing_token_and_rejects_website_origins() {
        let tok = generate_hex_token();
        assert_eq!(tok.len(), 64);
        assert!(is_valid_hex64(&tok));

        let bridge = Bridge::default();
        let st = bridge.status();
        assert_eq!(st["connected"], json!(false));
        assert_eq!(st["state"], json!("disconnected"));

        let pairing = bridge.pairing();
        let p_tok = pairing["token"].as_str().unwrap_or("");
        assert!(is_valid_hex64(p_tok));
        assert_eq!(pairing["port"], json!(DEFAULT_PORT));

        let mut hdrs = HashMap::new();
        assert_eq!(validate_extension_origin(&hdrs), Ok(None));

        hdrs.insert("origin".into(), "chrome-extension://abcdefghijklmnopabcdefghijklmnop".into());
        assert_eq!(
            validate_extension_origin(&hdrs),
            Ok(Some("chrome-extension://abcdefghijklmnopabcdefghijklmnop".into()))
        );

        for bad in ["https://evil.example", "http://127.0.0.1:3000", "null", "file://"] {
            hdrs.insert("origin".into(), bad.into());
            assert!(validate_extension_origin(&hdrs).is_err(), "expected origin {:?} to be rejected", bad);
        }
    }

    #[tokio::test]
    async fn disconnect_invalidates_inflight_long_poll_and_blocks_other_clients() {
        let (bridge, base, tok, srv) = serve().await;
        let client = reqwest::Client::new();

        // Website Origin is rejected with 403 even with valid token.
        let bad_origin = client
            .post(format!("{}/hello", base))
            .header("Authorization", format!("Bearer {}", tok))
            .header("Origin", "https://olx.ba")
            .header("X-Pip-Client", "client-a")
            .json(&json!({ "clientId": "client-a", "browser": "Chrome" }))
            .send()
            .await
            .unwrap();
        assert_eq!(bad_origin.status().as_u16(), 403);

        // Valid extension /hello connects client-a.
        let hello = client
            .post(format!("{}/hello", base))
            .header("Authorization", format!("Bearer {}", tok))
            .header("Origin", "chrome-extension://abcdefghijklmnop")
            .header("X-Pip-Client", "client-a")
            .json(&json!({ "clientId": "client-a", "browser": "Chrome" }))
            .send()
            .await
            .unwrap();
        assert_eq!(hello.status().as_u16(), 200);
        assert!(bridge.is_connected());

        // Rival client-b cannot steal /poll without /hello takeover.
        let rival = client
            .get(format!("{}/poll", base))
            .header("Authorization", format!("Bearer {}", tok))
            .header("X-Pip-Client", "client-b")
            .send()
            .await
            .unwrap();
        assert_eq!(rival.status().as_u16(), 409);

        // Start a long-poll for client-a, then disconnect while it's in flight.
        let c_poll = client.clone();
        let base_poll = base.clone();
        let tok_poll = tok.clone();
        let poll_fut = tokio::spawn(async move {
            c_poll
                .get(format!("{}/poll", base_poll))
                .header("Authorization", format!("Bearer {}", tok_poll))
                .header("X-Pip-Client", "client-a")
                .send()
                .await
                .unwrap()
        });

        tokio::time::sleep(Duration::from_millis(80)).await;
        let disc = client
            .post(format!("{}/disconnect", base))
            .header("Authorization", format!("Bearer {}", tok))
            .header("X-Pip-Client", "client-a")
            .send()
            .await
            .unwrap();
        assert_eq!(disc.status().as_u16(), 200);

        let poll_res = tokio::time::timeout(Duration::from_secs(2), poll_fut)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(poll_res.status().as_u16(), 204);
        assert!(!bridge.is_connected(), "stale poll drop must not resurrect disconnected client");

        srv.abort();
    }
}
