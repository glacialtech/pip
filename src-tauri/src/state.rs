//! Shared application state, Tauri-managed. Mirrors the mutable globals that lived at
//! the top of src/main/main.js (config, runtime state, island/quitting flags).

use crate::db::Db;
use crate::store::ConfigStore;
use parking_lot::Mutex;
use serde_json::{json, Value};
use std::path::PathBuf;

pub struct RuntimeState {
    /// one of: idle | listening | thinking | speaking
    pub state: String,
    pub detail: Value,
    pub island_open: bool,
    pub quitting: bool,
    pub control_on: bool,
    pub booted_open: bool,
    /// The interactivity the notch renderer last asked for (via setNotchInteractive).
    /// While true the renderer owns the notch's click-through; while false the cursor
    /// loop makes the pill clickable on hover.
    pub notch_interactive: bool,
}

impl Default for RuntimeState {
    fn default() -> Self {
        RuntimeState {
            state: "idle".into(),
            detail: Value::Null,
            island_open: false,
            quitting: false,
            control_on: false,
            booted_open: false,
            notch_interactive: false,
        }
    }
}

pub struct AppState {
    pub user_data_dir: PathBuf,
    pub config: Mutex<ConfigStore>,
    pub runtime: Mutex<RuntimeState>,
    pub db: Db,
}

impl AppState {
    pub fn new(user_data_dir: PathBuf) -> Self {
        let config = ConfigStore::new(&user_data_dir);
        crate::providers::init_usage_store(&user_data_dir);
        let db = Db::open(&user_data_dir).expect("failed to open pip.db");
        // Any job left running/queued from a previous session is marked stopped.
        let _ = db.mark_stale_jobs();
        AppState {
            user_data_dir,
            config: Mutex::new(config),
            runtime: Mutex::new(RuntimeState::default()),
            db,
        }
    }

    pub fn state_payload(&self) -> Value {
        let rt = self.runtime.lock();
        json!({ "state": rt.state, "detail": rt.detail })
    }
}
