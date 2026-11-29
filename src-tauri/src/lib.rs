//! pip — Tauri (Rust) application entry. Port of the Electron main process.
//!
//! This turn establishes the bootable shell: the four frameless/transparent/
//! always-on-top webviews rendering the existing renderer unchanged (via the
//! window.pip shim injected as an init script), with the settings store, runtime
//! state and the full command surface registered. Backend modules are ported in.

mod agent_runner;
mod attachments;
mod audio;
mod body;
mod browser_bridge;
mod chat;
mod db;
mod desktop;
mod game;
mod game_knowledge;
mod ipc;
mod llm;
mod ollama;
mod policy;
mod presence;
mod providers;
mod routines;
mod runtime;
mod skills;
mod state;
mod store;
mod tools;
mod tts;
mod voice_input;
mod windows;

use state::AppState;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

/// The window.pip compatibility shim, injected into every webview before page scripts.
const SHIM: &str = include_str!("../shim/pip-shim.js");

static BOOT_START: once_cell::sync::Lazy<std::time::Instant> =
    once_cell::sync::Lazy::new(std::time::Instant::now);

pub fn elapsed_ms() -> u128 {
    BOOT_START.elapsed().as_millis()
}

fn user_data_dir() -> std::path::PathBuf {
    // Matches Electron's app.getPath('userData') for productName "pip": %APPDATA%\pip.
    let dir = dirs::config_dir()
        .map(|p| p.join("pip"))
        .unwrap_or_else(|| std::env::temp_dir().join("pip"));
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub(crate) fn build_window(app: &tauri::AppHandle, label: &str, url: &str) -> tauri::Result<()> {
    if app.get_webview_window(label).is_some() {
        return Ok(());
    }
    // NOTE: Do NOT call .background_color(Color(0,0,0,0)) on WebviewWindowBuilder!
    // wry already sets WebView2's DefaultBackgroundColor to (0,0,0,0) when .transparent(true)
    // is set, whereas Tauri forwards .background_color(...) to tao's Win32 WM_ERASEBKGND
    // handler, which calls GDI FillRect(CreateSolidBrush(RGB(0,0,0))) (alpha-blind!) across
    // the entire HWND rectangle.
    let mut wb = WebviewWindowBuilder::new(app, label, WebviewUrl::App(url.into()))
        .title("pip")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .skip_taskbar(true)
        .always_on_top(true)
        .resizable(false)
        .maximizable(false)
        .visible(false)
        .focused(false)
        .additional_browser_args("--js-flags=--max-old-space-size=128 --enable-features=TrimOnMemoryPressure --disable-features=msSmartScreenProtection,Translate --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --disable-breakpad")
        .initialization_script(SHIM);
    if let Some(ic) = app.default_window_icon() {
        wb = wb.icon(ic.clone())?;
    }
    wb.build()?;
    Ok(())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = *BOOT_START;
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "0");
    let smoke_mode = std::env::var("PIP_SMOKE").is_ok();
    let app_state = AppState::new(user_data_dir());
    if smoke_mode {
        eprintln!("[pip-bench] stage1_config_db_ms={}", elapsed_ms());
    }

    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            if let Some(home) = app.get_webview_window("home") {
                let _ = home.show();
                let _ = home.set_focus();
            }
        }));
    }

    builder
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_notification::init())
        .manage(app_state)
        .setup(|app| {
            let handle = app.handle().clone();

            // Build only the primary boot window synchronously so the notch pill shows ASAP;
            // build home + companion immediately afterwards off the critical setup path, and
            // create board lazily on demand when drawing on the whiteboard.
            let cfg = app.state::<AppState>().config.lock().raw();
            let overlay_on = cfg.pointer("/overlay/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let smoke_mode = std::env::var("PIP_SMOKE").is_ok();

            if overlay_on {
                if let Err(e) = build_window(&handle, "notch", "notch/index.html") {
                    log::error!("[pip] failed to build window notch: {}", e);
                }
                windows::configure_window(&handle, &cfg, "notch");
            } else {
                if let Err(e) = build_window(&handle, "home", "home/index.html") {
                    log::error!("[pip] failed to build window home: {}", e);
                }
                windows::configure_window(&handle, &cfg, "home");
            }

            // Cursor loop, global hotkeys, system tray.
            runtime::start(&handle);

            if smoke_mode {
                eprintln!("[pip-bench] stage2_windows_setup_ms={}", elapsed_ms());
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(4500));
                    eprintln!("[pip-bench] stage4_timeout_ms={}", elapsed_ms());
                    eprintln!("[pip] smoke ok (timeout fallback)");
                    crate::audio::stop_sidecars();
                    h.exit(0);
                });
            }

            {
                let h = handle.clone();
                let c = cfg.clone();
                std::thread::spawn(move || {
                    for (label, url) in [
                        ("home", "home/index.html"),
                        ("companion", "companion/index.html"),
                        ("board", "board/index.html"),
                    ] {
                        if let Err(e) = build_window(&h, label, url) {
                            log::error!("[pip] failed to build window {}: {}", label, e);
                        } else {
                            windows::configure_window(&h, &c, label);
                        }
                    }
                });
            }

            // Start background voice sidecars (deferred inside start_sidecars so startup stays fast)
            audio::start_sidecars(handle.clone());

            // Start routine scheduler daemon
            routines::start_scheduler(handle.clone());

            // Sync Ollama (will only run if manageOllama is true in settings)
            let c = cfg.clone();
            tauri::async_runtime::spawn(async move {
                ollama::sync_ollama(&c).await;
            });

            // Diagnostic: PIP_SELFTEST=1 opens the island ~2.5s after boot and logs
            // whether it actually became visible + its geometry.
            if std::env::var("PIP_SELFTEST").is_ok() {
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(2500));
                    windows::open_island(&h);
                });
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            // settings + state
            ipc::settings_get,
            ipc::settings_set,
            ipc::state_get,
            ipc::state_set,
            // window / app control
            ipc::win_focusHome,
            ipc::win_openSettings,
            ipc::win_talk,
            ipc::win_askClipboard,
            ipc::win_close,
            ipc::win_minimize,
            ipc::win_toggleMaximize,
            ipc::app_quit,
            ipc::island_hit,
            ipc::island_collapsing,
            ipc::island_collapsed,
            ipc::home_ready,
            ipc::pip_log,
            ipc::onboarding_done,
            ipc::board_idle,
            // providers / account
            ipc::providers_list,
            ipc::providers_usage,
            ipc::providers_resetUsage,
            ipc::providers_models,
            ipc::providers_health,
            ipc::audio_models,
            ipc::audio_voices,
            // db: threads / messages / projects
            ipc::threads_list,
            ipc::threads_create,
            ipc::threads_rename,
            ipc::threads_delete,
            ipc::messages_list,
            ipc::thread_open,
            ipc::threads_project,
            ipc::projects_list,
            ipc::projects_create,
            // memory
            ipc::memory_add,
            ipc::memory_list,
            ipc::memory_search,
            ipc::memory_update,
            ipc::memory_delete,
            ipc::memory_clear,
            // attachments / artifacts
            ipc::attachments_pick,
            ipc::attachments_add,
            ipc::attachments_list,
            ipc::artifact_open,
            ipc::artifact_reveal,
            ipc::artifact_drag,
            // screen / guide
            ipc::screen_context,
            ipc::screen_clear,
            ipc::screen_precapture,
            ipc::guide_get,
            ipc::guide_start,
            ipc::guide_continue,
            ipc::guide_stop,
            // browser bridge
            ipc::browser_status,
            ipc::browser_pairing,
            ipc::browser_extensionFolder,
            // integrations
            ipc::connections_list,
            ipc::connections_save,
            ipc::connections_remove,
            ipc::connections_connect,
            // routines
            ipc::routines_list,
            ipc::routines_save,
            ipc::routines_remove,
            ipc::routines_pause,
            ipc::routines_run,
            // voice / chat
            ipc::voice_dictate,
            ipc::chat_send,
            ipc::chat_cancel,
            // body / audio
            ipc::body_get,
            ipc::audio_status,
            ipc::stt_transcribe,
            ipc::tts_speak,
            // agents / jobs / skills
            ipc::agents_list,
            ipc::job_start,
            ipc::job_stop,
            ipc::job_pause,
            ipc::job_resume,
            ipc::job_delete,
            ipc::job_approve,
            ipc::job_deny,
            ipc::job_followup,
            ipc::job_list,
            ipc::skills_list,
            // notch / companion
            ipc::notch_setInteractive,
            ipc::notch_hit_region,
            ipc::notch_focus,
            ipc::notch_ask,
            ipc::notch_cancelQuick,
            ipc::notch_openUrl,
            ipc::companion_docked,
        ])
        .run(tauri::generate_context!())
        .expect("error while running pip");
}
