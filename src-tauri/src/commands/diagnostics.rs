use serde::Serialize;
use tauri::{AppHandle, State};

use crate::app::state::AppState;
use crate::errors::{AppError, AppResult};
use crate::services::diagnostics::{current_timestamp_ms, DiagnosticLogEntry};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct AppInfoResponse {
    pub name: String,
    pub version: String,
    pub is_packaged: bool,
    pub platform: String,
    pub arch: String,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SecurityStateResponse {
    pub context_isolated: bool,
    pub node_integration_disabled: bool,
    pub sandbox_enabled: bool,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PingResponse {
    pub status: String,
    pub timestamp: u64,
    pub runtime: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RuntimeDiagnosticsResponse {
    pub runtime: String,
    pub tauri_version: String,
    pub app_name: String,
    pub app_version: String,
    pub identifier: String,
    pub platform: String,
    pub arch: String,
    pub debug_build: bool,
    pub native_dll_loaded: bool,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct SystemHardwareInfoResponse {
    pub os_name: String,
    pub os_version: String,
    pub os_build: String,
    pub os_arch: String,
    pub cpu_name: String,
    pub cpu_cores: usize,
    pub total_memory_mb: u64,
    pub gpu_adapters: Vec<String>,
    pub webview_version: Option<String>,
    pub app_name: String,
    pub app_version: String,
    pub tauri_version: String,
    pub identifier: String,
    pub build_mode: String,
}

pub fn build_ping_response() -> AppResult<PingResponse> {
    Ok(PingResponse {
        status: "pong".to_string(),
        timestamp: current_timestamp_ms()?,
        runtime: "tauri".to_string(),
    })
}

pub fn build_app_info(app: &AppHandle) -> AppInfoResponse {
    let pkg = app.package_info();
    AppInfoResponse {
        name: pkg.name.clone(),
        version: pkg.version.to_string(),
        is_packaged: !cfg!(debug_assertions),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        runtime: "tauri".to_string(),
    }
}

pub fn build_security_state() -> SecurityStateResponse {
    SecurityStateResponse {
        context_isolated: true,
        node_integration_disabled: true,
        sandbox_enabled: true,
        runtime: "tauri".to_string(),
    }
}

pub fn build_runtime_diagnostics(app: &AppHandle) -> RuntimeDiagnosticsResponse {
    let pkg = app.package_info();
    RuntimeDiagnosticsResponse {
        runtime: "tauri".to_string(),
        tauri_version: tauri::VERSION.to_string(),
        app_name: pkg.name.clone(),
        app_version: pkg.version.to_string(),
        identifier: app.config().identifier.clone(),
        platform: std::env::consts::OS.to_string(),
        arch: std::env::consts::ARCH.to_string(),
        debug_build: cfg!(debug_assertions),
        native_dll_loaded: false,
    }
}

pub fn query_logs(state: &AppState, limit: Option<usize>) -> AppResult<Vec<DiagnosticLogEntry>> {
    state.require_active()?;
    let max_entries = match limit {
        Some(0) => {
            return Err(AppError::InvalidInput(
                "limit must be greater than 0".to_string(),
            ));
        }
        Some(n) if n > 500 => {
            return Err(AppError::ValidationFailed(
                "limit cannot exceed 500 log entries".to_string(),
            ));
        }
        Some(n) => n,
        None => 50,
    };
    state.diagnostics().recent_entries(max_entries)
}

#[tauri::command]
pub fn app_ping(state: State<'_, AppState>) -> AppResult<PingResponse> {
    state.require_active()?;
    build_ping_response()
}

#[tauri::command]
pub fn app_get_info(app: AppHandle, state: State<'_, AppState>) -> AppResult<AppInfoResponse> {
    state.require_active()?;
    Ok(build_app_info(&app))
}

#[tauri::command]
pub fn app_get_security_state(state: State<'_, AppState>) -> AppResult<SecurityStateResponse> {
    state.require_active()?;
    Ok(build_security_state())
}

#[tauri::command]
pub fn app_runtime_diagnostics(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<RuntimeDiagnosticsResponse> {
    state.require_active()?;
    Ok(build_runtime_diagnostics(&app))
}

#[tauri::command]
pub fn app_get_logs(
    state: State<'_, AppState>,
    limit: Option<usize>,
) -> AppResult<Vec<DiagnosticLogEntry>> {
    query_logs(&state, limit)
}

#[tauri::command]
pub fn app_get_poc_video(state: State<'_, AppState>) -> AppResult<Option<String>> {
    state.require_active()?;
    if cfg!(debug_assertions) {
        Ok(std::env::var("NOSVED_POC_VIDEO")
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty()))
    } else {
        Ok(None)
    }
}

#[cfg(windows)]
fn read_hklm_string(subkey: &str, value_name: &str) -> Option<String> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_SZ,
    };

    let subkey_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let value_w: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();

    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey.is_null() {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut size: u32 = 0;
    let query_size_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            std::ptr::null_mut(),
            &mut size,
        )
    };

    if query_size_status != 0 || size == 0 || reg_type != REG_SZ {
        unsafe { RegCloseKey(hkey) };
        return None;
    }

    let mut buf = vec![0u16; (size as usize / 2) + 1];
    let mut byte_len = (buf.len() * 2) as u32;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            buf.as_mut_ptr() as *mut u8,
            &mut byte_len,
        )
    };
    unsafe { RegCloseKey(hkey) };

    if query_status != 0 {
        return None;
    }

    let len = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
    let result = String::from_utf16_lossy(&buf[..len]).trim().to_string();
    if result.is_empty() {
        None
    } else {
        Some(result)
    }
}

#[cfg(windows)]
fn read_hklm_u32(subkey: &str, value_name: &str) -> Option<u32> {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegOpenKeyExW, RegQueryValueExW, HKEY, HKEY_LOCAL_MACHINE, KEY_READ, REG_DWORD,
    };

    let subkey_w: Vec<u16> = OsStr::new(subkey).encode_wide().chain(Some(0)).collect();
    let value_w: Vec<u16> = OsStr::new(value_name).encode_wide().chain(Some(0)).collect();

    let mut hkey: HKEY = std::ptr::null_mut();
    let status = unsafe { RegOpenKeyExW(HKEY_LOCAL_MACHINE, subkey_w.as_ptr(), 0, KEY_READ, &mut hkey) };
    if status != 0 || hkey.is_null() {
        return None;
    }

    let mut reg_type: u32 = 0;
    let mut data: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let query_status = unsafe {
        RegQueryValueExW(
            hkey,
            value_w.as_ptr(),
            std::ptr::null_mut(),
            &mut reg_type,
            (&mut data as *mut u32) as *mut u8,
            &mut size,
        )
    };
    unsafe { RegCloseKey(hkey) };

    if query_status == 0 && reg_type == REG_DWORD {
        Some(data)
    } else {
        None
    }
}

#[cfg(windows)]
fn collect_windows_hardware_info() -> (String, String, String, String, u64, Vec<String>) {
    use windows_sys::Win32::Graphics::Gdi::{EnumDisplayDevicesW, DISPLAY_DEVICEW};
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let nt_key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let mut product_name = read_hklm_string(nt_key, "ProductName").unwrap_or_else(|| "Windows".to_string());
    let display_version = read_hklm_string(nt_key, "DisplayVersion").unwrap_or_default();
    let build_num_str = read_hklm_string(nt_key, "CurrentBuildNumber").unwrap_or_default();
    let ubr = read_hklm_u32(nt_key, "UBR");

    if let Ok(build_num) = build_num_str.parse::<u32>() {
        if build_num >= 22000 && product_name.contains("Windows 10") {
            product_name = product_name.replace("Windows 10", "Windows 11");
        }
    }

    let os_build = match (build_num_str.is_empty(), ubr) {
        (false, Some(u)) => format!("{build_num_str}.{u}"),
        (false, None) => build_num_str,
        (true, _) => "Unknown".to_string(),
    };

    let cpu_name = read_hklm_string(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    )
    .unwrap_or_else(|| format!("{} Processor", std::env::consts::ARCH));

    let mut mem_status: MEMORYSTATUSEX = unsafe { std::mem::zeroed() };
    mem_status.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
    let total_memory_mb = if unsafe { GlobalMemoryStatusEx(&mut mem_status) } != 0 {
        mem_status.ullTotalPhys / (1024 * 1024)
    } else {
        0
    };

    let mut gpus: Vec<String> = Vec::new();
    let mut dev_idx: u32 = 0;
    loop {
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as u32;
        if unsafe { EnumDisplayDevicesW(std::ptr::null(), dev_idx, &mut dd, 0) } == 0 {
            break;
        }
        dev_idx += 1;
        let len = dd.DeviceString.iter().position(|&c| c == 0).unwrap_or(dd.DeviceString.len());
        let name = String::from_utf16_lossy(&dd.DeviceString[..len]).trim().to_string();
        if !name.is_empty() && !gpus.iter().any(|g| g == &name) {
            gpus.push(name);
        }
    }

    if gpus.len() > 1 {
        let filtered: Vec<String> = gpus
            .iter()
            .filter(|g| !g.eq_ignore_ascii_case("Microsoft Basic Display Driver"))
            .cloned()
            .collect();
        if !filtered.is_empty() {
            gpus = filtered;
        }
    }

    (product_name, display_version, os_build, cpu_name, total_memory_mb, gpus)
}

#[tauri::command]
pub fn app_system_hardware_info(
    app: AppHandle,
    state: State<'_, AppState>,
) -> AppResult<SystemHardwareInfoResponse> {
    state.require_active()?;
    let pkg = app.package_info();
    let cpu_cores = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1);
    let webview_version = tauri::webview_version().ok();

    #[cfg(windows)]
    let (os_name, os_version, os_build, cpu_name, total_memory_mb, gpu_adapters) =
        collect_windows_hardware_info();

    #[cfg(not(windows))]
    let (os_name, os_version, os_build, cpu_name, total_memory_mb, gpu_adapters) = (
        std::env::consts::OS.to_string(),
        String::new(),
        String::new(),
        std::env::consts::ARCH.to_string(),
        0u64,
        Vec::<String>::new(),
    );

    Ok(SystemHardwareInfoResponse {
        os_name,
        os_version,
        os_build,
        os_arch: std::env::consts::ARCH.to_string(),
        cpu_name,
        cpu_cores,
        total_memory_mb,
        gpu_adapters,
        webview_version,
        app_name: pkg.name.clone(),
        app_version: pkg.version.to_string(),
        tauri_version: tauri::VERSION.to_string(),
        identifier: app.config().identifier.clone(),
        build_mode: if cfg!(debug_assertions) {
            "Debug".to_string()
        } else {
            "Release".to_string()
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ping_response_contains_pong_and_timestamp() {
        let ping = build_ping_response().expect("ping response should succeed");
        assert_eq!(ping.status, "pong");
        assert_eq!(ping.runtime, "tauri");
        assert!(ping.timestamp > 0);
    }

    #[test]
    fn ping_response_serializes_with_camel_case_fields() {
        let ping = build_ping_response().expect("ping response should succeed");
        let json = serde_json::to_value(&ping).expect("should serialize");
        assert_eq!(json["status"], "pong");
        assert_eq!(json["runtime"], "tauri");
        assert!(json["timestamp"].as_u64().unwrap_or(0) > 0);
    }

    #[test]
    fn rejects_invalid_log_limits_and_access_after_shutdown() {
        let state = AppState::new_in_memory();
        assert!(matches!(
            query_logs(&state, Some(10)),
            Err(AppError::NotInitialized(_))
        ));

        state.initialize().expect("init succeeds");
        assert!(matches!(
            query_logs(&state, Some(0)),
            Err(AppError::InvalidInput(_))
        ));
        assert!(matches!(
            query_logs(&state, Some(999)),
            Err(AppError::ValidationFailed(_))
        ));
        assert!(!query_logs(&state, Some(10)).unwrap().is_empty());

        state.shutdown().expect("shutdown succeeds");
        assert!(matches!(
            query_logs(&state, Some(10)),
            Err(AppError::AlreadyShutdown(_))
        ));
    }
}
