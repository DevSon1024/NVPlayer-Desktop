#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicI64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use nosved_player_desktop_lib::app::state::AppState;
use nosved_player_desktop_lib::windows::dialogs::{pick_files_with_hwnd, pick_folder_with_hwnd};
use nosved_player_desktop_lib::db::MediaRecord;
use nosved_player_desktop_lib::library::scanner::{list_explorer_directory, scan_library_roots};
use nosved_player_desktop_lib::library::{LibrarySnapshot, LiveVideoEntry};
use nosved_player_desktop_lib::metadata::{
    compute_media_thumbnail_key, resolve_thumbnail_path, ThumbnailStrategy,
};
use nosved_player_desktop_lib::player::state::MediaPlaybackState;
use nosved_player_desktop_lib::windows::WindowSurfaceBounds;
use slint::{
    ComponentHandle, Model, ModelRc, PhysicalPosition, Rgba8Pixel, SharedPixelBuffer, Timer,
    TimerMode, VecModel,
};

slint::include_modules!();

const SPEED_STEPS: [f64; 8] = [0.25, 0.5, 0.75, 1.0, 1.25, 1.5, 1.75, 2.0];

#[cfg(windows)]
fn extract_win32_hwnd(window: &slint::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    let handle = window.window_handle();
    if let Ok(win_handle) = handle.window_handle() {
        if let RawWindowHandle::Win32(h) = win_handle.as_raw() {
            return Some(h.hwnd.get());
        }
    }
    None
}

fn format_time(seconds: f64) -> String {
    if !seconds.is_finite() || seconds < 0.0 {
        return "00:00".to_string();
    }
    let total = seconds.floor() as u64;
    let hrs = total / 3600;
    let mins = (total % 3600) / 60;
    let secs = total % 60;
    if hrs > 0 {
        format!("{hrs}:{mins:02}:{secs:02}")
    } else {
        format!("{mins:02}:{secs:02}")
    }
}

fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.1} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn downscale_thumbnail_rgba(path: &Path, dst_w: u32, dst_h: u32) -> Option<SharedPixelBuffer<Rgba8Pixel>> {
    let img = slint::Image::load_from_path(path).ok()?;
    let src = img.to_rgba8()?;
    let src_w = src.width();
    let src_h = src.height();
    if src_w == 0 || src_h == 0 {
        return None;
    }
    if src_w <= dst_w && src_h <= dst_h {
        return Some(src);
    }
    let src_bytes = src.as_bytes();
    let mut dst_bytes = vec![0u8; (dst_w * dst_h * 4) as usize];
    for y in 0..dst_h {
        let sy = ((y as u64 * src_h as u64) / dst_h as u64).min((src_h - 1) as u64) as usize;
        for x in 0..dst_w {
            let sx = ((x as u64 * src_w as u64) / dst_w as u64).min((src_w - 1) as u64) as usize;
            let si = (sy * src_w as usize + sx) * 4;
            let di = ((y * dst_w + x) * 4) as usize;
            dst_bytes[di..di + 4].copy_from_slice(&src_bytes[si..si + 4]);
        }
    }
    Some(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &dst_bytes,
        dst_w,
        dst_h,
    ))
}

fn thumb_cache(
) -> &'static Mutex<nosved_player_desktop_lib::ui_bridge::library_bridge::LruThumbnailCache> {
    static CACHE: std::sync::OnceLock<
        Mutex<nosved_player_desktop_lib::ui_bridge::library_bridge::LruThumbnailCache>,
    > = std::sync::OnceLock::new();
    CACHE.get_or_init(|| {
        Mutex::new(
            nosved_player_desktop_lib::ui_bridge::library_bridge::LruThumbnailCache::new(
                nosved_player_desktop_lib::ui_bridge::library_bridge::DEFAULT_THUMB_CACHE_CAPACITY,
            ),
        )
    })
}

fn opened_folder_state() -> &'static Mutex<Option<String>> {
    static OPENED: std::sync::OnceLock<Mutex<Option<String>>> = std::sync::OnceLock::new();
    OPENED.get_or_init(|| Mutex::new(None))
}

fn spawn_thumbnail_batch(
    ui_weak: slint::Weak<MainWindow>,
    jobs: Vec<(String, PathBuf)>,
    target: &'static str,
) {
    if jobs.is_empty() {
        return;
    }
    std::thread::spawn(move || {
        for (video_path, thumb_path) in jobs {
            let key = thumb_path.to_string_lossy().to_string();
            let cached = thumb_cache().lock().ok().and_then(|mut c| c.get(&key));
            let buf_opt = if let Some(b) = cached {
                Some(b)
            } else if let Some(b) = downscale_thumbnail_rgba(&thumb_path, 320, 180) {
                if let Ok(mut c) = thumb_cache().lock() {
                    c.insert(key, b.clone());
                }
                Some(b)
            } else {
                None
            };
            if let Some(buf) = buf_opt {
                let ui_w = ui_weak.clone();
                let vp = video_path.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = ui_w.upgrade() {
                        let img = slint::Image::from_rgba8(buf);
                        match target {
                            "continue" => {
                                let mut item = app.get_continue_item();
                                if item.path.as_str() == vp {
                                    item.thumbnail = img;
                                    item.has_thumbnail = true;
                                    app.set_continue_item(item);
                                }
                            }
                            "recent" => {
                                let model = app.get_recent_videos();
                                for i in 0..model.row_count() {
                                    if let Some(mut row) = model.row_data(i) {
                                        if row.path.as_str() == vp {
                                            row.thumbnail = img.clone();
                                            row.has_thumbnail = true;
                                            model.set_row_data(i, row);
                                        }
                                    }
                                }
                            }
                            _ => {
                                let model = app.get_library_videos();
                                for i in 0..model.row_count() {
                                    if let Some(mut row) = model.row_data(i) {
                                        if row.path.as_str() == vp {
                                            row.thumbnail = img.clone();
                                            row.has_thumbnail = true;
                                            model.set_row_data(i, row);
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            }
        }
    });
}

fn video_entry_to_slint(v: &LiveVideoEntry) -> VideoItemData {
    let dur_text = v.duration.filter(|&d| d > 0.0).map(format_time).unwrap_or_default();
    let res_text = match (v.width, v.height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => format!("{h}p"),
        _ => String::new(),
    };
    let codec_text = v.video_codec.clone().unwrap_or_default();
    let mut parts = Vec::new();
    let parent_name = Path::new(&v.parent_dir)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(&v.parent_dir);
    parts.push(parent_name.to_string());
    parts.push(format_bytes(v.file_size));
    if !res_text.is_empty() {
        parts.push(res_text.clone());
    }
    if !codec_text.is_empty() {
        parts.push(codec_text);
    }

    let progress = match (v.position, v.duration) {
        (Some(pos), Some(dur)) if dur > 0.0 && pos > 0.5 => (pos / dur).clamp(0.0, 1.0) as f32,
        _ => 0.0,
    };

    let badge = if v.is_watched {
        "WATCHED"
    } else if v.position.unwrap_or(0.0) > 1.0 {
        "IN PROGRESS"
    } else {
        "NEW"
    };

    VideoItemData {
        path: v.path.clone().into(),
        title: v.name.clone().into(),
        subtitle: parts.join(" · ").into(),
        duration_text: dur_text.into(),
        resolution_text: res_text.into(),
        size_text: format_bytes(v.file_size).into(),
        badge_text: badge.into(),
        progress,
        resume_pos: v.position.unwrap_or(0.0) as f32,
        thumbnail: slint::Image::default(),
        has_thumbnail: false,
    }
}

fn media_record_to_slint(m: &MediaRecord) -> VideoItemData {
    let dur_text = m.duration.filter(|&d| d > 0.0).map(format_time).unwrap_or_default();
    let res_text = match (m.video_width, m.video_height) {
        (Some(w), Some(h)) if w > 0 && h > 0 => format!("{h}p"),
        _ => String::new(),
    };
    let mut parts = Vec::new();
    if let Some(sz) = m.file_size {
        if sz > 0 {
            parts.push(format_bytes(sz as u64));
        }
    }
    if !res_text.is_empty() {
        parts.push(res_text.clone());
    }
    if let Some(ref c) = m.video_codec {
        if !c.is_empty() {
            parts.push(c.clone());
        }
    }

    let progress = match (m.last_position, m.duration) {
        (Some(pos), Some(dur)) if dur > 0.0 && pos > 0.5 => (pos / dur).clamp(0.0, 1.0) as f32,
        _ => 0.0,
    };

    VideoItemData {
        path: m.file_path.clone().into(),
        title: m.file_name.clone().into(),
        subtitle: parts.join(" · ").into(),
        duration_text: dur_text.into(),
        resolution_text: res_text.into(),
        size_text: m
            .file_size
            .map(|s| format_bytes(s.max(0) as u64))
            .unwrap_or_default()
            .into(),
        badge_text: "".into(),
        progress,
        resume_pos: m.last_position.unwrap_or(0.0) as f32,
        thumbnail: slint::Image::default(),
        has_thumbnail: false,
    }
}

fn refresh_playlists_ui(ui: &MainWindow, state: &AppState) {
    if let Ok(lists) = state.database().get_playlists() {
        ui.set_playlist_count(lists.len() as i32);
        let mapped: Vec<PlaylistData> = lists
            .iter()
            .map(|p| PlaylistData {
                id: p.id.clone().into(),
                name: p.name.clone().into(),
                count_text: format!("{} item(s)", p.item_count).into(),
                item_count: p.item_count as i32,
            })
            .collect();
        ui.set_playlists_list(ModelRc::new(VecModel::from(mapped)));
    }
    let sel_id = ui.get_selected_playlist_id().to_string();
    if !sel_id.is_empty() {
        if let Ok(Some(details)) = state.database().get_playlist_with_items(&sel_id) {
            ui.set_selected_playlist_name(details.playlist.name.into());
            let items: Vec<VideoItemData> = details
                .items
                .iter()
                .map(|it| media_record_to_slint(&it.media))
                .collect();
            ui.set_selected_playlist_items(ModelRc::new(VecModel::from(items)));
        }
    }
}

fn refresh_tracks_ui(ui: &MainWindow, state: &AppState) {
    if let Ok(tracks) = state.player().get_tracks() {
        let audio: Vec<TrackItemData> = tracks
            .audio_tracks
            .iter()
            .map(|t| {
                let id_str = t.id.to_string();
                TrackItemData {
                    id: id_str.clone().into(),
                    label: t
                        .title
                        .clone()
                        .or_else(|| t.lang.clone())
                        .unwrap_or_else(|| format!("Audio #{id_str}"))
                        .into(),
                    detail: t.lang.clone().unwrap_or_default().into(),
                    selected: t.selected,
                }
            })
            .collect();
        let subs: Vec<TrackItemData> = tracks
            .subtitle_tracks
            .iter()
            .map(|t| {
                let id_str = t.id.to_string();
                TrackItemData {
                    id: id_str.clone().into(),
                    label: t
                        .title
                        .clone()
                        .or_else(|| t.lang.clone())
                        .unwrap_or_else(|| format!("Subtitle #{id_str}"))
                        .into(),
                    detail: t.lang.clone().unwrap_or_default().into(),
                    selected: t.selected,
                }
            })
            .collect();
        ui.set_audio_tracks(ModelRc::new(VecModel::from(audio)));
        ui.set_subtitle_tracks(ModelRc::new(VecModel::from(subs)));
    }
}

fn sync_video_modal_occlusion(ui: &MainWindow, state: &AppState) {
    let any_modal = ui.get_show_open_url()
        || ui.get_show_audio_sub()
        || ui.get_show_media_info()
        || ui.get_show_search()
        || ui.get_show_playlist_modal()
        || ui.get_show_frame_capture()
        || ui.get_show_shortcuts_cheatsheet()
        || ui.get_show_context_menu()
        || ui.get_is_drawer_open();
    let should_show = ui.get_active_nav() == NavDestination::Player && !any_modal;
    if should_show {
        let _ = state.windows().show_video_surface();
        let bounds = compute_player_bounds(ui);
        let _ = state.windows().set_video_bounds(bounds);
    } else {
        let _ = state.windows().hide_video_surface();
    }
}

fn to_nav_view(dest: NavDestination) -> nosved_player_desktop_lib::ui_bridge::navigation::NavView {
    use nosved_player_desktop_lib::ui_bridge::navigation::NavView;
    match dest {
        NavDestination::Home => NavView::Home,
        NavDestination::Library => NavView::Library,
        NavDestination::Playlists => NavView::Playlists,
        NavDestination::Recent => NavView::Recent,
        NavDestination::Settings => NavView::Settings,
        NavDestination::Player => NavView::Player,
    }
}

fn to_nav_destination(view: nosved_player_desktop_lib::ui_bridge::navigation::NavView) -> NavDestination {
    use nosved_player_desktop_lib::ui_bridge::navigation::NavView;
    match view {
        NavView::Home => NavDestination::Home,
        NavView::Library => NavDestination::Library,
        NavView::Playlists => NavDestination::Playlists,
        NavView::Recent => NavDestination::Recent,
        NavView::Settings => NavDestination::Settings,
        NavView::Player => NavDestination::Player,
    }
}

fn apply_saved_sidebar_layout(ui: &MainWindow, state: &AppState) {
    let settings = state.database().get_all_settings().unwrap_or_default();
    let collapsed = settings
        .get("sidebarCollapsed")
        .map(|v| v == "true")
        .unwrap_or(false);
    let width = settings
        .get("sidebarWidth")
        .and_then(|v| v.parse::<f32>().ok())
        .unwrap_or(220.0)
        .clamp(116.0, 300.0);
    ui.set_sidebar_collapsed(collapsed);
    ui.set_sidebar_width(width);
}

fn sync_history_flags(
    ui: &MainWindow,
    history: &nosved_player_desktop_lib::ui_bridge::navigation::NavigationHistory,
) {
    let can_player = ui.get_has_active_media();
    ui.set_can_go_back(history.can_go_back(can_player));
    ui.set_can_go_forward(history.can_go_forward(can_player));
}

fn persist_last_visited_route(
    state: &AppState,
    entry: &nosved_player_desktop_lib::ui_bridge::navigation::NavEntry,
) {
    use nosved_player_desktop_lib::ui_bridge::navigation::{LastVisitedRoute, NavView};
    if entry.view == NavView::Player {
        return;
    }
    let settings = state.database().get_all_settings().unwrap_or_default();
    let remember = settings
        .get("rememberLastPage")
        .map(|v| v == "true")
        .unwrap_or(false);
    if !remember {
        return;
    }
    let route = LastVisitedRoute {
        view: entry.view,
        library_folder: entry.library_folder.clone(),
        playlist_id: entry.playlist_id.clone(),
        settings_tab: entry.settings_tab.clone(),
    };
    if let Ok(json) = serde_json::to_string(&route) {
        let _ = state.database().set_setting("lastVisitedRoute", &json);
    }
}

fn trigger_nav_transition(ui: &MainWindow, direction: &str) {
    if ui.get_active_nav() == NavDestination::Player {
        ui.set_nav_offset_x(0.0);
        ui.set_nav_offset_y(0.0);
        ui.set_nav_opacity(1.0);
        return;
    }
    match direction {
        "back" => {
            ui.set_nav_offset_x(-28.0);
            ui.set_nav_offset_y(0.0);
            ui.set_nav_opacity(0.45);
        }
        "forward" => {
            ui.set_nav_offset_x(28.0);
            ui.set_nav_offset_y(0.0);
            ui.set_nav_opacity(0.45);
        }
        _ => {
            ui.set_nav_offset_x(0.0);
            ui.set_nav_offset_y(8.0);
            ui.set_nav_opacity(0.78);
        }
    }
    let ui_w = ui.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, Duration::from_millis(16), move || {
        if let Some(app) = ui_w.upgrade() {
            app.set_nav_offset_x(0.0);
            app.set_nav_offset_y(0.0);
            app.set_nav_opacity(1.0);
        }
    });
}

fn apply_nav_entry(
    ui: &MainWindow,
    state: &AppState,
    history: &nosved_player_desktop_lib::ui_bridge::navigation::NavigationHistory,
    entry: &nosved_player_desktop_lib::ui_bridge::navigation::NavEntry,
) {
    use nosved_player_desktop_lib::ui_bridge::navigation::NavView;
    let dest = to_nav_destination(entry.view);
    ui.set_active_nav(dest);
    if entry.view != NavView::Player {
        let _ = state.windows().hide_video_surface();
        if entry.view == NavView::Recent {
            refresh_recent_ui(ui, state);
        } else if entry.view == NavView::Playlists {
            refresh_playlists_ui(ui, state);
        }
        persist_last_visited_route(state, entry);
    } else {
        sync_video_modal_occlusion(ui, state);
    }
    sync_history_flags(ui, history);
}

fn refresh_recent_ui(ui: &MainWindow, state: &AppState) {
    if let Ok(records) = state.database().get_recent_media(50) {
        let filtered: Vec<_> = records
            .into_iter()
            .filter(|m| {
                nosved_player_desktop_lib::app::paths::is_network_url(&m.file_path)
                    || Path::new(&m.file_path).is_file()
            })
            .collect();
        let items: Vec<VideoItemData> = filtered.iter().map(media_record_to_slint).collect();
        ui.set_recent_videos(ModelRc::new(VecModel::from(items)));

        let jobs: Vec<(String, PathBuf)> = filtered
            .iter()
            .take(20)
            .filter_map(|m| {
                let key = compute_media_thumbnail_key(
                    &m.file_path,
                    m.file_size.map(|s| s.max(0) as u64),
                    m.last_modified,
                    &ThumbnailStrategy::default(),
                );
                resolve_thumbnail_path(&key)
                    .ok()
                    .flatten()
                    .map(|p| (m.file_path.clone(), p))
            })
            .collect();
        spawn_thumbnail_batch(ui.as_weak(), jobs, "recent");
    }
}

fn refresh_shortcuts_ui(
    ui: &MainWindow,
    reg: &nosved_player_desktop_lib::ui_bridge::shortcuts::ShortcutRegistry,
) {
    use nosved_player_desktop_lib::ui_bridge::shortcuts::SHORTCUT_ACTIONS;
    let q = ui.get_settings_shortcuts_filter().trim().to_lowercase();
    let items: Vec<ShortcutItemData> = SHORTCUT_ACTIONS
        .iter()
        .filter(|def| {
            if q.is_empty() {
                return true;
            }
            let combo = reg.get(def.id).to_lowercase();
            def.label.to_lowercase().contains(&q)
                || def.category.to_lowercase().contains(&q)
                || combo.contains(&q)
        })
        .map(|def| {
            let combo = reg.get(def.id);
            ShortcutItemData {
                id: def.id.into(),
                label: def.label.into(),
                category: def.category.into(),
                combo: combo.into(),
                default_combo: def.default_combo.into(),
                scope: def.scope.as_str().into(),
                is_custom: combo != def.default_combo,
            }
        })
        .collect();
    ui.set_settings_shortcuts(ModelRc::new(VecModel::from(items)));
    ui.set_settings_shortcuts_custom_count(reg.custom_count() as i32);
}

fn apply_saved_all_settings(
    ui: &MainWindow,
    state: &AppState,
    reg: &mut nosved_player_desktop_lib::ui_bridge::shortcuts::ShortcutRegistry,
) {
    let settings = state.database().get_all_settings().unwrap_or_default();
    let get_bool = |k: &str, default: bool| -> bool {
        settings
            .get(k)
            .map(|v| v == "true")
            .unwrap_or(default)
    };
    let get_i32 = |k: &str, default: i32| -> i32 {
        settings
            .get(k)
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(default)
    };
    let get_str = |k: &str, default: &str| -> String {
        settings
            .get(k)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    };

    ui.set_settings_sidebar_width(get_i32("settingsSidebarWidth", 210).clamp(160, 280) as f32);
    ui.set_settings_dynamic_color(get_bool("dynamicColor", false));
    ui.set_settings_show_thumbnails(get_bool("showThumbnails", true));
    ui.set_settings_thumbnail_mode(get_str("thumbnailMode", "smart").into());
    ui.set_settings_thumbnail_frame_pos(get_i32("thumbnailFramePosition", 5).clamp(0, 100));
    ui.set_settings_high_contrast(get_bool("highContrast", false));
    ui.set_settings_compact_ui(get_bool("compactUi", false));
    let reduced = get_bool("reducedMotion", false);
    ui.set_settings_reduced_motion(reduced);
    ui.global::<FluentTokens>().set_reduced_motion(reduced);
    ui.set_settings_auto_play_next(get_bool("autoPlayNext", true));
    ui.set_settings_resume_prompt(get_bool("resumePlaybackPrompt", true));
    ui.set_settings_remember_last_page(get_bool("rememberLastPage", false));
    ui.set_show_hover_island(get_bool("showHoverIsland", true));
    ui.set_settings_remember_volume(get_bool("rememberVolume", true));
    ui.set_settings_seek_step(get_i32("seekStepSeconds", 10).clamp(1, 120));
    ui.set_settings_hide_controls_ms(get_i32("hideControlsTimeoutMs", 5000).clamp(1000, 30000));
    ui.set_settings_hwdec(get_str("hardwareDecoding", "d3d11va-copy,auto-copy").into());
    ui.set_settings_vo(get_str("videoOutput", "gpu").into());
    ui.set_settings_audio_norm(get_bool("audioNormalization", false));
    ui.set_settings_deinterlace(get_bool("deinterlace", false));
    ui.set_settings_custom_mpv(get_str("customMpvOptions", "").into());
    ui.set_settings_subtitles_enabled(get_bool("subtitlesEnabled", true));
    ui.set_settings_sub_font_size(get_i32("subtitleFontSize", 42).clamp(24, 64));
    ui.set_settings_sub_color(get_str("subtitleColor", "#FFFFFF").into());
    ui.set_settings_prefer_audio_lang(get_str("preferAudioLanguage", "eng").into());
    ui.set_settings_system_summary(
        format!(
            "OS: {} ({}) · UI: Pure Rust + Slint · Engine: libmpv + SQLite",
            std::env::consts::OS,
            std::env::consts::ARCH
        )
        .into(),
    );

    *reg = nosved_player_desktop_lib::ui_bridge::shortcuts::ShortcutRegistry::load_from_json(
        settings.get("shortcuts").map(|s| s.as_str()),
    );
    refresh_shortcuts_ui(ui, reg);
}

fn populate_diagnostics_ui(ui: &MainWindow, state: &AppState) {
    let mut rows = Vec::new();
    let status = state.player().get_status();
    rows.push(InfoRowData {
        label: "Runtime Architecture".into(),
        value: "Pure Rust + Slint Native (Zero WebView2)".into(),
    });
    rows.push(InfoRowData {
        label: "libmpv Lifecycle".into(),
        value: format!("{:?}", status.state).into(),
    });
    if let Some(ver) = status.api_version {
        rows.push(InfoRowData {
            label: "libmpv API Version".into(),
            value: format!("{}.{}", ver.major, ver.minor).into(),
        });
    }
    if let Ok(surf) = state.windows().video_surface_status() {
        rows.push(InfoRowData {
            label: "Win32 Video HWND".into(),
            value: format!(
                "valid={} visible={} {}x{}",
                surf.valid, surf.visible, surf.width, surf.height
            )
            .into(),
        });
    }
    rows.push(InfoRowData {
        label: "Diagnostic Log Entries".into(),
        value: state.diagnostics().entry_count().to_string().into(),
    });
    ui.set_settings_diagnostics_rows(ModelRc::new(VecModel::from(rows)));
}

fn apply_saved_library_display_settings(ui: &MainWindow, state: &AppState) {
    let settings = state.database().get_all_settings().unwrap_or_default();
    let mode = match settings.get("libraryViewMode").map(|s| s.as_str()) {
        Some("explorer") => LibraryViewMode::Explorer,
        Some("all_folders") => LibraryViewMode::AllFolders,
        _ => LibraryViewMode::AllVideos,
    };
    let is_grid = settings
        .get("libraryLayoutMode")
        .map(|s| s != "list")
        .unwrap_or(true);
    let sort_by = settings
        .get("librarySortBy")
        .map(|s| s.as_str())
        .unwrap_or("date");
    let sort_order = settings
        .get("librarySortOrder")
        .map(|s| s.as_str())
        .unwrap_or("desc");
    ui.set_library_view_mode(mode);
    ui.set_library_is_grid(is_grid);
    ui.set_library_sort_by(sort_by.into());
    ui.set_library_sort_order(sort_order.into());
}

fn apply_snapshot_to_ui(
    ui: &MainWindow,
    snap: &LibrarySnapshot,
    explorer_dir: Option<&str>,
    state: &AppState,
) {
    use nosved_player_desktop_lib::ui_bridge::library_bridge::{
        filter_all_folders, filter_live_videos, sort_all_folders, sort_live_videos,
    };

    ui.set_video_count(snap.videos.len() as i32);
    ui.set_root_folder_count(snap.roots.len() as i32);
    ui.set_library_scanning(false);

    let sort_by = ui.get_library_sort_by().to_string();
    let sort_order = ui.get_library_sort_order().to_string();
    let filter_query = ui.get_library_filter_query().to_string();
    let opened_folder = opened_folder_state().lock().ok().and_then(|g| g.clone());

    let lib_root_items: Vec<RootFolderItemData> = snap
        .roots
        .iter()
        .map(|r| RootFolderItemData {
            path: r.path.clone().into(),
            label: r.label.clone().into(),
            info_text: format!("{} video(s) · {}", r.video_count, format_bytes(r.total_size)).into(),
            online: Path::new(&r.path).is_dir(),
        })
        .collect();
    ui.set_library_root_folders(ModelRc::new(VecModel::from(lib_root_items)));

    let quick_folders: Vec<FolderItemData> = snap
        .all_folders
        .iter()
        .take(8)
        .map(|f| FolderItemData {
            path: f.path.clone().into(),
            name: f.name.clone().into(),
            subtitle: f.relative_path.clone().into(),
            count_text: format!("{} video(s)", f.video_count).into(),
            size_text: format_bytes(f.total_size).into(),
            is_root: f.parent_path == f.root_path,
            thumbnail: slint::Image::default(),
            has_thumbnail: false,
        })
        .collect();
    ui.set_home_quick_folders(ModelRc::new(VecModel::from(quick_folders)));

    let mode = ui.get_library_view_mode();
    let mut active_thumb_jobs: Vec<(String, PathBuf)> = Vec::new();
    match mode {
        LibraryViewMode::AllVideos => {
            ui.set_library_opened_folder_title("".into());
            ui.set_library_explorer_path("".into());
            let mut sorted = snap.videos.clone();
            sort_live_videos(&mut sorted, &sort_by, &sort_order);
            let filtered = filter_live_videos(&sorted, &filter_query);
            active_thumb_jobs = filtered
                .iter()
                .filter_map(|v| {
                    v.thumbnail_path
                        .as_deref()
                        .map(|tp| (v.path.clone(), PathBuf::from(tp)))
                })
                .collect();
            let items: Vec<VideoItemData> =
                filtered.into_iter().map(video_entry_to_slint).collect();
            ui.set_library_videos(ModelRc::new(VecModel::from(items)));
            ui.set_library_folders(ModelRc::new(VecModel::default()));
            ui.set_library_breadcrumbs(ModelRc::new(VecModel::default()));
        }
        LibraryViewMode::AllFolders => {
            ui.set_library_explorer_path("".into());
            if let Some(folder_path) = opened_folder {
                let folder_title = snap
                    .all_folders
                    .iter()
                    .find(|f| f.path == folder_path)
                    .map(|f| f.name.clone())
                    .unwrap_or_else(|| {
                        Path::new(&folder_path)
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(&folder_path)
                            .to_string()
                    });
                ui.set_library_opened_folder_title(folder_title.into());
                let mut folder_videos: Vec<LiveVideoEntry> = snap
                    .videos
                    .iter()
                    .filter(|v| v.parent_dir == folder_path)
                    .cloned()
                    .collect();
                sort_live_videos(&mut folder_videos, &sort_by, &sort_order);
                let filtered = filter_live_videos(&folder_videos, &filter_query);
                active_thumb_jobs = filtered
                    .iter()
                    .filter_map(|v| {
                        v.thumbnail_path
                            .as_deref()
                            .map(|tp| (v.path.clone(), PathBuf::from(tp)))
                    })
                    .collect();
                let items: Vec<VideoItemData> =
                    filtered.into_iter().map(video_entry_to_slint).collect();
                ui.set_library_videos(ModelRc::new(VecModel::from(items)));
                ui.set_library_folders(ModelRc::new(VecModel::default()));
                ui.set_library_breadcrumbs(ModelRc::new(VecModel::default()));
            } else {
                ui.set_library_opened_folder_title("".into());
                let mut sorted_folders = snap.all_folders.clone();
                sort_all_folders(&mut sorted_folders, &sort_by, &sort_order);
                let filtered_folders = filter_all_folders(&sorted_folders, &filter_query);
                let folders: Vec<FolderItemData> = filtered_folders
                    .into_iter()
                    .map(|f| FolderItemData {
                        path: f.path.clone().into(),
                        name: f.name.clone().into(),
                        subtitle: f.relative_path.clone().into(),
                        count_text: format!("{} video(s)", f.video_count).into(),
                        size_text: format_bytes(f.total_size).into(),
                        is_root: f.parent_path == f.root_path,
                        thumbnail: slint::Image::default(),
                        has_thumbnail: false,
                    })
                    .collect();
                ui.set_library_folders(ModelRc::new(VecModel::from(folders)));
                ui.set_library_videos(ModelRc::new(VecModel::default()));
                ui.set_library_breadcrumbs(ModelRc::new(VecModel::default()));
            }
        }
        LibraryViewMode::Explorer => {
            ui.set_library_opened_folder_title("".into());
            let target_dir = explorer_dir.map(|s| s.to_string()).or_else(|| {
                if snap.roots.len() == 1 {
                    Some(snap.roots[0].path.clone())
                } else {
                    None
                }
            });
            ui.set_library_explorer_path(target_dir.clone().unwrap_or_default().into());

            if let Some(dir) = target_dir {
                if let (Ok(db_roots), Ok(cache), Ok(watch)) = (
                    state.database().get_library_folders(),
                    state.database().get_video_cache_map(),
                    state.database().get_watch_history_map(),
                ) {
                    if let Ok(listing) =
                        list_explorer_directory(Some(&dir), &db_roots, &cache, &watch)
                    {
                        let folders: Vec<FolderItemData> = listing
                            .subfolders
                            .iter()
                            .map(|sf| FolderItemData {
                                path: sf.path.clone().into(),
                                name: sf.name.clone().into(),
                                subtitle: "".into(),
                                count_text: format!(
                                    "{} video(s) · {} folder(s)",
                                    sf.video_count, sf.subfolder_count
                                )
                                .into(),
                                size_text: format_bytes(sf.total_size).into(),
                                is_root: false,
                                thumbnail: slint::Image::default(),
                                has_thumbnail: false,
                            })
                            .collect();
                        let mut direct = listing.direct_videos;
                        sort_live_videos(&mut direct, &sort_by, &sort_order);
                        let filtered = filter_live_videos(&direct, &filter_query);
                        active_thumb_jobs = filtered
                            .iter()
                            .filter_map(|v| {
                                v.thumbnail_path
                                    .as_deref()
                                    .map(|tp| (v.path.clone(), PathBuf::from(tp)))
                            })
                            .collect();
                        let vids: Vec<VideoItemData> =
                            filtered.into_iter().map(video_entry_to_slint).collect();
                        let mut crumbs = Vec::new();
                        for bc in listing.breadcrumbs {
                            crumbs.push(BreadcrumbItem {
                                label: bc.label.into(),
                                path: bc.path.unwrap_or_default().into(),
                            });
                        }
                        ui.set_library_folders(ModelRc::new(VecModel::from(folders)));
                        ui.set_library_videos(ModelRc::new(VecModel::from(vids)));
                        ui.set_library_breadcrumbs(ModelRc::new(VecModel::from(crumbs)));
                    }
                }
            } else {
                let folders: Vec<FolderItemData> = snap
                    .roots
                    .iter()
                    .map(|r| FolderItemData {
                        path: r.path.clone().into(),
                        name: r.label.clone().into(),
                        subtitle: r.path.clone().into(),
                        count_text: format!("{} video(s)", r.video_count).into(),
                        size_text: format_bytes(r.total_size).into(),
                        is_root: true,
                        thumbnail: slint::Image::default(),
                        has_thumbnail: false,
                    })
                    .collect();
                ui.set_library_folders(ModelRc::new(VecModel::from(folders)));
                ui.set_library_videos(ModelRc::new(VecModel::default()));
                ui.set_library_breadcrumbs(ModelRc::new(VecModel::default()));
            }
        }
    }

    // Populate Home Continue Watching + Recent shelf
    let mut recent: Vec<&LiveVideoEntry> = snap
        .videos
        .iter()
        .filter(|v| v.last_played_at.is_some())
        .collect();
    recent.sort_by(|a, b| b.last_played_at.cmp(&a.last_played_at));

    if let Some(first_in_progress) = recent
        .iter()
        .copied()
        .find(|v| !v.is_watched && v.position.unwrap_or(0.0) > 1.0)
        .or_else(|| recent.first().copied())
    {
        ui.set_has_continue(true);
        ui.set_continue_item(video_entry_to_slint(first_in_progress));
        if let Some(ref tp) = first_in_progress.thumbnail_path {
            spawn_thumbnail_batch(
                ui.as_weak(),
                vec![(first_in_progress.path.clone(), PathBuf::from(tp))],
                "continue",
            );
        }
    } else {
        ui.set_has_continue(false);
    }

    let root_items: Vec<FolderItemData> = snap
        .roots
        .iter()
        .map(|r| FolderItemData {
            path: r.path.clone().into(),
            name: r.label.clone().into(),
            subtitle: r.path.clone().into(),
            count_text: format!("{} video(s)", r.video_count).into(),
            size_text: format_bytes(r.total_size).into(),
            is_root: true,
            thumbnail: slint::Image::default(),
            has_thumbnail: false,
        })
        .collect();
    ui.set_settings_root_folders(ModelRc::new(VecModel::from(root_items)));

    let recent_slice: Vec<&LiveVideoEntry> = recent.into_iter().take(8).collect();
    let recent_jobs: Vec<(String, PathBuf)> = recent_slice
        .iter()
        .filter_map(|v| {
            v.thumbnail_path
                .as_deref()
                .map(|tp| (v.path.clone(), PathBuf::from(tp)))
        })
        .collect();
    let recent_items: Vec<VideoItemData> = recent_slice
        .into_iter()
        .map(video_entry_to_slint)
        .collect();
    ui.set_recent_videos(ModelRc::new(VecModel::from(recent_items)));
    spawn_thumbnail_batch(ui.as_weak(), recent_jobs, "recent");
    spawn_thumbnail_batch(ui.as_weak(), active_thumb_jobs, "library");
}

fn trigger_library_scan(
    ui_weak: slint::Weak<MainWindow>,
    state: Arc<AppState>,
    cached_snapshot: Arc<Mutex<Option<LibrarySnapshot>>>,
    explorer_dir: Arc<Mutex<Option<String>>>,
) {
    if let Some(app) = ui_weak.upgrade() {
        app.set_library_scanning(true);
    }
    let state_bg = Arc::clone(&state);
    std::thread::spawn(move || {
        let db = state_bg.database();
        if let (Ok(db_roots), Ok(cache), Ok(watch)) = (
            db.get_library_folders(),
            db.get_video_cache_map(),
            db.get_watch_history_map(),
        ) {
            let _ = state_bg.library_watcher().sync_roots(&db_roots);
            let snap = scan_library_roots(&db_roots, &cache, &watch);
            let unhydrated: Vec<String> = snap
                .videos
                .iter()
                .filter(|v| !v.metadata_ready || v.thumbnail_path.is_none())
                .take(40)
                .map(|v| v.path.clone())
                .collect();
            if !unhydrated.is_empty() {
                state_bg.library_hydrator().enqueue_batch(unhydrated);
            }

            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = ui_weak.upgrade() {
                    let exp = explorer_dir.lock().ok().and_then(|g| g.clone());
                    apply_snapshot_to_ui(&app, &snap, exp.as_deref(), &state_bg);
                    if let Ok(mut guard) = cached_snapshot.lock() {
                        *guard = Some(snap);
                    }
                }
            });
        } else {
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(app) = ui_weak.upgrade() {
                    app.set_library_scanning(false);
                }
            });
        }
    });
}

fn apply_saved_theme(ui: &MainWindow, state: &AppState) {
    let settings = state.database().get_all_settings().unwrap_or_default();
    let resolved = nosved_player_desktop_lib::ui_bridge::theme::resolve_theme_state(&settings);
    nosved_player_desktop_lib::ui_bridge::theme::sync_dwm_title_bar(state, &resolved);

    ui.set_settings_theme_mode(resolved.mode_str.clone().into());
    ui.set_settings_amoled_mode(resolved.is_amoled);
    ui.set_settings_accent_preset(resolved.accent_preset.clone().into());

    let tokens = ui.global::<FluentTokens>();
    tokens.set_theme_mode(resolved.mode_str.into());
    tokens.set_accent_preset(resolved.accent_preset.into());
    tokens.set_high_contrast(resolved.high_contrast);
    tokens.set_compact_ui(resolved.compact_ui);
    if !resolved.is_effective_dark {
        tokens.set_theme(ThemeKind::Light);
    } else if resolved.is_amoled {
        tokens.set_theme(ThemeKind::Amoled);
    } else {
        tokens.set_theme(ThemeKind::Dark);
    }
}

fn compute_player_bounds(app: &MainWindow) -> WindowSurfaceBounds {
    let scale = app.window().scale_factor().max(1.0);
    if app.get_is_fullscreen() {
        let sz = app.window().size();
        WindowSurfaceBounds {
            x: 0,
            y: 0,
            width: sz.width.max(1),
            height: sz.height.max(1),
            visible: true,
        }
    } else {
        let mut x = (app.get_player_stage_x() * scale).round() as i32;
        let mut y = (app.get_player_stage_y() * scale).round() as i32;
        let mut w = (app.get_player_stage_w() * scale).round() as u32;
        let mut h = (app.get_player_stage_h() * scale).round() as u32;
        if w < 10 || h < 10 {
            let sz = app.window().size();
            let sb_w = if app.get_sidebar_collapsed() { 68.0 } else { 228.0 };
            x = (sb_w * scale).round() as i32;
            y = (48.0 * scale).round() as i32;
            w = sz.width.saturating_sub(x.max(0) as u32).max(100);
            h = sz.height.saturating_sub(((48.0 + 88.0) * scale).round() as u32).max(100);
        }
        WindowSurfaceBounds {
            x,
            y,
            width: w,
            height: h,
            visible: true,
        }
    }
}

fn ensure_native_window_attached(ui: &MainWindow, state: &Arc<AppState>) {
    if state.windows().video_hwnd() != 0 {
        return;
    }

    #[cfg(windows)]
    let main_hwnd = extract_win32_hwnd(ui.window()).unwrap_or(0);
    #[cfg(not(windows))]
    let main_hwnd = 0isize;

    if main_hwnd == 0 {
        return;
    }

    let _ = state.windows().set_parent_hwnd(main_hwnd);
    if let Ok(child_hwnd) = state.windows().create_video_surface(main_hwnd) {
        state.player().set_video_window_hwnd(Some(child_hwnd));
    }

    #[cfg(windows)]
    {
        let state_mk = Arc::clone(state);
        nosved_player_desktop_lib::windows::media_keys::install(
            main_hwnd,
            Arc::new(move |action: &str| match action {
                "play-pause" => {
                    let _ = state_mk.player().toggle_pause();
                }
                "stop" => {
                    let _ = state_mk.player().pause();
                }
                _ => {}
            }),
            true,
        );
    }

    apply_saved_theme(ui, state);
}

fn load_and_play_file(ui: &MainWindow, state: &Arc<AppState>, path: &str, start_pos: Option<f64>) {
    ensure_native_window_attached(ui, state);
    let title = Path::new(path)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or(path)
        .to_string();
    ui.set_media_title(title.into());
    ui.set_current_playing_file(path.into());
    ui.set_has_active_media(true);
    ui.set_mini_player_dismissed(false);
    ui.set_active_nav(NavDestination::Player);
    let _ = state.windows().show_video_surface();
    let bounds = compute_player_bounds(ui);
    let _ = state.windows().set_video_bounds(bounds);

    if state.player().load_media(path).is_ok() {
        if let Some(pos) = start_pos {
            if pos > 1.0 {
                let _ = state.player().seek(pos);
            }
        }
    }
}

#[cfg(windows)]
struct SingleInstanceGuard(windows_sys::Win32::Foundation::HANDLE);

#[cfg(windows)]
impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            // SAFETY: Closes the named mutex handle created by CreateMutexW.
            unsafe {
                windows_sys::Win32::Foundation::CloseHandle(self.0);
            }
        }
    }
}

#[cfg(windows)]
fn acquire_single_instance_or_focus() -> Option<SingleInstanceGuard> {
    use windows_sys::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS};
    use windows_sys::Win32::System::Threading::CreateMutexW;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        FindWindowW, IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE,
    };

    let mutex_name: Vec<u16> = "Local\\NosvedPlayerDesktop_SingleInstance\0"
        .encode_utf16()
        .collect();
    // SAFETY: Creates or opens a per-session named mutex to prevent duplicate instances.
    let handle = unsafe { CreateMutexW(std::ptr::null(), 0, mutex_name.as_ptr()) };
    if handle.is_null() {
        return Some(SingleInstanceGuard(std::ptr::null_mut()));
    }
    // SAFETY: Reads thread-local Win32 error immediately after CreateMutexW.
    if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
        let title: Vec<u16> = "Nosved Player Desktop\0".encode_utf16().collect();
        // SAFETY: Finds and restores the existing main application window.
        unsafe {
            windows_sys::Win32::Foundation::CloseHandle(handle);
            let existing_hwnd = FindWindowW(std::ptr::null(), title.as_ptr());
            if !existing_hwnd.is_null() {
                if IsIconic(existing_hwnd) != 0 {
                    let _ = ShowWindow(existing_hwnd, SW_RESTORE);
                }
                let _ = SetForegroundWindow(existing_hwnd);
            }
        }
        return None;
    }
    Some(SingleInstanceGuard(handle))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    #[cfg(windows)]
    let _instance_guard = match acquire_single_instance_or_focus() {
        Some(guard) => guard,
        None => return Ok(()),
    };

    let state = Arc::new(AppState::new());
    state.initialize()?;

    if let Ok(exe) = std::env::current_exe() {
        if let Some(exe_dir) = exe.parent() {
            state.player().set_resource_dir(exe_dir.to_path_buf());
        }
    }

    #[cfg(windows)]
    {
        let _ = nosved_player_desktop_lib::windows::file_association::register_default_player();
    }

    let ui = MainWindow::new()?;
    let overlay_slot: Rc<RefCell<Option<FullscreenOverlay>>> = Rc::new(RefCell::new(None));
    let overlay_weak_ref: Arc<Mutex<Option<slint::Weak<FullscreenOverlay>>>> =
        Arc::new(Mutex::new(None));
    // Show the window; winit realizes the Win32 HWND when ui.run() enters the event loop.
    ui.show()?;
    ensure_native_window_attached(&ui, &state);

    // libmpv initializes lazily on first load_media / load_network_stream call.
    let shortcut_reg = Rc::new(RefCell::new(
        nosved_player_desktop_lib::ui_bridge::shortcuts::ShortcutRegistry::default(),
    ));
    apply_saved_theme(&ui, &state);
    apply_saved_sidebar_layout(&ui, &state);
    apply_saved_library_display_settings(&ui, &state);
    {
        let mut reg = shortcut_reg.borrow_mut();
        apply_saved_all_settings(&ui, &state, &mut reg);
    }
    {
        let dp_status =
            nosved_player_desktop_lib::windows::file_association::get_default_player_status();
        let label = if dp_status.is_default {
            "Registered as default video player on Windows".to_string()
        } else if dp_status.registered {
            "Registered in Windows Default Apps (select Nosved in Default Apps)".to_string()
        } else {
            "Not yet registered as default video player".to_string()
        };
        ui.set_settings_default_player_status(label.into());
    }

    refresh_playlists_ui(&ui, &state);
    refresh_recent_ui(&ui, &state);

    let prev_nav = Rc::new(RefCell::new(NavDestination::Home));
    let nav_history = Rc::new(RefCell::new(
        nosved_player_desktop_lib::ui_bridge::navigation::NavigationHistory::default(),
    ));
    {
        let settings = state.database().get_all_settings().unwrap_or_default();
        let remember = settings
            .get("rememberLastPage")
            .map(|v| v == "true")
            .unwrap_or(false);
        if remember {
            if let Some(saved) =
                nosved_player_desktop_lib::ui_bridge::navigation::sanitize_last_visited_route(
                    settings.get("lastVisitedRoute").map(|s| s.as_str()),
                )
            {
                let label = nosved_player_desktop_lib::ui_bridge::navigation::build_nav_label(
                    saved.view,
                    saved.library_folder.as_deref(),
                    None,
                    saved.settings_tab.as_deref(),
                );
                let entry = nosved_player_desktop_lib::ui_bridge::navigation::NavEntry {
                    view: saved.view,
                    library_folder: saved.library_folder,
                    playlist_id: saved.playlist_id,
                    settings_tab: saved.settings_tab,
                    label,
                };
                if nav_history.borrow_mut().hydrate_initial(entry.clone()) {
                    *prev_nav.borrow_mut() = to_nav_destination(entry.view);
                    apply_nav_entry(&ui, &state, &nav_history.borrow(), &entry);
                }
            }
        }
    }
    let last_bounds = Rc::new(RefCell::new(None::<WindowSurfaceBounds>));
    let last_activity = Rc::new(RefCell::new(Instant::now()));
    let overlay_interacting = Arc::new(AtomicBool::new(false));
    let overlay_visible = Rc::new(RefCell::new(false));
    let cached_snapshot: Arc<Mutex<Option<LibrarySnapshot>>> = Arc::new(Mutex::new(None));
    let explorer_dir: Arc<Mutex<Option<String>>> = Arc::new(Mutex::new(None));
    let active_queue: Arc<Mutex<(Vec<String>, usize)>> = Arc::new(Mutex::new((Vec::new(), 0)));
    let eof_handled = Arc::new(AtomicBool::new(false));

    // Live filesystem watcher -> auto-refresh Library, Home & Recent on disk changes
    {
        let ui_w_fs = ui.as_weak();
        let st_fs = Arc::clone(&state);
        let snap_fs = Arc::clone(&cached_snapshot);
        let exp_fs = Arc::clone(&explorer_dir);
        state.library_watcher().set_emitter(Some(Arc::new(move |_ev| {
            let ui_w = ui_w_fs.clone();
            let st = Arc::clone(&st_fs);
            let snap = Arc::clone(&snap_fs);
            let exp = Arc::clone(&exp_fs);
            let _ = slint::invoke_from_event_loop(move || {
                trigger_library_scan(ui_w.clone(), Arc::clone(&st), snap, exp);
                if let Some(app) = ui_w.upgrade() {
                    refresh_recent_ui(&app, &st);
                }
            });
        })));
    }

    // Initial live library scan & deferred Win32 HWND attachment
    {
        let ui_weak_init = ui.as_weak();
        let state_init = Arc::clone(&state);
        let snap_ref = Arc::clone(&cached_snapshot);
        let exp_ref = Arc::clone(&explorer_dir);
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(app) = ui_weak_init.upgrade() {
                ensure_native_window_attached(&app, &state_init);
                // Open CLI file if passed at launch (after Win32 HWND is realized)
                for arg in std::env::args().skip(1) {
                    if arg.starts_with('-') {
                        continue;
                    }
                    if let Ok(valid) =
                        nosved_player_desktop_lib::app::paths::validate_local_path_syntax(
                            &arg, "cliFile",
                        )
                    {
                        if valid.is_file() {
                            load_and_play_file(
                                &app,
                                &state_init,
                                &valid.to_string_lossy(),
                                None,
                            );
                            break;
                        }
                    }
                }
            }
            trigger_library_scan(ui_weak_init, state_init, snap_ref, exp_ref);
        });
    }

    // Playback status emitter -> Slint UI thread
    let ui_weak_status = ui.as_weak();
    let overlay_weak_status = Arc::clone(&overlay_weak_ref);
    let state_for_db = Arc::clone(&state);
    let last_saved_pos_ms = Arc::new(AtomicI64::new(0));
    let queue_for_eof = Arc::clone(&active_queue);
    let eof_flag = Arc::clone(&eof_handled);
    state.player().set_emitters(
        Some(Arc::new(move |status| {
            let status_clone = status.clone();
            let is_ended = matches!(status.media_state, MediaPlaybackState::Ended);
            if !is_ended {
                eof_flag.store(false, Ordering::Relaxed);
            } else if !eof_flag.swap(true, Ordering::Relaxed) {
                if let Ok(mut q) = queue_for_eof.lock() {
                    if !q.0.is_empty() && q.1 + 1 < q.0.len() {
                        q.1 += 1;
                        let next_path = q.0[q.1].clone();
                        let ui_w_next = ui_weak_status.clone();
                        let st_next = Arc::clone(&state_for_db);
                        let _ = slint::invoke_from_event_loop(move || {
                            if let Some(app) = ui_w_next.upgrade() {
                                load_and_play_file(&app, &st_next, &next_path, None);
                            }
                        });
                    }
                }
            }
            if let Some(ref current_file) = status.current_file {
                if !nosved_player_desktop_lib::app::paths::is_network_url(current_file) {
                    if let Some(pos) = status.position {
                        if pos > 1.0 {
                            let now_ms = nosved_player_desktop_lib::db::current_epoch_millis();
                            let prev_ms = last_saved_pos_ms.load(Ordering::Relaxed);
                            let ended = matches!(status.media_state, MediaPlaybackState::Ended);
                            if now_ms - prev_ms > 4000 || status.paused || ended {
                                last_saved_pos_ms.store(now_ms, Ordering::Relaxed);
                                let db = Arc::clone(&state_for_db);
                                let file = current_file.clone();
                                let dur = status.duration;
                                std::thread::spawn(move || {
                                    let _ = db.database().update_playback_position(&file, pos, dur);
                                });
                            }
                        }
                    }
                }
            }

            let ui_w = ui_weak_status.clone();
            let ov_w_ref = Arc::clone(&overlay_weak_status);
            let _ = slint::invoke_from_event_loop(move || {
                let pos = status_clone.position.unwrap_or(0.0) as f32;
                let dur = status_clone.duration.unwrap_or(0.0) as f32;
                let elapsed = format_time(status_clone.position.unwrap_or(0.0));
                let dur_str = format_time(status_clone.duration.unwrap_or(0.0));
                let res = match (status_clone.video_width, status_clone.video_height) {
                    (Some(w), Some(h)) if w > 0 && h > 0 => format!("{w}x{h}"),
                    _ => String::new(),
                };
                let fps = status_clone
                    .fps
                    .filter(|f| *f > 0.0)
                    .map(|f| format!("{f:.0} FPS"))
                    .unwrap_or_default();
                let hwdec = status_clone
                    .hwdec
                    .clone()
                    .unwrap_or_default()
                    .to_uppercase();

                if let Some(app) = ui_w.upgrade() {
                    let has_media = status_clone.current_file.is_some()
                        && !matches!(status_clone.media_state, MediaPlaybackState::Idle);
                    app.set_has_active_media(has_media);
                    app.set_playback_position(pos);
                    app.set_playback_duration(dur);
                    app.set_elapsed_text(elapsed.clone().into());
                    app.set_duration_text(dur_str.clone().into());
                    app.set_mini_player_time_text(format!("{elapsed} / {dur_str}").into());
                    let prog = if dur > 0.0 { (pos / dur).clamp(0.0, 1.0) } else { 0.0 };
                    app.set_mini_player_progress(prog);
                    app.set_playback_paused(status_clone.paused);
                    app.set_playback_volume(status_clone.volume);
                    app.set_playback_muted(status_clone.muted);
                    app.set_playback_speed(status_clone.speed.unwrap_or(1.0) as f32);
                    if !res.is_empty() {
                        app.set_resolution_badge(res.clone().into());
                    }
                    if !fps.is_empty() {
                        app.set_fps_badge(fps.clone().into());
                    }
                    app.set_hwdec_badge(hwdec.clone().into());
                }
                let ov_weak = ov_w_ref.lock().ok().and_then(|g| g.clone());
                if let Some(ov) = ov_weak.and_then(|w| w.upgrade()) {
                    ov.set_position(pos);
                    ov.set_duration(dur);
                    ov.set_elapsed_text(elapsed.into());
                    ov.set_duration_text(dur_str.into());
                    ov.set_paused(status_clone.paused);
                    ov.set_muted(status_clone.muted);
                    ov.set_speed(status_clone.speed.unwrap_or(1.0) as f32);
                    if !res.is_empty() {
                        ov.set_resolution_badge(res.into());
                    }
                    if !fps.is_empty() {
                        ov.set_fps_badge(fps.into());
                    }
                    ov.set_hwdec_badge(hwdec.into());
                }
            });
        })),
        Some(Arc::new({
            let ui_w = ui.as_weak();
            move || {
                let ui_w = ui_w.clone();
                let _ = slint::invoke_from_event_loop(move || {
                    if let Some(app) = ui_w.upgrade() {
                        app.invoke_player_toggle_fullscreen();
                    }
                });
            }
        })),
    );

    // Fullscreen user activity callback
    let ov_weak_act = Arc::clone(&overlay_weak_ref);
    let ui_weak_act = ui.as_weak();
    let last_act_cb = Rc::clone(&last_activity);
    let ov_vis_act = Rc::clone(&overlay_visible);
    state.windows().set_user_active_emitter(Some(Arc::new(move || {
        let ov_w_ref = Arc::clone(&ov_weak_act);
        let ui_w = ui_weak_act.clone();
        let _ = slint::invoke_from_event_loop(move || {
            let ov_w = ov_w_ref.lock().ok().and_then(|g| g.clone());
            if let (Some(app), Some(ov)) = (ui_w.upgrade(), ov_w.and_then(|w| w.upgrade())) {
                if app.get_is_fullscreen() {
                    let scale = app.window().scale_factor();
                    let main_pos = app.window().position();
                    let main_sz = app.window().size();
                    let logical_w = (main_sz.width as f32 / scale - 24.0).clamp(320.0, 780.0);
                    ov.window()
                        .set_size(slint::LogicalSize::new(logical_w, 124.0));
                    let ov_w_px = ((logical_w * scale).round() as i32).max(1);
                    let ov_h_px = ((124.0 * scale).round() as i32).max(1);
                    let x = main_pos.x + (main_sz.width as i32 - ov_w_px) / 2;
                    let y = main_pos.y + main_sz.height as i32 - ov_h_px - (24.0 * scale) as i32;
                    ov.window().set_position(PhysicalPosition::new(x, y));
                    let _ = ov.show();
                }
            }
        });
    })));
    let _ = (&last_act_cb, &ov_vis_act);

    // Navigation, History Stack, Sidebar Persistence & Video Surface Visibility
    let state_nav = Arc::clone(&state);
    let prev_nav_cb = Rc::clone(&prev_nav);
    let nav_hist_cb = Rc::clone(&nav_history);
    let ui_w_nav_refresh = ui.as_weak();
    ui.on_navigate(move |dest| {
        let view = to_nav_view(dest);
        let label = nosved_player_desktop_lib::ui_bridge::navigation::build_nav_label(
            view, None, None, None,
        );
        let entry = nosved_player_desktop_lib::ui_bridge::navigation::NavEntry {
            view,
            library_folder: None,
            playlist_id: None,
            settings_tab: None,
            label,
        };
        let mut hist = nav_hist_cb.borrow_mut();
        let pushed = hist.navigate(entry.clone());
        if dest != NavDestination::Player {
            *prev_nav_cb.borrow_mut() = dest;
        }
        if let Some(app) = ui_w_nav_refresh.upgrade() {
            apply_nav_entry(&app, &state_nav, &hist, &entry);
            if pushed {
                trigger_nav_transition(&app, "push");
            }
        }
    });

    let ui_w_gb = ui.as_weak();
    let st_gb = Arc::clone(&state);
    let hist_gb = Rc::clone(&nav_history);
    let prev_gb = Rc::clone(&prev_nav);
    ui.on_go_back(move || {
        if let Some(app) = ui_w_gb.upgrade() {
            let can_player = app.get_has_active_media();
            let mut hist = hist_gb.borrow_mut();
            if let Some(target) = hist.go_back(can_player).cloned() {
                if target.view != nosved_player_desktop_lib::ui_bridge::navigation::NavView::Player {
                    *prev_gb.borrow_mut() = to_nav_destination(target.view);
                }
                apply_nav_entry(&app, &st_gb, &hist, &target);
                trigger_nav_transition(&app, "back");
            }
        }
    });

    let ui_w_gf = ui.as_weak();
    let st_gf = Arc::clone(&state);
    let hist_gf = Rc::clone(&nav_history);
    let prev_gf = Rc::clone(&prev_nav);
    ui.on_go_forward(move || {
        if let Some(app) = ui_w_gf.upgrade() {
            let can_player = app.get_has_active_media();
            let mut hist = hist_gf.borrow_mut();
            if let Some(target) = hist.go_forward(can_player).cloned() {
                if target.view != nosved_player_desktop_lib::ui_bridge::navigation::NavView::Player {
                    *prev_gf.borrow_mut() = to_nav_destination(target.view);
                }
                apply_nav_entry(&app, &st_gf, &hist, &target);
                trigger_nav_transition(&app, "forward");
            }
        }
    });

    // Cancelable 2-finger touchpad swipe navigation (zero idle timers)
    let swipe_ctrl = Rc::new(RefCell::new(
        nosved_player_desktop_lib::ui_bridge::swipe::SwipeNavigationController::new(),
    ));
    let swipe_settle_timer = Rc::new(Timer::default());
    let ui_w_sw = ui.as_weak();
    let hist_sw = Rc::clone(&nav_history);
    let swipe_ctrl_cb = Rc::clone(&swipe_ctrl);
    let swipe_timer_cb = Rc::clone(&swipe_settle_timer);
    ui.on_swipe_scroll_delta(move |dx, dy| {
        use nosved_player_desktop_lib::ui_bridge::swipe::{SwipeDirection, SETTLE_TIMEOUT_MS};
        let Some(app) = ui_w_sw.upgrade() else {
            return;
        };
        let blocked = app.get_is_fullscreen()
            || app.get_is_drawer_open()
            || app.get_show_open_url()
            || app.get_show_audio_sub()
            || app.get_show_media_info()
            || app.get_show_search()
            || app.get_show_playlist_modal()
            || app.get_show_frame_capture()
            || app.get_show_shortcuts_cheatsheet()
            || app.get_show_context_menu()
            || app.get_active_nav() == NavDestination::Player;
        let can_player = app.get_has_active_media();
        let (can_back, can_fwd, back_lbl, fwd_lbl) = {
            let hist = hist_sw.borrow();
            (
                hist.can_go_back(can_player),
                hist.can_go_forward(can_player),
                hist.back_entry(can_player)
                    .map(|e| e.label.clone())
                    .unwrap_or_else(|| "Previous Page".to_string()),
                hist.forward_entry(can_player)
                    .map(|e| e.label.clone())
                    .unwrap_or_else(|| "Next Page".to_string()),
            )
        };
        let now_ms = nosved_player_desktop_lib::db::current_epoch_millis() as u64;
        if let Some(vis) = swipe_ctrl_cb
            .borrow_mut()
            .feed_wheel(dx, dy, now_ms, !blocked, can_back, can_fwd)
        {
            let is_back = vis.direction != Some(SwipeDirection::Forward);
            app.set_swipe_active(vis.active);
            app.set_swipe_settling(vis.settling);
            app.set_swipe_is_back(is_back);
            app.set_swipe_progress(vis.progress);
            app.set_swipe_armed(vis.armed);
            app.set_swipe_visual_offset(vis.visual_offset);
            app.set_workspace_parallax_x(vis.parallax_x);
            app.set_swipe_label(if is_back { back_lbl } else { fwd_lbl }.into());

            if vis.active {
                let ui_w_st = app.as_weak();
                let ctrl_st = Rc::clone(&swipe_ctrl_cb);
                swipe_timer_cb.start(
                    TimerMode::SingleShot,
                    Duration::from_millis(SETTLE_TIMEOUT_MS),
                    move || {
                        let now = nosved_player_desktop_lib::db::current_epoch_millis() as u64;
                        let (committed, settled) = ctrl_st.borrow_mut().settle(now);
                        if let Some(a) = ui_w_st.upgrade() {
                            a.set_swipe_active(settled.active);
                            a.set_swipe_settling(settled.settling);
                            a.set_swipe_progress(settled.progress);
                            a.set_swipe_armed(settled.armed);
                            a.set_swipe_visual_offset(settled.visual_offset);
                            a.set_workspace_parallax_x(settled.parallax_x);
                            match committed {
                                Some(SwipeDirection::Back) => a.invoke_go_back(),
                                Some(SwipeDirection::Forward) => a.invoke_go_forward(),
                                None => {
                                    let ui_w_clr = a.as_weak();
                                    let clr_timer = Timer::default();
                                    clr_timer.start(
                                        TimerMode::SingleShot,
                                        Duration::from_millis(200),
                                        move || {
                                            if let Some(ap) = ui_w_clr.upgrade() {
                                                ap.set_swipe_settling(false);
                                            }
                                        },
                                    );
                                }
                            }
                        }
                    },
                );
            }
        }
    });

    let ui_w_sb = ui.as_weak();
    let st_sb = Arc::clone(&state);
    ui.on_toggle_sidebar(move || {
        if let Some(app) = ui_w_sb.upgrade() {
            let collapsed = app.get_sidebar_collapsed();
            let _ = st_sb
                .database()
                .set_setting("sidebarCollapsed", if collapsed { "true" } else { "false" });
        }
    });

    let st_sbl = Arc::clone(&state);
    ui.on_commit_sidebar_layout(move |collapsed, width_px| {
        let _ = st_sbl
            .database()
            .set_setting("sidebarCollapsed", if collapsed { "true" } else { "false" });
        let clamped = width_px.clamp(116.0, 300.0).round() as i32;
        let _ = st_sbl
            .database()
            .set_setting("sidebarWidth", &clamped.to_string());
    });

    // Context Menus
    let ui_w_pcm = ui.as_weak();
    ui.on_open_page_context_menu(move |mx, my| {
        if let Some(app) = ui_w_pcm.upgrade() {
            let view_str = match app.get_active_nav() {
                NavDestination::Home => "home",
                NavDestination::Library => "library",
                NavDestination::Playlists => "playlists",
                NavDestination::Recent => "recent",
                NavDestination::Settings => "settings",
                NavDestination::Player => "player",
            };
            let is_light = app.global::<FluentTokens>().get_is_light();
            let entries = nosved_player_desktop_lib::ui_bridge::context_menu::build_page_menu(
                view_str,
                app.get_has_active_media(),
                is_light,
            );
            let slint_items: Vec<ContextMenuItemData> = entries
                .into_iter()
                .map(|e| ContextMenuItemData {
                    id: e.id.into(),
                    label: e.label.into(),
                    icon_name: e.icon_name.into(),
                    shortcut: e.shortcut.into(),
                    danger: e.danger,
                    disabled: e.disabled,
                    separator: e.separator,
                    target: e.target.into(),
                })
                .collect();
            app.set_context_menu_items(ModelRc::new(VecModel::from(slint_items)));
            app.set_context_menu_x(mx);
            app.set_context_menu_y(my);
            app.set_show_context_menu(true);
        }
    });

    let ui_w_mcm = ui.as_weak();
    ui.on_open_mini_player_context_menu(move |mx, my| {
        if let Some(app) = ui_w_mcm.upgrade() {
            let entries = nosved_player_desktop_lib::ui_bridge::context_menu::build_mini_player_menu(
                app.get_playback_paused(),
                app.get_playback_muted(),
                app.get_mini_player_can_prev(),
                app.get_mini_player_can_next(),
            );
            let slint_items: Vec<ContextMenuItemData> = entries
                .into_iter()
                .map(|e| ContextMenuItemData {
                    id: e.id.into(),
                    label: e.label.into(),
                    icon_name: e.icon_name.into(),
                    shortcut: e.shortcut.into(),
                    danger: e.danger,
                    disabled: e.disabled,
                    separator: e.separator,
                    target: e.target.into(),
                })
                .collect();
            app.set_context_menu_items(ModelRc::new(VecModel::from(slint_items)));
            app.set_context_menu_x(mx);
            app.set_context_menu_y(my);
            app.set_show_context_menu(true);
        }
    });

    let ui_w_cma = ui.as_weak();
    let st_cma = Arc::clone(&state);
    ui.on_context_menu_action(move |action_id, target| {
        if let Some(app) = ui_w_cma.upgrade() {
            match action_id.as_str() {
                "open-file" => app.invoke_open_file_clicked(),
                "refresh-library" => app.invoke_refresh_library_clicked(),
                "nav-player" => app.invoke_navigate(NavDestination::Player),
                "nav-home" => app.invoke_navigate(NavDestination::Home),
                "nav-library" => app.invoke_navigate(NavDestination::Library),
                "nav-playlists" => app.invoke_navigate(NavDestination::Playlists),
                "nav-recent" => app.invoke_navigate(NavDestination::Recent),
                "nav-settings" => app.invoke_navigate(NavDestination::Settings),
                "toggle-theme" => {
                    let is_light = app.global::<FluentTokens>().get_is_light();
                    let next_mode = if is_light { "dark" } else { "light" };
                    app.invoke_settings_theme_changed(
                        next_mode.into(),
                        app.get_settings_amoled_mode(),
                    );
                }
                "toggle-fullscreen" => app.invoke_player_toggle_fullscreen(),
                "mini-toggle-play" => app.invoke_player_toggle_pause(),
                "mini-toggle-mute" => app.invoke_player_toggle_mute(),
                "mini-prev" => app.invoke_player_prev(),
                "mini-next" => app.invoke_player_next(),
                "mini-expand" => app.invoke_navigate(NavDestination::Player),
                "play-resume" => {
                    let lib_model = app.get_library_videos();
                    let mut resume_pos = 0.0f32;
                    for i in 0..lib_model.row_count() {
                        if let Some(row) = lib_model.row_data(i) {
                            if row.path == target {
                                resume_pos = row.resume_pos;
                                break;
                            }
                        }
                    }
                    app.invoke_play_video_at(target, resume_pos);
                }
                "play-start" => {
                    app.invoke_play_video_at(target, 0.0);
                }
                "reveal-explorer" => {
                    app.invoke_reveal_in_explorer(target);
                }
                "media-info" => {
                    app.invoke_open_media_info_modal();
                }
                "add-to-playlist" => {
                    let fname = Path::new(target.as_str())
                        .file_name()
                        .and_then(|n| n.to_str())
                        .unwrap_or(target.as_str())
                        .to_string();
                    app.set_playlist_modal_mode("add_to_playlist".into());
                    app.set_playlist_modal_file_path(target);
                    app.set_playlist_modal_file_name(fname.into());
                    app.set_show_playlist_modal(true);
                    app.invoke_modal_visibility_changed();
                }
                _ => {}
            }
            let _ = &st_cma;
        }
    });

    let ui_w_vcm = ui.as_weak();
    ui.on_open_video_context_menu(move |path, mx, my| {
        if let Some(app) = ui_w_vcm.upgrade() {
            let mut resume_label: Option<String> = None;
            let model = app.get_library_videos();
            for i in 0..model.row_count() {
                if let Some(row) = model.row_data(i) {
                    if row.path == path && row.resume_pos > 1.0 {
                        resume_label = Some(format!(
                            "Resume from {}",
                            format_time(row.resume_pos as f64)
                        ));
                        break;
                    }
                }
            }
            let entries = nosved_player_desktop_lib::ui_bridge::context_menu::build_video_menu(
                path.as_str(),
                resume_label.as_deref(),
            );
            let slint_items: Vec<ContextMenuItemData> = entries
                .into_iter()
                .map(|e| ContextMenuItemData {
                    id: e.id.into(),
                    label: e.label.into(),
                    icon_name: e.icon_name.into(),
                    shortcut: e.shortcut.into(),
                    danger: e.danger,
                    disabled: e.disabled,
                    separator: e.separator,
                    target: e.target.into(),
                })
                .collect();
            app.set_context_menu_items(ModelRc::new(VecModel::from(slint_items)));
            app.set_context_menu_x(mx);
            app.set_context_menu_y(my);
            app.set_show_context_menu(true);
        }
    });

    // Playlists & Recent callbacks
    let ui_w_cp = ui.as_weak();
    let st_cp = Arc::clone(&state);
    ui.on_create_playlist(move |name| {
        if let Ok(created) = st_cp.database().create_playlist(name.as_str()) {
            if let Some(app) = ui_w_cp.upgrade() {
                app.set_selected_playlist_id(created.id.into());
                refresh_playlists_ui(&app, &st_cp);
            }
        }
    });

    let ui_w_sp = ui.as_weak();
    let st_sp = Arc::clone(&state);
    ui.on_select_playlist(move |id| {
        if let Some(app) = ui_w_sp.upgrade() {
            app.set_selected_playlist_id(id);
            refresh_playlists_ui(&app, &st_sp);
        }
    });

    let ui_w_dp = ui.as_weak();
    let st_dp = Arc::clone(&state);
    ui.on_delete_playlist(move |id| {
        if st_dp.database().delete_playlist(id.as_str()).unwrap_or(false) {
            if let Some(app) = ui_w_dp.upgrade() {
                if app.get_selected_playlist_id() == id {
                    app.set_selected_playlist_id("".into());
                    app.set_selected_playlist_items(ModelRc::new(VecModel::default()));
                }
                refresh_playlists_ui(&app, &st_dp);
            }
        }
    });

    let ui_w_ap = ui.as_weak();
    let st_ap = Arc::clone(&state);
    ui.on_add_files_to_playlist(move |pid| {
        let exts = vec![
            "mp4".into(),
            "mkv".into(),
            "webm".into(),
            "avi".into(),
            "mov".into(),
            "m4v".into(),
        ];
        let owner_hwnd = ui_w_ap
            .upgrade()
            .and_then(|app| extract_win32_hwnd(app.window()))
            .unwrap_or(0);
        if let Ok(files) = pick_files_with_hwnd(
            owner_hwnd,
            Some("Add Videos to Playlist".into()),
            Some("Video Files".into()),
            Some(exts),
            Some(true),
        ) {
            if !files.is_empty() && st_ap.database().add_files_to_playlist(pid.as_str(), &files).is_ok() {
                if let Some(app) = ui_w_ap.upgrade() {
                    refresh_playlists_ui(&app, &st_ap);
                }
            }
        }
    });

    let ui_w_rp = ui.as_weak();
    let st_rp = Arc::clone(&state);
    ui.on_remove_playlist_item(move |pid, file_path| {
        if let Ok(Some(details)) = st_rp.database().get_playlist_with_items(pid.as_str()) {
            if let Some(item) = details.items.iter().find(|it| it.media.file_path == file_path.as_str()) {
                let _ = st_rp.database().remove_item_from_playlist(pid.as_str(), &item.media_id);
                if let Some(app) = ui_w_rp.upgrade() {
                    refresh_playlists_ui(&app, &st_rp);
                }
            }
        }
    });

    let ui_w_pp = ui.as_weak();
    let st_pp = Arc::clone(&state);
    let q_pp = Arc::clone(&active_queue);
    ui.on_play_playlist_item(move |path, pos, idx| {
        if let Some(app) = ui_w_pp.upgrade() {
            let pid = app.get_selected_playlist_id().to_string();
            if let Ok(Some(details)) = st_pp.database().get_playlist_with_items(&pid) {
                let paths: Vec<String> = details.items.into_iter().map(|it| it.media.file_path).collect();
                if let Ok(mut q) = q_pp.lock() {
                    *q = (paths, (idx.max(0)) as usize);
                }
            }
            let start = if pos > 1.0 { Some(pos as f64) } else { None };
            load_and_play_file(&app, &st_pp, path.as_str(), start);
        }
    });

    let ui_w_rr = ui.as_weak();
    let st_rr = Arc::clone(&state);
    ui.on_refresh_recent_clicked(move || {
        if let Some(app) = ui_w_rr.upgrade() {
            refresh_recent_ui(&app, &st_rr);
        }
    });

    let ui_w_rrec = ui.as_weak();
    let st_rrec = Arc::clone(&state);
    ui.on_remove_recent(move |path| {
        let _ = st_rrec.database().remove_watch_history(path.as_str());
        if let Some(app) = ui_w_rrec.upgrade() {
            refresh_recent_ui(&app, &st_rrec);
        }
    });

    let ui_w_crec = ui.as_weak();
    let st_crec = Arc::clone(&state);
    ui.on_clear_recent_history(move || {
        let _ = st_crec.database().clear_watch_history();
        if let Some(app) = ui_w_crec.upgrade() {
            refresh_recent_ui(&app, &st_crec);
        }
    });

    let ui_w_reord = ui.as_weak();
    let st_reord = Arc::clone(&state);
    ui.on_reorder_playlist_item(move |pid, from_idx, to_idx| {
        if let Ok(Some(details)) = st_reord.database().get_playlist_with_items(pid.as_str()) {
            let mut ids: Vec<String> = details.items.into_iter().map(|it| it.media_id).collect();
            let from = from_idx as usize;
            let to = to_idx as usize;
            if from < ids.len() && to < ids.len() && from != to {
                let moved = ids.remove(from);
                ids.insert(to, moved);
                let _ = st_reord.database().reorder_playlist_items(pid.as_str(), &ids);
                if let Some(app) = ui_w_reord.upgrade() {
                    refresh_playlists_ui(&app, &st_reord);
                }
            }
        }
    });

    let ui_w_shuf = ui.as_weak();
    let st_shuf = Arc::clone(&state);
    let q_shuf = Arc::clone(&active_queue);
    ui.on_shuffle_playlist(move |pid| {
        if let Ok(Some(details)) = st_shuf.database().get_playlist_with_items(pid.as_str()) {
            if details.items.is_empty() {
                return;
            }
            let mut items = details.items;
            let mut seed = (nosved_player_desktop_lib::db::current_epoch_millis() as u64).max(1);
            for i in (1..items.len()).rev() {
                seed ^= seed << 13;
                seed ^= seed >> 7;
                seed ^= seed << 17;
                let j = (seed as usize) % (i + 1);
                items.swap(i, j);
            }
            let ids: Vec<String> = items.iter().map(|it| it.media_id.clone()).collect();
            let _ = st_shuf.database().reorder_playlist_items(pid.as_str(), &ids);
            let paths: Vec<String> = items.iter().map(|it| it.media.file_path.clone()).collect();
            let first = paths.first().cloned();
            if let Ok(mut q) = q_shuf.lock() {
                *q = (paths, 0);
            }
            if let Some(app) = ui_w_shuf.upgrade() {
                refresh_playlists_ui(&app, &st_shuf);
                if let Some(first_path) = first {
                    load_and_play_file(&app, &st_shuf, &first_path, None);
                }
            }
        }
    });

    // Queue Prev / Next
    let ui_w_prev = ui.as_weak();
    let st_prev = Arc::clone(&state);
    let q_prev = Arc::clone(&active_queue);
    ui.on_player_prev(move || {
        if let Ok(mut q) = q_prev.lock() {
            if !q.0.is_empty() && q.1 > 0 {
                q.1 -= 1;
                let path = q.0[q.1].clone();
                if let Some(app) = ui_w_prev.upgrade() {
                    load_and_play_file(&app, &st_prev, &path, None);
                }
            }
        }
    });

    let ui_w_next = ui.as_weak();
    let st_next = Arc::clone(&state);
    let q_next = Arc::clone(&active_queue);
    ui.on_player_next(move || {
        if let Ok(mut q) = q_next.lock() {
            if !q.0.is_empty() && q.1 + 1 < q.0.len() {
                q.1 += 1;
                let path = q.0[q.1].clone();
                if let Some(app) = ui_w_next.upgrade() {
                    load_and_play_file(&app, &st_next, &path, None);
                }
            }
        }
    });

    // Modal visibility coordination with Win32 child HWND
    let ui_w_mv = ui.as_weak();
    let st_mv = Arc::clone(&state);
    ui.on_modal_visibility_changed(move || {
        if let Some(app) = ui_w_mv.upgrade() {
            sync_video_modal_occlusion(&app, &st_mv);
        }
    });

    // Open Network Stream / URL
    let ui_w_url = ui.as_weak();
    let st_url = Arc::clone(&state);
    ui.on_play_network_stream(move |url, fmt| {
        if let Some(app) = ui_w_url.upgrade() {
            ensure_native_window_attached(&app, &st_url);
            let fmt_opt = if fmt.is_empty() {
                None
            } else {
                Some(fmt.as_str())
            };
            match st_url
                .player()
                .load_network_stream(url.as_str(), None, fmt_opt, None, None, None)
            {
                Ok(_) => {
                    app.set_open_url_error("".into());
                    app.set_show_open_url(false);
                    app.set_media_title(url);
                    app.set_active_nav(NavDestination::Player);
                    let _ = st_url.windows().show_video_surface();
                    sync_video_modal_occlusion(&app, &st_url);
                }
                Err(err) => {
                    app.set_open_url_error(err.to_string().into());
                }
            }
        }
    });

    // Audio & Subtitles modal
    let ui_w_as = ui.as_weak();
    let st_as = Arc::clone(&state);
    ui.on_open_audio_sub_modal(move || {
        if let Some(app) = ui_w_as.upgrade() {
            refresh_tracks_ui(&app, &st_as);
            app.set_show_audio_sub(true);
            sync_video_modal_occlusion(&app, &st_as);
        }
    });

    let ui_w_sa = ui.as_weak();
    let st_sa = Arc::clone(&state);
    ui.on_select_audio_track(move |id| {
        if st_sa.player().set_audio_track(id.as_str()).is_ok() {
            if let Some(app) = ui_w_sa.upgrade() {
                refresh_tracks_ui(&app, &st_sa);
            }
        }
    });

    let ui_w_ss = ui.as_weak();
    let st_ss = Arc::clone(&state);
    ui.on_select_subtitle_track(move |id| {
        let _ = st_ss.player().set_subtitle_track(id.as_str());
        if let Some(app) = ui_w_ss.upgrade() {
            refresh_tracks_ui(&app, &st_ss);
        }
    });

    let ui_w_ls = ui.as_weak();
    let st_ls = Arc::clone(&state);
    ui.on_load_subtitle_file(move || {
        let exts = vec!["srt".into(), "ass".into(), "ssa".into(), "vtt".into(), "sub".into()];
        let owner_hwnd = ui_w_ls
            .upgrade()
            .and_then(|app| extract_win32_hwnd(app.window()))
            .unwrap_or(0);
        if let Ok(files) = pick_files_with_hwnd(
            owner_hwnd,
            Some("Select Subtitle File".into()),
            Some("Subtitle Files".into()),
            Some(exts),
            Some(false),
        ) {
            if let Some(first) = files.first() {
                if st_ls.player().add_subtitle_file(first).is_ok() {
                    if let Some(app) = ui_w_ls.upgrade() {
                        refresh_tracks_ui(&app, &st_ls);
                    }
                }
            }
        }
    });

    // Media Info modal
    let ui_w_mi = ui.as_weak();
    let st_mi = Arc::clone(&state);
    ui.on_open_media_info_modal(move || {
        if let Some(app) = ui_w_mi.upgrade() {
            if let Ok(info) = st_mi.player().get_media_info() {
                let mut rows = Vec::new();
                let mut push_row = |label: &str, val: Option<String>| {
                    if let Some(v) = val {
                        if !v.is_empty() {
                            rows.push(InfoRowData {
                                label: label.into(),
                                value: v.into(),
                            });
                        }
                    }
                };
                push_row("File Name", info.general.filename);
                push_row("Container", info.general.file_format);
                push_row("Duration", info.general.duration.map(format_time));
                push_row(
                    "File Size",
                    info.general
                        .file_size
                        .map(|s| format_bytes(s.max(0) as u64)),
                );
                push_row("Video Codec", info.video.codec);
                push_row(
                    "Resolution",
                    match (info.video.width, info.video.height) {
                        (Some(w), Some(h)) => Some(format!("{w}x{h}")),
                        _ => None,
                    },
                );
                push_row(
                    "FPS",
                    info.video
                        .container_fps
                        .or(info.video.estimated_fps)
                        .map(|f| format!("{f:.2} fps")),
                );
                push_row("HW Decoder", info.video.hwdec_current);
                push_row("HDR / Color", info.color.hdr_format);
                push_row("Pixel Format", info.color.pixel_format);
                push_row("Audio Codec", info.audio.codec);
                push_row(
                    "Sample Rate",
                    info.audio.sample_rate.map(|sr| format!("{sr} Hz")),
                );
                push_row("Channels", info.audio.channels);
                app.set_media_info_rows(ModelRc::new(VecModel::from(rows)));
            }
            app.set_show_media_info(true);
            sync_video_modal_occlusion(&app, &st_mi);
        }
    });

    // Global Search (Ctrl+F)
    let ui_w_sq = ui.as_weak();
    let st_sq = Arc::clone(&state);
    let snap_sq = Arc::clone(&cached_snapshot);
    ui.on_search_query_changed(move |q| {
        if let Some(app) = ui_w_sq.upgrade() {
            let needle = q.to_lowercase();
            let mut out = Vec::new();
            if let Ok(guard) = snap_sq.lock() {
                if let Some(snap) = guard.as_ref() {
                    for v in &snap.videos {
                        if needle.is_empty()
                            || v.name.to_lowercase().contains(&needle)
                            || v.parent_dir.to_lowercase().contains(&needle)
                        {
                            out.push(SearchResultData {
                                kind: "VIDEO".into(),
                                title: v.name.clone().into(),
                                subtitle: v.parent_dir.clone().into(),
                                target_id: v.path.clone().into(),
                                resume_pos: v.position.unwrap_or(0.0) as f32,
                            });
                            if out.len() >= 25 {
                                break;
                            }
                        }
                    }
                    for f in &snap.all_folders {
                        if out.len() >= 40 {
                            break;
                        }
                        if needle.is_empty() || f.name.to_lowercase().contains(&needle) {
                            out.push(SearchResultData {
                                kind: "FOLDER".into(),
                                title: f.name.clone().into(),
                                subtitle: format!("{} video(s)", f.video_count).into(),
                                target_id: f.path.clone().into(),
                                resume_pos: 0.0,
                            });
                        }
                    }
                }
            }
            if let Ok(pls) = st_sq.database().get_playlists() {
                for p in pls {
                    if out.len() >= 50 {
                        break;
                    }
                    if needle.is_empty() || p.name.to_lowercase().contains(&needle) {
                        out.push(SearchResultData {
                            kind: "PLAYLIST".into(),
                            title: p.name.clone().into(),
                            subtitle: format!("{} item(s)", p.item_count).into(),
                            target_id: p.id.clone().into(),
                            resume_pos: 0.0,
                        });
                    }
                }
            }
            app.set_search_results(ModelRc::new(VecModel::from(out)));
        }
    });

    let ui_w_sr = ui.as_weak();
    let st_sr = Arc::clone(&state);
    let snap_sr = Arc::clone(&cached_snapshot);
    let exp_sr = Arc::clone(&explorer_dir);
    ui.on_select_search_result(move |res| {
        if let Some(app) = ui_w_sr.upgrade() {
            match res.kind.as_str() {
                "VIDEO" => {
                    let start = if res.resume_pos > 1.0 {
                        Some(res.resume_pos as f64)
                    } else {
                        None
                    };
                    load_and_play_file(&app, &st_sr, res.target_id.as_str(), start);
                }
                "FOLDER" => {
                    let target = res.target_id.to_string();
                    if let Ok(mut g) = exp_sr.lock() {
                        *g = Some(target.clone());
                    }
                    app.set_library_view_mode(LibraryViewMode::Explorer);
                    app.set_active_nav(NavDestination::Library);
                    sync_video_modal_occlusion(&app, &st_sr);
                    if let Ok(guard) = snap_sr.lock() {
                        if let Some(snap) = guard.as_ref() {
                            apply_snapshot_to_ui(&app, snap, Some(&target), &st_sr);
                        }
                    }
                }
                "PLAYLIST" => {
                    app.set_selected_playlist_id(res.target_id);
                    app.set_active_nav(NavDestination::Playlists);
                    sync_video_modal_occlusion(&app, &st_sr);
                    refresh_playlists_ui(&app, &st_sr);
                }
                _ => {}
            }
        }
    });

    // Play video from Home or Library
    let ui_w_play = ui.as_weak();
    let st_play = Arc::clone(&state);
    let q_play = Arc::clone(&active_queue);
    ui.on_play_video_at(move |path, pos| {
        if let Some(app) = ui_w_play.upgrade() {
            let model = if app.get_active_nav() == NavDestination::Recent {
                app.get_recent_videos()
            } else {
                app.get_library_videos()
            };
            let mut paths = Vec::with_capacity(model.row_count());
            let mut idx = 0usize;
            for i in 0..model.row_count() {
                if let Some(row) = model.row_data(i) {
                    if row.path == path {
                        idx = paths.len();
                    }
                    paths.push(row.path.to_string());
                }
            }
            if !paths.is_empty() {
                if let Ok(mut q) = q_play.lock() {
                    *q = (paths, idx);
                }
            }
            let start = if pos > 1.0 { Some(pos as f64) } else { None };
            load_and_play_file(&app, &st_play, path.as_str(), start);
        }
    });

    // Library: Select Folder
    let ui_w_sf = ui.as_weak();
    let st_sf = Arc::clone(&state);
    let snap_sf = Arc::clone(&cached_snapshot);
    let exp_sf = Arc::clone(&explorer_dir);
    ui.on_select_folder_clicked(move || {
        let owner_hwnd = ui_w_sf
            .upgrade()
            .and_then(|app| extract_win32_hwnd(app.window()))
            .unwrap_or(0);
        if let Ok(Some(folder)) = pick_folder_with_hwnd(owner_hwnd, Some("Select Video Folder".into())) {
            if st_sf.database().add_library_folder(&folder, None).is_ok() {
                trigger_library_scan(
                    ui_w_sf.clone(),
                    Arc::clone(&st_sf),
                    Arc::clone(&snap_sf),
                    Arc::clone(&exp_sf),
                );
            }
        }
    });

    // Library: Refresh
    let ui_w_ref = ui.as_weak();
    let st_ref = Arc::clone(&state);
    let snap_ref = Arc::clone(&cached_snapshot);
    let exp_ref = Arc::clone(&explorer_dir);
    ui.on_refresh_library_clicked(move || {
        trigger_library_scan(
            ui_w_ref.clone(),
            Arc::clone(&st_ref),
            Arc::clone(&snap_ref),
            Arc::clone(&exp_ref),
        );
    });

    // Library: Mode Changed (persisted as default, NEVER pushed to NavigationHistory)
    let ui_w_mode = ui.as_weak();
    let st_mode = Arc::clone(&state);
    let snap_mode = Arc::clone(&cached_snapshot);
    let exp_mode = Arc::clone(&explorer_dir);
    ui.on_library_mode_changed(move |m| {
        let mode_str = match m {
            LibraryViewMode::Explorer => "explorer",
            LibraryViewMode::AllFolders => "all_folders",
            LibraryViewMode::AllVideos => "all_videos",
        };
        let _ = st_mode.database().set_setting("libraryViewMode", mode_str);
        if let Ok(mut g) = opened_folder_state().lock() {
            *g = None;
        }
        if let (Some(app), Ok(guard)) = (ui_w_mode.upgrade(), snap_mode.lock()) {
            if let Some(snap) = guard.as_ref() {
                let exp = exp_mode.lock().ok().and_then(|g| g.clone());
                apply_snapshot_to_ui(&app, snap, exp.as_deref(), &st_mode);
            }
        }
    });

    // Library: Layout / Sort / Filter Changed (non-navigable)
    let st_lay = Arc::clone(&state);
    ui.on_library_layout_changed(move |is_grid| {
        let _ = st_lay
            .database()
            .set_setting("libraryLayoutMode", if is_grid { "grid" } else { "list" });
    });

    let ui_w_sort = ui.as_weak();
    let st_sort = Arc::clone(&state);
    let snap_sort = Arc::clone(&cached_snapshot);
    let exp_sort = Arc::clone(&explorer_dir);
    ui.on_library_sort_changed(move |sb, so| {
        let _ = st_sort.database().set_setting("librarySortBy", sb.as_str());
        let _ = st_sort.database().set_setting("librarySortOrder", so.as_str());
        if let (Some(app), Ok(guard)) = (ui_w_sort.upgrade(), snap_sort.lock()) {
            if let Some(snap) = guard.as_ref() {
                let exp = exp_sort.lock().ok().and_then(|g| g.clone());
                apply_snapshot_to_ui(&app, snap, exp.as_deref(), &st_sort);
            }
        }
    });

    let ui_w_flt = ui.as_weak();
    let st_flt = Arc::clone(&state);
    let snap_flt = Arc::clone(&cached_snapshot);
    let exp_flt = Arc::clone(&explorer_dir);
    ui.on_library_filter_changed(move |_q| {
        if let (Some(app), Ok(guard)) = (ui_w_flt.upgrade(), snap_flt.lock()) {
            if let Some(snap) = guard.as_ref() {
                let exp = exp_flt.lock().ok().and_then(|g| g.clone());
                apply_snapshot_to_ui(&app, snap, exp.as_deref(), &st_flt);
            }
        }
    });

    // Library: Open Folder (Explorer drill-down or AllFolders drill-down -> pushes NavigationHistory)
    let ui_w_dir = ui.as_weak();
    let st_dir = Arc::clone(&state);
    let snap_dir = Arc::clone(&cached_snapshot);
    let exp_dir = Arc::clone(&explorer_dir);
    let hist_dir = Rc::clone(&nav_history);
    ui.on_library_open_folder(move |path| {
        let next = if path.is_empty() {
            None
        } else {
            Some(path.to_string())
        };
        if let Some(app) = ui_w_dir.upgrade() {
            let mode = app.get_library_view_mode();
            if mode == LibraryViewMode::AllFolders {
                if let Ok(mut g) = opened_folder_state().lock() {
                    *g = next.clone();
                }
            } else if let Ok(mut g) = exp_dir.lock() {
                *g = next.clone();
            }
            if let Some(ref folder) = next {
                use nosved_player_desktop_lib::ui_bridge::navigation::{
                    build_nav_label, NavEntry, NavView,
                };
                let mut hist = hist_dir.borrow_mut();
                let entry = NavEntry {
                    view: NavView::Library,
                    library_folder: Some(folder.clone()),
                    playlist_id: None,
                    settings_tab: None,
                    label: build_nav_label(NavView::Library, Some(folder), None, None),
                };
                hist.navigate(entry);
                sync_history_flags(&app, &hist);
            }
            if let Ok(guard) = snap_dir.lock() {
                if let Some(snap) = guard.as_ref() {
                    let exp = exp_dir.lock().ok().and_then(|g| g.clone());
                    apply_snapshot_to_ui(&app, snap, exp.as_deref(), &st_dir);
                }
            }
        }
    });

    let ui_w_cof = ui.as_weak();
    let st_cof = Arc::clone(&state);
    let snap_cof = Arc::clone(&cached_snapshot);
    let exp_cof = Arc::clone(&explorer_dir);
    ui.on_library_close_opened_folder(move || {
        if let Ok(mut g) = opened_folder_state().lock() {
            *g = None;
        }
        if let (Some(app), Ok(guard)) = (ui_w_cof.upgrade(), snap_cof.lock()) {
            if let Some(snap) = guard.as_ref() {
                let exp = exp_cof.lock().ok().and_then(|g| g.clone());
                apply_snapshot_to_ui(&app, snap, exp.as_deref(), &st_cof);
            }
        }
    });

    let ui_w_paf = ui.as_weak();
    let st_paf = Arc::clone(&state);
    let q_paf = Arc::clone(&active_queue);
    ui.on_library_play_all_opened_folder(move || {
        if let Some(app) = ui_w_paf.upgrade() {
            let model = app.get_library_videos();
            let mut paths = Vec::with_capacity(model.row_count());
            for i in 0..model.row_count() {
                if let Some(row) = model.row_data(i) {
                    paths.push(row.path.to_string());
                }
            }
            if let Some(first) = paths.first().cloned() {
                if let Ok(mut q) = q_paf.lock() {
                    *q = (paths, 0);
                }
                load_and_play_file(&app, &st_paf, &first, None);
            }
        }
    });

    ui.on_reveal_in_explorer(move |raw_path| {
        if let Ok(valid) =
            nosved_player_desktop_lib::app::paths::validate_local_path_syntax(
                raw_path.as_str(),
                "revealInExplorer",
            )
        {
            #[cfg(windows)]
            {
                let mut cmd = std::process::Command::new("explorer.exe");
                if valid.is_file() {
                    cmd.arg("/select,").arg(&valid);
                } else {
                    cmd.arg(&valid);
                }
                let _ = cmd.spawn();
            }
        }
    });

    // Open File Dialog
    let state_open = Arc::clone(&state);
    let ui_weak_open = ui.as_weak();
    ui.on_open_file_clicked(move || {
        let exts = vec![
            "mp4".into(),
            "mkv".into(),
            "webm".into(),
            "avi".into(),
            "mov".into(),
            "m4v".into(),
            "ts".into(),
            "flv".into(),
        ];
        let owner_hwnd = ui_weak_open
            .upgrade()
            .and_then(|app| extract_win32_hwnd(app.window()))
            .unwrap_or(0);
        if let Ok(files) = pick_files_with_hwnd(
            owner_hwnd,
            Some("Open Video File".to_string()),
            Some("Video Files".to_string()),
            Some(exts),
            Some(false),
        ) {
            if let Some(first) = files.first() {
                if let Some(app) = ui_weak_open.upgrade() {
                    load_and_play_file(&app, &state_open, first, None);
                }
            }
        }
    });

    // Player Back
    let ui_weak_back = ui.as_weak();
    let state_back = Arc::clone(&state);
    let prev_nav_back = Rc::clone(&prev_nav);
    let hist_back = Rc::clone(&nav_history);
    ui.on_player_back(move || {
        let _ = state_back.windows().hide_video_surface();
        if let Some(app) = ui_weak_back.upgrade() {
            let mut hist = hist_back.borrow_mut();
            if let Some(target) = hist.go_back(false).cloned() {
                *prev_nav_back.borrow_mut() = to_nav_destination(target.view);
                apply_nav_entry(&app, &state_back, &hist, &target);
            } else {
                app.set_active_nav(*prev_nav_back.borrow());
                sync_history_flags(&app, &hist);
            }
        }
    });

    // Transport callbacks (FullscreenOverlay callbacks are wired lazily on creation)
    let st = Arc::clone(&state);
    ui.on_player_toggle_pause(move || {
        let _ = st.player().toggle_pause();
    });

    let st = Arc::clone(&state);
    ui.on_player_seek_to(move |pos| {
        let _ = st.player().seek(pos as f64);
    });

    let st = Arc::clone(&state);
    let ui_w_rel = ui.as_weak();
    ui.on_player_seek_relative(move |delta| {
        if let Some(app) = ui_w_rel.upgrade() {
            let target = (app.get_playback_position() + delta).max(0.0) as f64;
            let _ = st.player().seek(target);
        }
    });

    let st = Arc::clone(&state);
    ui.on_player_toggle_mute(move || {
        let _ = st.player().toggle_mute();
    });

    let st = Arc::clone(&state);
    ui.on_player_set_volume(move |vol| {
        let _ = st.player().set_volume(f64::from(vol));
    });

    let st = Arc::clone(&state);
    let ui_w_spd = ui.as_weak();
    ui.on_player_cycle_speed(move || {
        if let Some(app) = ui_w_spd.upgrade() {
            let cur = app.get_playback_speed() as f64;
            let next_idx = SPEED_STEPS
                .iter()
                .position(|&s| (s - cur).abs() < 0.05)
                .map(|i| (i + 1) % SPEED_STEPS.len())
                .unwrap_or(3);
            let _ = st.player().set_speed(SPEED_STEPS[next_idx]);
        }
    });

    let ui_w_loop = ui.as_weak();
    let st = Arc::clone(&state);
    ui.on_player_toggle_loop(move || {
        if let Some(app) = ui_w_loop.upgrade() {
            let next = !app.get_playback_looping();
            app.set_playback_looping(next);
            let _ = st
                .player()
                .set_property_string("loop-file", if next { "inf" } else { "no" });
        }
    });

    // Lazy FullscreenOverlay creation, WS_EX_NOACTIVATE, 5s inactivity auto-hide & atomic exit
    let ui_w_fs = ui.as_weak();
    let ov_slot_fs = Rc::clone(&overlay_slot);
    let ov_ref_fs = Arc::clone(&overlay_weak_ref);
    let ov_int_fs = Arc::clone(&overlay_interacting);
    let st_fs = Arc::clone(&state);
    let last_act_fs = Rc::clone(&last_activity);
    let ov_vis_fs = Rc::clone(&overlay_visible);
    ui.on_player_toggle_fullscreen(move || {
        if let Some(app) = ui_w_fs.upgrade() {
            let next = !app.get_is_fullscreen();
            if !next {
                app.invoke_player_exit_fullscreen();
                return;
            }
            app.set_is_fullscreen(true);
            app.window().set_fullscreen(true);
            let _ = st_fs.windows().set_fullscreen(true);
            *last_act_fs.borrow_mut() = Instant::now();

            let mut slot = ov_slot_fs.borrow_mut();
            if slot.is_none() {
                if let Ok(ov) = FullscreenOverlay::new() {
                    let uw1 = app.as_weak();
                    ov.on_toggle_pause(move || {
                        if let Some(a) = uw1.upgrade() { a.invoke_player_toggle_pause(); }
                    });
                    let uw2 = app.as_weak();
                    ov.on_seek_to(move |pos| {
                        if let Some(a) = uw2.upgrade() { a.invoke_player_seek_to(pos); }
                    });
                    let uw3 = app.as_weak();
                    ov.on_seek_relative(move |d| {
                        if let Some(a) = uw3.upgrade() { a.invoke_player_seek_relative(d); }
                    });
                    let uw4 = app.as_weak();
                    ov.on_prev_clicked(move || {
                        if let Some(a) = uw4.upgrade() { a.invoke_player_prev(); }
                    });
                    let uw5 = app.as_weak();
                    ov.on_next_clicked(move || {
                        if let Some(a) = uw5.upgrade() { a.invoke_player_next(); }
                    });
                    let uw6 = app.as_weak();
                    ov.on_toggle_mute(move || {
                        if let Some(a) = uw6.upgrade() { a.invoke_player_toggle_mute(); }
                    });
                    let uw7 = app.as_weak();
                    ov.on_toggle_loop(move || {
                        if let Some(a) = uw7.upgrade() { a.invoke_player_toggle_loop(); }
                    });
                    let uw8 = app.as_weak();
                    ov.on_cycle_speed(move || {
                        if let Some(a) = uw8.upgrade() { a.invoke_player_cycle_speed(); }
                    });
                    let uw9 = app.as_weak();
                    ov.on_audio_sub_clicked(move || {
                        if let Some(a) = uw9.upgrade() { a.invoke_open_audio_sub_modal(); }
                    });
                    let uw10 = app.as_weak();
                    ov.on_exit_fullscreen(move || {
                        if let Some(a) = uw10.upgrade() { a.invoke_player_exit_fullscreen(); }
                    });
                    let oi = Arc::clone(&ov_int_fs);
                    let la = Rc::clone(&last_act_fs);
                    ov.on_user_interacting(move |active| {
                        oi.store(active, Ordering::Relaxed);
                        *la.borrow_mut() = Instant::now();
                    });
                    if let Ok(mut g) = ov_ref_fs.lock() {
                        *g = Some(ov.as_weak());
                    }
                    *slot = Some(ov);
                }
            }

            if let Some(ref ov) = *slot {
                ov.set_media_title(app.get_media_title());
                ov.set_resolution_badge(app.get_resolution_badge());
                ov.set_fps_badge(app.get_fps_badge());
                ov.set_hwdec_badge(app.get_hwdec_badge());
                ov.set_is_live(app.get_has_active_media() && app.get_playback_duration() <= 0.0);
                ov.set_position(app.get_playback_position());
                ov.set_duration(app.get_playback_duration());
                ov.set_elapsed_text(app.get_elapsed_text());
                ov.set_duration_text(app.get_duration_text());
                ov.set_paused(app.get_playback_paused());
                ov.set_muted(app.get_playback_muted());
                ov.set_looping(app.get_playback_looping());
                ov.set_speed(app.get_playback_speed());

                let scale = app.window().scale_factor();
                let main_pos = app.window().position();
                let main_sz = app.window().size();
                let logical_w = (main_sz.width as f32 / scale - 24.0).clamp(320.0, 780.0);
                ov.window()
                    .set_size(slint::LogicalSize::new(logical_w, 124.0));
                let ov_w_px = ((logical_w * scale).round() as i32).max(1);
                let ov_h_px = ((124.0 * scale).round() as i32).max(1);
                let x = main_pos.x + (main_sz.width as i32 - ov_w_px) / 2;
                let y = main_pos.y + main_sz.height as i32 - ov_h_px - (24.0 * scale) as i32;
                ov.window().set_position(PhysicalPosition::new(x, y));
                let _ = ov.show();

                #[cfg(windows)]
                if let Some(ov_hwnd) = extract_win32_hwnd(ov.window()) {
                    unsafe {
                        use windows_sys::Win32::UI::WindowsAndMessaging::{
                            GetWindowLongPtrW, SetWindowLongPtrW, GWL_EXSTYLE, WS_EX_NOACTIVATE,
                            WS_EX_TOOLWINDOW,
                        };
                        let ex = GetWindowLongPtrW(ov_hwnd as _, GWL_EXSTYLE);
                        SetWindowLongPtrW(
                            ov_hwnd as _,
                            GWL_EXSTYLE,
                            ex | (WS_EX_NOACTIVATE as isize) | (WS_EX_TOOLWINDOW as isize),
                        );
                    }
                }
                *ov_vis_fs.borrow_mut() = true;
            }
        }
    });

    let ui_w_ex = ui.as_weak();
    let ov_slot_ex = Rc::clone(&overlay_slot);
    let ov_ref_ex = Arc::clone(&overlay_weak_ref);
    let ov_int_ex = Arc::clone(&overlay_interacting);
    let st_ex = Arc::clone(&state);
    let ov_vis_ex = Rc::clone(&overlay_visible);
    let last_bounds_ex = Rc::clone(&last_bounds);
    ui.on_player_exit_fullscreen(move || {
        if let Some(app) = ui_w_ex.upgrade() {
            app.set_is_fullscreen(false);
            app.window().set_fullscreen(false);
            let _ = st_ex.windows().set_fullscreen(false);
            if let Some(ov) = ov_slot_ex.borrow_mut().take() {
                let _ = ov.hide();
            }
            if let Ok(mut g) = ov_ref_ex.lock() {
                *g = None;
            }
            *ov_vis_ex.borrow_mut() = false;
            ov_int_ex.store(false, Ordering::Relaxed);
            if app.get_active_nav() == NavDestination::Player {
                let _ = st_ex.windows().show_video_surface();
                let bounds = compute_player_bounds(&app);
                let _ = st_ex.windows().set_video_bounds(bounds);
                *last_bounds_ex.borrow_mut() = Some(bounds);
            }
        }
    });

    // Fullscreen 5s inactivity auto-hide + cursor reveal timer
    let fs_idle_timer = Timer::default();
    let ui_w_idle = ui.as_weak();
    let ov_slot_idle = Rc::clone(&overlay_slot);
    let ov_vis_idle = Rc::clone(&overlay_visible);
    let ov_int_idle = Arc::clone(&overlay_interacting);
    let last_act_idle = Rc::clone(&last_activity);
    let last_cursor_pos = Rc::new(RefCell::new((0i32, 0i32)));
    fs_idle_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
        let Some(app) = ui_w_idle.upgrade() else {
            return;
        };
        if !app.get_is_fullscreen() {
            return;
        }
        #[cfg(windows)]
        {
            let mut pt = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
            let ok = unsafe { windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos(&mut pt) };
            if ok != 0 {
                let mut prev = last_cursor_pos.borrow_mut();
                if *prev != (pt.x, pt.y) {
                    *prev = (pt.x, pt.y);
                    *last_act_idle.borrow_mut() = Instant::now();
                    if !*ov_vis_idle.borrow() {
                        if let Some(ref ov) = *ov_slot_idle.borrow() {
                            let _ = ov.show();
                            *ov_vis_idle.borrow_mut() = true;
                        }
                    }
                }
            }
        }
        if *ov_vis_idle.borrow()
            && !app.get_playback_paused()
            && !ov_int_idle.load(Ordering::Relaxed)
            && last_act_idle.borrow().elapsed() >= Duration::from_secs(5)
        {
            if let Some(ref ov) = *ov_slot_idle.borrow() {
                let _ = ov.hide();
            }
            *ov_vis_idle.borrow_mut() = false;
        }
    });

    // Periodic 16ms timer to sync Win32 child video bounds when PlayerView is active
    let sync_timer = Timer::default();
    let ui_w_sync = ui.as_weak();
    let st_sync = Arc::clone(&state);
    let last_bounds_sync = Rc::clone(&last_bounds);
    sync_timer.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if let Some(app) = ui_w_sync.upgrade() {
            let any_modal = app.get_show_open_url()
                || app.get_show_audio_sub()
                || app.get_show_media_info()
                || app.get_show_search()
                || app.get_show_playlist_modal()
                || app.get_show_frame_capture()
                || app.get_show_shortcuts_cheatsheet()
                || app.get_show_context_menu()
                || app.get_is_drawer_open();
            if app.get_active_nav() != NavDestination::Player || any_modal {
                return;
            }
            let bounds = compute_player_bounds(&app);
            let mut prev = last_bounds_sync.borrow_mut();
            if prev.as_ref() != Some(&bounds) {
                if st_sync.windows().set_video_bounds(bounds).is_ok() {
                    *prev = Some(bounds);
                }
            }
        }
    });

    // Settings callbacks
    let ui_w_th = ui.as_weak();
    let st_th = Arc::clone(&state);
    ui.on_settings_theme_changed(move |mode, amoled| {
        let _ = st_th.database().set_setting("theme", mode.as_str());
        let _ = st_th
            .database()
            .set_setting("amoledMode", if amoled { "true" } else { "false" });
        if let Some(app) = ui_w_th.upgrade() {
            apply_saved_theme(&app, &st_th);
        }
    });

    let ui_w_acc = ui.as_weak();
    let st_acc = Arc::clone(&state);
    ui.on_settings_accent_changed(move |preset| {
        let normalized = nosved_player_desktop_lib::ui_bridge::theme::normalize_accent_preset(
            Some(preset.as_str()),
        );
        let _ = st_acc.database().set_setting("accentPalette", &normalized);
        if let Some(app) = ui_w_acc.upgrade() {
            apply_saved_theme(&app, &st_acc);
        }
    });

    let ui_w_rf = ui.as_weak();
    let st_rf = Arc::clone(&state);
    let snap_rf = Arc::clone(&cached_snapshot);
    let exp_rf = Arc::clone(&explorer_dir);
    ui.on_settings_remove_folder(move |path| {
        if st_rf
            .database()
            .remove_library_folder(path.as_str())
            .unwrap_or(false)
        {
            trigger_library_scan(
                ui_w_rf.clone(),
                Arc::clone(&st_rf),
                Arc::clone(&snap_rf),
                Arc::clone(&exp_rf),
            );
        }
    });

    let ui_w_pc = ui.as_weak();
    let st_pc = Arc::clone(&state);
    ui.on_settings_prune_cache(move || {
        if let Ok(thumb_dir) = nosved_player_desktop_lib::metadata::resolve_thumbnail_dir() {
            if let Ok(rep) = st_pc.database().prune_missing_files(None, &thumb_dir) {
                if let Some(app) = ui_w_pc.upgrade() {
                    app.set_settings_cache_status(
                        format!(
                            "Pruned {} cache row(s), {} thumbnail(s), {} history row(s).",
                            rep.pruned_cache, rep.pruned_thumbnails, rep.pruned_history
                        )
                        .into(),
                    );
                }
            }
        }
    });

    let ui_w_ct = ui.as_weak();
    let st_ct = Arc::clone(&state);
    ui.on_settings_clear_thumbnails(move || {
        if let Ok(removed) = st_ct.metadata().clear_all_thumbnails() {
            let _ = st_ct.database().clear_all_thumbnail_keys();
            if let Ok(mut cache) = thumb_cache().lock() {
                cache.clear();
            }
            if let Some(app) = ui_w_ct.upgrade() {
                app.set_settings_cache_status(
                    format!("Cleared {removed} cached thumbnail(s).").into(),
                );
            }
        }
    });

    let ui_w_dp = ui.as_weak();
    ui.on_settings_register_default_player(move || {
        let _ = nosved_player_desktop_lib::windows::file_association::register_default_player();
        if let Ok(st) =
            nosved_player_desktop_lib::windows::file_association::open_windows_default_apps_settings(
            )
        {
            if let Some(app) = ui_w_dp.upgrade() {
                let msg = if st.is_default {
                    "Registered as default video player on Windows"
                } else {
                    "Registered — select Nosved Player Desktop in Windows Default Apps"
                };
                app.set_settings_default_player_status(msg.into());
            }
        }
    });

    // Central Shortcut Dispatch
    let ui_w_sc = ui.as_weak();
    let st_sc = Arc::clone(&state);
    let reg_sc = Rc::clone(&shortcut_reg);
    ui.on_dispatch_shortcut(move |combo| {
        let Some(app) = ui_w_sc.upgrade() else {
            return;
        };
        let in_player = app.get_active_nav() == NavDestination::Player;
        let action_opt = reg_sc
            .borrow()
            .match_action(combo.as_str(), in_player)
            .map(|s| s.to_string());
        let Some(action) = action_opt else {
            return;
        };
        let step = app.get_settings_seek_step().max(1) as f32;
        match action.as_str() {
            "playPause" | "playPauseAlt" => app.invoke_player_toggle_pause(),
            "mute" => app.invoke_player_toggle_mute(),
            "nextTrack" => app.invoke_player_next(),
            "prevTrack" => app.invoke_player_prev(),
            "openFile" => app.invoke_open_file_clicked(),
            "seekForward" => app.invoke_player_seek_relative(step),
            "seekBackward" => app.invoke_player_seek_relative(-step),
            "seekForwardLong" => app.invoke_player_seek_relative(10.0),
            "seekBackwardLong" => app.invoke_player_seek_relative(-10.0),
            "volumeUp" => {
                let next = (app.get_playback_volume() + 5).clamp(0, 100);
                app.invoke_player_set_volume(next);
            }
            "volumeDown" => {
                let next = (app.get_playback_volume() - 5).clamp(0, 100);
                app.invoke_player_set_volume(next);
            }
            "audioTracks" | "subtitleTracks" => app.invoke_open_audio_sub_modal(),
            "frameCapture" => {
                app.set_frame_capture_status("".into());
                app.set_show_frame_capture(true);
                app.invoke_modal_visibility_changed();
            }
            "shortcutsCheatsheet" => {
                app.set_show_shortcuts_cheatsheet(true);
                app.invoke_modal_visibility_changed();
            }
            "playerFullscreen" | "appFullscreen" => app.invoke_player_toggle_fullscreen(),
            "toggleSidebar" => {
                if app.get_is_medium() {
                    let next = !app.get_is_drawer_open();
                    app.set_is_drawer_open(next);
                    app.invoke_modal_visibility_changed();
                } else {
                    app.set_sidebar_collapsed(!app.get_sidebar_collapsed());
                    app.invoke_toggle_sidebar();
                }
            }
            "navigateBack" => app.invoke_go_back(),
            "navigateForward" => app.invoke_go_forward(),
            "globalSearch" => {
                let next = !app.get_show_search();
                app.set_show_search(next);
                if next {
                    app.invoke_search_query_changed("".into());
                }
                app.invoke_modal_visibility_changed();
            }
            "openUrl" => {
                app.set_open_url_error("".into());
                app.set_show_open_url(true);
                app.invoke_modal_visibility_changed();
            }
            "mediaInfo" | "mediaInfoAlt" => app.invoke_open_media_info_modal(),
            _ => {
                let _ = &st_sc;
            }
        }
    });

    // Extended Settings Callbacks
    let ui_w_tab = ui.as_weak();
    let st_tab = Arc::clone(&state);
    ui.on_settings_tab_changed(move |tab| {
        if tab == 7 {
            if let Some(app) = ui_w_tab.upgrade() {
                populate_diagnostics_ui(&app, &st_tab);
            }
        }
    });

    let ui_w_diag = ui.as_weak();
    let st_diag = Arc::clone(&state);
    ui.on_refresh_diagnostics(move || {
        if let Some(app) = ui_w_diag.upgrade() {
            populate_diagnostics_ui(&app, &st_diag);
        }
    });

    let st_ssw = Arc::clone(&state);
    ui.on_commit_settings_sidebar_width(move |w| {
        let clamped = (w.round() as i32).clamp(160, 280);
        let _ = st_ssw
            .database()
            .set_setting("settingsSidebarWidth", &clamped.to_string());
    });

    let ui_w_dyn = ui.as_weak();
    let st_dyn = Arc::clone(&state);
    ui.on_settings_dynamic_color_changed(move |enabled| {
        let _ = st_dyn
            .database()
            .set_setting("dynamicColor", if enabled { "true" } else { "false" });
        if let Some(app) = ui_w_dyn.upgrade() {
            apply_saved_theme(&app, &st_dyn);
        }
    });

    let ui_w_sb2 = ui.as_weak();
    let st_sb2 = Arc::clone(&state);
    ui.on_settings_bool_changed(move |key, val| {
        let _ = st_sb2
            .database()
            .set_setting(key.as_str(), if val { "true" } else { "false" });
        if let Some(app) = ui_w_sb2.upgrade() {
            match key.as_str() {
                "reducedMotion" => app.global::<FluentTokens>().set_reduced_motion(val),
                "showHoverIsland" => app.set_show_hover_island(val),
                "deinterlace" => {
                    let _ = st_sb2
                        .player()
                        .set_property_string("deinterlace", if val { "yes" } else { "no" });
                }
                _ => {}
            }
        }
    });

    let st_ss2 = Arc::clone(&state);
    ui.on_settings_string_changed(move |key, val| {
        let _ = st_ss2.database().set_setting(key.as_str(), val.as_str());
        match key.as_str() {
            "subtitleColor" => {
                let _ = st_ss2.player().set_property_string("sub-color", val.as_str());
            }
            "preferAudioLanguage" => {
                let _ = st_ss2.player().set_property_string("alang", val.as_str());
            }
            "hardwareDecoding" => {
                let _ = st_ss2.player().set_property_string("hwdec", val.as_str());
            }
            _ => {}
        }
    });

    let st_si2 = Arc::clone(&state);
    ui.on_settings_int_changed(move |key, val| {
        let _ = st_si2
            .database()
            .set_setting(key.as_str(), &val.to_string());
        if key.as_str() == "subtitleFontSize" {
            let _ = st_si2
                .player()
                .set_property_string("sub-font-size", &val.to_string());
        }
    });

    let ui_w_yt = ui.as_weak();
    ui.on_settings_check_ytdlp(move || {
        let out = std::process::Command::new("yt-dlp").arg("--version").output();
        if let Some(app) = ui_w_yt.upgrade() {
            let msg = match out {
                Ok(o) if o.status.success() => format!(
                    "yt-dlp ready (v{})",
                    String::from_utf8_lossy(&o.stdout).trim()
                ),
                _ => "yt-dlp not found on PATH".to_string(),
            };
            app.set_settings_ytdlp_status(msg.into());
        }
    });

    // Shortcuts Remapper Callbacks
    let ui_w_sfq = ui.as_weak();
    let reg_sfq = Rc::clone(&shortcut_reg);
    ui.on_shortcuts_filter_changed(move |_q| {
        if let Some(app) = ui_w_sfq.upgrade() {
            refresh_shortcuts_ui(&app, &reg_sfq.borrow());
        }
    });

    let ui_w_rec = ui.as_weak();
    let st_rec = Arc::clone(&state);
    let reg_rec = Rc::clone(&shortcut_reg);
    ui.on_record_shortcut_combo(move |action_id, raw_combo| {
        let Some(app) = ui_w_rec.upgrade() else {
            return;
        };
        let norm = nosved_player_desktop_lib::ui_bridge::shortcuts::normalize_combo(
            raw_combo.as_str(),
        );
        if norm.is_empty() {
            return;
        }
        let mut reg = reg_rec.borrow_mut();
        if let Some((other_id, other_label)) = reg.find_conflict(action_id.as_str(), &norm) {
            app.set_settings_conflict_action_id(action_id);
            app.set_settings_conflict_other_id(other_id.into());
            app.set_settings_conflict_other_label(other_label.into());
            app.set_settings_conflict_combo(norm.into());
        } else {
            reg.set_binding(action_id.as_str(), &norm);
            let _ = st_rec.database().set_setting("shortcuts", &reg.to_json());
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    let ui_w_clr = ui.as_weak();
    let st_clr = Arc::clone(&state);
    let reg_clr = Rc::clone(&shortcut_reg);
    ui.on_clear_shortcut(move |action_id| {
        let mut reg = reg_clr.borrow_mut();
        reg.set_binding(action_id.as_str(), "");
        let _ = st_clr.database().set_setting("shortcuts", &reg.to_json());
        if let Some(app) = ui_w_clr.upgrade() {
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    let ui_w_rst = ui.as_weak();
    let st_rst = Arc::clone(&state);
    let reg_rst = Rc::clone(&shortcut_reg);
    ui.on_reset_shortcut(move |action_id| {
        let mut reg = reg_rst.borrow_mut();
        reg.reset_action(action_id.as_str());
        let _ = st_rst.database().set_setting("shortcuts", &reg.to_json());
        if let Some(app) = ui_w_rst.upgrade() {
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    let ui_w_rep = ui.as_weak();
    let st_rep = Arc::clone(&state);
    let reg_rep = Rc::clone(&shortcut_reg);
    ui.on_resolve_shortcut_conflict_replace(move |action_id, other_id, combo| {
        let mut reg = reg_rep.borrow_mut();
        reg.replace_binding(action_id.as_str(), other_id.as_str(), combo.as_str());
        let _ = st_rep.database().set_setting("shortcuts", &reg.to_json());
        if let Some(app) = ui_w_rep.upgrade() {
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    let ui_w_swp = ui.as_weak();
    let st_swp = Arc::clone(&state);
    let reg_swp = Rc::clone(&shortcut_reg);
    ui.on_resolve_shortcut_conflict_swap(move |action_id, other_id| {
        let mut reg = reg_swp.borrow_mut();
        reg.swap_binding(action_id.as_str(), other_id.as_str());
        let _ = st_swp.database().set_setting("shortcuts", &reg.to_json());
        if let Some(app) = ui_w_swp.upgrade() {
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    let ui_w_rsa = ui.as_weak();
    let st_rsa = Arc::clone(&state);
    let reg_rsa = Rc::clone(&shortcut_reg);
    ui.on_reset_all_shortcuts(move || {
        let mut reg = reg_rsa.borrow_mut();
        reg.reset_all();
        let _ = st_rsa.database().set_setting("shortcuts", &reg.to_json());
        if let Some(app) = ui_w_rsa.upgrade() {
            refresh_shortcuts_ui(&app, &reg);
        }
    });

    // Backup & Factory Reset
    let ui_w_exp = ui.as_weak();
    let st_exp = Arc::clone(&state);
    ui.on_export_settings(move || {
        if let Ok(json) = st_exp.database().export_settings_json("0.1.2") {
            let path = std::env::temp_dir().join("nosved-settings-backup.json");
            let msg = if std::fs::write(&path, json).is_ok() {
                format!("Exported settings to {}", path.display())
            } else {
                "Failed to write backup file.".to_string()
            };
            if let Some(app) = ui_w_exp.upgrade() {
                app.set_settings_backup_status(msg.into());
            }
        }
    });

    let ui_w_imp = ui.as_weak();
    let st_imp = Arc::clone(&state);
    let reg_imp = Rc::clone(&shortcut_reg);
    ui.on_import_settings(move || {
        let owner_hwnd = ui_w_imp
            .upgrade()
            .and_then(|app| extract_win32_hwnd(app.window()))
            .unwrap_or(0);
        if let Ok(files) = pick_files_with_hwnd(
            owner_hwnd,
            Some("Import Settings Backup".into()),
            Some("JSON Files".into()),
            Some(vec!["json".into()]),
            Some(false),
        ) {
            if let Some(first) = files.first() {
                if let Ok(raw) = std::fs::read_to_string(first) {
                    if st_imp.database().import_settings_json(&raw).is_ok() {
                        if let Some(app) = ui_w_imp.upgrade() {
                            apply_saved_theme(&app, &st_imp);
                            apply_saved_sidebar_layout(&app, &st_imp);
                            apply_saved_library_display_settings(&app, &st_imp);
                            apply_saved_all_settings(&app, &st_imp, &mut reg_imp.borrow_mut());
                            app.set_settings_backup_status("Settings imported cleanly.".into());
                        }
                    }
                }
            }
        }
    });

    let ui_w_def = ui.as_weak();
    let st_def = Arc::clone(&state);
    let reg_def = Rc::clone(&shortcut_reg);
    ui.on_restore_defaults(move || {
        if st_def.database().reset_settings().is_ok() {
            if let Some(app) = ui_w_def.upgrade() {
                apply_saved_theme(&app, &st_def);
                apply_saved_sidebar_layout(&app, &st_def);
                apply_saved_library_display_settings(&app, &st_def);
                apply_saved_all_settings(&app, &st_def, &mut reg_def.borrow_mut());
                app.set_settings_backup_status("Restored factory default settings.".into());
            }
        }
    });

    let ui_w_csi = ui.as_weak();
    ui.on_copy_system_info(move || {
        if let Some(app) = ui_w_csi.upgrade() {
            app.set_status_banner("System info summary ready.".into());
        }
    });

    // Step 7 Modals Callbacks
    let ui_w_pnh = ui.as_weak();
    let st_pnh = Arc::clone(&state);
    ui.on_play_network_stream_with_headers(move |url, title, fmt, ua, referer| {
        if let Some(app) = ui_w_pnh.upgrade() {
            ensure_native_window_attached(&app, &st_pnh);
            let title_opt = if title.is_empty() { None } else { Some(title.as_str()) };
            let fmt_opt = if fmt.is_empty() { None } else { Some(fmt.as_str()) };
            let ua_opt = if ua.is_empty() { None } else { Some(ua.as_str()) };
            let ref_opt = if referer.is_empty() { None } else { Some(referer.as_str()) };
            match st_pnh.player().load_network_stream(
                url.as_str(),
                title_opt,
                fmt_opt,
                ua_opt,
                ref_opt,
                None,
            ) {
                Ok(_) => {
                    app.set_open_url_error("".into());
                    app.set_show_open_url(false);
                    app.set_media_title(if title.is_empty() { url.clone() } else { title });
                    app.set_has_active_media(true);
                    app.set_active_nav(NavDestination::Player);
                    let _ = st_pnh.windows().show_video_surface();
                    sync_video_modal_occlusion(&app, &st_pnh);

                    let mut list: Vec<String> = Vec::new();
                    let model = app.get_recent_streams();
                    list.push(url.to_string());
                    for i in 0..model.row_count() {
                        if let Some(s) = model.row_data(i) {
                            if s != url && list.len() < 15 {
                                list.push(s.to_string());
                            }
                        }
                    }
                    let slint_list: Vec<slint::SharedString> =
                        list.into_iter().map(Into::into).collect();
                    app.set_recent_streams(ModelRc::new(VecModel::from(slint_list)));
                }
                Err(err) => {
                    app.set_open_url_error(err.to_string().into());
                }
            }
        }
    });

    let ui_w_crs = ui.as_weak();
    ui.on_clear_recent_streams(move || {
        if let Some(app) = ui_w_crs.upgrade() {
            app.set_recent_streams(ModelRc::new(VecModel::default()));
        }
    });

    let st_ad = Arc::clone(&state);
    ui.on_set_audio_delay_ms(move |ms| {
        let _ = st_ad
            .player()
            .set_property_string("audio-delay", &format!("{:.3}", ms as f64 / 1000.0));
    });

    let st_sd = Arc::clone(&state);
    ui.on_set_sub_delay_ms(move |ms| {
        let _ = st_sd
            .player()
            .set_property_string("sub-delay", &format!("{:.3}", ms as f64 / 1000.0));
    });

    let media_info_timer = Rc::new(Timer::default());
    let ui_w_milr = ui.as_weak();
    let timer_milr = Rc::clone(&media_info_timer);
    ui.on_toggle_media_info_live_refresh(move |on| {
        if !on {
            timer_milr.stop();
            return;
        }
        let uw = ui_w_milr.clone();
        timer_milr.start(TimerMode::Repeated, Duration::from_secs(1), move || {
            if let Some(app) = uw.upgrade() {
                if app.get_show_media_info() {
                    app.invoke_open_media_info_modal();
                }
            }
        });
    });

    let ui_w_cmi = ui.as_weak();
    ui.on_copy_media_info(move || {
        if let Some(app) = ui_w_cmi.upgrade() {
            app.set_media_info_copied(true);
        }
    });

    let ui_w_rpl = ui.as_weak();
    let st_rpl = Arc::clone(&state);
    ui.on_rename_playlist(move |pid, name| {
        let _ = st_rpl.database().rename_playlist(pid.as_str(), name.as_str());
        if let Some(app) = ui_w_rpl.upgrade() {
            refresh_playlists_ui(&app, &st_rpl);
        }
    });

    let ui_w_apl = ui.as_weak();
    let st_apl = Arc::clone(&state);
    ui.on_add_to_playlist_file(move |pid, path| {
        let _ = st_apl
            .database()
            .add_files_to_playlist(pid.as_str(), &[path.to_string()]);
        if let Some(app) = ui_w_apl.upgrade() {
            refresh_playlists_ui(&app, &st_apl);
        }
    });

    let ui_w_fc = ui.as_weak();
    let st_fc = Arc::clone(&state);
    ui.on_capture_frame(move |_fmt| {
        let res = st_fc.player().capture_frame(None);
        if let Some(app) = ui_w_fc.upgrade() {
            if res.success {
                if let Some(ref path) = res.file_path {
                    app.set_frame_capture_saved_path(path.clone().into());
                    if let Ok(img) = slint::Image::load_from_path(Path::new(path)) {
                        app.set_frame_capture_preview(img);
                        app.set_frame_capture_has_preview(true);
                    }
                    app.set_frame_capture_status(format!("Saved frame to {path}").into());
                } else {
                    app.set_frame_capture_status("Frame captured.".into());
                }
            } else {
                app.set_frame_capture_status(
                    res.error
                        .unwrap_or_else(|| "Frame capture failed.".to_string())
                        .into(),
                );
            }
        }
    });

    ui.run()?;
    nosved_player_desktop_lib::windows::media_keys::uninstall();
    if let Some(ov) = overlay_slot.borrow_mut().take() {
        let _ = ov.hide();
    }
    let _ = state.shutdown();
    Ok(())
}
