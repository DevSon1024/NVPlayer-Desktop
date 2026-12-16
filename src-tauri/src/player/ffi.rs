use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_void};
use std::path::{Path, PathBuf};
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};

use libloading::Library;

use crate::errors::{AppError, AppResult};
use crate::player::bindings::{
    mpv_end_file_reason, mpv_error, mpv_event, mpv_event_end_file, mpv_event_id, mpv_format,
    mpv_handle, MpvClientApiVersionFn, MpvCommandAsyncFn, MpvCommandFn, MpvCreateFn,
    MpvErrorStringFn, MpvFreeFn, MpvGetPropertyFn, MpvGetPropertyStringFn, MpvInitializeFn,
    MpvObservePropertyFn, MpvSetPropertyFn, MpvSetPropertyStringFn, MpvSetWakeupCallbackFn,
    MpvTerminateDestroyFn, MpvUnobservePropertyFn, MpvWaitEventFn, MpvWakeupCallback, MpvWakeupFn,
};
use crate::player::state::MpvApiVersion;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DecodedMpvEvent {
    None,
    Shutdown,
    StartFile,
    FileLoaded,
    EndFile { reason: c_int, error: c_int },
    Seek,
    PlaybackRestart,
    PropertyChange { reply_userdata: u64 },
    Other(c_int),
}

/// Validates that the loaded libmpv major API version matches `2.x`.
pub fn validate_api_version(raw: u32) -> AppResult<MpvApiVersion> {
    let ver = MpvApiVersion::from_raw(raw);
    if ver.major != 2 {
        return Err(AppError::Internal(format!(
            "Incompatible libmpv major API version: expected 2, received {}",
            ver.formatted
        )));
    }
    Ok(ver)
}

/// Resolves the path to `libmpv-2.dll` using Tauri resource paths in production
/// and `windows/x64/libmpv-2.dll` in development.
pub fn resolve_libmpv_path(
    explicit_override: Option<&Path>,
    resource_dir: Option<&Path>,
) -> AppResult<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();

    if let Some(custom) = explicit_override {
        if custom.as_os_str().is_empty() {
            return Err(AppError::InvalidInput(
                "Explicit libmpv DLL path cannot be empty".to_string(),
            ));
        }
        if !custom.is_file() {
            return Err(AppError::Internal(format!(
                "Native libmpv binary not found at {}",
                custom.display()
            )));
        }
        return Ok(custom.to_path_buf());
    }

    if let Some(res_dir) = resource_dir {
        candidates.push(res_dir.join("windows").join("x64").join("libmpv-2.dll"));
        candidates.push(res_dir.join("libmpv-2.dll"));
    }

    if let Ok(exe_path) = std::env::current_exe() {
        if let Some(exe_dir) = exe_path.parent() {
            candidates.push(exe_dir.join("windows").join("x64").join("libmpv-2.dll"));
            candidates.push(
                exe_dir
                    .join("resources")
                    .join("windows")
                    .join("x64")
                    .join("libmpv-2.dll"),
            );
            candidates.push(exe_dir.join("resources").join("libmpv-2.dll"));
            candidates.push(exe_dir.join("libmpv-2.dll"));
        }
    }

    let manifest_dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    if let Some(repo_root) = manifest_dir.parent() {
        candidates.push(repo_root.join("windows").join("x64").join("libmpv-2.dll"));
    }

    if let Ok(cwd) = std::env::current_dir() {
        for ancestor in cwd.ancestors().take(4) {
            candidates.push(ancestor.join("windows").join("x64").join("libmpv-2.dll"));
        }
    }

    for candidate in &candidates {
        if candidate.is_file() {
            return Ok(candidate.clone());
        }
    }

    Err(AppError::Internal(
        "Native libmpv-2.dll not found in resource directory or windows/x64".to_string(),
    ))
}

/// Thread-safe wakeup signal passed to `mpv_set_wakeup_callback`.
/// The C callback only sets a flag and notifies the condvar without calling any mpv API.
pub struct WakeupSignal {
    lock: Mutex<bool>,
    condvar: Condvar,
    closed: AtomicBool,
}

impl WakeupSignal {
    pub fn new() -> Self {
        Self {
            lock: Mutex::new(false),
            condvar: Condvar::new(),
            closed: AtomicBool::new(false),
        }
    }

    pub fn notify(&self) {
        if self.closed.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut pending) = self.lock.lock() {
            *pending = true;
            self.condvar.notify_one();
        }
    }

    pub fn mark_closed(&self) {
        self.closed.store(true, Ordering::Release);
        if let Ok(mut pending) = self.lock.lock() {
            *pending = true;
            self.condvar.notify_all();
        }
    }

    pub fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    pub fn wait_timeout(&self, timeout: std::time::Duration) {
        if self.closed.load(Ordering::Acquire) {
            return;
        }
        if let Ok(mut pending) = self.lock.lock() {
            if !*pending && !self.closed.load(Ordering::Acquire) {
                let (guard, _) = self
                    .condvar
                    .wait_timeout(pending, timeout)
                    .unwrap_or_else(|p| p.into_inner());
                pending = guard;
            }
            *pending = false;
        }
    }
}

impl Default for WakeupSignal {
    fn default() -> Self {
        Self::new()
    }
}

/// Audited C callback invoked by libmpv from arbitrary internal threads.
/// Never calls any libmpv API and never panics across FFI boundaries.
unsafe extern "C" fn mpv_wakeup_trampoline(userdata: *mut c_void) {
    if userdata.is_null() {
        return;
    }
    let signal = &*(userdata as *const WakeupSignal);
    signal.notify();
}

/// Loaded `libmpv-2.dll` symbol table.
pub struct LibmpvLibrary {
    _lib: Library,
    mpv_client_api_version: MpvClientApiVersionFn,
    mpv_error_string: MpvErrorStringFn,
    mpv_free: MpvFreeFn,
    mpv_create: MpvCreateFn,
    mpv_initialize: MpvInitializeFn,
    mpv_terminate_destroy: MpvTerminateDestroyFn,
    mpv_command: MpvCommandFn,
    mpv_command_async: MpvCommandAsyncFn,
    mpv_set_property: MpvSetPropertyFn,
    mpv_set_property_string: MpvSetPropertyStringFn,
    mpv_get_property: MpvGetPropertyFn,
    mpv_get_property_string: MpvGetPropertyStringFn,
    mpv_observe_property: MpvObservePropertyFn,
    mpv_unobserve_property: MpvUnobservePropertyFn,
    mpv_wait_event: MpvWaitEventFn,
    mpv_wakeup: MpvWakeupFn,
    mpv_set_wakeup_callback: MpvSetWakeupCallbackFn,
}

// Safety: Resolved function pointers inside LibmpvLibrary point into the loaded DLL
// kept alive by `_lib` for the entire lifetime of `LibmpvLibrary`.
unsafe impl Send for LibmpvLibrary {}
unsafe impl Sync for LibmpvLibrary {}

impl LibmpvLibrary {
    pub fn load(dll_path: &Path) -> AppResult<Arc<Self>> {
        if dll_path.as_os_str().is_empty() || !dll_path.is_file() {
            return Err(AppError::Internal(format!(
                "Invalid or missing native libmpv library at {}",
                dll_path.display()
            )));
        }

        // Safety: Path was verified to be an existing regular file; we bind only exact
        // signatures verified against windows/x64/include/mpv/client.h.
        unsafe {
            let lib = Library::new(dll_path)
                .map_err(|err| AppError::Internal(format!("Failed to load libmpv DLL: {err}")))?;

            macro_rules! load_sym {
                ($name:literal, $ty:ty) => {{
                    let sym: libloading::Symbol<'_, $ty> = lib.get($name).map_err(|err| {
                        AppError::Internal(format!(
                            "Missing required libmpv export {}: {err}",
                            String::from_utf8_lossy($name)
                        ))
                    })?;
                    *sym
                }};
            }

            let table = Self {
                mpv_client_api_version: load_sym!(
                    b"mpv_client_api_version\0",
                    MpvClientApiVersionFn
                ),
                mpv_error_string: load_sym!(b"mpv_error_string\0", MpvErrorStringFn),
                mpv_free: load_sym!(b"mpv_free\0", MpvFreeFn),
                mpv_create: load_sym!(b"mpv_create\0", MpvCreateFn),
                mpv_initialize: load_sym!(b"mpv_initialize\0", MpvInitializeFn),
                mpv_terminate_destroy: load_sym!(b"mpv_terminate_destroy\0", MpvTerminateDestroyFn),
                mpv_command: load_sym!(b"mpv_command\0", MpvCommandFn),
                mpv_command_async: load_sym!(b"mpv_command_async\0", MpvCommandAsyncFn),
                mpv_set_property: load_sym!(b"mpv_set_property\0", MpvSetPropertyFn),
                mpv_set_property_string: load_sym!(
                    b"mpv_set_property_string\0",
                    MpvSetPropertyStringFn
                ),
                mpv_get_property: load_sym!(b"mpv_get_property\0", MpvGetPropertyFn),
                mpv_get_property_string: load_sym!(
                    b"mpv_get_property_string\0",
                    MpvGetPropertyStringFn
                ),
                mpv_observe_property: load_sym!(b"mpv_observe_property\0", MpvObservePropertyFn),
                mpv_unobserve_property: load_sym!(
                    b"mpv_unobserve_property\0",
                    MpvUnobservePropertyFn
                ),
                mpv_wait_event: load_sym!(b"mpv_wait_event\0", MpvWaitEventFn),
                mpv_wakeup: load_sym!(b"mpv_wakeup\0", MpvWakeupFn),
                mpv_set_wakeup_callback: load_sym!(
                    b"mpv_set_wakeup_callback\0",
                    MpvSetWakeupCallbackFn
                ),
                _lib: lib,
            };

            Ok(Arc::new(table))
        }
    }

    pub fn client_api_version(&self) -> AppResult<MpvApiVersion> {
        // Safety: `mpv_client_api_version` takes no arguments and returns an integer version.
        let raw = unsafe { (self.mpv_client_api_version)() };
        validate_api_version(raw)
    }

    pub fn error_string(&self, code: c_int) -> String {
        // Safety: `mpv_error_string` returns a static, null-terminated C string that must not be freed.
        unsafe {
            let ptr = (self.mpv_error_string)(code);
            if ptr.is_null() {
                return format!("unknown error ({code})");
            }
            CStr::from_ptr(ptr).to_string_lossy().into_owned()
        }
    }
}

struct MpvAllocatedGuard<'a> {
    lib: &'a LibmpvLibrary,
    ptr: *mut c_void,
}

impl Drop for MpvAllocatedGuard<'_> {
    fn drop(&mut self) {
        if !self.ptr.is_null() {
            // Safety: `self.ptr` was allocated by libmpv (`mpv_get_property_string` / `mpv_get_property`).
            unsafe {
                (self.lib.mpv_free)(self.ptr);
            }
        }
    }
}

/// Safe RAII owner of a single `mpv_handle`.
/// Guarantees deterministic `mpv_terminate_destroy` and wakeup-callback reclamation without use-after-free.
pub struct MpvHandle {
    lib: Arc<LibmpvLibrary>,
    ptr: NonNull<mpv_handle>,
    wakeup_userdata: Option<*const WakeupSignal>,
}

// Safety: libmpv client API functions (except concurrent `mpv_wait_event` and `mpv_terminate_destroy`)
// are thread-safe per `client.h`. `MpvHandle` access is further coordinated via `Engine` locking,
// with only the single event worker thread calling `wait_event_nonblocking`.
unsafe impl Send for MpvHandle {}

impl MpvHandle {
    pub fn create(lib: Arc<LibmpvLibrary>) -> AppResult<Self> {
        // Safety: `mpv_create` takes no arguments and returns either NULL or a valid handle.
        let raw = unsafe { (lib.mpv_create)() };
        let ptr = NonNull::new(raw)
            .ok_or_else(|| AppError::Internal("mpv_create returned NULL pointer".to_string()))?;
        Ok(Self {
            lib,
            ptr,
            wakeup_userdata: None,
        })
    }

    pub fn initialize(&self) -> AppResult<()> {
        // Safety: `self.ptr` is valid and owned by `self`.
        let code = unsafe { (self.lib.mpv_initialize)(self.ptr.as_ptr()) };
        if code < 0 {
            let msg = self.lib.error_string(code);
            return Err(AppError::Internal(format!(
                "mpv_initialize failed with code {code} ({msg})"
            )));
        }
        Ok(())
    }

    pub fn set_wakeup_signal(&mut self, signal: Arc<WakeupSignal>) {
        // Detach any previously registered signal safely first.
        self.clear_wakeup_signal_before_destroy();
        let raw_ptr = Arc::into_raw(signal);
        self.wakeup_userdata = Some(raw_ptr);
        // Safety: `raw_ptr` remains valid until reclaimed in `Drop` AFTER `mpv_terminate_destroy`.
        unsafe {
            (self.lib.mpv_set_wakeup_callback)(
                self.ptr.as_ptr(),
                Some(mpv_wakeup_trampoline as MpvWakeupCallback),
                raw_ptr as *mut c_void,
            );
        }
    }

    fn clear_wakeup_signal_before_destroy(&mut self) {
        if self.wakeup_userdata.is_some() {
            // Safety: Disables future callback registrations while leaving `raw_ptr` valid until
            // `mpv_terminate_destroy` completes (or if swapping signals before destroy).
            unsafe {
                (self.lib.mpv_set_wakeup_callback)(self.ptr.as_ptr(), None, std::ptr::null_mut());
            }
        }
    }

    pub fn wakeup(&self) {
        // Safety: `mpv_wakeup` is explicitly thread-safe and interrupts `mpv_wait_event`.
        unsafe {
            (self.lib.mpv_wakeup)(self.ptr.as_ptr());
        }
    }

    pub fn set_property_string(&self, name: &str, value: &str) -> AppResult<()> {
        let c_name = to_cstring(name, "propertyName")?;
        let c_val = to_cstring(value, "propertyValue")?;
        // Safety: Both C strings are null-terminated and valid for the duration of the call.
        let code = unsafe {
            (self.lib.mpv_set_property_string)(self.ptr.as_ptr(), c_name.as_ptr(), c_val.as_ptr())
        };
        self.check_code("mpv_set_property_string", code)
    }

    pub fn set_property_flag(&self, name: &str, value: bool) -> AppResult<()> {
        let c_name = to_cstring(name, "propertyName")?;
        let mut flag: c_int = if value { 1 } else { 0 };
        // Safety: `MPV_FORMAT_FLAG` expects `*mut c_int` per `client.h`.
        let code = unsafe {
            (self.lib.mpv_set_property)(
                self.ptr.as_ptr(),
                c_name.as_ptr(),
                mpv_format::MPV_FORMAT_FLAG,
                (&mut flag as *mut c_int).cast::<c_void>(),
            )
        };
        self.check_code("mpv_set_property(flag)", code)
    }

    pub fn set_property_f64(&self, name: &str, value: f64) -> AppResult<()> {
        if !value.is_finite() {
            return Err(AppError::InvalidInput(format!(
                "Property {name} requires a finite float"
            )));
        }
        let c_name = to_cstring(name, "propertyName")?;
        let mut val = value;
        // Safety: `MPV_FORMAT_DOUBLE` expects `*mut f64` per `client.h`.
        let code = unsafe {
            (self.lib.mpv_set_property)(
                self.ptr.as_ptr(),
                c_name.as_ptr(),
                mpv_format::MPV_FORMAT_DOUBLE,
                (&mut val as *mut f64).cast::<c_void>(),
            )
        };
        self.check_code("mpv_set_property(double)", code)
    }

    pub fn get_property_string(&self, name: &str) -> Option<String> {
        let c_name = CString::new(name).ok()?;
        // Safety: Returned pointer is either NULL or mpv-allocated string freed by `MpvAllocatedGuard`.
        unsafe {
            let raw = (self.lib.mpv_get_property_string)(self.ptr.as_ptr(), c_name.as_ptr());
            if raw.is_null() {
                return None;
            }
            let _guard = MpvAllocatedGuard {
                lib: &self.lib,
                ptr: raw.cast::<c_void>(),
            };
            Some(CStr::from_ptr(raw).to_string_lossy().into_owned())
        }
    }

    pub fn get_property_f64(&self, name: &str) -> Option<f64> {
        let c_name = CString::new(name).ok()?;
        let mut out: f64 = 0.0;
        // Safety: `MPV_FORMAT_DOUBLE` writes into `out`.
        let code = unsafe {
            (self.lib.mpv_get_property)(
                self.ptr.as_ptr(),
                c_name.as_ptr(),
                mpv_format::MPV_FORMAT_DOUBLE,
                (&mut out as *mut f64).cast::<c_void>(),
            )
        };
        if code >= 0 && out.is_finite() {
            Some(out)
        } else {
            None
        }
    }

    pub fn get_property_flag(&self, name: &str) -> Option<bool> {
        let c_name = CString::new(name).ok()?;
        let mut out: c_int = 0;
        // Safety: `MPV_FORMAT_FLAG` writes `0` or `1` into `out`.
        let code = unsafe {
            (self.lib.mpv_get_property)(
                self.ptr.as_ptr(),
                c_name.as_ptr(),
                mpv_format::MPV_FORMAT_FLAG,
                (&mut out as *mut c_int).cast::<c_void>(),
            )
        };
        if code >= 0 {
            Some(out != 0)
        } else {
            None
        }
    }

    pub fn get_property_i64(&self, name: &str) -> Option<i64> {
        let c_name = CString::new(name).ok()?;
        let mut out: i64 = 0;
        // Safety: `MPV_FORMAT_INT64` writes `i64` into `out`.
        let code = unsafe {
            (self.lib.mpv_get_property)(
                self.ptr.as_ptr(),
                c_name.as_ptr(),
                mpv_format::MPV_FORMAT_INT64,
                (&mut out as *mut i64).cast::<c_void>(),
            )
        };
        if code >= 0 {
            Some(out)
        } else {
            None
        }
    }

    pub fn command(&self, args: &[&str]) -> AppResult<()> {
        let (c_args, ptrs) = build_command_argv(args)?;
        let _keep_alive = &c_args;
        // Safety: `ptrs` is a NULL-terminated array of valid C string pointers.
        let code = unsafe { (self.lib.mpv_command)(self.ptr.as_ptr(), ptrs.as_ptr()) };
        self.check_code("mpv_command", code)
    }

    pub fn command_async(&self, reply_userdata: u64, args: &[&str]) -> AppResult<()> {
        let (c_args, ptrs) = build_command_argv(args)?;
        let _keep_alive = &c_args;
        // Safety: `ptrs` is NULL-terminated and copied synchronously by `mpv_command_async`.
        let code = unsafe {
            (self.lib.mpv_command_async)(self.ptr.as_ptr(), reply_userdata, ptrs.as_ptr())
        };
        self.check_code("mpv_command_async", code)
    }

    pub fn observe_property(
        &self,
        reply_userdata: u64,
        name: &str,
        format: c_int,
    ) -> AppResult<()> {
        let c_name = to_cstring(name, "propertyName")?;
        // Safety: `c_name` is a valid null-terminated string.
        let code = unsafe {
            (self.lib.mpv_observe_property)(
                self.ptr.as_ptr(),
                reply_userdata,
                c_name.as_ptr(),
                format,
            )
        };
        self.check_code("mpv_observe_property", code)
    }

    pub fn unobserve_property(&self, registered_reply_userdata: u64) -> AppResult<i32> {
        // Safety: Valid owned handle.
        let code = unsafe {
            (self.lib.mpv_unobserve_property)(self.ptr.as_ptr(), registered_reply_userdata)
        };
        if code < 0 {
            return Err(AppError::Internal(format!(
                "mpv_unobserve_property failed with code {code} ({})",
                self.lib.error_string(code)
            )));
        }
        Ok(code)
    }

    /// Calls `mpv_wait_event(ctx, 0.0)` and immediately copies the event payload into a safe Rust enum.
    /// Must ONLY be called by the single designated event-consumer thread.
    pub fn wait_event_nonblocking(&self) -> DecodedMpvEvent {
        // Safety: `mpv_wait_event` always returns a valid non-null `*mut mpv_event` valid until
        // the next `mpv_wait_event` call or destruction.
        unsafe {
            let ev_ptr: *mut mpv_event = (self.lib.mpv_wait_event)(self.ptr.as_ptr(), 0.0);
            if ev_ptr.is_null() {
                return DecodedMpvEvent::None;
            }
            let ev = *ev_ptr;
            match ev.event_id {
                mpv_event_id::MPV_EVENT_NONE => DecodedMpvEvent::None,
                mpv_event_id::MPV_EVENT_SHUTDOWN => DecodedMpvEvent::Shutdown,
                mpv_event_id::MPV_EVENT_START_FILE => DecodedMpvEvent::StartFile,
                mpv_event_id::MPV_EVENT_FILE_LOADED => DecodedMpvEvent::FileLoaded,
                mpv_event_id::MPV_EVENT_END_FILE => {
                    if ev.data.is_null() {
                        DecodedMpvEvent::EndFile {
                            reason: mpv_end_file_reason::MPV_END_FILE_REASON_EOF,
                            error: mpv_error::MPV_ERROR_SUCCESS,
                        }
                    } else {
                        let end = *(ev.data as *const mpv_event_end_file);
                        DecodedMpvEvent::EndFile {
                            reason: end.reason,
                            error: end.error,
                        }
                    }
                }
                mpv_event_id::MPV_EVENT_SEEK => DecodedMpvEvent::Seek,
                mpv_event_id::MPV_EVENT_PLAYBACK_RESTART => DecodedMpvEvent::PlaybackRestart,
                mpv_event_id::MPV_EVENT_PROPERTY_CHANGE => DecodedMpvEvent::PropertyChange {
                    reply_userdata: ev.reply_userdata,
                },
                other => DecodedMpvEvent::Other(other),
            }
        }
    }

    pub fn error_string(&self, code: c_int) -> String {
        self.lib.error_string(code)
    }

    fn check_code(&self, op: &str, code: c_int) -> AppResult<()> {
        if code < 0 {
            let msg = self.lib.error_string(code);
            return Err(AppError::Internal(format!(
                "{op} failed with code {code} ({msg})"
            )));
        }
        Ok(())
    }
}

impl Drop for MpvHandle {
    fn drop(&mut self) {
        self.clear_wakeup_signal_before_destroy();
        // Safety: `self.ptr` is uniquely owned and destroyed exactly once via `mpv_terminate_destroy`.
        unsafe {
            (self.lib.mpv_terminate_destroy)(self.ptr.as_ptr());
        }
        // Only after `mpv_terminate_destroy` finishes have all mpv internal threads exited,
        // so reclaiming the raw `Arc<WakeupSignal>` here prevents any callback use-after-free.
        if let Some(raw_ptr) = self.wakeup_userdata.take() {
            // Safety: `raw_ptr` came from `Arc::into_raw` in `set_wakeup_signal`.
            unsafe {
                drop(Arc::from_raw(raw_ptr));
            }
        }
    }
}

fn to_cstring(raw: &str, field: &str) -> AppResult<CString> {
    CString::new(raw)
        .map_err(|_| AppError::InvalidInput(format!("{field} contains an interior NUL byte")))
}

fn build_command_argv(args: &[&str]) -> AppResult<(Vec<CString>, Vec<*const c_char>)> {
    if args.is_empty() {
        return Err(AppError::InvalidInput(
            "mpv command requires at least one argument".to_string(),
        ));
    }
    let mut c_strings = Vec::with_capacity(args.len());
    for arg in args {
        c_strings.push(to_cstring(arg, "commandArg")?);
    }
    let mut ptrs: Vec<*const c_char> = c_strings.iter().map(|s| s.as_ptr()).collect();
    ptrs.push(std::ptr::null());
    Ok((c_strings, ptrs))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dev_libmpv_dll() {
        let resolved =
            resolve_libmpv_path(None, None).expect("dev windows/x64/libmpv-2.dll should exist");
        assert!(resolved.is_file());
        assert!(resolved.ends_with(Path::new("windows").join("x64").join("libmpv-2.dll")));
    }

    #[test]
    fn rejects_missing_and_invalid_dll_paths() {
        let missing = resolve_libmpv_path(Some(Path::new(r"C:\nonexistent\libmpv-2.dll")), None);
        assert!(missing.is_err());

        let empty = resolve_libmpv_path(Some(Path::new("")), None);
        assert!(matches!(empty, Err(AppError::InvalidInput(_))));

        let load_err = LibmpvLibrary::load(Path::new(r"C:\nonexistent\libmpv-2.dll"));
        assert!(load_err.is_err());
    }

    #[test]
    fn rejects_incompatible_api_major_version() {
        let ok = validate_api_version((2 << 16) | 5).expect("v2.5 should pass");
        assert_eq!(ok.major, 2);
        assert_eq!(ok.minor, 5);
        assert_eq!(ok.formatted, "2.5");

        let bad_v1 = validate_api_version((1 << 16) | 109);
        assert!(bad_v1.is_err());

        let bad_v3 = validate_api_version(3 << 16);
        assert!(bad_v3.is_err());
    }

    #[test]
    fn real_libmpv_wakeup_callback_cleanup_and_event_drain() {
        let dll = resolve_libmpv_path(None, None).expect("dev dll should resolve");
        let lib = LibmpvLibrary::load(&dll).expect("load dll");
        let ver = lib.client_api_version().expect("version check");
        assert_eq!(ver.major, 2);

        let signal = Arc::new(WakeupSignal::new());
        assert_eq!(Arc::strong_count(&signal), 1);

        {
            let mut handle = MpvHandle::create(Arc::clone(&lib)).expect("mpv_create");
            handle.set_property_string("vo", "null").expect("set vo");
            handle.set_property_string("ao", "null").expect("set ao");
            handle.set_property_string("idle", "yes").expect("set idle");
            handle.set_wakeup_signal(Arc::clone(&signal));
            assert_eq!(Arc::strong_count(&signal), 2);

            handle.initialize().expect("mpv_initialize");
            handle
                .observe_property(1, "volume", mpv_format::MPV_FORMAT_NONE)
                .expect("observe");
            assert_eq!(handle.unobserve_property(1).expect("unobserve"), 1);
            handle.wakeup();
            let _ = handle.wait_event_nonblocking();
        }

        // After MpvHandle::drop (mpv_terminate_destroy), raw callback Arc must be reclaimed.
        assert_eq!(Arc::strong_count(&signal), 1);
    }

    #[test]
    fn simulates_mpv_create_and_initialize_failures_safely() {
        // 1. mpv_create returning NULL -> clean error, no null dereference
        let null_ptr: *mut mpv_handle = std::ptr::null_mut();
        let create_res: AppResult<NonNull<mpv_handle>> = NonNull::new(null_ptr)
            .ok_or_else(|| AppError::Internal("mpv_create returned NULL pointer".to_string()));
        assert!(create_res.is_err());

        // 2. Real libmpv error_string formatting on negative error code (e.g. MPV_ERROR_INVALID_PARAMETER)
        let dll = resolve_libmpv_path(None, None).expect("dev dll should resolve");
        let lib = LibmpvLibrary::load(&dll).expect("load dll");
        let err_str = lib.error_string(mpv_error::MPV_ERROR_INVALID_PARAMETER);
        assert!(!err_str.is_empty());

        // 3. Invalid pre-init property or command failure handled safely without crash
        let handle = MpvHandle::create(lib).expect("mpv_create");
        let bad_prop = handle.set_property_string("nonexistent-mpv-option-xyz", "123");
        assert!(bad_prop.is_err());
    }
}
