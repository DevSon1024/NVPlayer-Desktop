use serde::Serialize;
use std::sync::{Arc, Mutex};

use crate::errors::{AppError, AppResult};
use crate::services::diagnostics::{DiagnosticsService, LogLevel};
use crate::services::ManagedService;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum LifecyclePhase {
    Uninitialized,
    Initializing,
    Initialized,
    Failed,
    ShuttingDown,
    Shutdown,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LifecycleSnapshot {
    pub phase: LifecyclePhase,
    pub initialized_services: Vec<String>,
    pub shutdown_order: Vec<String>,
    pub active_service_count: usize,
    pub last_error: Option<String>,
}

struct LifecycleInner {
    phase: LifecyclePhase,
    initialized_services: Vec<Arc<dyn ManagedService>>,
    shutdown_order: Vec<String>,
    last_error: Option<String>,
}

/// Coordinates ordered service startup, rollback on partial failure,
/// active-access gating, and deterministic reverse-order teardown.
pub struct AppLifecycle {
    services: Vec<Arc<dyn ManagedService>>,
    diagnostics: Option<Arc<DiagnosticsService>>,
    inner: Mutex<LifecycleInner>,
}

impl AppLifecycle {
    pub fn new(
        services: Vec<Arc<dyn ManagedService>>,
        diagnostics: Option<Arc<DiagnosticsService>>,
    ) -> Self {
        Self {
            services,
            diagnostics,
            inner: Mutex::new(LifecycleInner {
                phase: LifecyclePhase::Uninitialized,
                initialized_services: Vec::new(),
                shutdown_order: Vec::new(),
                last_error: None,
            }),
        }
    }

    pub fn phase(&self) -> AppResult<LifecyclePhase> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("Lifecycle mutex poisoned".to_string()))?;
        Ok(guard.phase)
    }

    pub fn snapshot(&self) -> AppResult<LifecycleSnapshot> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("Lifecycle mutex poisoned".to_string()))?;
        let active_service_count = guard
            .initialized_services
            .iter()
            .filter(|s| s.is_active())
            .count();
        Ok(LifecycleSnapshot {
            phase: guard.phase,
            initialized_services: guard
                .initialized_services
                .iter()
                .map(|s| s.name().to_string())
                .collect(),
            shutdown_order: guard.shutdown_order.clone(),
            active_service_count,
            last_error: guard.last_error.clone(),
        })
    }

    pub fn has_active_resources(&self) -> bool {
        self.services.iter().any(|svc| svc.is_active())
    }

    pub fn require_active(&self) -> AppResult<()> {
        let guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("Lifecycle mutex poisoned".to_string()))?;
        match guard.phase {
            LifecyclePhase::Initialized => Ok(()),
            LifecyclePhase::Uninitialized => Err(AppError::NotInitialized(
                "Application core has not been initialized".to_string(),
            )),
            LifecyclePhase::Initializing => Err(AppError::NotInitialized(
                "Application core is currently initializing".to_string(),
            )),
            LifecyclePhase::Failed => Err(AppError::NotInitialized(
                guard
                    .last_error
                    .clone()
                    .unwrap_or_else(|| "Application core initialization failed".to_string()),
            )),
            LifecyclePhase::ShuttingDown => Err(AppError::ShuttingDown(
                "Application core is shutting down".to_string(),
            )),
            LifecyclePhase::Shutdown => Err(AppError::AlreadyShutdown(
                "Application core has been shut down".to_string(),
            )),
        }
    }

    /// Initializes all registered services in dependency order.
    /// Rejects duplicate initialization and rolls back already-started services on failure.
    pub fn initialize(&self) -> AppResult<LifecycleSnapshot> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("Lifecycle mutex poisoned".to_string()))?;

        match guard.phase {
            LifecyclePhase::Initialized | LifecyclePhase::Initializing => {
                return Err(AppError::AlreadyInitialized(
                    "Application core is already initialized".to_string(),
                ));
            }
            LifecyclePhase::ShuttingDown => {
                return Err(AppError::ShuttingDown(
                    "Cannot initialize while shutting down".to_string(),
                ));
            }
            LifecyclePhase::Uninitialized | LifecyclePhase::Failed | LifecyclePhase::Shutdown => {}
        }

        guard.phase = LifecyclePhase::Initializing;
        guard.initialized_services.clear();
        guard.shutdown_order.clear();
        guard.last_error = None;

        for service in &self.services {
            if let Err(err) = service.initialize() {
                let failure = AppError::InitializationFailed {
                    service: service.name().to_string(),
                    reason: err.to_string(),
                };
                if let Some(diag) = &self.diagnostics {
                    diag.record(
                        LogLevel::Error,
                        "lifecycle",
                        format!("Service '{}' failed to initialize: {}", service.name(), err),
                    );
                }

                // Roll back already-initialized services in reverse dependency order.
                while let Some(started) = guard.initialized_services.pop() {
                    let _ = started.shutdown();
                    guard.shutdown_order.push(started.name().to_string());
                }

                guard.phase = LifecyclePhase::Failed;
                guard.last_error = Some(failure.to_string());
                return Err(failure);
            }

            guard.initialized_services.push(Arc::clone(service));
        }

        guard.phase = LifecyclePhase::Initialized;
        if let Some(diag) = &self.diagnostics {
            diag.record(
                LogLevel::Info,
                "lifecycle",
                format!(
                    "Initialized {} services in order",
                    guard.initialized_services.len()
                ),
            );
        }

        let active_service_count = guard
            .initialized_services
            .iter()
            .filter(|s| s.is_active())
            .count();
        Ok(LifecycleSnapshot {
            phase: guard.phase,
            initialized_services: guard
                .initialized_services
                .iter()
                .map(|s| s.name().to_string())
                .collect(),
            shutdown_order: guard.shutdown_order.clone(),
            active_service_count,
            last_error: guard.last_error.clone(),
        })
    }

    /// Shuts down all active services in reverse initialization order.
    /// Idempotent and safe when called before initialization or repeatedly.
    pub fn shutdown(&self) -> AppResult<LifecycleSnapshot> {
        let mut guard = self
            .inner
            .lock()
            .map_err(|_| AppError::Internal("Lifecycle mutex poisoned".to_string()))?;

        if guard.phase == LifecyclePhase::Shutdown {
            return Ok(LifecycleSnapshot {
                phase: guard.phase,
                initialized_services: Vec::new(),
                shutdown_order: guard.shutdown_order.clone(),
                active_service_count: 0,
                last_error: guard.last_error.clone(),
            });
        }

        guard.phase = LifecyclePhase::ShuttingDown;

        let mut first_error: Option<AppError> = None;
        while let Some(service) = guard.initialized_services.pop() {
            let name = service.name().to_string();
            if let Err(err) = service.shutdown() {
                if first_error.is_none() {
                    first_error = Some(err);
                }
            }
            guard.shutdown_order.push(name);
        }

        // Ensure no stray service remains active even if never pushed (defensive cleanup).
        for service in self.services.iter().rev() {
            if service.is_active() {
                let _ = service.shutdown();
            }
        }

        guard.phase = LifecyclePhase::Shutdown;

        if let Some(err) = first_error {
            guard.last_error = Some(err.to_string());
            return Err(err);
        }

        Ok(LifecycleSnapshot {
            phase: guard.phase,
            initialized_services: Vec::new(),
            shutdown_order: guard.shutdown_order.clone(),
            active_service_count: 0,
            last_error: guard.last_error.clone(),
        })
    }
}

