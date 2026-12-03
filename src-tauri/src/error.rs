use chrono::Local;
use serde::Serialize;
use std::fs::{self, OpenOptions};
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum OrbitError {
    #[error("Database error: {0}")]
    Database(String),
    #[error("Invalid URL: {0}")]
    InvalidUrl(String),
    #[error("File system error: {0}")]
    FileSystem(String),
    #[error("Window error: {0}")]
    Window(String),
    #[error("Browser error: {0}")]
    Browser(String),
    #[error("Shortcut error: {0}")]
    Shortcut(String),
    #[error("Validation error: {0}")]
    Validation(String),
    #[error("Not found: {0}")]
    NotFound(String),
}

impl Serialize for OrbitError {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        serializer.serialize_str(&self.to_string())
    }
}

impl From<rusqlite::Error> for OrbitError {
    fn from(err: rusqlite::Error) -> Self {
        OrbitError::Database(err.to_string())
    }
}

impl From<std::io::Error> for OrbitError {
    fn from(err: std::io::Error) -> Self {
        OrbitError::FileSystem(err.to_string())
    }
}

pub type OrbitResult<T> = Result<T, OrbitError>;

pub struct OrbitLogger {
    log_path: PathBuf,
    lock: Mutex<()>,
}

impl OrbitLogger {
    pub fn new(logs_dir: &Path) -> Self {
        let _ = fs::create_dir_all(logs_dir);
        let log_path = logs_dir.join("pattu-orbit.log");
        Self {
            log_path,
            lock: Mutex::new(()),
        }
    }

    pub fn log_path(&self) -> &Path {
        &self.log_path
    }

    pub fn info(&self, area: &str, message: &str) {
        self.write_entry("INFO", area, message);
    }

    pub fn warn(&self, area: &str, message: &str) {
        self.write_entry("WARN", area, message);
    }

    pub fn error(&self, area: &str, message: &str) {
        self.write_entry("ERROR", area, message);
    }

    fn write_entry(&self, level: &str, area: &str, message: &str) {
        let Ok(_guard) = self.lock.lock() else {
            return;
        };
        self.rotate_if_oversized();
        let ts = Local::now().format("%Y-%m-%d %H:%M:%S");
        // Strip line breaks so logs remain single-line structured entries and never dump raw file payloads.
        let sanitized = message.replace(['\r', '\n'], " ");
        if let Ok(mut f) = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.log_path)
        {
            let _ = writeln!(f, "[{ts}] [{level}] [{area}] {sanitized}");
        }
    }

    fn rotate_if_oversized(&self) {
        const MAX_LOG_BYTES: u64 = 2 * 1024 * 1024;
        if let Ok(meta) = fs::metadata(&self.log_path) {
            if meta.len() > MAX_LOG_BYTES {
                let rotated = self.log_path.with_extension("log.1");
                let _ = fs::remove_file(&rotated);
                let _ = fs::rename(&self.log_path, rotated);
            }
        }
    }

    pub fn tail(&self, lines: usize) -> Vec<String> {
        let Ok(_guard) = self.lock.lock() else {
            return Vec::new();
        };
        let Ok(file) = fs::File::open(&self.log_path) else {
            return Vec::new();
        };
        let reader = BufReader::new(file);
        let all: Vec<String> = reader.lines().map_while(Result::ok).collect();
        let start = all.len().saturating_sub(lines.max(1));
        all[start..].to_vec()
    }
}

pub fn app_data_root() -> PathBuf {
    #[cfg(windows)]
    if let Some(local) = std::env::var_os("LOCALAPPDATA") {
        return PathBuf::from(local).join("Pattu-Orbit-Data");
    }
    if let Some(home) = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")) {
        return PathBuf::from(home).join(".pattu-orbit-data");
    }
    std::env::temp_dir().join("Pattu-Orbit-Data")
}
