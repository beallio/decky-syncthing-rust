use std::collections::HashMap;
use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::time::Duration;

use decky_syncthing_backend::{
    SETTINGS_FILENAME, SettingsStore, WATCHDOG_PID_FILENAME, build_watchdog_env,
};
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::UnixStream;
use tokio::process::Command;
use tokio::time::{Instant, sleep};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "decky-syncthing-test-{}-{name}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[tokio::test]
async fn load_or_init_creates_default_v2_settings_when_missing() {
    let dir = TempDir::new("defaults");
    let path = dir.path().join(SETTINGS_FILENAME);
    let migrated = Arc::new(AtomicBool::new(false));
    let migrated_clone = Arc::clone(&migrated);

    let store = SettingsStore::load_or_init(path.clone(), move || async move {
        migrated_clone.store(true, Ordering::SeqCst);
    })
    .await
    .unwrap();

    assert!(!migrated.load(Ordering::SeqCst));
    assert!(path.exists());

    let parsed: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
    assert_eq!(parsed["config_version"], json!(2));
    assert_eq!(parsed["mode"], json!("systemd"));
    assert_eq!(parsed["service_name"], json!(""));
    assert_eq!(parsed["flatpak_name"], json!(""));
    assert_eq!(parsed["flatpak_binary"], json!("syncthing"));
    assert_eq!(parsed["autostart"], json!("no"));
    assert_eq!(parsed["keep_running_on_desktop"], json!(false));
    assert_eq!(parsed["port"], json!(8384));
    assert_eq!(parsed["api_key"], json!(""));
    assert_eq!(parsed["basic_auth_user"], json!(""));
    assert_eq!(parsed["basic_auth_pass"], json!(""));
    assert_eq!(parsed["is_setup"], json!(false));

    let on_disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(on_disk, parsed);
}

#[tokio::test]
async fn load_or_init_falls_back_to_defaults_on_corrupt_or_unversioned_json() {
    for (label, content) in [
        ("corrupt", "{ not json"),
        ("missing-version", r#"{"mode":"flatpak"}"#),
        ("unsupported-version", r#"{"config_version":99}"#),
    ] {
        let dir = TempDir::new(label);
        let path = dir.path().join(SETTINGS_FILENAME);
        fs::write(&path, content).unwrap();

        let store = SettingsStore::load_or_init(path.clone(), || async {})
            .await
            .unwrap();
        let parsed: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
        assert_eq!(parsed["config_version"], json!(2), "{label}");
        assert_eq!(parsed["port"], json!(8384), "{label}");
        assert_eq!(parsed["is_setup"], json!(false), "{label}");
    }
}

#[tokio::test]
async fn load_or_init_migrates_v1_to_v2_and_calls_reset_hook() {
    for (autostart_v1, expected_autostart) in [(true, "gamescope"), (false, "no")] {
        let dir = TempDir::new(&format!("v1-{expected_autostart}"));
        let path = dir.path().join(SETTINGS_FILENAME);
        let v1 = json!({
            "config_version": 1,
            "autostart": autostart_v1,
            "flatpak_name": "me.kozec.syncthingtk",
            "port": 8385,
            "api_key": "secret-key",
            "basic_auth_user": "deck",
            "basic_auth_pass": "pw",
            "keep_running_on_desktop": true
        });
        fs::write(&path, serde_json::to_string(&v1).unwrap()).unwrap();

        let reset_called = Arc::new(AtomicBool::new(false));
        let reset_clone = Arc::clone(&reset_called);
        let store = SettingsStore::load_or_init(path.clone(), move || async move {
            reset_clone.store(true, Ordering::SeqCst);
        })
        .await
        .unwrap();

        assert!(reset_called.load(Ordering::SeqCst));
        let parsed: Value = serde_json::from_str(&store.to_json_string().unwrap()).unwrap();
        assert_eq!(parsed["config_version"], json!(2));
        assert_eq!(parsed["mode"], json!("flatpak"));
        assert_eq!(parsed["service_name"], json!(""));
        assert_eq!(parsed["flatpak_name"], json!("me.kozec.syncthingtk"));
        assert_eq!(parsed["flatpak_binary"], json!("syncthing"));
        assert_eq!(parsed["autostart"], json!(expected_autostart));
        assert_eq!(parsed["keep_running_on_desktop"], json!(true));
        assert_eq!(parsed["port"], json!(8385));
        assert_eq!(parsed["api_key"], json!("secret-key"));
        assert_eq!(parsed["basic_auth_user"], json!("deck"));
        assert_eq!(parsed["basic_auth_pass"], json!("pw"));
        assert_eq!(parsed["is_setup"], json!("migratingV2"));

        let on_disk: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
        assert_eq!(on_disk, parsed);
    }
}

#[tokio::test]
async fn set_setting_validates_coerces_and_persists() {
    let dir = TempDir::new("set-setting");
    let path = dir.path().join(SETTINGS_FILENAME);
    let mut store = SettingsStore::load_or_init(path.clone(), || async {})
        .await
        .unwrap();

    // Reject unknown setting key
    assert!(store.set_setting("unknown_key", json!("x")).is_err());

    // Port coercion from string and number, rejection of non-int
    store.set_setting("port", json!("8484")).unwrap();
    store
        .set_setting("keep_running_on_desktop", json!("true"))
        .unwrap();
    store.set_setting("is_setup", json!("false")).unwrap();
    store
        .set_setting("_wizard_force_flatpak_config_for", json!("com.example.App"))
        .unwrap();
    assert!(store.set_setting("port", json!("not-a-number")).is_err());

    let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed["port"], json!(8484));
    assert_eq!(parsed["keep_running_on_desktop"], json!(true));
    assert_eq!(parsed["is_setup"], json!(false));
    assert_eq!(
        parsed["_wizard_force_flatpak_config_for"],
        json!("com.example.App")
    );

    // Clearing _wizard_force_flatpak_config_for to null works
    store
        .set_setting("_wizard_force_flatpak_config_for", Value::Null)
        .unwrap();
    let parsed: Value = serde_json::from_str(&fs::read_to_string(&path).unwrap()).unwrap();
    assert_eq!(parsed["_wizard_force_flatpak_config_for"], Value::Null);
}

#[test]
fn build_watchdog_env_clears_ld_library_path_and_sets_dbus_fallback() {
    let env = build_watchdog_env(
        HashMap::from([
            ("LD_LIBRARY_PATH".to_owned(), "/some/lib".to_owned()),
            ("HOME".to_owned(), "/home/deck".to_owned()),
        ]),
        1000,
    );
    assert_eq!(env.get("LD_LIBRARY_PATH").map(String::as_str), Some(""));
    assert_eq!(
        env.get("DBUS_SESSION_BUS_ADDRESS").map(String::as_str),
        Some("unix:path=/run/user/1000/bus")
    );

    // Preserves existing DBUS_SESSION_BUS_ADDRESS if already set
    let env_existing = build_watchdog_env(
        HashMap::from([(
            "DBUS_SESSION_BUS_ADDRESS".to_owned(),
            "unix:path=/custom/bus".to_owned(),
        )]),
        1000,
    );
    assert_eq!(
        env_existing
            .get("DBUS_SESSION_BUS_ADDRESS")
            .map(String::as_str),
        Some("unix:path=/custom/bus")
    );
}

#[tokio::test]
async fn backend_binary_serves_native_protocol_and_spawns_watchdog() {
    let dir = TempDir::new("protocol");
    let plugin_dir = dir.path().join("plugin");
    let settings_dir = dir.path().join("settings");
    let runtime_dir = dir.path().join("runtime");
    let log_dir = dir.path().join("logs");
    let socket_path = dir.path().join("plugin.sock");
    let watchdog_record = dir.path().join("watchdog-invocations.log");

    fs::create_dir_all(plugin_dir.join("bin")).unwrap();
    fs::create_dir_all(&settings_dir).unwrap();
    fs::create_dir_all(&runtime_dir).unwrap();
    fs::create_dir_all(&log_dir).unwrap();

    // Fake watchdog script that records its args, LD_LIBRARY_PATH, DBUS_SESSION_BUS_ADDRESS,
    // and whether it started in its own session (sid == pid).
    let fake_watchdog = plugin_dir.join("bin/decky-syncthing-watchdog");
    let script = format!(
        "#!/bin/sh\nprintf '%s|%s|%s|%s|%s\\n' \"$1\" \"$2\" \"$3\" \"$LD_LIBRARY_PATH\" \"$DBUS_SESSION_BUS_ADDRESS\" >> '{}'\n",
        watchdog_record.display()
    );
    fs::write(&fake_watchdog, script).unwrap();
    fs::set_permissions(&fake_watchdog, fs::Permissions::from_mode(0o755)).unwrap();

    let bin = env!("CARGO_BIN_EXE_backend");
    let mut child = Command::new(bin)
        .env("DECKY_PLUGIN_SOCKET", &socket_path)
        .env("DECKY_PLUGIN_DIR", &plugin_dir)
        .env("DECKY_PLUGIN_SETTINGS_DIR", &settings_dir)
        .env("DECKY_PLUGIN_RUNTIME_DIR", &runtime_dir)
        .env("DECKY_PLUGIN_LOG_DIR", &log_dir)
        .env("DECKY_PLUGIN_NAME", "Syncthing")
        .env("LD_LIBRARY_PATH", "/should/be/cleared")
        .env_remove("DBUS_SESSION_BUS_ADDRESS")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();

    // Wait for socket to appear
    let deadline = Instant::now() + Duration::from_secs(5);
    let stream = loop {
        match UnixStream::connect(&socket_path).await {
            Ok(s) => break s,
            Err(_) if Instant::now() < deadline => sleep(Duration::from_millis(25)).await,
            Err(e) => panic!("backend never opened socket: {e}"),
        }
    };

    let (reader, mut writer) = stream.into_split();
    let mut lines = BufReader::new(reader).lines();

    async fn send_rpc(
        writer: &mut tokio::net::unix::OwnedWriteHalf,
        lines: &mut tokio::io::Lines<BufReader<tokio::net::unix::OwnedReadHalf>>,
        req: Value,
    ) -> Value {
        let mut line = serde_json::to_string(&req).unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
        let reply = lines.next_line().await.unwrap().unwrap();
        serde_json::from_str(&reply).unwrap()
    }

    // 1. Legacy calls must be rejected
    let legacy_reply = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "legacy-1",
            "method": "get_settings_json",
            "args": {},
            "legacy": true
        }),
    )
    .await;
    assert_eq!(legacy_reply["success"], json!(false));

    // 2. get_settings_json returns initialized V2 JSON string
    let get_reply = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "get-1",
            "method": "get_settings_json",
            "args": []
        }),
    )
    .await;
    assert_eq!(get_reply["success"], json!(true));
    let settings_json = get_reply["res"].as_str().unwrap();
    let settings: Value = serde_json::from_str(settings_json).unwrap();
    assert_eq!(settings["config_version"], json!(2));
    assert_eq!(settings["port"], json!(8384));

    // 3. set_setting updates and persists
    let set_reply = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "set-1",
            "method": "set_setting",
            "args": ["port", "9090"]
        }),
    )
    .await;
    assert_eq!(set_reply["success"], json!(true));

    let get_reply_2 = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "get-2",
            "method": "get_settings_json",
            "args": []
        }),
    )
    .await;
    let settings2: Value = serde_json::from_str(get_reply_2["res"].as_str().unwrap()).unwrap();
    assert_eq!(settings2["port"], json!(9090));

    // 4. Unknown setting returns error
    let bad_reply = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "set-bad",
            "method": "set_setting",
            "args": ["nope", 123]
        }),
    )
    .await;
    assert_eq!(bad_reply["success"], json!(false));

    // 4b. Concurrent set_setting calls (as SetupPage.tsx does via Promise.all) all persist cleanly
    for (idx, (k, v)) in [
        ("mode", json!("flatpak")),
        ("flatpak_name", json!("me.kozec.syncthingtk")),
        ("flatpak_binary", json!("syncthing")),
        ("_wizard_force_flatpak_config_for", Value::Null),
    ]
    .into_iter()
    .enumerate()
    {
        let mut line = serde_json::to_string(&json!({
            "type": 0,
            "id": format!("batch-{idx}"),
            "method": "set_setting",
            "args": [k, v]
        }))
        .unwrap();
        line.push('\n');
        writer.write_all(line.as_bytes()).await.unwrap();
    }
    for _ in 0..4 {
        let reply: Value =
            serde_json::from_str(&lines.next_line().await.unwrap().unwrap()).unwrap();
        assert_eq!(reply["success"], json!(true), "batch reply failed: {reply}");
    }
    let get_reply_3 = send_rpc(
        &mut writer,
        &mut lines,
        json!({
            "type": 0,
            "id": "get-3",
            "method": "get_settings_json",
            "args": []
        }),
    )
    .await;
    let settings3: Value = serde_json::from_str(get_reply_3["res"].as_str().unwrap()).unwrap();
    assert_eq!(settings3["mode"], json!("flatpak"));
    assert_eq!(settings3["flatpak_name"], json!("me.kozec.syncthingtk"));
    assert_eq!(settings3["flatpak_binary"], json!("syncthing"));
    assert_eq!(settings3["_wizard_force_flatpak_config_for"], Value::Null);

    // 5. Watchdog was spawned on startup with expected args and patched env
    let wait_record = Instant::now() + Duration::from_secs(3);
    while !watchdog_record.exists() && Instant::now() < wait_record {
        sleep(Duration::from_millis(25)).await;
    }
    let record = fs::read_to_string(&watchdog_record).unwrap();
    let expected_settings = settings_dir.join(SETTINGS_FILENAME);
    let expected_pid = runtime_dir.join(WATCHDOG_PID_FILENAME);
    assert!(record.contains(&format!(
        "{}|{}|{}||unix:path=/run/user/",
        expected_settings.display(),
        expected_pid.display(),
        log_dir.display()
    )));

    // Cleanly stop backend via SIGTERM
    unsafe {
        libc::kill(child.id().unwrap() as i32, libc::SIGTERM);
    }
    let status = child.wait().await.unwrap();
    assert!(status.success(), "backend exited with {status:?}");
}
