mod agent_runner;
mod apps;
mod attachments;
mod audio;
mod body;
mod browser_bridge;
mod browser_tool;
mod chat;
mod computer;
mod db;
mod debug_log;
mod dev;
mod desktop;
mod game;
mod game_knowledge;
mod instant;
mod integrations;
mod ipc;
mod jpeg;
mod llm;
mod loop_guard;
mod office;
mod rewrite;
mod ollama;
mod places;
mod pointer;
mod policy;
mod presence;
mod providers;
mod review;
mod routines;
mod runtime;
mod screen_task;
mod screen_watch;
mod skills;
mod spotify;
mod spotify_headless;
mod state;
mod store;
mod takeover;
mod targets;
mod timing;
mod tools;
mod trail;
mod tts;
mod voice_input;
mod windows;

use state::AppState;
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

#[cfg(all(test, windows, target_env = "msvc"))]
#[used]
#[link_section = ".drectve"]
static TEST_COMMON_CONTROLS_MANIFEST: [u8; 168] = *b" \"/MANIFESTDEPENDENCY:type='win32' name='Microsoft.Windows.Common-Controls' version='6.0.0.0' processorArchitecture='*' publicKeyToken='6595b64144ccf1df' language='*'\" ";

const SHIM: &str = include_str!("../shim/pip-shim.js");

static BOOT_START: once_cell::sync::Lazy<std::time::Instant> =
    once_cell::sync::Lazy::new(std::time::Instant::now);

pub fn elapsed_ms() -> u128 {
    BOOT_START.elapsed().as_millis()
}

/// A separate profile for test runs, so they never touch the user's settings,
/// browser pairing or voice runtime. Debug builds only.
fn test_profile() -> Option<std::path::PathBuf> {
    if !cfg!(debug_assertions) {
        return None;
    }
    std::env::var_os("PIP_DATA_DIR").filter(|dir| !dir.is_empty()).map(Into::into)
}

fn user_data_dir() -> std::path::PathBuf {
    let dir = test_profile().unwrap_or_else(|| {
        dirs::config_dir()
            .map(|p| p.join("pip"))
            .unwrap_or_else(|| std::env::temp_dir().join("pip"))
    });
    let _ = std::fs::create_dir_all(&dir);
    dir
}

pub(crate) fn build_window(app: &tauri::AppHandle, label: &str, url: &str) -> tauri::Result<()> {
    if app.get_webview_window(label).is_some() {
        return Ok(());
    }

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
        // A click on the question must leave the keyboard with the app pip works in.
        .focusable(label != "companion")
        .additional_browser_args("--renderer-process-limit=1 --process-per-site --js-flags=--max-old-space-size=64 --enable-features=TrimOnMemoryPressure,QuickIntensiveWakeUpThrottlingAfterLoading --disable-features=msSmartScreenProtection,Translate,MediaRouter,OptimizationHints --disable-background-networking --disable-component-update --disable-domain-reliability --disable-sync --disable-breakpad --disk-cache-size=10485760")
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
    debug_log::install();
    std::env::set_var("WEBVIEW2_DEFAULT_BACKGROUND_COLOR", "0");
    let smoke_mode = std::env::var("PIP_SMOKE").is_ok();
    let app_state = AppState::new(user_data_dir());
    if smoke_mode {
        crate::dlog!("[pip-bench] stage1_config_db_ms={}", elapsed_ms());
    }

    let mut builder = tauri::Builder::default();

    #[cfg(desktop)]
    if test_profile().is_none() {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, _argv, _cwd| {
            crate::windows::open_island(app);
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

            runtime::start(&handle);
            if !smoke_mode && test_profile().is_none() {
                browser_bridge::start(handle.clone(), user_data_dir());
                spotify::warm_up(&handle);
            }

            if smoke_mode {
                crate::dlog!("[pip-bench] stage2_windows_setup_ms={}", elapsed_ms());
                let h = handle.clone();
                std::thread::spawn(move || {
                    std::thread::sleep(std::time::Duration::from_millis(4500));
                    crate::dlog!("[pip-bench] stage4_timeout_ms={}", elapsed_ms());
                    crate::dlog!("[pip] smoke ok (timeout fallback)");
                    crate::audio::stop_sidecars();
                    h.exit(0);
                });
            }

            // Build `home` off the UI thread at startup (building a WebView2 synchronously inside
            // a UI button IPC command deadlocks WebView2 on Windows). Keep `companion` (when
            // docked) and `board` lazy on demand; all windows share one Chromium renderer process.
            let companion_on = cfg.pointer("/companion/enabled").and_then(|v| v.as_bool()).unwrap_or(true);
            let dock_when_idle = cfg.pointer("/companion/dockWhenIdle").and_then(|v| v.as_bool()).unwrap_or(true);
            {
                let h = handle.clone();
                let c = cfg.clone();
                let need_home = overlay_on;
                let need_comp = overlay_on && companion_on && !dock_when_idle;
                std::thread::spawn(move || {
                    if need_home {
                        if let Err(e) = build_window(&h, "home", "home/index.html") {
                            log::error!("[pip] failed to build window home: {}", e);
                        } else {
                            windows::configure_window(&h, &c, "home");
                        }
                    }
                    if need_comp {
                        if let Err(e) = build_window(&h, "companion", "companion/index.html") {
                            log::error!("[pip] failed to build window companion: {}", e);
                        } else {
                            windows::configure_window(&h, &c, "companion");
                        }
                    }
                });
            }

            if test_profile().is_none() {
                audio::start_sidecars(handle.clone());
            }

            routines::start_scheduler(handle.clone());

            let c = cfg.clone();
            tauri::async_runtime::spawn(async move {
                ollama::sync_ollama(&c).await;
            });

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

            ipc::settings_get,
            ipc::settings_set,
            ipc::state_get,
            ipc::state_set,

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
            ipc::tour_fullscreen,
            ipc::board_idle,

            ipc::providers_list,
            ipc::providers_usage,
            ipc::providers_resetUsage,
            ipc::providers_models,
            ipc::providers_health,
            ipc::audio_models,
            ipc::audio_voices,

            ipc::threads_list,
            ipc::threads_create,
            ipc::threads_rename,
            ipc::threads_delete,
            ipc::messages_list,
            ipc::thread_open,
            ipc::threads_project,
            ipc::projects_list,
            ipc::projects_create,

            ipc::memory_add,
            ipc::memory_list,
            ipc::memory_search,
            ipc::memory_update,
            ipc::memory_delete,
            ipc::memory_clear,

            ipc::attachments_pick,
            ipc::attachments_add,
            ipc::attachments_list,
            ipc::artifact_open,
            ipc::artifact_reveal,
            ipc::artifact_drag,

            ipc::screen_context,
            ipc::screen_clear,
            ipc::screen_precapture,
            ipc::guide_get,
            ipc::guide_start,
            ipc::guide_continue,
            ipc::guide_stop,

            ipc::browser_status,
            ipc::browser_pairing,
            ipc::browser_extensionFolder,

            ipc::connections_list,
            ipc::connections_save,
            ipc::connections_remove,
            ipc::connections_connect,

            ipc::routines_list,
            ipc::routines_save,
            ipc::routines_remove,
            ipc::routines_pause,
            ipc::routines_run,

            ipc::voice_dictate,
            ipc::voice_clip,
            ipc::spotify_connect,
            ipc::spotify_status,
            ipc::spotify_disconnect,
            ipc::spotify_play,
            ipc::spotify_pause,
            ipc::spotify_next,
            ipc::spotify_prev,
            ipc::spotify_now,
            ipc::spotify_repeat,
            ipc::spotify_seek,
            ipc::dev_exec,
            ipc::dev_logs,
            ipc::dev_snapshot,
            ipc::dev_reload_ui,
            ipc::dev_export_logs,
            ipc::dev_open,
            ipc::integrations_check,
            ipc::apps_builtin_status,
            ipc::rewrite_text,
            ipc::integrations_status,
            ipc::integrations_set_composio_key,
            ipc::integrations_sync,
            ipc::integrations_connect_oauth,
            ipc::integrations_connect_direct,
            ipc::integrations_disconnect,
            ipc::integrations_pick_folder,
            ipc::media_control,
            ipc::voice_level,
            ipc::chat_send,
            ipc::chat_cancel,
            ipc::chat_steer,
            ipc::review_answer,
            ipc::review_area,
            ipc::review_hover,
            ipc::review_current,

            ipc::body_get,
            ipc::audio_status,
            ipc::stt_transcribe,
            ipc::tts_speak,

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

            ipc::notch_setInteractive,
            ipc::notch_hit_region,
            ipc::notch_hit,
            ipc::notch_focus,
            ipc::notch_ask,
            ipc::notch_cancelQuick,
            ipc::notch_openUrl,
            ipc::companion_docked,
        ])
        .run(tauri::generate_context!())
        .expect("error while running pip");
}
