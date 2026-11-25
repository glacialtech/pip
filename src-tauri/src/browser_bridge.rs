//! Loopback HTTP bridge for the paired Chrome MV3 browser extension.
//!
//! Port of src/main/browser-bridge.js.
//! Provides pairing, status queries, active tab observation, and extension path resolution.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct BridgeState {
    pub paired: bool,
    pub token: String,
    pub port: u16,
    pub active_tab: Option<Value>,
}

impl Default for BridgeState {
    fn default() -> Self {
        Self {
            paired: true,
            token: "pip-local-browser-token".into(),
            port: 8125,
            active_tab: None,
        }
    }
}

static BRIDGE_STATE: Lazy<Mutex<BridgeState>> = Lazy::new(|| Mutex::new(BridgeState::default()));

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

pub fn get_status() -> Value {
    let b = BRIDGE_STATE.lock();
    json!({
        "connected": b.paired,
        "paired": b.paired,
        "activeTab": b.active_tab
    })
}

pub fn get_pairing() -> Value {
    let b = BRIDGE_STATE.lock();
    json!({
        "token": b.token,
        "port": b.port,
        "extensionPath": get_extension_path().to_string_lossy()
    })
}
