#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContextMenuEntry {
    pub id: String,
    pub label: String,
    pub icon_name: String,
    pub shortcut: String,
    pub danger: bool,
    pub disabled: bool,
    pub separator: bool,
    pub target: String,
}

impl ContextMenuEntry {
    pub fn item(id: &str, label: &str, icon_name: &str, target: &str) -> Self {
        Self {
            id: id.to_string(),
            label: label.to_string(),
            icon_name: icon_name.to_string(),
            shortcut: String::new(),
            danger: false,
            disabled: false,
            separator: false,
            target: target.to_string(),
        }
    }

    pub fn separator() -> Self {
        Self {
            id: String::new(),
            label: String::new(),
            icon_name: String::new(),
            shortcut: String::new(),
            danger: false,
            disabled: false,
            separator: true,
            target: String::new(),
        }
    }

    pub fn with_shortcut(mut self, shortcut: &str) -> Self {
        self.shortcut = shortcut.to_string();
        self
    }

    pub fn with_danger(mut self, danger: bool) -> Self {
        self.danger = danger;
        self
    }

    pub fn with_disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

pub fn build_video_menu(file_path: &str, resume_label: Option<&str>) -> Vec<ContextMenuEntry> {
    let mut items = Vec::new();
    if let Some(label) = resume_label {
        items.push(ContextMenuEntry::item("play-resume", label, "play", file_path));
        items.push(ContextMenuEntry::item(
            "play-start",
            "Play From Start",
            "rotate-ccw",
            file_path,
        ));
    } else {
        items.push(ContextMenuEntry::item(
            "play-start",
            "Play Video",
            "play",
            file_path,
        ));
    }
    items.push(ContextMenuEntry::separator());
    items.push(ContextMenuEntry::item(
        "reveal-explorer",
        "Reveal in Windows Explorer",
        "folder-open",
        file_path,
    ));
    items.push(
        ContextMenuEntry::item("media-info", "Properties", "info", file_path)
            .with_shortcut("Alt+Enter"),
    );
    items
}

pub fn build_mini_player_menu(
    paused: bool,
    muted: bool,
    has_prev: bool,
    has_next: bool,
) -> Vec<ContextMenuEntry> {
    vec![
        ContextMenuEntry::item(
            "mini-toggle-play",
            if paused { "Play" } else { "Pause" },
            if paused { "play" } else { "pause" },
            "",
        )
        .with_shortcut("Space"),
        ContextMenuEntry::item(
            "mini-toggle-mute",
            if muted { "Unmute" } else { "Mute" },
            if muted { "volume" } else { "mute" },
            "",
        )
        .with_shortcut("M"),
        ContextMenuEntry::separator(),
        ContextMenuEntry::item("mini-prev", "Previous Video", "prev", "").with_disabled(!has_prev),
        ContextMenuEntry::item("mini-next", "Next Video", "next", "").with_disabled(!has_next),
        ContextMenuEntry::separator(),
        ContextMenuEntry::item("mini-expand", "Expand to Player", "fullscreen", ""),
    ]
}

pub fn build_page_menu(
    active_view: &str,
    has_active_media: bool,
    is_light: bool,
) -> Vec<ContextMenuEntry> {
    let mut items = vec![
        ContextMenuEntry::item("open-file", "Open Video File...", "folder-open", ""),
        ContextMenuEntry::item("refresh-library", "Refresh Library", "refresh", ""),
        ContextMenuEntry::separator(),
    ];

    if has_active_media && active_view != "player" {
        items.push(ContextMenuEntry::item(
            "nav-player",
            "Back to Now Playing",
            "play",
            "",
        ));
    }
    if active_view != "home" {
        items.push(ContextMenuEntry::item("nav-home", "Go to Home", "home", ""));
    }
    if active_view != "library" {
        items.push(ContextMenuEntry::item(
            "nav-library",
            "Go to Library",
            "library",
            "",
        ));
    }
    if active_view != "playlists" {
        items.push(ContextMenuEntry::item(
            "nav-playlists",
            "Go to Playlists",
            "playlists",
            "",
        ));
    }
    if active_view != "recent" {
        items.push(ContextMenuEntry::item(
            "nav-recent",
            "Go to Recent",
            "recent",
            "",
        ));
    }
    if active_view != "settings" {
        items.push(ContextMenuEntry::item(
            "nav-settings",
            "Open Settings",
            "settings",
            "",
        ));
    }

    items.push(ContextMenuEntry::separator());
    items.push(ContextMenuEntry::item(
        "toggle-theme",
        if is_light {
            "Switch to Dark Mode"
        } else {
            "Switch to Light Mode"
        },
        "palette",
        "",
    ));
    items.push(
        ContextMenuEntry::item("toggle-fullscreen", "Toggle App Fullscreen", "fullscreen", "")
            .with_shortcut("F11"),
    );

    items
}
