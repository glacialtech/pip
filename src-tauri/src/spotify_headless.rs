//! Headless Spotify: pip runs its own hidden Spotify Connect device ("pip") using
//! librespot, so music plays with no Spotify window at all. Linking is a one-time
//! Spotify sign-in in the browser (Spotify's own login page); librespot then stores a
//! reusable credential blob in %APPDATA%\pip\librespot so later starts are silent.
//! Requires Spotify Premium (Spotify only streams to Connect devices for Premium).

#[cfg(feature = "headless-spotify")]
mod imp {
    use librespot_connect::{ConnectConfig, LoadRequest, LoadRequestOptions, PlayingTrack, Spirc};
    use librespot_core::{
        authentication::Credentials,
        cache::Cache,
        config::{DeviceType, SessionConfig},
        session::Session,
    };
    use librespot_playback::{
        audio_backend,
        config::{AudioFormat, PlayerConfig},
        mixer::{self, MixerConfig},
        player::Player,
    };
    use once_cell::sync::Lazy;
    use std::path::PathBuf;
    use tokio::sync::Mutex;

    /// librespot's own OAuth client and loopback redirect (registered by Spotify for it).
    const OAUTH_CLIENT_ID: &str = "65b708073fc0480ea92a077233ca87bd";
    const OAUTH_REDIRECT: &str = "http://127.0.0.1:8898/login";
    const OAUTH_SCOPES: &[&str] = &[
        "streaming",
        "user-read-playback-state",
        "user-modify-playback-state",
        "user-read-currently-playing",
        "user-read-private",
        "user-library-read",
        "playlist-read-private",
    ];

    struct Engine {
        session: Session,
        spirc: Spirc,
        _player: std::sync::Arc<Player>,
        task: tokio::task::JoinHandle<()>,
    }

    static ENGINE: Lazy<Mutex<Option<Engine>>> = Lazy::new(|| Mutex::new(None));

    fn dir() -> PathBuf {
        dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("pip").join("librespot")
    }

    fn cache() -> Result<Cache, String> {
        let d = dir();
        std::fs::create_dir_all(&d).map_err(|e| e.to_string())?;
        Cache::new(Some(d.clone()), Some(d), None, None).map_err(|e| e.to_string())
    }

    /// Stable Connect device id so Spotify keeps showing one "pip" device across restarts.
    fn device_id() -> String {
        let f = dir().join("device_id");
        if let Ok(s) = std::fs::read_to_string(&f) {
            let s = s.trim().to_string();
            if s.len() >= 32 {
                return s;
            }
        }
        let id = format!("{}{}", uuid::Uuid::new_v4().simple(), &uuid::Uuid::new_v4().simple().to_string()[..8]);
        let _ = std::fs::create_dir_all(dir());
        let _ = std::fs::write(&f, &id);
        id
    }

    pub fn is_linked() -> bool {
        cache().ok().and_then(|c| c.credentials()).is_some()
    }

    async fn start_with(creds: Credentials) -> Result<String, String> {
        let mut guard = ENGINE.lock().await;
        if let Some(e) = guard.as_ref() {
            if !e.task.is_finished() {
                return Ok(e.session.username());
            }
        }
        let session_cfg = SessionConfig { device_id: device_id(), ..Default::default() };
        let session = Session::new(session_cfg, Some(cache()?));

        let mixer = mixer::find(None).ok_or("no audio mixer available")?(MixerConfig::default())
            .map_err(|e| format!("audio mixer: {}", e))?;
        let backend = audio_backend::find(None).ok_or("no audio output backend available")?;
        let player = Player::new(PlayerConfig::default(), session.clone(), mixer.get_soft_volume(), move || {
            backend(None, AudioFormat::default())
        });
        let connect = ConnectConfig {
            name: "pip".into(),
            device_type: DeviceType::Computer,
            initial_volume: u16::MAX / 10 * 7,
            ..Default::default()
        };
        let (spirc, task) = Spirc::new(connect, session.clone(), creds, player.clone(), mixer)
            .await
            .map_err(|e| {
                let m = e.to_string();
                if m.to_lowercase().contains("premium") {
                    "Spotify only allows headless playback on Premium accounts.".to_string()
                } else {
                    format!("Couldn't start pip's Spotify player: {}", m)
                }
            })?;
        let task = tokio::spawn(task);
        let user = session.username();
        *guard = Some(Engine { session, spirc, _player: player, task });
        Ok(user)
    }

    /// Start from stored credentials (silent). Err("NOT_LINKED") if never linked.
    pub async fn ensure_started() -> Result<String, String> {
        if let Some(e) = ENGINE.lock().await.as_ref() {
            if !e.task.is_finished() {
                return Ok(e.session.username());
            }
        }
        let creds = cache()?.credentials().ok_or("NOT_LINKED")?;
        start_with(creds).await
    }

    /// One-time link: Spotify's own sign-in page in the browser, then start the device.
    pub async fn link() -> Result<String, String> {
        if is_linked() {
            if let Ok(u) = ensure_started().await {
                return Ok(u);
            }
        }
        let token = tokio::task::spawn_blocking(|| {
            librespot_oauth::OAuthClientBuilder::new(OAUTH_CLIENT_ID, OAUTH_REDIRECT, OAUTH_SCOPES.to_vec())
                .open_in_browser()
                .with_custom_message("pip is linked to Spotify — you can close this tab and go back to pip.")
                .build()
                .map_err(|e| e.to_string())?
                .get_access_token()
                .map_err(|e| format!("Spotify sign-in didn't finish: {}", e))
        })
        .await
        .map_err(|e| e.to_string())??;
        start_with(Credentials::with_access_token(token.access_token)).await
    }

    pub async fn unlink() {
        if let Some(e) = ENGINE.lock().await.take() {
            let _ = e.spirc.shutdown();
            let _ = tokio::time::timeout(std::time::Duration::from_secs(3), e.task).await;
        }
        let _ = std::fs::remove_file(dir().join("credentials.json"));
    }

    /// Web API bearer token minted by the logged-in session (no developer app needed).
    pub async fn web_token() -> Result<String, String> {
        ensure_started().await?;
        let guard = ENGINE.lock().await;
        let e = guard.as_ref().ok_or("pip's Spotify player isn't running")?;
        match e.session.login5().auth_token().await {
            Ok(t) => Ok(t.access_token),
            Err(_) => e
                .session
                .token_provider()
                .get_token("user-read-playback-state,user-modify-playback-state,user-read-currently-playing")
                .await
                .map(|t| t.access_token)
                .map_err(|e| format!("Spotify token: {}", e)),
        }
    }

    /// Play a track on pip's own device (taking over playback from any other device).
    /// With an album/playlist context, the queue continues through it afterwards.
    pub async fn play_uri(track_uri: &str, context_uri: Option<&str>) -> Result<(), String> {
        ensure_started().await?;
        let guard = ENGINE.lock().await;
        let e = guard.as_ref().ok_or("pip's Spotify player isn't running")?;
        e.spirc.activate().map_err(|e| e.to_string())?;
        let options = LoadRequestOptions {
            start_playing: true,
            playing_track: Some(PlayingTrack::Uri(track_uri.to_string())),
            ..Default::default()
        };
        let req = match context_uri.filter(|c| !c.is_empty()) {
            Some(ctx) => LoadRequest::from_context_uri(ctx.to_string(), options),
            None => LoadRequest::from_tracks(vec![track_uri.to_string()], options),
        };
        e.spirc.load(req).map_err(|e| e.to_string())
    }

    /// Transport control on pip's device: play | pause | next | previous | activate | seek:<ms>.
    pub async fn control(action: &str) -> Result<(), String> {
        ensure_started().await?;
        let guard = ENGINE.lock().await;
        let e = guard.as_ref().ok_or("pip's Spotify player isn't running")?;
        let r = match action {
            "play" => e.spirc.play(),
            "pause" => e.spirc.pause(),
            "next" => e.spirc.next(),
            "previous" => e.spirc.prev(),
            "activate" => e.spirc.activate(),
            a if a.starts_with("seek:") => {
                let ms: u32 = a[5..].parse().map_err(|_| "bad seek position".to_string())?;
                e.spirc.set_position_ms(ms)
            }
            _ => return Err(format!("unknown action {}", action)),
        };
        r.map_err(|e| e.to_string())
    }
}

#[cfg(feature = "headless-spotify")]
pub use imp::*;

#[cfg(not(feature = "headless-spotify"))]
mod stub {
    const OFF: &str = "Headless Spotify isn't included in this build.";
    pub fn is_linked() -> bool { false }
    pub async fn ensure_started() -> Result<String, String> { Err(OFF.into()) }
    pub async fn link() -> Result<String, String> { Err(OFF.into()) }
    pub async fn unlink() {}
    pub async fn web_token() -> Result<String, String> { Err(OFF.into()) }
    pub async fn play_uri(_t: &str, _c: Option<&str>) -> Result<(), String> { Err(OFF.into()) }
    pub async fn control(_a: &str) -> Result<(), String> { Err(OFF.into()) }
}

#[cfg(not(feature = "headless-spotify"))]
pub use stub::*;
