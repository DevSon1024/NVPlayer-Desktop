use std::collections::HashMap;

use serde::{Deserialize, Serialize};

pub const MAX_HISTORY_ENTRIES: usize = 50;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum NavView {
    Home,
    Library,
    Playlists,
    Recent,
    Settings,
    Player,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NavEntry {
    pub view: NavView,
    pub library_folder: Option<String>,
    pub playlist_id: Option<String>,
    pub settings_tab: Option<String>,
    pub label: String,
}

impl NavEntry {
    pub fn same_route(&self, other: &Self) -> bool {
        self.view == other.view
            && self.library_folder == other.library_folder
            && self.playlist_id == other.playlist_id
            && self.settings_tab == other.settings_tab
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LastVisitedRoute {
    pub view: NavView,
    #[serde(default)]
    pub library_folder: Option<String>,
    #[serde(default)]
    pub playlist_id: Option<String>,
    #[serde(default)]
    pub settings_tab: Option<String>,
}

pub fn build_nav_label(
    view: NavView,
    library_folder: Option<&str>,
    playlist_name: Option<&str>,
    settings_tab: Option<&str>,
) -> String {
    match view {
        NavView::Home => "Home".to_string(),
        NavView::Library => {
            if let Some(folder) = library_folder.filter(|s| !s.is_empty()) {
                let name = folder
                    .split(['/', '\\'])
                    .rfind(|s| !s.is_empty())
                    .unwrap_or(folder);
                format!("Library - {name}")
            } else {
                "Library".to_string()
            }
        }
        NavView::Recent => "Recent".to_string(),
        NavView::Playlists => {
            if let Some(name) = playlist_name.filter(|s| !s.is_empty()) {
                format!("Playlists - {name}")
            } else {
                "Playlists".to_string()
            }
        }
        NavView::Settings => {
            if let Some(tab) = settings_tab.filter(|s| !s.is_empty()) {
                let mut chars = tab.chars();
                let cap = match chars.next() {
                    Some(c) => format!("{}{}", c.to_uppercase(), chars.as_str()),
                    None => String::new(),
                };
                format!("Settings - {cap}")
            } else {
                "Settings".to_string()
            }
        }
        NavView::Player => "Now Playing".to_string(),
    }
}

pub fn sanitize_last_visited_route(raw: Option<&str>) -> Option<LastVisitedRoute> {
    let text = raw?.trim();
    if text.is_empty() || text == "null" {
        return None;
    }
    let parsed: LastVisitedRoute = serde_json::from_str(text).ok()?;
    if parsed.view == NavView::Player {
        return None;
    }
    Some(parsed)
}

pub struct NavigationHistory {
    entries: Vec<NavEntry>,
    index: usize,
    scroll_positions: HashMap<usize, f32>,
    has_user_navigated: bool,
}

impl Default for NavigationHistory {
    fn default() -> Self {
        Self::new(NavEntry {
            view: NavView::Home,
            library_folder: None,
            playlist_id: None,
            settings_tab: None,
            label: "Home".to_string(),
        })
    }
}

impl NavigationHistory {
    pub fn new(initial: NavEntry) -> Self {
        Self {
            entries: vec![initial],
            index: 0,
            scroll_positions: HashMap::new(),
            has_user_navigated: false,
        }
    }

    pub fn current(&self) -> &NavEntry {
        &self.entries[self.index]
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn current_index(&self) -> usize {
        self.index
    }

    pub fn set_scroll_position(&mut self, scroll_y: f32) {
        self.scroll_positions.insert(self.index, scroll_y.max(0.0));
    }

    pub fn current_scroll_position(&self) -> f32 {
        self.scroll_positions.get(&self.index).copied().unwrap_or(0.0)
    }

    pub fn navigate(&mut self, entry: NavEntry) -> bool {
        self.has_user_navigated = true;
        if self.entries[self.index].same_route(&entry) {
            return false;
        }

        // Trim forward branch
        self.entries.truncate(self.index + 1);
        self.scroll_positions.retain(|k, _| *k <= self.index);
        self.entries.push(entry);

        if self.entries.len() > MAX_HISTORY_ENTRIES {
            let overflow = self.entries.len() - MAX_HISTORY_ENTRIES;
            self.entries.drain(0..overflow);
            let mut shifted = HashMap::new();
            for (k, v) in self.scroll_positions.drain() {
                if k >= overflow {
                    shifted.insert(k - overflow, v);
                }
            }
            self.scroll_positions = shifted;
        }

        self.index = self.entries.len() - 1;
        true
    }

    pub fn replace_current(&mut self, entry: NavEntry) {
        if let Some(slot) = self.entries.get_mut(self.index) {
            *slot = entry;
        }
    }

    pub fn hydrate_initial(&mut self, entry: NavEntry) -> bool {
        if self.has_user_navigated || self.entries.len() != 1 || self.index != 0 {
            return false;
        }
        if self.entries[0].same_route(&entry) {
            return false;
        }
        self.entries[0] = entry;
        true
    }

    fn find_target_index(&self, step: isize, can_enter_player: bool) -> Option<usize> {
        let mut idx = self.index as isize + step;
        while idx >= 0 && (idx as usize) < self.entries.len() {
            let candidate = &self.entries[idx as usize];
            if candidate.view != NavView::Player || can_enter_player {
                return Some(idx as usize);
            }
            idx += step;
        }
        None
    }

    pub fn can_go_back(&self, can_enter_player: bool) -> bool {
        self.find_target_index(-1, can_enter_player).is_some()
    }

    pub fn can_go_forward(&self, can_enter_player: bool) -> bool {
        self.find_target_index(1, can_enter_player).is_some()
    }

    pub fn back_entry(&self, can_enter_player: bool) -> Option<&NavEntry> {
        self.find_target_index(-1, can_enter_player)
            .and_then(|i| self.entries.get(i))
    }

    pub fn forward_entry(&self, can_enter_player: bool) -> Option<&NavEntry> {
        self.find_target_index(1, can_enter_player)
            .and_then(|i| self.entries.get(i))
    }

    pub fn go_back(&mut self, can_enter_player: bool) -> Option<&NavEntry> {
        self.has_user_navigated = true;
        let target = self.find_target_index(-1, can_enter_player)?;
        self.index = target;
        self.entries.get(self.index)
    }

    pub fn go_forward(&mut self, can_enter_player: bool) -> Option<&NavEntry> {
        self.has_user_navigated = true;
        let target = self.find_target_index(1, can_enter_player)?;
        self.index = target;
        self.entries.get(self.index)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(view: NavView, label: &str) -> NavEntry {
        NavEntry {
            view,
            library_folder: None,
            playlist_id: None,
            settings_tab: None,
            label: label.to_string(),
        }
    }

    #[test]
    fn deduplicates_identical_routes_and_trims_forward_branch() {
        let mut hist = NavigationHistory::default();
        assert!(!hist.navigate(entry(NavView::Home, "Home")));
        assert!(hist.navigate(entry(NavView::Library, "Library")));
        assert!(hist.navigate(entry(NavView::Recent, "Recent")));
        assert_eq!(hist.len(), 3);

        assert_eq!(hist.go_back(false).unwrap().view, NavView::Library);
        assert!(hist.can_go_forward(false));

        assert!(hist.navigate(entry(NavView::Settings, "Settings")));
        assert!(!hist.can_go_forward(false));
        assert_eq!(hist.len(), 3);
    }

    #[test]
    fn caps_history_at_50_entries_and_shifts_scroll_positions() {
        let mut hist = NavigationHistory::default();
        hist.set_scroll_position(120.0);
        for i in 1..=60 {
            let folder = format!("C:\\Videos\\Folder{i}");
            hist.navigate(NavEntry {
                view: NavView::Library,
                library_folder: Some(folder),
                playlist_id: None,
                settings_tab: None,
                label: format!("Folder{i}"),
            });
            hist.set_scroll_position(i as f32 * 10.0);
        }
        assert_eq!(hist.len(), MAX_HISTORY_ENTRIES);
        assert_eq!(hist.current_scroll_position(), 600.0);
    }

    #[test]
    fn skips_player_entries_when_no_active_media() {
        let mut hist = NavigationHistory::default();
        hist.navigate(entry(NavView::Player, "Now Playing"));
        hist.navigate(entry(NavView::Library, "Library"));

        assert_eq!(hist.back_entry(false).unwrap().view, NavView::Home);
        assert_eq!(hist.back_entry(true).unwrap().view, NavView::Player);
        assert_eq!(hist.go_back(false).unwrap().view, NavView::Home);
    }

    #[test]
    fn sanitizes_last_visited_route_and_rejects_player() {
        assert!(sanitize_last_visited_route(None).is_none());
        assert!(sanitize_last_visited_route(Some("null")).is_none());
        assert!(sanitize_last_visited_route(Some(r#"{"view":"player"}"#)).is_none());

        let valid = sanitize_last_visited_route(Some(
            r#"{"view":"library","libraryFolder":"D:\\Movies"}"#,
        ))
        .expect("valid route must parse");
        assert_eq!(valid.view, NavView::Library);
        assert_eq!(valid.library_folder.as_deref(), Some("D:\\Movies"));
    }
}
