use hyper::Client;
use hyper::body::HttpBody;
use hyper::client::HttpConnector;
use hyper_rustls::HttpsConnector;
use rustls::client::{ServerCertVerified, ServerCertVerifier};
use rustls::{Certificate, ClientConfig, Error, ServerName};
use std::env;
use std::ffi::{CStr, CString, OsStr};
use std::fs;
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

pub fn make_unsafe_https_client<B>() -> Client<HttpsConnector<HttpConnector>, B>
where
    B: HttpBody + Send,
    B::Data: Send,
{
    let https = hyper_rustls::HttpsConnectorBuilder::new()
        .with_tls_config(
            ClientConfig::builder()
                .with_safe_defaults()
                // We just accept any cert. Yes this is unsafe, but we only ever talk to the Syncthing on localhost.
                .with_custom_certificate_verifier(Arc::new(AcceptAnyCert))
                .with_no_client_auth(),
        )
        .https_or_http()
        .enable_http1()
        .build();
    Client::builder().build::<_, B>(https)
}

pub fn home_dir() -> Option<PathBuf> {
    if let Some(home) = env::var_os("HOME")
        && !home.is_empty()
    {
        return Some(PathBuf::from(home));
    }
    home_dir_from_passwd()
}

/// Thread-safe `getpwuid_r` lookup for the current user's home directory.
pub fn home_dir_from_passwd() -> Option<PathBuf> {
    // SAFETY: `getuid` is always safe to call.
    let uid = unsafe { libc::getuid() };
    let mut buf_len = 1024usize;
    loop {
        let mut buf = vec![0u8; buf_len];
        let mut pwd: libc::passwd = unsafe { std::mem::zeroed() };
        let mut result: *mut libc::passwd = std::ptr::null_mut();
        // SAFETY: `pwd`, `buf`, and `result` are valid caller-owned buffers;
        // `getpwuid_r` is reentrant and thread-safe.
        let rc = unsafe {
            libc::getpwuid_r(
                uid,
                &mut pwd,
                buf.as_mut_ptr().cast::<libc::c_char>(),
                buf.len(),
                &mut result,
            )
        };
        if rc == libc::ERANGE && buf_len < 65536 {
            buf_len *= 2;
            continue;
        }
        if rc != 0 || result.is_null() || pwd.pw_dir.is_null() {
            return None;
        }
        // SAFETY: `pwd.pw_dir` points to a NUL-terminated string inside `buf`.
        let dir = unsafe { CStr::from_ptr(pwd.pw_dir).to_bytes() };
        if dir.is_empty() {
            return None;
        }
        return Some(PathBuf::from(OsStr::from_bytes(dir)));
    }
}

pub fn find_in_path(executable: &str) -> Option<PathBuf> {
    let path_var = env::var_os("PATH")?;
    find_in_path_in(executable, &path_var)
}

/// Searches `path_var` for an executable regular file accessible to the current
/// user (`access(X_OK)`) and returns an absolute path suitable for systemd `ExecStart=`.
pub fn find_in_path_in(executable: &str, path_var: &OsStr) -> Option<PathBuf> {
    for dir in env::split_paths(path_var) {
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
        if let Ok(cwd) = env::current_dir() {
            return Some(cwd.join(candidate));
        }
    }
    None
}

struct AcceptAnyCert;

impl ServerCertVerifier for AcceptAnyCert {
    fn verify_server_cert(
        &self,
        _end_entity: &Certificate,
        _intermediates: &[Certificate],
        _server_name: &ServerName,
        _scts: &mut dyn Iterator<Item = &[u8]>,
        _ocsp_response: &[u8],
        _now: SystemTime,
    ) -> Result<ServerCertVerified, Error> {
        Ok(ServerCertVerified::assertion())
    }
}
