use serde::Serialize;
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::errors::{AppError, AppResult};
use crate::services::ManagedService;

const DEFAULT_LOG_CAPACITY: usize = 500;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LogLevel {
    Debug,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DiagnosticLogEntry {
    pub timestamp_ms: u64,
    pub level: LogLevel,
    pub target: String,
    pub message: String,
}

/// Bounded in-memory diagnostic logger and telemetry service.
pub struct DiagnosticsService {
    active: AtomicBool,
    capacity: usize,
    entries: Mutex<VecDeque<DiagnosticLogEntry>>,
}

impl DiagnosticsService {
    pub fn new() -> Self {
        Self::with_capacity(DEFAULT_LOG_CAPACITY)
    }

    pub fn with_capacity(capacity: usize) -> Self {
        let bounded = capacity.max(16);
        Self {
            active: AtomicBool::new(false),
            capacity: bounded,
            entries: Mutex::new(VecDeque::with_capacity(bounded)),
        }
    }

    pub fn record(&self, level: LogLevel, target: &str, message: impl Into<String>) {
        let msg = message.into();
        let timestamp_ms = current_timestamp_ms_lossy();
        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= self.capacity {
                guard.pop_front();
            }
            guard.push_back(DiagnosticLogEntry {
                timestamp_ms,
                level,
                target: target.to_string(),
                message: msg.clone(),
            });
        }
        if cfg!(debug_assertions) {
            eprintln!("[{target}] ({level:?}) {msg}");
        }
    }

    pub fn recent_entries(&self, limit: usize) -> AppResult<Vec<DiagnosticLogEntry>> {
        let guard = self
            .entries
            .lock()
            .map_err(|_| AppError::Internal("Diagnostics log mutex poisoned".to_string()))?;
        let count = limit.min(guard.len());
        Ok(guard.iter().rev().take(count).cloned().collect())
    }

    pub fn entry_count(&self) -> usize {
        self.entries.lock().map(|g| g.len()).unwrap_or(0)
    }
}

impl Default for DiagnosticsService {
    fn default() -> Self {
        Self::new()
    }
}

impl ManagedService for DiagnosticsService {
    fn name(&self) -> &'static str {
        "diagnostics"
    }

    fn initialize(&self) -> AppResult<()> {
        if self.active.swap(true, Ordering::SeqCst) {
            return Err(AppError::AlreadyInitialized(
                "DiagnosticsService is already initialized".to_string(),
            ));
        }
        self.record(
            LogLevel::Info,
            "diagnostics",
            "DiagnosticsService initialized",
        );
        Ok(())
    }

    fn shutdown(&self) -> AppResult<()> {
        if self.active.swap(false, Ordering::SeqCst) {
            self.record(
                LogLevel::Info,
                "diagnostics",
                "DiagnosticsService shut down",
            );
        }
        Ok(())
    }

    fn is_active(&self) -> bool {
        self.active.load(Ordering::SeqCst)
    }
}

pub fn current_timestamp_ms() -> AppResult<u64> {
    let duration = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(|err| AppError::Internal(format!("System clock error: {err}")))?;
    u64::try_from(duration.as_millis())
        .map_err(|err| AppError::Internal(format!("Timestamp overflow: {err}")))
}

fn current_timestamp_ms_lossy() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .ok()
        .and_then(|d| u64::try_from(d.as_millis()).ok())
        .unwrap_or(0)
}
