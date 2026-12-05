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

        let version = map.get("config_version").and_then(|v| match v {
            Value::Number(n) => n.as_u64(),
            Value::String(s) => s.trim().parse::<u64>().ok(),
            _ => None,
        });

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
        if let Some(parent) = self.path.parent()
            && !parent.as_os_str().is_empty()
        {
            fs::create_dir_all(parent)
                .map_err(|e| format!("failed to create settings dir {}: {e}", parent.display()))?;
        }

        let payload = serde_json::to_vec(&self.settings)
            .map_err(|e| format!("failed to serialize settings: {e}"))?;

        let seq = ATOMIC_WRITE_SEQ.fetch_add(1, Ordering::Relaxed);
        let file_name = self
            .path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or(SETTINGS_FILENAME);
        let tmp_path = self
            .path
            .with_file_name(format!(".{file_name}.tmp.{}.{seq}", std::process::id()));

        fs::write(&tmp_path, &payload)
            .map_err(|e| format!("failed to write temp settings {}: {e}", tmp_path.display()))?;
        if let Err(err) = fs::rename(&tmp_path, &self.path) {
            let _ = fs::remove_file(&tmp_path);
            return Err(format!(
                "failed to replace settings {}: {err}",
                self.path.display()
            ));
        }
        Ok(())
    }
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
            let settings_path = context.env().plugin_settings_dir.join(SETTINGS_FILENAME);
            let store = SettingsStore::load_or_init(settings_path, reset_all_processes).await?;
            *migration_state.lock().await = Some(store);
            Ok(())
        })
        .on_main(|context| async move {
            log::info!("Loaded.");
            if let Err(err) = start_watchdog(context.env()) {
                log::error!("{err}");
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
}
