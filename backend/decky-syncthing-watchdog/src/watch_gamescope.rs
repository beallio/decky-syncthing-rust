use std::convert::Infallible;
use std::fs;
use std::sync::Arc;
use std::time::Duration;

use log::{debug, info, warn};
use tokio::time::sleep;

use crate::service::{start_service, stop_service};
use crate::settings::{Autostart, SettingsProvider};

const BACKGROUND_WATCH_INTERVAL_SECS: u64 = 15;
const GAMESCOPE_SESSION_BIN: &[u8] = b"/usr/bin/gamescope-session";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GamescopeAction {
    Start,
    Stop,
}

/// Tracks Gamescope session presence independently of whether start/stop
/// service actions succeeded, so temporary failures retry on the next tick and
/// live `autostart` changes apply consistently during an active session.
#[derive(Debug, Default)]
pub struct GamescopeState {
    was_running: bool,
    started_in_session: bool,
    stop_pending: bool,
}

impl GamescopeState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn next_action(
        &mut self,
        gamescope_running: bool,
        autostart_gamescope: bool,
        keep_running_on_desktop: bool,
    ) -> Option<GamescopeAction> {
        if gamescope_running {
            self.was_running = true;
            self.stop_pending = false;
            if autostart_gamescope && !self.started_in_session {
                return Some(GamescopeAction::Start);
            }
            None
        } else {
            if self.was_running && !keep_running_on_desktop {
                self.stop_pending = true;
            }
            self.was_running = false;
            self.started_in_session = false;
            if self.stop_pending && !keep_running_on_desktop {
                return Some(GamescopeAction::Stop);
            }
            if keep_running_on_desktop {
                self.stop_pending = false;
            }
            None
        }
    }

    pub fn mark_started(&mut self) {
        self.started_in_session = true;
    }

    pub fn mark_stopped(&mut self) {
        self.stop_pending = false;
    }

    pub fn reset_pending(&mut self) {
        self.stop_pending = false;
    }
}

pub struct GamescopeWatchdog {
    settings: Arc<SettingsProvider>,
    gamescope_pid: Option<u32>,
    state: GamescopeState,
}

impl GamescopeWatchdog {
    pub fn new(settings: Arc<SettingsProvider>) -> Self {
        Self {
            settings,
            gamescope_pid: None,
            state: GamescopeState::new(),
        }
    }

    pub async fn background_watch(&mut self) -> Infallible {
        loop {
            debug!("background loop");
            let current = self.settings.settings().await.clone();
            if current.is_not_setup() {
                info!("Skipping Gamescope check: Configuration not setup.");
                self.state.reset_pending();
            } else {
                let running = self.gamescope_process_is_running();
                let autostart = matches!(current.autostart, Autostart::Gamescope);
                match self
                    .state
                    .next_action(running, autostart, current.keep_running_on_desktop)
                {
                    Some(GamescopeAction::Start) => {
                        debug!("Gamescope is running with autostart enabled; starting Syncthing");
                        match start_service(&current).await {
                            Ok(()) => self.state.mark_started(),
                            Err(err) => warn!("Failed to autostart Syncthing: {err:?}"),
                        }
                    }
                    Some(GamescopeAction::Stop) => {
                        debug!("Gamescope exited; stopping Syncthing");
                        match stop_service(&current).await {
                            Ok(()) => self.state.mark_stopped(),
                            Err(err) => {
                                warn!("Failed to stop Syncthing on Desktop switch: {err:?}")
                            }
                        }
                    }
                    None => {}
                }
            }
            sleep(Duration::from_secs(BACKGROUND_WATCH_INTERVAL_SECS)).await;
        }
    }

    fn refresh_gamescope_state(&mut self) -> Option<u32> {
        self.gamescope_pid = find_gamescope_pid();
        self.gamescope_pid
    }

    fn gamescope_process_is_running(&mut self) -> bool {
        if let Some(pid) = self.gamescope_pid
            && pid_is_gamescope(pid)
        {
            return true;
        }
        self.refresh_gamescope_state().is_some()
    }
}

/// Checks whether raw `/proc/<pid>/cmdline` bytes contain `/usr/bin/gamescope-session`.
pub fn cmdline_is_gamescope(raw: &[u8]) -> bool {
    raw.split(|&b| b == 0)
        .any(|arg| arg == GAMESCOPE_SESSION_BIN)
}

fn pid_is_gamescope(pid: u32) -> bool {
    fs::read(format!("/proc/{pid}/cmdline"))
        .map(|bytes| cmdline_is_gamescope(&bytes))
        .unwrap_or(false)
}

fn find_gamescope_pid() -> Option<u32> {
    let entries = fs::read_dir("/proc").ok()?;
    for entry in entries.flatten() {
        let name = entry.file_name();
        let Some(name_str) = name.to_str() else {
            continue;
        };
        let Ok(pid) = name_str.parse::<u32>() else {
            continue;
        };
        if pid_is_gamescope(pid) {
            return Some(pid);
        }
    }
    None
}
