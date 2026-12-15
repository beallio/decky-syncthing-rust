use std::collections::HashMap;
use std::env;
use std::ffi::CString;
use std::fs;
use std::future::Future;
use std::io;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{
    Arc,
    atomic::{AtomicU64, Ordering},
};
use std::time::Duration;

use decky_plugin::serde_json::{Map, Value, json};
use decky_plugin::{Env, Plugin};
use tokio::process::Command;
use tokio::sync::Mutex;
use tokio::time::sleep;

pub const SETTINGS_FILENAME: &str = "decky-syncthing.json";
pub const WATCHDOG_BIN_REL: &str = "bin/decky-syncthing-watchdog";
pub const WATCHDOG_PID_FILENAME: &str = "watchdog.pid";
const LEGACY_SETTINGS_IMPORTED_FILENAME: &str = ".legacy-settings-imported";

const WIZARD_FORCE_FLATPAK_KEY: &str = "_wizard_force_flatpak_config_for";
static ATOMIC_WRITE_SEQ: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, PartialEq)]
pub struct SettingsStore {
    path: PathBuf,
    settings: Map<String, Value>,
}

impl SettingsStore {
    pub fn default_map() -> Map<String, Value> {
        let Value::Object(map) = json!({
            "config_version": 2,
            "mode": "systemd",
            "service_name": "",
            "flatpak_name": "",
            "flatpak_binary": "syncthing",
            "autostart": "no",
            "keep_running_on_desktop": false,
            "port": 8384,
            "api_key": "",
            "basic_auth_user": "",
            "basic_auth_pass": "",
            "is_setup": false,
        }) else {
            unreachable!("default settings JSON is always an object");
        };
        map
    }

    pub async fn load_or_init<F, Fut>(path: PathBuf, on_migrate: F) -> Result<Self, String>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = ()>,
    {
        if !path.exists() {
            let store = Self {
                path,
                settings: Self::default_map(),
            };
            store.save()?;
            return Ok(store);
        }

        let raw = match fs::read_to_string(&path) {
            Ok(raw) => raw,
            Err(err) => {
                log::error!("Failed reading config, using default. Error: {err}");
                return Self::reset_to_defaults(path);
            }
        };

        let parsed: Value = match serde_json::from_str(&raw) {
            Ok(val) => val,
            Err(err) => {
                log::error!("Failed reading config, using default. Error: {err}");
                return Self::reset_to_defaults(path);
            }
        };

        let Value::Object(map) = parsed else {
            log::error!("Unsupported settings format, using default.");
            return Self::reset_to_defaults(path);
        };

        let version = config_version(&map);

        match version {
            Some(1) => {
                log::info!("Running settings migration to V2.");
                let migrated = migrate_v1_map(&map);
                on_migrate().await;
                let store = Self {
                    path,
                    settings: migrated,
                };
                store.save()?;
                Ok(store)
            }
            Some(2) => Ok(Self {
                path,
                settings: map,
            }),
            _ => {
                log::error!("Unsupported settings version, using default.");
                Self::reset_to_defaults(path)
            }
        }
    }

    fn reset_to_defaults(path: PathBuf) -> Result<Self, String> {
        let store = Self {
            path,
            settings: Self::default_map(),
        };
        store.save()?;
        Ok(store)
    }

    pub fn to_json_string(&self) -> Result<String, String> {
        serde_json::to_string(&self.settings)
            .map_err(|e| format!("failed to serialize settings: {e}"))
    }

    pub fn set_setting(&mut self, key: &str, value: Value) -> Result<(), String> {
        if !self.settings.contains_key(key) && key != WIZARD_FORCE_FLATPAK_KEY {
            log::error!("Unknown setting: {key}");
            return Err(format!("Unknown setting: {key}"));
        }

        let coerced = coerce_setting_value(key, value)?;
        self.settings.insert(key.to_owned(), coerced);
        self.save()?;
        log::info!("Updated settings.");
        Ok(())
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn save(&self) -> Result<(), String> {
        let payload = serde_json::to_vec(&self.settings)
            .map_err(|e| format!("failed to serialize settings: {e}"))?;
        atomic_write(&self.path, &payload)
    }
}
fn atomic_write(path: &Path, payload: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        fs::create_dir_all(parent)
            .map_err(|e| format!("failed to create settings dir {}: {e}", parent.display()))?;
    }

    let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(SETTINGS_FILENAME);
    let tmp_path = path.with_file_name(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));

    fs::write(&tmp_path, payload)
        .map_err(|e| format!("failed to write temp settings {}: {e}", tmp_path.display()))?;
    if let Err(err) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "failed to replace settings {}: {err}",
            path.display()
        ));
    }
    Ok(())
}

fn config_version(map: &Map<String, Value>) -> Option<u64> {
    map.get("config_version").and_then(|v| match v {
        Value::Number(n) => n.as_u64(),
        Value::String(s) => s.trim().parse::<u64>().ok(),
        _ => None,
    })
}

fn plugin_legacy_dir(plugin_dir: &Path) -> Option<PathBuf> {
    plugin_dir
        .parent()
        .map(|parent| parent.join("decky-syncthing"))
}

fn legacy_settings_to_import<'a>(
    our_path: &Path,
    legacy_path: &Path,
    our_raw: Option<&str>,
    legacy_raw: Option<&'a str>,
) -> Option<&'a str> {
    if our_path.parent() == legacy_path.parent()
        || our_raw.is_some_and(|raw| {
            serde_json::from_str::<Value>(raw)
                .ok()
                .and_then(|value| value.get("is_setup").and_then(Value::as_bool))
                == Some(true)
        })
    {
        return None;
    }

    let legacy_raw = legacy_raw?;
    let Value::Object(legacy_map) = serde_json::from_str(legacy_raw).ok()? else {
        return None;
    };
    match config_version(&legacy_map) {
        // V1 migration always replaces this field with "migratingV2".
        Some(1)
            if migrate_v1_map(&legacy_map)
                .get("is_setup")
                .is_some_and(|value| value.as_str() == Some("migratingV2")) =>
        {
            Some(legacy_raw)
        }
        Some(2) if legacy_map.get("is_setup").and_then(Value::as_bool) == Some(true) => {
            Some(legacy_raw)
        }
        _ => None,
    }
}

fn try_import_legacy_settings(our_path: &Path, legacy_path: &Path) {
    if our_path.parent() == legacy_path.parent() {
        return;
    }
    let Some(settings_dir) = our_path.parent() else {
        return;
    };
    let marker_path = settings_dir.join(LEGACY_SETTINGS_IMPORTED_FILENAME);
    match fs::symlink_metadata(&marker_path) {
        Ok(_) => return,
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => {
            log::error!(
                "Failed checking legacy settings import marker {}: {err}",
                marker_path.display()
            );
            return;
        }
    }

    let our_raw = match fs::read_to_string(our_path) {
        Ok(raw) => Some(raw),
        Err(err) if err.kind() == io::ErrorKind::NotFound => None,
        Err(err) => {
            log::warn!(
                "Failed reading current settings {}: {err}",
                our_path.display()
            );
            None
        }
    };
    let legacy_raw = match fs::read_to_string(legacy_path) {
        Ok(raw) => raw,
        Err(err) if err.kind() == io::ErrorKind::NotFound => return,
        Err(err) => {
            log::error!(
                "Failed reading legacy settings {}: {err}",
                legacy_path.display()
            );
            return;
        }
    };

    if let Some(raw) =
        legacy_settings_to_import(our_path, legacy_path, our_raw.as_deref(), Some(&legacy_raw))
    {
        match atomic_write(our_path, raw.as_bytes()) {
            Ok(()) => {
                log::info!("Imported settings from {}", legacy_path.display());
                if let Err(err) = fs::write(&marker_path, b"") {
                    log::error!(
                        "Failed creating legacy settings import marker {}: {err}",
                        marker_path.display()
                    );
                }
            }
            Err(err) => log::error!(
                "Failed importing legacy settings from {}: {err}",
                legacy_path.display()
            ),
        }
    }
}

async fn load_settings<F, Fut>(settings_dir: &Path, on_migrate: F) -> Result<SettingsStore, String>
where
    F: FnOnce() -> Fut,
    Fut: Future<Output = ()>,
{
    let settings_path = settings_dir.join(SETTINGS_FILENAME);
    if let Some(legacy_dir) = plugin_legacy_dir(settings_dir)
        && legacy_dir.as_path() != settings_dir
    {
        try_import_legacy_settings(&settings_path, &legacy_dir.join(SETTINGS_FILENAME));
    }
    SettingsStore::load_or_init(settings_path, on_migrate).await
}

fn migrate_v1_map(old: &Map<String, Value>) -> Map<String, Value> {
    let mut settings = SettingsStore::default_map();
    settings.insert("config_version".to_owned(), json!(2));
    settings.insert("mode".to_owned(), json!("flatpak"));
    settings.insert("service_name".to_owned(), json!(""));
    settings.insert("flatpak_binary".to_owned(), json!("syncthing"));
    settings.insert("is_setup".to_owned(), json!("migratingV2"));

    let autostart_v1 = old
        .get("autostart")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    settings.insert(
        "autostart".to_owned(),
        json!(if autostart_v1 { "gamescope" } else { "no" }),
    );

    for key in [
        "flatpak_name",
        "keep_running_on_desktop",
        "port",
        "api_key",
        "basic_auth_user",
        "basic_auth_pass",
    ] {
        if let Some(val) = old.get(key) {
            settings.insert(key.to_owned(), val.clone());
        }
    }

    settings
}

fn coerce_setting_value(key: &str, value: Value) -> Result<Value, String> {
    if key == "port" {
        let port = match &value {
            Value::Number(n) => n
                .as_u64()
                .and_then(|v| u32::try_from(v).ok())
                .ok_or_else(|| format!("Invalid port value: {value}"))?,
            Value::String(s) => s
                .trim()
                .parse::<u32>()
                .map_err(|_| format!("Invalid port value: {s}"))?,
            _ => return Err(format!("Invalid port value: {value}")),
        };
        return Ok(Value::Number(port.into()));
    }

    if matches!(key, "keep_running_on_desktop" | "is_setup")
        && let Value::String(ref s) = value
    {
        if s == "true" {
            return Ok(Value::Bool(true));
        }
        if s == "false" {
            return Ok(Value::Bool(false));
        }
    }

    Ok(value)
}

pub fn build_watchdog_env(
    base: impl IntoIterator<Item = (String, String)>,
    uid: u32,
) -> HashMap<String, String> {
    let mut env_map: HashMap<String, String> = base.into_iter().collect();
    // Empty LD_LIBRARY_PATH mandatory for compatibility reasons with Steam runtime.
    env_map.insert("LD_LIBRARY_PATH".to_owned(), String::new());
    let needs_dbus = env_map
        .get("DBUS_SESSION_BUS_ADDRESS")
        .is_none_or(|v| v.is_empty());
    if needs_dbus {
        env_map.insert(
            "DBUS_SESSION_BUS_ADDRESS".to_owned(),
            format!("unix:path=/run/user/{uid}/bus"),
        );
    }
    env_map
}

fn current_uid() -> u32 {
    // SAFETY: getuid is always safe to call and cannot fail.
    unsafe { libc::getuid() }
}

fn find_in_path(executable: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    for dir in env::split_paths(&path_var) {
        let candidate = dir.join(executable);
        let Ok(meta) = fs::metadata(&candidate) else {
            continue;
        };
        if !meta.is_file() {
            continue;
        }
        let Ok(c_path) = CString::new(candidate.as_os_str().as_bytes()) else {
            continue;
        };
        // SAFETY: `c_path` is a valid NUL-terminated path string.
        if unsafe { libc::access(c_path.as_ptr(), libc::X_OK) } != 0 {
            continue;
        }
        if let Ok(canonical) = fs::canonicalize(&candidate) {
            return Some(canonical);
        }
        if candidate.is_absolute() {
            return Some(candidate);
        }
    }
    None
}

fn spawn_detached(
    program: &Path,
    args: &[&std::ffi::OsStr],
    env_map: &HashMap<String, String>,
) -> io::Result<()> {
    let mut cmd = Command::new(program);
    cmd.args(args)
        .env_clear()
        .envs(env_map)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());

    // Start in a new session so Decky's process-group SIGTERM/SIGKILL does not stop the watchdog.
    // SAFETY: setsid is async-signal-safe and called in the child before exec.
    unsafe {
        cmd.pre_exec(|| {
            if libc::setsid() == -1 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }

    let mut child = cmd.spawn()?;
    // Reap asynchronously if the child exits (e.g. watchdog self-exits when already running)
    // without killing it on drop.
    tokio::spawn(async move {
        let _ = child.wait().await;
    });
    Ok(())
}

pub fn start_watchdog(plugin_env: &Env) -> Result<(), String> {
    log::info!("Watchdog starting...");
    let watchdog_bin = plugin_env.plugin_dir.join(WATCHDOG_BIN_REL);
    let settings_path = plugin_env.plugin_settings_dir.join(SETTINGS_FILENAME);
    let pid_path = plugin_env.plugin_runtime_dir.join(WATCHDOG_PID_FILENAME);
    let log_dir = &plugin_env.plugin_log_dir;

    let env_map = build_watchdog_env(env::vars(), current_uid());
    let args = [
        settings_path.as_os_str(),
        pid_path.as_os_str(),
        log_dir.as_os_str(),
    ];

    spawn_detached(&watchdog_bin, &args, &env_map).map_err(|err| {
        log::error!("Failed to start watchdog {}: {err}", watchdog_bin.display());
        format!("Failed to start watchdog: {err}")
    })
}

fn watchdog_cmdline_matches(cmdline: &[u8], settings_path: &Path) -> bool {
    if !cmdline.ends_with(&[0]) {
        return false;
    }
    let mut argv = cmdline.split(|byte| *byte == 0);
    let Some(argv0) = argv.next() else {
        return false;
    };
    let Some(argv1) = argv.next() else {
        return false;
    };
    let argv0 = argv0.strip_suffix(b" (deleted)").unwrap_or(argv0);
    argv0.rsplit(|byte| *byte == b'/').next() == Some(b"decky-syncthing-watchdog")
        && argv1 == settings_path.as_os_str().as_bytes()
}

fn watchdog_process_alive(pid: libc::pid_t) -> bool {
    // SAFETY: signal 0 only checks whether this PID exists and is signalable.
    (unsafe { libc::kill(pid, 0) }) == 0
        || io::Error::last_os_error().raw_os_error() == Some(libc::EPERM)
}

fn watchdog_process_matches(pid: libc::pid_t, settings_path: &Path) -> bool {
    watchdog_process_alive(pid)
        && fs::read(format!("/proc/{pid}/cmdline"))
            .is_ok_and(|cmdline| watchdog_cmdline_matches(&cmdline, settings_path))
}

fn send_watchdog_signal(pid: libc::pid_t, signal: libc::c_int) -> io::Result<()> {
    // SAFETY: callers validate the PID and verify its watchdog command line first.
    if unsafe { libc::kill(pid, signal) } == 0 {
        Ok(())
    } else {
        Err(io::Error::last_os_error())
    }
}

/// A missing, empty or invalid PID file means no watchdog is recorded.
fn read_watchdog_pid(pid_path: &Path) -> io::Result<Option<libc::pid_t>> {
    match fs::read_to_string(pid_path) {
        Ok(contents) => Ok(contents
            .trim()
            .parse::<libc::pid_t>()
            .ok()
            .filter(|pid| *pid > 0)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(err),
    }
}

fn watchdog_running(pid_path: &Path, settings_path: &Path) -> io::Result<bool> {
    Ok(
        read_watchdog_pid(pid_path)?
            .is_some_and(|pid| watchdog_process_matches(pid, settings_path)),
    )
}

async fn terminate_watchdog_from_pid_file(pid_path: &Path, settings_path: &Path) -> bool {
    match read_watchdog_pid(pid_path) {
        Ok(Some(pid)) => terminate_watchdog(pid, settings_path).await,
        Ok(None) => false,
        Err(err) => {
            log::warn!(
                "Failed reading watchdog PID file {}: {err}",
                pid_path.display()
            );
            false
        }
    }
}

async fn terminate_watchdog(pid: libc::pid_t, settings_path: &Path) -> bool {
    if !watchdog_process_matches(pid, settings_path) {
        return false;
    }
    if let Err(err) = send_watchdog_signal(pid, libc::SIGTERM) {
        if err.raw_os_error() == Some(libc::ESRCH) {
            return true;
        }
        log::warn!("Failed sending SIGTERM to watchdog process {pid}: {err}");
        return false;
    }

    for _ in 0..30 {
        sleep(Duration::from_millis(100)).await;
        if !watchdog_process_matches(pid, settings_path) {
            return true;
        }
    }

    match send_watchdog_signal(pid, libc::SIGKILL) {
        Ok(()) => true,
        Err(err) if err.raw_os_error() == Some(libc::ESRCH) => true,
        Err(err) => {
            log::warn!("Failed sending SIGKILL to watchdog process {pid}: {err}");
            false
        }
    }
}

pub async fn reset_all_processes() {
    let mut env_map: HashMap<String, String> = env::vars().collect();
    env_map.insert("LD_LIBRARY_PATH".to_owned(), String::new());

    if let Some(pkill) = find_in_path("pkill") {
        log::info!("Killing all syncthing processes with pkill...");
        let args = [std::ffi::OsStr::new("syncthing")];
        if let Err(err) = spawn_detached(&pkill, &args, &env_map) {
            log::warn!("Failed running pkill: {err}");
        }
    } else if let Some(killall) = find_in_path("killall") {
        log::info!("Killing all syncthing processes with killall...");
        let args = [
            std::ffi::OsStr::new("-r"),
            std::ffi::OsStr::new(".*syncthing.*"),
        ];
        if let Err(err) = spawn_detached(&killall, &args, &env_map) {
            log::warn!("Failed running killall: {err}");
        }
    } else {
        log::warn!("Could not kill watchdog, neither killall nor pkill found!");
    }

    sleep(Duration::from_secs(2)).await;
}

pub fn build_plugin() -> Plugin {
    let state: Arc<Mutex<Option<SettingsStore>>> = Arc::new(Mutex::new(None));

    let migration_state = Arc::clone(&state);
    let get_state = Arc::clone(&state);
    let set_state = Arc::clone(&state);

    Plugin::new()
        .on_migration(move |context| async move {
            let settings_dir = context.env().plugin_settings_dir.clone();
            let store = load_settings(&settings_dir, reset_all_processes).await?;
            *migration_state.lock().await = Some(store);
            Ok(())
        })
        .on_main(|context| async move {
            log::info!("Loaded.");
            let plugin_env = context.env();
            if let (Some(legacy_runtime_dir), Some(legacy_settings_dir)) = (
                plugin_legacy_dir(&plugin_env.plugin_runtime_dir),
                plugin_legacy_dir(&plugin_env.plugin_settings_dir),
            ) && legacy_runtime_dir.as_path() != plugin_env.plugin_runtime_dir.as_path()
            {
                let stopped = terminate_watchdog_from_pid_file(
                    &legacy_runtime_dir.join(WATCHDOG_PID_FILENAME),
                    &legacy_settings_dir.join(SETTINGS_FILENAME),
                )
                .await;
                if stopped {
                    log::warn!(
                        "Stopped a leftover legacy Syncthing watchdog; uninstall the old Syncthing plugin to prevent it from returning."
                    );
                }
            }
            if let Err(err) = start_watchdog(plugin_env) {
                log::error!("{err}");
            }
            Ok(())
        })
        .on_uninstall(|context| async move {
            let plugin_env = context.env();
            let pid_path = plugin_env
                .plugin_runtime_dir
                .join(WATCHDOG_PID_FILENAME);
            let settings_path = plugin_env
                .plugin_settings_dir
                .join(SETTINGS_FILENAME);
            if terminate_watchdog_from_pid_file(&pid_path, &settings_path).await {
                log::info!("Stopped the Syncthing watchdog during plugin uninstall.");
            }
            Ok(())
        })
        .method("get_settings_json", move |_context, _args| {
            let state = Arc::clone(&get_state);
            async move {
                let guard = state.lock().await;
                let store = guard
                    .as_ref()
                    .ok_or_else(|| "Settings not initialized".to_owned())?;
                Ok(Value::String(store.to_json_string()?))
            }
        })
        .method("set_setting", move |_context, args| {
            let state = Arc::clone(&set_state);
            async move {
                let key = args
                    .first()
                    .and_then(Value::as_str)
                    .ok_or_else(|| "setting name must be a string".to_owned())?;
                let value = args.get(1).cloned().unwrap_or(Value::Null);
                let mut guard = state.lock().await;
                let store = guard
                    .as_mut()
                    .ok_or_else(|| "Settings not initialized".to_owned())?;
                store.set_setting(key, value)?;
                Ok(Value::Null)
            }
        })
        .method("restart_watchdog", |context, _args| async move {
            reset_all_processes().await;
            start_watchdog(context.env())?;
            Ok(Value::Null)
        })
        .method("watchdog_running", |context, _args| async move {
            let plugin_env = context.env();
            let pid_path = plugin_env
                .plugin_runtime_dir
                .join(WATCHDOG_PID_FILENAME);
            let settings_path = plugin_env
                .plugin_settings_dir
                .join(SETTINGS_FILENAME);
            watchdog_running(&pid_path, &settings_path)
                .map(Value::Bool)
                .map_err(|err| {
                    format!(
                        "Failed reading watchdog PID file {}: {err}",
                        pid_path.display()
                    )
                })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    struct TempDir(PathBuf);

    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!(
                "decky-syncthing-unit-{}-{name}-{}",
                std::process::id(),
                std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }
    }

    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn import_paths(name: &str) -> (TempDir, PathBuf, PathBuf) {
        let temp = TempDir::new(name);
        let our_dir = temp.0.join("decky-syncthing-rust");
        let legacy_dir = temp.0.join("decky-syncthing");
        fs::create_dir_all(&our_dir).unwrap();
        fs::create_dir_all(&legacy_dir).unwrap();
        (
            temp,
            our_dir.join(SETTINGS_FILENAME),
            legacy_dir.join(SETTINGS_FILENAME),
        )
    }

    fn setup_v2(is_setup: bool) -> String {
        json!({"config_version": 2, "is_setup": is_setup}).to_string()
    }

    #[test]
    fn imports_legacy_settings_when_own_file_is_missing() {
        let (_temp, our_path, legacy_path) = import_paths("missing-own");
        let raw = setup_v2(true);
        fs::write(&legacy_path, &raw).unwrap();

        try_import_legacy_settings(&our_path, &legacy_path);

        assert_eq!(fs::read_to_string(&our_path).unwrap(), raw);
        assert_eq!(fs::read_to_string(&legacy_path).unwrap(), raw);
    }

    #[test]
    fn imports_legacy_settings_when_own_file_is_not_set_up() {
        let (_temp, our_path, legacy_path) = import_paths("own-not-setup");
        fs::write(&our_path, setup_v2(false)).unwrap();
        let raw = setup_v2(true);
        fs::write(&legacy_path, &raw).unwrap();

        try_import_legacy_settings(&our_path, &legacy_path);

        assert_eq!(fs::read_to_string(&our_path).unwrap(), raw);
    }

    #[test]
    fn does_not_import_when_own_file_is_set_up() {
        let (_temp, our_path, legacy_path) = import_paths("own-setup");
        let own_raw = setup_v2(true);
        let legacy_raw = setup_v2(true);
        fs::write(&our_path, &own_raw).unwrap();
        fs::write(&legacy_path, &legacy_raw).unwrap();

        try_import_legacy_settings(&our_path, &legacy_path);

        assert_eq!(fs::read_to_string(&our_path).unwrap(), own_raw);
    }

    #[test]
    fn does_not_import_missing_malformed_or_unset_up_legacy_settings() {
        for (name, legacy_raw) in [
            ("legacy-missing", None),
            ("legacy-malformed", Some("{ invalid json")),
            (
                "legacy-not-setup",
                Some(r#"{"config_version":2,"is_setup":false}"#),
            ),
        ] {
            let (_temp, our_path, legacy_path) = import_paths(name);
            if let Some(raw) = legacy_raw {
                fs::write(&legacy_path, raw).unwrap();
            }

            try_import_legacy_settings(&our_path, &legacy_path);

            assert!(!our_path.exists(), "{name}");
        }
    }

    #[test]
    fn does_not_import_when_legacy_directory_is_our_directory() {
        let temp = TempDir::new("same-directory");
        let our_path = temp.0.join(SETTINGS_FILENAME);
        let raw = setup_v2(false);
        fs::write(&our_path, &raw).unwrap();

        try_import_legacy_settings(&our_path, &our_path);

        assert_eq!(fs::read_to_string(&our_path).unwrap(), raw);
    }

    #[tokio::test]
    async fn legacy_v1_import_is_not_repeated_after_restart() {
        let (_temp, our_path, legacy_path) = import_paths("legacy-v1-restart");
        let settings_dir = our_path.parent().unwrap();
        let legacy_raw = json!({
            "config_version": 1,
            "autostart": true,
            "flatpak_name": "me.kozec.syncthingtk",
            "port": 8385
        })
        .to_string();
        fs::write(&legacy_path, &legacy_raw).unwrap();
        let migrations = Arc::new(AtomicUsize::new(0));

        let first_migration = Arc::clone(&migrations);
        let mut store = load_settings(settings_dir, move || async move {
            first_migration.fetch_add(1, Ordering::SeqCst);
        })
        .await
        .unwrap();
        let first_settings: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
        assert_eq!(first_settings["config_version"], json!(2));
        assert_eq!(first_settings["is_setup"], json!("migratingV2"));
        assert_eq!(
            first_settings["flatpak_name"],
            json!("me.kozec.syncthingtk")
        );
        assert_eq!(first_settings["autostart"], json!("gamescope"));
        assert_eq!(migrations.load(Ordering::SeqCst), 1);

        store.set_setting("port", json!(9999)).unwrap();
        let second_migration = Arc::clone(&migrations);
        let store = load_settings(settings_dir, move || async move {
            second_migration.fetch_add(1, Ordering::SeqCst);
        })
        .await
        .unwrap();
        let second_settings: Value =
            serde_json::from_str(&store.to_json_string().unwrap()).unwrap();

        assert_eq!(second_settings["port"], json!(9999));
        assert_eq!(second_settings["is_setup"], json!("migratingV2"));
        assert_eq!(migrations.load(Ordering::SeqCst), 1);
        assert_eq!(fs::read_to_string(legacy_path).unwrap(), legacy_raw);
    }

    #[tokio::test]
    async fn legacy_v2_import_is_not_repeated_when_setup_is_false() {
        let (_temp, our_path, legacy_path) = import_paths("legacy-v2-restart");
        let settings_dir = our_path.parent().unwrap();
        let legacy_raw = json!({
            "config_version": 2,
            "is_setup": true,
            "port": 8385
        })
        .to_string();
        fs::write(&legacy_path, &legacy_raw).unwrap();

        let mut store = load_settings(settings_dir, || async {}).await.unwrap();
        store.set_setting("port", json!(9999)).unwrap();
        store.set_setting("is_setup", json!(false)).unwrap();
        let store = load_settings(settings_dir, || async {}).await.unwrap();
        let settings: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();

        assert_eq!(settings["port"], json!(9999));
        assert_eq!(settings["is_setup"], json!(false));
        assert_eq!(fs::read_to_string(legacy_path).unwrap(), legacy_raw);
    }

    #[test]
    fn watchdog_cmdline_matches_expected_binary_and_settings_path() {
        let settings_path = Path::new("/home/deck/settings/decky-syncthing.json");
        let cmdline = format!(
            "/plugins/decky-syncthing/bin/decky-syncthing-watchdog (deleted)\0{}\0pid\0logs\0",
            settings_path.display()
        );

        assert!(watchdog_cmdline_matches(cmdline.as_bytes(), settings_path));
    }

    #[test]
    fn watchdog_cmdline_rejects_wrong_settings_path() {
        let cmdline = b"/plugins/decky-syncthing-watchdog\0/other/settings.json\0\0";

        assert!(!watchdog_cmdline_matches(
            cmdline,
            Path::new("/home/deck/settings/decky-syncthing.json")
        ));
    }

    #[test]
    fn watchdog_cmdline_rejects_wrong_binary() {
        let cmdline = b"/plugins/other-helper\0/home/deck/settings/decky-syncthing.json\0\0";

        assert!(!watchdog_cmdline_matches(
            cmdline,
            Path::new("/home/deck/settings/decky-syncthing.json")
        ));
    }

    #[test]
    fn watchdog_running_needs_a_live_watchdog_from_the_pid_file() {
        let temp = TempDir::new("watchdog-running");
        let pid_path = temp.0.join(WATCHDOG_PID_FILENAME);
        let settings_path = temp.0.join(SETTINGS_FILENAME);

        assert!(!watchdog_running(&pid_path, &settings_path).unwrap());
        fs::write(&pid_path, "not a pid").unwrap();
        assert!(!watchdog_running(&pid_path, &settings_path).unwrap());
        // A live process that is not this plugin's watchdog (the test runner itself).
        fs::write(&pid_path, std::process::id().to_string()).unwrap();
        assert!(!watchdog_running(&pid_path, &settings_path).unwrap());
        // An unreadable PID file is an error, not "not running".
        assert!(watchdog_running(&temp.0, &settings_path).is_err());
    }

    #[test]
    fn watchdog_cmdline_rejects_empty_or_malformed_cmdline() {
        let settings_path = Path::new("/home/deck/settings/decky-syncthing.json");

        assert!(!watchdog_cmdline_matches(&[], settings_path));
        assert!(!watchdog_cmdline_matches(
            b"/plugins/decky-syncthing-watchdog",
            settings_path
        ));
        assert!(!watchdog_cmdline_matches(
            b"/plugins/decky-syncthing-watchdog\0",
            settings_path
        ));
    }
}
