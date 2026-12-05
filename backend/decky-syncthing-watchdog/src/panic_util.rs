use std::any::Any;
use std::backtrace::Backtrace;
use std::fs::File;
use std::io::Write;
use std::panic;
use std::path::Path;

use log::error;

/// Registers the panic hook that captures the backtrace.
pub fn register_panic_hook(log_dir: &Path) {
    let out_file = log_dir.join("last_panic.txt");
    panic::set_hook(Box::new(move |panic_info| {
        let panic_str = panic_to_string(panic_info.payload());
        if let Ok(mut w) = File::create(&out_file) {
            let _ = writeln!(w, "{panic_str}");
            let _ = writeln!(w, "{}", Backtrace::force_capture());
        }
        error!("panicked: {panic_str}");
    }));
}

pub fn panic_to_string(panic: &(dyn Any + Send)) -> String {
    match panic.downcast_ref::<String>() {
        Some(v) => v.clone(),
        None => match panic.downcast_ref::<&str>() {
            Some(v) => (*v).to_owned(),
            _ => "Unknown Source of Panic".to_owned(),
        },
    }
}
