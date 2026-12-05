use std::fs;
use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread;

use decky_syncthing_watchdog::checks::{extract_gui_config, probe_syncthing_port};
use decky_syncthing_watchdog::logging::RollingFileWriter;
use decky_syncthing_watchdog::pid_lock::PidLock;
use decky_syncthing_watchdog::service::systemctl::{is_missing_unit_error, is_transport_error};
use decky_syncthing_watchdog::util::{find_in_path_in, home_dir_from_passwd};
use decky_syncthing_watchdog::watch_gamescope::{
    GamescopeAction, GamescopeState, cmdline_is_gamescope,
};

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!(
            "watchdog-test-{}-{name}-{}",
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
        let _ = fs::set_permissions(&self.0, fs::Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn pid_lock_prevents_duplicate_and_writes_pid() {
    let dir = TempDir::new("pid-lock");
    let pid_file = dir.path().join("watchdog.pid");

    let lock = PidLock::acquire(&pid_file)
        .unwrap()
        .expect("first acquire should succeed");
    assert_eq!(
        fs::read_to_string(&pid_file).unwrap().trim(),
        std::process::id().to_string()
    );

    assert!(PidLock::acquire(&pid_file).unwrap().is_none());

    drop(lock);
    assert!(PidLock::acquire(&pid_file).unwrap().is_some());
}

#[test]
fn pid_lock_defers_to_live_legacy_watchdog_without_overwriting_pid() {
    let dir = TempDir::new("pid-lock-legacy");
    let pid_file = dir.path().join("watchdog.pid");
    fs::write(&pid_file, "424242").unwrap();

    // Simulate a live legacy watchdog holding no flock
    let res = PidLock::acquire_with_legacy_check(&pid_file, |pid| pid == 424242).unwrap();
    assert!(res.is_none());
    // Must not overwrite the legacy watchdog's PID file
    assert_eq!(fs::read_to_string(&pid_file).unwrap().trim(), "424242");

    // Once the legacy watchdog is gone, acquire succeeds and updates PID file
    let lock = PidLock::acquire_with_legacy_check(&pid_file, |_| false)
        .unwrap()
        .expect("should acquire when legacy PID is stale");
    assert_eq!(
        fs::read_to_string(&pid_file).unwrap().trim(),
        std::process::id().to_string()
    );
    drop(lock);
}

#[test]
fn cmdline_is_gamescope_matches_nul_separated_args() {
    assert!(cmdline_is_gamescope(
        b"/bin/bash\0/usr/bin/gamescope-session\0--arg\0"
    ));
    assert!(cmdline_is_gamescope(b"/usr/bin/gamescope-session\0"));
    assert!(!cmdline_is_gamescope(b"/usr/bin/gamescope\0-W\x001280\0"));
    assert!(!cmdline_is_gamescope(b"/usr/bin/gamescope-session-extra\0"));
    assert!(!cmdline_is_gamescope(b""));
}

#[test]
fn rolling_file_writer_rotates_within_window() {
    let dir = TempDir::new("rolling-log");
    let mut writer = RollingFileWriter::new(dir.path(), "watchdog.log", "watchdog", 64, 3).unwrap();

    for i in 0..10 {
        writer
            .write_line(&format!(
                "log entry number {i:02} padding-padding-padding\n"
            ))
            .unwrap();
    }

    assert!(dir.path().join("watchdog.log").exists());
    assert!(dir.path().join("watchdog.0.log").exists());
    assert!(dir.path().join("watchdog.1.log").exists());
    assert!(dir.path().join("watchdog.2.log").exists());
    assert!(!dir.path().join("watchdog.3.log").exists());
}

#[test]
fn rolling_file_writer_preserves_active_log_when_rotation_fails() {
    let dir = TempDir::new("rolling-log-ro-dir");
    let mut writer = RollingFileWriter::new(dir.path(), "watchdog.log", "watchdog", 32, 3).unwrap();
    let initial = "important-entry-0123456789\n";
    writer.write_line(initial).unwrap();

    // Make directory read-only so rename fails while active file stays writable
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
    let result = writer.write_line("second-entry-triggers-rotate\n");
    fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();

    assert!(
        result.is_err(),
        "rotation failure should return an error instead of silently succeeding"
    );
    let contents = fs::read_to_string(dir.path().join("watchdog.log")).unwrap();
    assert!(
        contents.contains(initial),
        "active log must not be truncated when archive rename fails; got: {contents:?}"
    );
}

#[test]
fn extract_gui_config_handles_entities_comments_and_malformed_xml() {
    // Numeric refs (Go's encoding/xml emits &#39; and &#34;), comments, and CDATA
    let xml = r#"
<configuration version="37">
    <!-- <gui enabled="true"><address>127.0.0.1:9999</address><user>commented</user><apikey>bad</apikey></gui> -->
    <device id="ABC-123" name="Deck">
        <address>dynamic</address>
    </device>
    <gui enabled="true" tls="true" debugging="false">
        <address>127.0.0.1:8384</address>
        <apikey>key-123&amp;456</apikey>
        <user>deck&#39;admin&#34;&#x21;</user>
        <password>$2a$10$hash</password>
    </gui>
</configuration>
"#;
    let gui = extract_gui_config(xml).expect("valid XML should parse");
    assert_eq!(gui.port, Some(8384));
    assert_eq!(gui.api_key.as_deref(), Some("key-123&456"));
    assert_eq!(gui.user.as_deref(), Some("deck'admin\"!"));

    // IPv6 address & whitespace-only user
    let xml_v6 = r#"
<configuration>
    <gui enabled="true">
        <address>[::1]:8484</address>
        <apikey>abc</apikey>
        <user>   </user>
    </gui>
</configuration>
"#;
    let gui_v6 = extract_gui_config(xml_v6).expect("valid IPv6 XML should parse");
    assert_eq!(gui_v6.port, Some(8484));
    assert_eq!(gui_v6.api_key.as_deref(), Some("abc"));
    assert_eq!(gui_v6.user, None);

    // Malformed / empty XML must return None so fallback paths are still tried
    assert!(extract_gui_config("").is_none());
    assert!(extract_gui_config("<configuration><gui><address>broken").is_none());
    assert!(
        extract_gui_config("<other><gui><address>127.0.0.1:8384</address></gui></other>").is_none()
    );
}

#[test]
fn dbus_error_classification_separates_transport_from_missing_unit() {
    let io_err = zbus::Error::InputOutput(Arc::new(io::Error::new(
        io::ErrorKind::BrokenPipe,
        "dbus disconnected",
    )));
    assert!(is_transport_error(&io_err));
    assert!(!is_missing_unit_error(&io_err));

    let fdo_invalid = zbus::Error::FDO(Box::new(zbus::fdo::Error::InvalidArgs(
        "Unit name .service is neither a valid invocation ID nor unit name.".to_owned(),
    )));
    assert!(!is_transport_error(&fdo_invalid));
    assert!(is_missing_unit_error(&fdo_invalid));

    let fdo_disconnected = zbus::Error::FDO(Box::new(zbus::fdo::Error::Disconnected(
        "connection closed".to_owned(),
    )));
    assert!(is_transport_error(&fdo_disconnected));
    assert!(!is_missing_unit_error(&fdo_disconnected));
}

#[test]
fn find_in_path_checks_effective_execute_permission_and_returns_absolute_path() {
    let dir = TempDir::new("find-in-path");
    let first = dir.path().join("first");
    let second = dir.path().join("second");
    fs::create_dir_all(&first).unwrap();
    fs::create_dir_all(&second).unwrap();

    // Owner has rw- (no owner x), only others have x -> NOT executable by owner!
    let bad = first.join("fake-flatpak");
    fs::write(&bad, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&bad, fs::Permissions::from_mode(0o601)).unwrap();

    let good = second.join("fake-flatpak");
    fs::write(&good, "#!/bin/sh\n").unwrap();
    fs::set_permissions(&good, fs::Permissions::from_mode(0o755)).unwrap();

    let path_env = std::env::join_paths([&first, &second]).unwrap();
    let found = find_in_path_in("fake-flatpak", &path_env).expect("should find second binary");
    assert_eq!(found, fs::canonicalize(&good).unwrap());
    assert!(found.is_absolute());
}

#[test]
fn home_dir_from_passwd_is_thread_safe() {
    let handles: Vec<_> = (0..8)
        .map(|_| thread::spawn(home_dir_from_passwd))
        .collect();
    let results: Vec<_> = handles.into_iter().map(|h| h.join().unwrap()).collect();
    assert!(results.iter().all(Option::is_some));
    assert!(results.windows(2).all(|w| w[0] == w[1]));
}

#[test]
fn gamescope_state_machine_retries_failed_actions_and_handles_live_autostart_toggle() {
    let mut state = GamescopeState::new();

    // 1. Gamescope running at startup with autostart=Gamescope -> Start
    assert_eq!(
        state.next_action(true, true, false),
        Some(GamescopeAction::Start)
    );
    // Start fails -> do NOT call mark_started -> retries on next tick!
    assert_eq!(
        state.next_action(true, true, false),
        Some(GamescopeAction::Start)
    );
    // Start succeeds -> no repeated start while still in same session
    state.mark_started();
    assert_eq!(state.next_action(true, true, false), None);

    // 2. Gamescope exits with keep_running_on_desktop=false -> Stop
    assert_eq!(
        state.next_action(false, true, false),
        Some(GamescopeAction::Stop)
    );
    // Stop fails -> retries on next tick!
    assert_eq!(
        state.next_action(false, true, false),
        Some(GamescopeAction::Stop)
    );
    // Stop succeeds -> idle
    state.mark_stopped();
    assert_eq!(state.next_action(false, true, false), None);

    // 3. Gamescope starts while autostart=false -> no start
    assert_eq!(state.next_action(true, false, false), None);
    // User enables autostart=Gamescope live during same session -> Start!
    assert_eq!(
        state.next_action(true, true, false),
        Some(GamescopeAction::Start)
    );
    state.mark_started();
    assert_eq!(state.next_action(true, true, false), None);

    // 4. Gamescope exits with keep_running_on_desktop=true -> no Stop
    assert_eq!(state.next_action(false, true, true), None);
}

async fn spawn_mock_http_server<F>(handler: F) -> (u32, tokio::task::JoinHandle<()>)
where
    F: Fn(hyper::Request<hyper::Body>) -> hyper::Response<hyper::Body> + Send + Sync + 'static,
{
    let handler = Arc::new(handler);
    let make_svc = hyper::service::make_service_fn(move |_| {
        let handler = Arc::clone(&handler);
        async move {
            Ok::<_, std::convert::Infallible>(hyper::service::service_fn(move |req| {
                let handler = Arc::clone(&handler);
                async move { Ok::<_, std::convert::Infallible>(handler(req)) }
            }))
        }
    });
    let server =
        hyper::Server::bind(&std::net::SocketAddr::from(([127, 0, 0, 1], 0))).serve(make_svc);
    let port = u32::from(server.local_addr().port());
    let handle = tokio::spawn(async move {
        let _ = server.await;
    });
    (port, handle)
}

#[tokio::test]
async fn probe_syncthing_port_detects_non_default_port_and_basic_auth_and_rejects_other_servers() {
    // 1. Standard Syncthing web UI on an arbitrary non-8384 port
    let (st_port, st_handle) = spawn_mock_http_server(|_req| {
        hyper::Response::builder()
            .status(hyper::StatusCode::OK)
            .body(hyper::Body::from(
                r#"<html><script src="syncthing/app.js"></script></html>"#,
            ))
            .unwrap()
    })
    .await;
    assert_eq!(probe_syncthing_port(st_port).await.unwrap(), st_port);
    st_handle.abort();

    // 2. Syncthing with Basic Auth enabled (GET / -> 401, GET /rest/noauth/health -> 200 OK)
    let (auth_port, auth_handle) = spawn_mock_http_server(|req| {
        if req.uri().path() == "/rest/noauth/health" {
            hyper::Response::builder()
                .status(hyper::StatusCode::OK)
                .header("X-Syncthing-Version", "v2.1.7")
                .body(hyper::Body::from(r#"{"status":"OK"}"#))
                .unwrap()
        } else {
            hyper::Response::builder()
                .status(hyper::StatusCode::UNAUTHORIZED)
                .header(
                    "WWW-Authenticate",
                    r#"Basic realm="Authorization Required""#,
                )
                .body(hyper::Body::empty())
                .unwrap()
        }
    })
    .await;
    assert_eq!(probe_syncthing_port(auth_port).await.unwrap(), auth_port);
    auth_handle.abort();

    // 3. Unrelated HTTP server returning 200 OK -> rejected
    let (other_port, other_handle) = spawn_mock_http_server(|_req| {
        hyper::Response::builder()
            .status(hyper::StatusCode::OK)
            .body(hyper::Body::from("<html><body>Not Syncthing</body></html>"))
            .unwrap()
    })
    .await;
    assert!(probe_syncthing_port(other_port).await.is_err());
    other_handle.abort();

    // 4. Unrelated server returning 401 on everything -> rejected
    let (other_auth_port, other_auth_handle) = spawn_mock_http_server(|_req| {
        hyper::Response::builder()
            .status(hyper::StatusCode::UNAUTHORIZED)
            .body(hyper::Body::empty())
            .unwrap()
    })
    .await;
    assert!(probe_syncthing_port(other_auth_port).await.is_err());
    other_auth_handle.abort();
}
