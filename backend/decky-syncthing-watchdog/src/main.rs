mod api;
mod checks;
mod logging;
mod panic_util;
mod pid_lock;
mod proxy;
mod service;
mod settings;
mod util;
mod watch_gamescope;

use crate::api::handle_api;
use crate::logging::init_logging;
use crate::panic_util::register_panic_hook;
use crate::pid_lock::PidLock;
use crate::proxy::handle_proxy;
use crate::service::init_service;
use crate::settings::SettingsProvider;
use crate::watch_gamescope::GamescopeWatchdog;
use hyper::header::{ACCESS_CONTROL_ALLOW_HEADERS, ACCESS_CONTROL_ALLOW_ORIGIN};
use hyper::server::conn::AddrStream;
use hyper::service::{make_service_fn, service_fn};
use hyper::{Body, Request, Response, Server};
use log::{debug, error, info, warn};
use std::convert::Infallible;
use std::env::args;
use std::net::IpAddr;
use std::ops::Deref;
use std::path::PathBuf;
use std::process::ExitCode;

const BIND_ADDR: &str = "127.0.0.1:58384";

#[tokio::main(flavor = "current_thread")]
async fn main() -> ExitCode {
    let mut args_iter = args();
    let settings_path = PathBuf::from(args_iter.nth(1).unwrap());
    let watchdog_pid_path = PathBuf::from(args_iter.next().unwrap());
    let watchdog_log_dir_path = PathBuf::from(args_iter.next().unwrap());

    let _pid_lock = match PidLock::acquire(&watchdog_pid_path) {
        Ok(Some(lock)) => lock,
        Ok(None) => return ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("failed to acquire watchdog PID lock: {err}");
            return ExitCode::FAILURE;
        }
    };

    init_logging(&watchdog_log_dir_path);
    register_panic_hook(&watchdog_log_dir_path);
    info!("started {}.", env!("CARGO_PKG_VERSION"));
    debug!("debug logging enabled.");

    let settings = SettingsProvider::new(settings_path).await.unwrap();

    let mut gamescope_watchdog = GamescopeWatchdog::new(settings.clone());
    if let Err(e) = init_service(&*settings.settings().await).await {
        warn!("failed to init service: {e:?}");
    }

    let make_svc = make_service_fn(|conn: &AddrStream| {
        let settings = settings.clone();
        let remote_addr = conn.remote_addr().ip();
        async move {
            Ok::<_, Infallible>(service_fn(move |req| {
                handle(remote_addr, req, settings.clone())
            }))
        }
    });

    let server = Server::bind(&BIND_ADDR.parse().unwrap()).serve(make_svc);
    let watcher = gamescope_watchdog.background_watch();

    let (r1, r2) = tokio::join!(server, watcher);

    error!("server exited with: {r1:?} & {r2:?}");
    ExitCode::FAILURE
}

async fn handle<S>(
    client_ip: IpAddr,
    req: Request<Body>,
    settings: S,
) -> Result<Response<Body>, Infallible>
where
    S: Deref<Target = SettingsProvider>,
{
    debug!("incoming request");
    let response_result = match handle_api(&client_ip, &req, &settings).await {
        Some(v) => v,
        None => handle_proxy(client_ip, req, &settings).await,
    };
    debug!("request handled");
    let mut response = response_result?;
    let headers_mut = response.headers_mut();
    headers_mut.insert(ACCESS_CONTROL_ALLOW_ORIGIN, "*".parse().unwrap());
    headers_mut.insert(ACCESS_CONTROL_ALLOW_HEADERS, "*".parse().unwrap());
    Ok(response)
}
