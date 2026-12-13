#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod local_tools;

use std::{
    env,
    fs::{self, File},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, MutexGuard},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use quotaclock::{
    claude,
    codex::{ReadError, read_usage},
    lan::{
        ClockState, DiscoveredClock, Discovery, DisplaySettings, Face, LiveProfile, Operation,
        PairedClock, PinChallenge, discover, scan_clocks as lan_scan_clocks,
        setup_new_clock as lan_setup_new_clock, snapshot_state,
        start_pin_pairing as lan_start_pin_pairing,
    },
    usage::{UsageSnapshot, UsageWindow},
};
use serde::{Deserialize, Serialize};
use tauri::{
    AppHandle, Emitter, Manager, RunEvent, State, WebviewUrl, WebviewWindowBuilder,
    menu::{Menu, MenuItem},
    tray::{TrayIconBuilder, TrayIconEvent},
};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;
use tokio::{process::Command, sync::Mutex as AsyncMutex};

const POLL: Duration = Duration::from_secs(300);
const CLAUDE_POLL: Duration = Duration::from_secs(600);
const MANUAL: Duration = Duration::from_secs(60);
const HEARTBEAT: Duration = Duration::from_secs(15);

#[derive(Clone, Deserialize, Serialize)]
struct Bookmark {
    address: String,
    device: String,
}

#[cfg(windows)]
fn credential(device: &str) -> keyring::Result<keyring::Entry> {
    keyring::Entry::new("dev.quotaclock.desktop", device)
}

fn saved_key(device: &str) -> Option<String> {
    #[cfg(windows)]
    {
        credential(device).ok()?.get_password().ok()
    }
    #[cfg(not(windows))]
    {
        let _ = device;
        None
    }
}

fn remember(device: &str, code: &str) -> bool {
    #[cfg(windows)]
    {
        credential(device)
            .and_then(|entry| entry.set_password(code))
            .is_ok()
    }
    #[cfg(not(windows))]
    {
        let _ = (device, code);
        false
    }
}

fn forget_key(device: &str) {
    #[cfg(windows)]
    {
        let _ = credential(device).and_then(|entry| entry.delete_credential());
    }
    #[cfg(not(windows))]
    {
        let _ = device;
    }
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Preferences {
    schema: u8,
    codex: bool,
    claude: bool,
    tray: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            schema: 1,
            codex: false,
            claude: false,
            tray: true,
        }
    }
}

#[derive(Default)]
struct Runtime {
    prefs: Preferences,
    warning: Option<&'static str>,
    paired: Option<Arc<PairedClock>>,
    clock: Option<ClockState>,
    address: Option<String>,
    bookmark: Option<Bookmark>,
    codex: Option<UsageSnapshot>,
    claude: Option<UsageSnapshot>,
    codex_state: Option<&'static str>,
    claude_state: Option<&'static str>,
    codex_paused: bool,
    device_state: Option<&'static str>,
    last_attempt: Option<Instant>,
    last_claude_attempt: Option<Instant>,
    last_sent: Option<Instant>,
}

struct AppState {
    path: PathBuf,
    data: Mutex<Runtime>,
    action: AsyncMutex<()>,
}

#[derive(Serialize)]
struct ProviderView<'a> {
    name: &'static str,
    enabled: bool,
    installed: bool,
    signed_in: bool,
    state: &'static str,
    windows: &'a [UsageWindow],
    observed_at: Option<i64>,
}

impl<'a> ProviderView<'a> {
    fn make(
        name: &'static str,
        enabled: bool,
        installed: bool,
        signed_in: bool,
        snapshot: Option<&'a UsageSnapshot>,
        error: Option<&'static str>,
        now: i64,
    ) -> Self {
        let state = if !enabled {
            "Disabled"
        } else if let Some(error) = error {
            error
        } else if let Some(snapshot) = snapshot {
            snapshot_state(snapshot, now)
        } else {
            "Waiting"
        };
        let valid = snapshot.filter(|sample| enabled && snapshot_state(sample, now) != "expired");
        ProviderView {
            name,
            enabled,
            installed,
            signed_in,
            state,
            windows: valid.map(|sample| sample.windows.as_slice()).unwrap_or(&[]),
            observed_at: valid.map(|sample| sample.source_observed_at),
        }
    }
}

#[derive(Serialize)]
struct View<'a> {
    prefs: Preferences,
    warning: Option<&'static str>,
    state: Option<&'static str>,
    address: Option<&'a str>,
    device: Option<&'a str>,
    firmware: Option<&'a str>,
    lan_ota: bool,
    clock: Option<&'a ClockState>,
    providers: [ProviderView<'a>; 2],
    autostart: bool,
}

fn data(state: &AppState) -> MutexGuard<'_, Runtime> {
    state.data.lock().expect("application state is consistent")
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}

fn load<T: for<'de> Deserialize<'de>>(path: &Path) -> io::Result<T> {
    let mut contents = Vec::new();
    File::open(path)?.take(2049).read_to_end(&mut contents)?;
    if contents.len() > 2048 {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "preferences are too large",
        ));
    }
    Ok(serde_json::from_slice(&contents)?)
}

fn save(path: &Path, value: &impl Serialize) -> io::Result<()> {
    let dir = path
        .parent()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "missing app directory"))?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer(&mut file, value)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|error| error.error)?;
    Ok(())
}

fn find_in_path(names: &[&str]) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths).filter(|dir| dir.is_absolute()) {
        for name in names {
            let candidate = dir.join(name);
            if candidate.is_file() {
                return Some(candidate);
            }
        }
    }
    None
}

fn codex_path() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = if cfg!(windows) {
        let mut list = Vec::new();
        if let Some(base) = env::var_os("LOCALAPPDATA") {
            list.push(PathBuf::from(base).join("Programs/OpenAI/Codex/bin/codex.exe"));
        }
        if let Some(base) = env::var_os("APPDATA") {
            let npm = PathBuf::from(base).join("npm");
            list.push(npm.join("codex.exe"));
            list.push(npm.join("codex.cmd"));
        }
        list
    } else {
        Vec::new()
    };
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| {
            if cfg!(windows) {
                find_in_path(&["codex.exe", "codex.cmd"])
            } else {
                find_in_path(&["codex"])
            }
        })
}

fn claude_path() -> Option<PathBuf> {
    let candidates: Vec<PathBuf> = if cfg!(windows) {
        let mut list = Vec::new();
        if let Some(home) = env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")) {
            list.push(PathBuf::from(home).join(".local/bin/claude.exe"));
        }
        if let Some(base) = env::var_os("APPDATA") {
            let npm = PathBuf::from(base).join("npm");
            list.push(npm.join("claude.exe"));
            list.push(npm.join("claude.cmd"));
        }
        list
    } else {
        env::var_os("HOME")
            .map(|home| vec![PathBuf::from(home).join(".local/bin/claude")])
            .unwrap_or_default()
    };
    candidates
        .into_iter()
        .find(|path| path.is_file())
        .or_else(|| {
            if cfg!(windows) {
                find_in_path(&["claude.exe", "claude.cmd"])
            } else {
                find_in_path(&["claude"])
            }
        })
}

fn home_dir() -> Option<PathBuf> {
    env::var_os("USERPROFILE")
        .or_else(|| env::var_os("HOME"))
        .map(PathBuf::from)
}

fn codex_signed_in(runtime: &Runtime) -> bool {
    if runtime.codex.is_some() {
        return true;
    }
    if runtime.codex_state == Some("Sign in through the official Codex CLI") {
        return false;
    }
    home_dir().is_some_and(|h| h.join(".codex/auth.json").is_file())
}

fn claude_signed_in(runtime: &Runtime) -> bool {
    if runtime.claude.is_some() {
        return true;
    }
    home_dir().is_some_and(|h| h.join(".claude/.credentials.json").is_file())
}

#[tauri::command]
fn view(app: AppHandle, state: State<'_, AppState>) -> Result<serde_json::Value, String> {
    let autostart = app.autolaunch().is_enabled().unwrap_or(false);
    let runtime = data(&state);
    let epoch = now();
    serde_json::to_value(View {
        prefs: runtime.prefs,
        warning: runtime.warning,
        state: runtime.device_state,
        address: runtime.address.as_deref(),
        device: runtime.paired.as_ref().map(|p| p.device.as_str()),
        firmware: runtime.paired.as_ref().map(|p| p.version.as_str()),
        lan_ota: runtime.paired.as_ref().is_some_and(|p| p.lan_ota),
        clock: runtime.clock.as_ref(),
        autostart,
        providers: [
            ProviderView::make(
                "Codex",
                runtime.prefs.codex,
                codex_path().is_some(),
                codex_signed_in(&runtime),
                runtime.codex.as_ref(),
                runtime.codex_state,
                epoch,
            ),
            ProviderView::make(
                "Claude",
                runtime.prefs.claude,
                claude_path().is_some(),
                claude_signed_in(&runtime),
                runtime.claude.as_ref(),
                runtime.claude_state,
                epoch,
            ),
        ],
    })
    .map_err(|_| "Could not render the current state.".into())
}

#[tauri::command]
async fn setup_new_clock_wifi(
    ssid: String,
    password: String,
    tz: String,
) -> Result<String, String> {
    let (device, key) = lan_setup_new_clock(&ssid, &password, &tz)
        .await
        .map_err(|e| e.message().to_string())?;
    let _ = remember(&device, &key);
    Ok(format!(
        "Wi-Fi sent to clock {device}. Reconnect your PC to home Wi-Fi and click Scan Wi-Fi."
    ))
}

#[tauri::command]
async fn update_clock_firmware(
    app: AppHandle,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let _action = state
        .action
        .try_lock()
        .map_err(|_| "Another action is already running.")?;
    let clock = data(&state)
        .paired
        .clone()
        .ok_or("Pair a clock first.")?;
    if !clock.lan_ota {
        return Err("This firmware does not support in-app LAN OTA.".into());
    }
    let picked = tokio::task::spawn_blocking(move || {
        app.dialog()
            .file()
            .add_filter("QuotaClock firmware (.bin)", &["bin"])
            .blocking_pick_file()
    })
    .await
    .map_err(|_| "Could not open file picker.")?;
    let Some(file) = picked else {
        return Ok("Update canceled.".into());
    };
    let path = file.into_path().map_err(|_| "Choose a local .bin file.")?;
    let bytes = fs::read(&path).map_err(|_| "Could not read firmware file.")?;
    clock
        .ota_update(&bytes)
        .await
        .map_err(|e| e.message().to_string())?;
    {
        let mut runtime = data(&state);
        runtime.paired = None;
        runtime.device_state = Some("Rebooting");
    }
    Ok("Firmware uploaded! Clock is rebooting and will reconnect automatically.".into())
}

#[tauri::command]
async fn scan_clocks() -> Vec<DiscoveredClock> {
    lan_scan_clocks().await
}

#[tauri::command]
async fn discover_clock(address: String) -> Result<Discovery, String> {
    discover(address.trim())
        .await
        .map_err(|e| e.message().into())
}

#[tauri::command]
async fn start_pin_pairing(address: String) -> Result<PinChallenge, String> {
    lan_start_pin_pairing(address.trim())
        .await
        .map_err(|e| e.message().into())
}

fn store_paired(
    state: &AppState,
    address: String,
    clock: PairedClock,
    key_hex: &str,
    status: ClockState,
) -> ClockState {
    let bookmark = Bookmark {
        address: address.clone(),
        device: clock.device.clone(),
    };
    let persisted = remember(&clock.device, key_hex)
        && save(&state.path.with_file_name("clock.json"), &bookmark).is_ok();
    if !persisted {
        forget_key(&clock.device);
    }
    let mut runtime = data(state);
    runtime.paired = Some(Arc::new(clock));
    runtime.address = Some(address);
    runtime.bookmark = persisted.then_some(bookmark);
    if !persisted {
        runtime.warning = Some(
            "Credential storage is unavailable. This pairing lasts until QuotaClock closes.",
        );
    }
    runtime.clock = Some(status.clone());
    runtime.device_state = Some("Online");
    runtime.last_sent = None;
    status
}

#[tauri::command]
async fn finish_pin_pairing(
    state: State<'_, AppState>,
    address: String,
    nonce: String,
    pin: String,
    private_lan: bool,
    enable_developer_face: Option<bool>,
) -> Result<ClockState, String> {
    if !private_lan {
        return Err("Confirm you are on a trusted private Wi-Fi network.".into());
    }
    let _action = state.action.lock().await;
    let address = address.trim().to_owned();
    let (clock, key_hex, mut status) = PairedClock::pair_with_pin(&address, &nonce, &pin)
        .await
        .map_err(|e| e.message().to_string())?;
    if enable_developer_face.unwrap_or(true) && status.config.face != Face::Developer {
        let mut next = status.config.clone();
        next.face = Face::Developer;
        if let Ok(updated) = clock.exchange(Operation::Set { config: &next }).await {
            status = updated;
        }
    }
    let stored = store_paired(&state, address, clock, &key_hex, status);
    let _ = publish(&state).await;
    Ok(stored)
}

#[tauri::command]
async fn pair_clock(
    state: State<'_, AppState>,
    address: String,
    code: String,
    private_lan: bool,
) -> Result<ClockState, String> {
    if !private_lan {
        return Err("Confirm you are on a trusted private Wi-Fi network.".into());
    }
    let _action = state.action.lock().await;
    let address = address.trim().to_owned();
    let (clock, status) = PairedClock::pair(&address, &code)
        .await
        .map_err(|e| e.message().to_string())?;
    Ok(store_paired(&state, address, clock, code.trim(), status))
}

#[tauri::command]
async fn clock_status(state: State<'_, AppState>) -> Result<ClockState, String> {
    let _action = state.action.lock().await;
    clock_exchange(&state, Operation::Status).await
}

#[tauri::command]
async fn apply_display(
    state: State<'_, AppState>,
    config: DisplaySettings,
) -> Result<ClockState, String> {
    let _action = state.action.lock().await;
    let result = clock_exchange(&state, Operation::Set { config: &config }).await?;
    let _ = publish(&state).await;
    Ok(result)
}

async fn clock_exchange(state: &AppState, op: Operation<'_>) -> Result<ClockState, String> {
    let device = data(state)
        .paired
        .clone()
        .ok_or("Pair a QuotaClock device first.")?;
    let result = device
        .exchange(op)
        .await
        .map_err(|e| e.message().to_string());
    let mut runtime = data(state);
    match &result {
        Ok(clock) => {
            runtime.clock = Some(clock.clone());
            runtime.device_state = Some("Online");
        }
        Err(_) => runtime.device_state = Some("Connection or settings error"),
    }
    result
}

#[tauri::command]
async fn unpair_clock(state: State<'_, AppState>) -> Result<(), String> {
    let _action = state.action.lock().await;
    if data(&state).paired.is_some() {
        clock_exchange(&state, Operation::Unpair).await?;
    }
    let mut runtime = data(&state);
    if let Some(bookmark) = runtime.bookmark.take() {
        forget_key(&bookmark.device);
    }
    let _ = fs::remove_file(state.path.with_file_name("clock.json"));
    runtime.paired = None;
    runtime.clock = None;
    runtime.address = None;
    runtime.device_state = None;
    Ok(())
}

#[tauri::command]
async fn set_preferences(state: State<'_, AppState>, prefs: Preferences) -> Result<(), String> {
    if prefs.schema != 1 {
        return Err("Unsupported settings version.".into());
    }
    let _action = state.action.lock().await;
    save(&state.path, &prefs).map_err(|_| "Settings could not be saved.")?;
    {
        let mut runtime = data(&state);
        if prefs.codex != runtime.prefs.codex {
            runtime.last_attempt = None;
            runtime.codex_paused = false;
        }
        if prefs.claude != runtime.prefs.claude {
            runtime.last_claude_attempt = None;
            runtime.claude_state = None;
        }
        runtime.prefs = prefs;
        runtime.warning = None;
        if !prefs.codex {
            runtime.codex = None;
            runtime.codex_state = None;
        }
        if !prefs.claude {
            runtime.claude = None;
            runtime.claude_state = None;
        }
    }
    let _ = publish(&state).await;
    Ok(())
}

#[tauri::command]
fn set_autostart(app: AppHandle, enabled: bool) -> Result<(), String> {
    if enabled {
        app.autolaunch().enable()
    } else {
        app.autolaunch().disable()
    }
    .map_err(|_| "Windows could not save the startup setting.".into())
}

#[tauri::command]
async fn install_provider_cli(
    provider: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let _action = state
        .action
        .try_lock()
        .map_err(|_| "Another action is already running.")?;
    match provider.as_str() {
        "codex" => {
            let npm = if cfg!(windows) {
                find_in_path(&["npm.cmd", "npm.exe"])
            } else {
                find_in_path(&["npm"])
            }
            .ok_or("Node.js (npm) is required to install Codex CLI. Install Node.js LTS first.")?;
            let mut cmd = Command::new(npm);
            cmd.args(["install", "-g", "@openai/codex"]);
            #[cfg(windows)]
            cmd.creation_flags(0x0800_0000);
            let status = cmd
                .status()
                .await
                .map_err(|_| "Could not start the Codex CLI installer.")?;
            if !status.success() || codex_path().is_none() {
                return Err("Codex CLI installation did not complete. Check your network and try again.".into());
            }
            let mut runtime = data(&state);
            runtime.codex_paused = false;
            runtime.codex_state = None;
            runtime.last_attempt = None;
            Ok("Codex CLI installed. Click Sign in to connect your account.".into())
        }
        "claude" => {
            let mut cmd = if cfg!(windows) {
                let mut c = Command::new("powershell");
                c.args([
                    "-NoProfile",
                    "-ExecutionPolicy",
                    "Bypass",
                    "-Command",
                    "irm https://claude.ai/install.ps1 | iex",
                ]);
                c
            } else {
                let mut c = Command::new("sh");
                c.args(["-c", "curl -fsSL https://claude.ai/install.sh | sh"]);
                c
            };
            #[cfg(windows)]
            cmd.creation_flags(0x0800_0000);
            let status = cmd
                .status()
                .await
                .map_err(|_| "Could not start the Claude Code installer.")?;
            if !status.success() || claude_path().is_none() {
                return Err("Claude Code installation did not complete. Check your network and try again.".into());
            }
            let mut runtime = data(&state);
            runtime.claude_state = None;
            runtime.last_claude_attempt = None;
            Ok("Claude Code installed. Click Sign in to connect your account.".into())
        }
        _ => Err("Unknown provider.".into()),
    }
}

#[tauri::command]
async fn signin_provider_cli(
    provider: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let (exe, args): (PathBuf, &[&str]) = match provider.as_str() {
        "codex" => (
            codex_path().ok_or("Install Codex CLI first.")?,
            &["login"],
        ),
        "claude" => (
            claude_path().ok_or("Install Claude Code first.")?,
            &["auth", "login"],
        ),
        _ => return Err("Unknown provider.".into()),
    };
    let mut cmd = Command::new(&exe);
    cmd.args(args).current_dir(env::temp_dir());
    cmd.spawn()
        .map_err(|_| "Could not launch the official sign-in flow.")?;
    let mut runtime = data(&state);
    if provider == "codex" {
        runtime.codex_paused = false;
        runtime.last_attempt = None;
    } else {
        runtime.last_claude_attempt = None;
    }
    Ok("Official sign-in opened. Complete login in your browser, then click Refresh.".into())
}

#[tauri::command]
async fn signout_provider_cli(
    provider: String,
    state: State<'_, AppState>,
) -> Result<String, String> {
    let _action = state
        .action
        .try_lock()
        .map_err(|_| "Another action is already running.")?;
    let (exe, args): (PathBuf, &[&str]) = match provider.as_str() {
        "codex" => (codex_path().ok_or("Codex CLI is not installed.")?, &["logout"]),
        "claude" => (
            claude_path().ok_or("Claude Code is not installed.")?,
            &["auth", "logout"],
        ),
        _ => return Err("Unknown provider.".into()),
    };
    let mut cmd = Command::new(&exe);
    cmd.args(args).current_dir(env::temp_dir());
    #[cfg(windows)]
    cmd.creation_flags(0x0800_0000);
    let status = cmd
        .status()
        .await
        .map_err(|_| "Could not run the official log-out command.")?;
    if !status.success() {
        return Err("Log out did not complete.".into());
    }
    {
        let mut runtime = data(&state);
        if provider == "codex" {
            runtime.codex = None;
            runtime.codex_state = Some("Sign in through the official Codex CLI");
            runtime.codex_paused = true;
            runtime.last_attempt = None;
        } else {
            runtime.claude = None;
            runtime.claude_state = None;
            runtime.last_claude_attempt = None;
            if let Some(cache) = claude::cache_path() {
                let _ = fs::remove_file(cache);
            }
        }
    }
    let _ = publish(&state).await;
    Ok(if provider == "codex" {
        "Signed out of Codex."
    } else {
        "Signed out of Claude."
    }
    .into())
}

#[tauri::command]
async fn refresh_quota(state: State<'_, AppState>) -> Result<(), String> {
    let _action = state
        .action
        .try_lock()
        .map_err(|_| "An update is already running.")?;
    {
        let runtime = data(&state);
        if !runtime.prefs.codex && !runtime.prefs.claude {
            return Err("Enable a data source first.".into());
        }
        let codex_recent = runtime.prefs.codex
            && runtime
                .last_attempt
                .is_some_and(|age| age.elapsed() < MANUAL);
        let claude_recent = runtime.prefs.claude
            && runtime
                .last_claude_attempt
                .is_some_and(|age| age.elapsed() < MANUAL);
        if codex_recent || claude_recent {
            return Err("Wait one minute between refreshes.".into());
        }
    }
    update_sources(&state, true, true, true).await;
    publish(&state).await
}

async fn update_sources(state: &AppState, codex_due: bool, claude_due: bool, manual: bool) {
    let prefs = data(state).prefs;
    if prefs.claude {
        let cached = claude::cache_path().and_then(|path| claude::snapshot(&path, now()));
        let cache_fresh = cached
            .as_ref()
            .is_some_and(|s| now().saturating_sub(s.source_observed_at) < CLAUDE_POLL.as_secs() as i64);
        data(state).claude = cached;
        if claude_due && (manual || !cache_fresh) {
            data(state).last_claude_attempt = Some(Instant::now());
            if let (Some(cli), Some(cache_path)) = (claude_path(), claude::cache_path()) {
                let mut command = Command::new(cli);
                command
                    .args([
                        "-p",
                        "ok",
                        "--model",
                        "haiku",
                        "--tools",
                        "",
                        "--no-session-persistence",
                        "--system-prompt",
                        ".",
                        "--output-format",
                        "stream-json",
                        "--verbose",
                        "--max-turns",
                        "1",
                    ])
                    .current_dir(env::temp_dir());
                data(state).claude_state = Some("Refreshing");
                let result =
                    claude::probe_usage(command, Duration::from_secs(30), now(), &cache_path).await;
                let mut runtime = data(state);
                if let Some(snapshot) = result {
                    runtime.claude = Some(snapshot);
                    runtime.claude_state = None;
                } else {
                    runtime.claude_state = None;
                }
            }
        }
    }
    if !prefs.codex || !codex_due {
        return;
    }
    data(state).last_attempt = Some(Instant::now());
    let Some(path) = codex_path() else {
        let mut runtime = data(state);
        runtime.codex = None;
        runtime.codex_state = Some("Install the official Codex CLI");
        return;
    };
    let mut command = Command::new(path);
    command
        .args(["app-server", "--listen", "stdio://"])
        .current_dir(env::temp_dir());
    data(state).codex_state = Some("Connecting");
    let result = read_usage(command, Duration::from_secs(30)).await;
    let mut runtime = data(state);
    match result {
        Ok(snapshot) => {
            runtime.codex = Some(snapshot);
            runtime.codex_state = None;
            runtime.codex_paused = false;
        }
        Err(error) => {
            runtime.codex_paused = matches!(
                error,
                ReadError::AuthenticationRequired
                    | ReadError::UnsupportedAccount
                    | ReadError::Rejected
            );
            if !matches!(
                error,
                ReadError::Io | ReadError::Closed | ReadError::Timeout | ReadError::Spawn
            ) {
                runtime.codex = None;
            }
            runtime.codex_state = Some(match error {
                ReadError::AuthenticationRequired => "Sign in through the official Codex CLI",
                ReadError::UnsupportedAccount | ReadError::UnsupportedLimits => {
                    "Subscription quota unavailable"
                }
                ReadError::AccountChanged => "Account changed · waiting for the next read",
                _ => "Codex did not return quota",
            });
        }
    }
}

async fn publish(state: &AppState) -> Result<(), String> {
    let profiles = {
        let runtime = data(state);
        if runtime.paired.is_none() {
            return Ok(());
        }
        [runtime.codex.as_ref(), runtime.claude.as_ref()]
            .into_iter()
            .flatten()
            .filter_map(|sample| LiveProfile::from_snapshot(sample, now()))
            .collect::<Vec<_>>()
    };
    let result = clock_exchange(
        state,
        Operation::Live {
            profiles: &profiles,
        },
    )
    .await;
    data(state).last_sent = Some(Instant::now());
    result.map(|_| ())
}

async fn worker(app: AppHandle) {
    let mut tick = tokio::time::interval(Duration::from_secs(15));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        tick.tick().await;
        let state = app.state::<AppState>();
        let Ok(_action) = state.action.try_lock() else {
            continue;
        };
        let bookmark = {
            let runtime = data(&state);
            if runtime.paired.is_none() {
                runtime.bookmark.clone()
            } else {
                None
            }
        };
        if let Some(bookmark) = bookmark
            && let Some(key) = saved_key(&bookmark.device)
            && let Ok((clock, status)) = PairedClock::pair(&bookmark.address, &key).await
            && clock.device == bookmark.device
        {
            let mut runtime = data(&state);
            runtime.paired = Some(Arc::new(clock));
            runtime.clock = Some(status);
            runtime.address = Some(bookmark.address);
            runtime.device_state = Some("Online");
            drop(runtime);
            let _ = app.emit("qc-state-changed", ());
        }
        let (paired, codex_due, claude_due, heartbeat) = {
            let runtime = data(&state);
            (
                runtime.paired.is_some(),
                runtime.prefs.codex
                    && !runtime.codex_paused
                    && runtime.last_attempt.is_none_or(|t| t.elapsed() >= POLL),
                runtime.prefs.claude
                    && runtime
                        .last_claude_attempt
                        .is_none_or(|t| t.elapsed() >= CLAUDE_POLL),
                runtime.last_sent.is_none_or(|t| t.elapsed() >= HEARTBEAT),
            )
        };
        let visible = app
            .get_webview_window("main")
            .is_some_and(|window| window.is_visible().unwrap_or(false));
        if !paired && !visible {
            continue;
        }
        update_sources(&state, codex_due, claude_due, false).await;
        if paired && (codex_due || claude_due || heartbeat) {
            let _ = publish(&state).await;
        }
        if codex_due || claude_due {
            let _ = app.emit("qc-state-changed", ());
        }
    }
}

fn show(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.unminimize();
        let _ = window.show();
        let _ = window.set_focus();
        return;
    }
    if let Ok(window) = WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
        .title("QuotaClock")
        .inner_size(1130.0, 740.0)
        .min_inner_size(680.0, 570.0)
        .build()
    {
        let _ = window.set_focus();
    }
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| show(app)))
        .plugin(
            tauri_plugin_autostart::Builder::new()
                .args(["--autostart"])
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            app.manage(local_tools::Wallpaper::default());
            let path = app.path().app_config_dir()?.join("preferences.json");
            let mut runtime = Runtime::default();
            match load::<Preferences>(&path) {
                Ok(prefs) if prefs.schema == 1 => runtime.prefs = prefs,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {
                    let _ = save(&path, &runtime.prefs);
                    let _ = app.autolaunch().enable();
                }
                _ => {
                    runtime.warning = Some(
                        "Saved settings could not be loaded. Review settings before saving again.",
                    )
                }
            }
            runtime.bookmark = load(&path.with_file_name("clock.json")).ok();
            app.manage(AppState {
                path,
                data: Mutex::new(runtime),
                action: AsyncMutex::new(()),
            });
            let open = MenuItem::with_id(app, "show", "Open QuotaClock", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&open, &quit])?;
            let mut tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("QuotaClock")
                .on_menu_event(|app, event| match event.id.as_ref() {
                    "show" => show(app),
                    "quit" => app.exit(0),
                    _ => {}
                })
                .on_tray_icon_event(|icon, event| {
                    if matches!(event, TrayIconEvent::DoubleClick { .. }) {
                        show(icon.app_handle());
                    }
                });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;
            if !env::args().any(|arg| arg == "--autostart") {
                show(app.handle());
            }
            tauri::async_runtime::spawn(worker(app.handle().clone()));
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            view,
            scan_clocks,
            setup_new_clock_wifi,
            update_clock_firmware,
            discover_clock,
            start_pin_pairing,
            finish_pin_pairing,
            pair_clock,
            clock_status,
            apply_display,
            unpair_clock,
            set_preferences,
            set_autostart,
            install_provider_cli,
            signin_provider_cli,
            signout_provider_cli,
            refresh_quota,
            local_tools::import_wallpaper,
            local_tools::export_wallpaper,
            local_tools::clear_wallpaper,
            local_tools::system_sample
        ])
        .build(tauri::generate_context!())
        .expect("QuotaClock desktop runtime")
        .run(|app, event| {
            if let RunEvent::ExitRequested { api, code, .. } = event
                && code.is_none()
                && data(&app.state::<AppState>()).prefs.tray
            {
                api.prevent_exit();
            }
        });
}
