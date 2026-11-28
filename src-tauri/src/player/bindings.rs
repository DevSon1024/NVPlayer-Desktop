#![allow(non_camel_case_types)]

use std::os::raw::{c_char, c_int, c_ulong, c_void};

/// Opaque client context from `windows/x64/include/mpv/client.h`.
#[repr(C)]
pub struct mpv_handle {
    _private: [u8; 0],
}

/// Error codes from `enum mpv_error` in `client.h`.
pub mod mpv_error {
    use std::os::raw::c_int;

    pub const MPV_ERROR_SUCCESS: c_int = 0;
    pub const MPV_ERROR_EVENT_QUEUE_FULL: c_int = -1;
    pub const MPV_ERROR_NOMEM: c_int = -2;
    pub const MPV_ERROR_UNINITIALIZED: c_int = -3;
    pub const MPV_ERROR_INVALID_PARAMETER: c_int = -4;
    pub const MPV_ERROR_OPTION_NOT_FOUND: c_int = -5;
    pub const MPV_ERROR_OPTION_FORMAT: c_int = -6;
    pub const MPV_ERROR_OPTION_ERROR: c_int = -7;
    pub const MPV_ERROR_PROPERTY_NOT_FOUND: c_int = -8;
    pub const MPV_ERROR_PROPERTY_FORMAT: c_int = -9;
    pub const MPV_ERROR_PROPERTY_UNAVAILABLE: c_int = -10;
    pub const MPV_ERROR_PROPERTY_ERROR: c_int = -11;
    pub const MPV_ERROR_COMMAND: c_int = -12;
    pub const MPV_ERROR_LOADING_FAILED: c_int = -13;
    pub const MPV_ERROR_AO_INIT_FAILED: c_int = -14;
    pub const MPV_ERROR_VO_INIT_FAILED: c_int = -15;
    pub const MPV_ERROR_NOTHING_TO_PLAY: c_int = -16;
    pub const MPV_ERROR_UNKNOWN_FORMAT: c_int = -17;
    pub const MPV_ERROR_UNSUPPORTED: c_int = -18;
    pub const MPV_ERROR_NOT_IMPLEMENTED: c_int = -19;
    pub const MPV_ERROR_GENERIC: c_int = -20;
}

/// Property/option data formats from `enum mpv_format` in `client.h`.
pub mod mpv_format {
    use std::os::raw::c_int;

    pub const MPV_FORMAT_NONE: c_int = 0;
    pub const MPV_FORMAT_STRING: c_int = 1;
    pub const MPV_FORMAT_OSD_STRING: c_int = 2;
    pub const MPV_FORMAT_FLAG: c_int = 3;
    pub const MPV_FORMAT_INT64: c_int = 4;
    pub const MPV_FORMAT_DOUBLE: c_int = 5;
    pub const MPV_FORMAT_NODE: c_int = 6;
    pub const MPV_FORMAT_NODE_ARRAY: c_int = 7;
    pub const MPV_FORMAT_NODE_MAP: c_int = 8;
    pub const MPV_FORMAT_BYTE_ARRAY: c_int = 9;
}

/// Event identifiers from `enum mpv_event_id` in `client.h`.
pub mod mpv_event_id {
    use std::os::raw::c_int;

    pub const MPV_EVENT_NONE: c_int = 0;
    pub const MPV_EVENT_SHUTDOWN: c_int = 1;
    pub const MPV_EVENT_LOG_MESSAGE: c_int = 2;
    pub const MPV_EVENT_GET_PROPERTY_REPLY: c_int = 3;
    pub const MPV_EVENT_SET_PROPERTY_REPLY: c_int = 4;
    pub const MPV_EVENT_COMMAND_REPLY: c_int = 5;
    pub const MPV_EVENT_START_FILE: c_int = 6;
    pub const MPV_EVENT_END_FILE: c_int = 7;
    pub const MPV_EVENT_FILE_LOADED: c_int = 8;
    pub const MPV_EVENT_IDLE: c_int = 11;
    pub const MPV_EVENT_TICK: c_int = 14;
    pub const MPV_EVENT_CLIENT_MESSAGE: c_int = 16;
    pub const MPV_EVENT_VIDEO_RECONFIG: c_int = 17;
    pub const MPV_EVENT_AUDIO_RECONFIG: c_int = 18;
    pub const MPV_EVENT_SEEK: c_int = 20;
    pub const MPV_EVENT_PLAYBACK_RESTART: c_int = 21;
    pub const MPV_EVENT_PROPERTY_CHANGE: c_int = 22;
    pub const MPV_EVENT_QUEUE_OVERFLOW: c_int = 24;
    pub const MPV_EVENT_HOOK: c_int = 25;
}

/// End-file reasons from `enum mpv_end_file_reason` in `client.h`.
pub mod mpv_end_file_reason {
    use std::os::raw::c_int;

    pub const MPV_END_FILE_REASON_EOF: c_int = 0;
    pub const MPV_END_FILE_REASON_STOP: c_int = 2;
    pub const MPV_END_FILE_REASON_QUIT: c_int = 3;
    pub const MPV_END_FILE_REASON_ERROR: c_int = 4;
    pub const MPV_END_FILE_REASON_REDIRECT: c_int = 5;
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct mpv_event {
    pub event_id: c_int,
    pub error: c_int,
    pub reply_userdata: u64,
    pub data: *mut c_void,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct mpv_event_property {
    pub name: *const c_char,
    pub format: c_int,
    pub data: *mut c_void,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct mpv_event_start_file {
    pub playlist_entry_id: i64,
}

#[repr(C)]
#[derive(Debug, Copy, Clone)]
pub struct mpv_event_end_file {
    pub reason: c_int,
    pub error: c_int,
    pub playlist_entry_id: i64,
    pub playlist_insert_id: i64,
    pub playlist_insert_num_entries: c_int,
}

pub type MpvWakeupCallback = unsafe extern "C" fn(d: *mut c_void);

pub type MpvClientApiVersionFn = unsafe extern "C" fn() -> c_ulong;
pub type MpvErrorStringFn = unsafe extern "C" fn(error: c_int) -> *const c_char;
pub type MpvFreeFn = unsafe extern "C" fn(data: *mut c_void);
pub type MpvCreateFn = unsafe extern "C" fn() -> *mut mpv_handle;
pub type MpvInitializeFn = unsafe extern "C" fn(ctx: *mut mpv_handle) -> c_int;
pub type MpvTerminateDestroyFn = unsafe extern "C" fn(ctx: *mut mpv_handle);
pub type MpvCommandFn =
    unsafe extern "C" fn(ctx: *mut mpv_handle, args: *const *const c_char) -> c_int;
pub type MpvCommandAsyncFn = unsafe extern "C" fn(
    ctx: *mut mpv_handle,
    reply_userdata: u64,
    args: *const *const c_char,
) -> c_int;
pub type MpvSetPropertyFn = unsafe extern "C" fn(
    ctx: *mut mpv_handle,
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
) -> c_int;
pub type MpvSetPropertyStringFn =
    unsafe extern "C" fn(ctx: *mut mpv_handle, name: *const c_char, data: *const c_char) -> c_int;
pub type MpvGetPropertyFn = unsafe extern "C" fn(
    ctx: *mut mpv_handle,
    name: *const c_char,
    format: c_int,
    data: *mut c_void,
) -> c_int;
pub type MpvGetPropertyStringFn =
    unsafe extern "C" fn(ctx: *mut mpv_handle, name: *const c_char) -> *mut c_char;
pub type MpvObservePropertyFn = unsafe extern "C" fn(
    mpv: *mut mpv_handle,
    reply_userdata: u64,
    name: *const c_char,
    format: c_int,
) -> c_int;
pub type MpvUnobservePropertyFn =
    unsafe extern "C" fn(mpv: *mut mpv_handle, registered_reply_userdata: u64) -> c_int;
pub type MpvWaitEventFn =
    unsafe extern "C" fn(ctx: *mut mpv_handle, timeout: f64) -> *mut mpv_event;
pub type MpvWakeupFn = unsafe extern "C" fn(ctx: *mut mpv_handle);
pub type MpvSetWakeupCallbackFn =
    unsafe extern "C" fn(ctx: *mut mpv_handle, cb: Option<MpvWakeupCallback>, d: *mut c_void);

#[cfg(test)]
mod tests {
    use super::*;
    use std::mem::{align_of, size_of};

    #[test]
    fn verify_x64_c_struct_layouts() {
        // On Windows x64 (LLP64): c_int=4, c_int=4, uint64_t=8, void*=8 -> 24 bytes
        assert_eq!(size_of::<mpv_event>(), 24);
        assert_eq!(align_of::<mpv_event>(), 8);
        // mpv_event_end_file: c_int(4)+c_int(4)+i64(8)+i64(8)+c_int(4)+pad(4) = 32 bytes
        assert_eq!(size_of::<mpv_event_end_file>(), 32);
        assert_eq!(align_of::<mpv_event_end_file>(), 8);
        // mpv_event_property: ptr(8)+c_int(4)+pad(4)+ptr(8) = 24 bytes
        assert_eq!(size_of::<mpv_event_property>(), 24);
        assert_eq!(size_of::<mpv_event_start_file>(), 8);
    }
}
