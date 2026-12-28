use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

use chrono::Utc;

const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;

static LOG_MUTEX: OnceLock<Mutex<()>> = OnceLock::new();

pub fn log_path() -> PathBuf {
    let base = dirs::data_local_dir().unwrap_or_else(|| PathBuf::from("."));
    base.join("yt-outlier-radar").join("logs").join("outube.log")
}

/// Initialize persistent file logging and install a panic hook so crashes
/// (even in GUI release builds without a console) are always recorded.
pub fn init() {
    let _ = LOG_MUTEX.get_or_init(|| Mutex::new(()));
    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    info(format!(
        "=== OuTube v{} starting (log: {}) ===",
        env!("CARGO_PKG_VERSION"),
        path.display()
    ));

    let prev_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic_info| {
        let thread = std::thread::current();
        let thread_name = thread.name().unwrap_or("unnamed");
        let location = panic_info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "unknown location".to_string());
        let payload = if let Some(s) = panic_info.payload().downcast_ref::<&str>() {
            (*s).to_string()
        } else if let Some(s) = panic_info.payload().downcast_ref::<String>() {
            s.clone()
        } else {
            "non-string panic payload".to_string()
        };
        let bt = std::backtrace::Backtrace::force_capture();
        write_line(
            "PANIC",
            &format!("thread={thread_name} location={location} message={payload}\nbacktrace:\n{bt}"),
        );
        prev_hook(panic_info);
    }));
}

fn write_line(level: &str, msg: &str) {
    let mutex = LOG_MUTEX.get_or_init(|| Mutex::new(()));
    let Ok(_guard) = mutex.lock() else {
        return;
    };

    let path = log_path();
    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    // Simple size-based rotation so the log file never grows unbounded.
    if let Ok(meta) = fs::metadata(&path)
        && meta.len() >= MAX_LOG_BYTES
    {
        let rotated = path.with_extension("old.log");
        let _ = fs::remove_file(&rotated);
        let _ = fs::rename(&path, &rotated);
    }

    if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(&path) {
        let ts = Utc::now().format("%Y-%m-%d %H:%M:%S%.3f UTC");
        let _ = writeln!(file, "[{ts}] [{level}] {msg}");
        let _ = file.flush();
    }
}

pub fn info(msg: impl AsRef<str>) {
    write_line("INFO", msg.as_ref());
}

pub fn warn(msg: impl AsRef<str>) {
    write_line("WARN", msg.as_ref());
}

pub fn error(msg: impl AsRef<str>) {
    write_line("ERROR", msg.as_ref());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn log_path_should_end_with_outube_log() {
        let p = log_path();
        assert_eq!(p.file_name().and_then(|n| n.to_str()), Some("outube.log"));
    }
}
