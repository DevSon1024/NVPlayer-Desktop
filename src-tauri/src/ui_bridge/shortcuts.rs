use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShortcutScope {
    Global,
    Player,
}

impl ShortcutScope {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Global => "global",
            Self::Player => "player",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ShortcutActionDef {
    pub id: &'static str,
    pub label: &'static str,
    pub category: &'static str,
    pub default_combo: &'static str,
    pub scope: ShortcutScope,
}

pub const SHORTCUT_ACTIONS: &[ShortcutActionDef] = &[
    // Playback
    ShortcutActionDef {
        id: "playPause",
        label: "Play / Pause",
        category: "Playback",
        default_combo: "Space",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "playPauseAlt",
        label: "Play / Pause (Alternate)",
        category: "Playback",
        default_combo: "K",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "mute",
        label: "Mute / Unmute",
        category: "Playback",
        default_combo: "M",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "nextTrack",
        label: "Next Playlist Video",
        category: "Playback",
        default_combo: "N",
        scope: ShortcutScope::Player,
    },
    ShortcutActionDef {
        id: "prevTrack",
        label: "Previous Playlist Video",
        category: "Playback",
        default_combo: "P",
        scope: ShortcutScope::Player,
    },
    ShortcutActionDef {
        id: "openFile",
        label: "Open Video File",
        category: "Playback",
        default_combo: "O",
        scope: ShortcutScope::Player,
    },
    // Seeking & Speed
    ShortcutActionDef {
        id: "seekForward",
        label: "Seek Forward",
        category: "Seeking & Speed",
        default_combo: "ArrowRight",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "seekBackward",
        label: "Seek Backward",
        category: "Seeking & Speed",
        default_combo: "ArrowLeft",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "seekForwardLong",
        label: "Seek Forward (10s)",
        category: "Seeking & Speed",
        default_combo: "L",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "seekBackwardLong",
        label: "Seek Backward (10s)",
        category: "Seeking & Speed",
        default_combo: "J",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "volumeUp",
        label: "Volume Up",
        category: "Seeking & Speed",
        default_combo: "ArrowUp",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "volumeDown",
        label: "Volume Down",
        category: "Seeking & Speed",
        default_combo: "ArrowDown",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "frameCapture",
        label: "Frame Capture Mode",
        category: "Seeking & Speed",
        default_combo: "Ctrl+Shift+F",
        scope: ShortcutScope::Player,
    },
    // Audio & Subtitles
    ShortcutActionDef {
        id: "audioTracks",
        label: "Audio Tracks",
        category: "Audio & Subtitles",
        default_combo: "A",
        scope: ShortcutScope::Player,
    },
    ShortcutActionDef {
        id: "subtitleTracks",
        label: "Subtitle Tracks",
        category: "Audio & Subtitles",
        default_combo: "S",
        scope: ShortcutScope::Player,
    },
    // Window & View
    ShortcutActionDef {
        id: "playerFullscreen",
        label: "Player Fullscreen",
        category: "Window & View",
        default_combo: "F",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "appFullscreen",
        label: "Window Fullscreen",
        category: "Window & View",
        default_combo: "F11",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "toggleSidebar",
        label: "Toggle Sidebar",
        category: "Window & View",
        default_combo: "Ctrl+B",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "navigateBack",
        label: "Previous Page",
        category: "Window & View",
        default_combo: "Alt+ArrowLeft",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "navigateForward",
        label: "Next Page",
        category: "Window & View",
        default_combo: "Alt+ArrowRight",
        scope: ShortcutScope::Global,
    },
    // Library & Tools
    ShortcutActionDef {
        id: "globalSearch",
        label: "Global Search",
        category: "Library & Tools",
        default_combo: "Ctrl+F",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "openUrl",
        label: "Open Network Stream",
        category: "Library & Tools",
        default_combo: "Ctrl+U",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "mediaInfo",
        label: "Media Properties",
        category: "Library & Tools",
        default_combo: "Ctrl+I",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "mediaInfoAlt",
        label: "Selected Item Properties",
        category: "Library & Tools",
        default_combo: "Alt+Enter",
        scope: ShortcutScope::Global,
    },
    ShortcutActionDef {
        id: "shortcutsCheatsheet",
        label: "Shortcuts Cheatsheet",
        category: "Library & Tools",
        default_combo: "Shift+/",
        scope: ShortcutScope::Global,
    },
];

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct PersistedShortcuts {
    #[serde(default)]
    bindings: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ShortcutRegistry {
    bindings: HashMap<String, String>,
}

impl Default for ShortcutRegistry {
    fn default() -> Self {
        let mut bindings = HashMap::new();
        for def in SHORTCUT_ACTIONS {
            bindings.insert(def.id.to_string(), def.default_combo.to_string());
        }
        Self { bindings }
    }
}

impl ShortcutRegistry {
    pub fn load_from_json(raw: Option<&str>) -> Self {
        let mut reg = Self::default();
        let Some(text) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
            return reg;
        };
        if let Ok(parsed) = serde_json::from_str::<PersistedShortcuts>(text) {
            if !parsed.bindings.is_empty() {
                for (k, v) in parsed.bindings {
                    if reg.bindings.contains_key(&k) {
                        let norm = if v.trim().is_empty() {
                            String::new()
                        } else {
                            normalize_combo(&v)
                        };
                        reg.bindings.insert(k, norm);
                    }
                }
                return reg;
            }
        }
        if let Ok(flat) = serde_json::from_str::<HashMap<String, String>>(text) {
            for (k, v) in flat {
                if reg.bindings.contains_key(&k) {
                    let norm = if v.trim().is_empty() {
                        String::new()
                    } else {
                        normalize_combo(&v)
                    };
                    reg.bindings.insert(k, norm);
                }
            }
        }
        reg
    }

    pub fn to_json(&self) -> String {
        let payload = PersistedShortcuts {
            bindings: self.bindings.clone(),
        };
        serde_json::to_string(&payload).unwrap_or_else(|_| "{}".to_string())
    }

    pub fn get(&self, action_id: &str) -> &str {
        self.bindings.get(action_id).map(|s| s.as_str()).unwrap_or("")
    }

    pub fn set_binding(&mut self, action_id: &str, combo: &str) {
        if self.bindings.contains_key(action_id) {
            let norm = if combo.trim().is_empty() {
                String::new()
            } else {
                normalize_combo(combo)
            };
            self.bindings.insert(action_id.to_string(), norm);
        }
    }

    pub fn find_conflict(&self, action_id: &str, combo: &str) -> Option<(&'static str, &'static str)> {
        let norm = normalize_combo(combo);
        if norm.is_empty() {
            return None;
        }
        let target_def = SHORTCUT_ACTIONS.iter().find(|d| d.id == action_id)?;
        for def in SHORTCUT_ACTIONS {
            if def.id == action_id {
                continue;
            }
            let scopes_overlap = target_def.scope == ShortcutScope::Global
                || def.scope == ShortcutScope::Global
                || target_def.scope == def.scope;
            if scopes_overlap && self.get(def.id) == norm {
                return Some((def.id, def.label));
            }
        }
        None
    }

    pub fn replace_binding(&mut self, action_id: &str, conflict_id: &str, combo: &str) {
        self.set_binding(conflict_id, "");
        self.set_binding(action_id, combo);
    }

    pub fn swap_binding(&mut self, action_id: &str, conflict_id: &str) {
        let a = self.get(action_id).to_string();
        let b = self.get(conflict_id).to_string();
        self.set_binding(action_id, &b);
        self.set_binding(conflict_id, &a);
    }

    pub fn reset_action(&mut self, action_id: &str) {
        if let Some(def) = SHORTCUT_ACTIONS.iter().find(|d| d.id == action_id) {
            self.bindings
                .insert(def.id.to_string(), def.default_combo.to_string());
        }
    }

    pub fn reset_all(&mut self) {
        *self = Self::default();
    }

    pub fn custom_count(&self) -> usize {
        SHORTCUT_ACTIONS
            .iter()
            .filter(|def| self.get(def.id) != def.default_combo)
            .count()
    }

    pub fn match_action(&self, combo: &str, in_player: bool) -> Option<&'static str> {
        let norm = normalize_combo(combo);
        if norm.is_empty() {
            return None;
        }
        if in_player {
            if let Some(def) = SHORTCUT_ACTIONS
                .iter()
                .find(|d| d.scope == ShortcutScope::Player && self.get(d.id) == norm)
            {
                return Some(def.id);
            }
        }
        SHORTCUT_ACTIONS
            .iter()
            .find(|d| d.scope == ShortcutScope::Global && self.get(d.id) == norm)
            .map(|d| d.id)
    }
}

pub fn normalize_combo(raw: &str) -> String {
    let mut ctrl = false;
    let mut alt = false;
    let mut shift = false;
    let mut key = String::new();

    for part in raw.split('+').map(str::trim).filter(|s| !s.is_empty()) {
        match part.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => ctrl = true,
            "alt" => alt = true,
            "shift" => shift = true,
            "meta" | "super" | "win" => {}
            " " | "space" | "spacebar" => key = "Space".to_string(),
            "left" | "arrowleft" => key = "ArrowLeft".to_string(),
            "right" | "arrowright" => key = "ArrowRight".to_string(),
            "up" | "arrowup" => key = "ArrowUp".to_string(),
            "down" | "arrowdown" => key = "ArrowDown".to_string(),
            "enter" | "return" => key = "Enter".to_string(),
            "escape" | "esc" => key = "Escape".to_string(),
            "backspace" => key = "Backspace".to_string(),
            other => {
                if other.len() == 1 {
                    key = other.to_ascii_uppercase();
                } else if other.starts_with('f') && other[1..].chars().all(|c| c.is_ascii_digit()) {
                    key = other.to_ascii_uppercase();
                } else {
                    key = part.to_string();
                }
            }
        }
    }

    if key.is_empty() {
        return String::new();
    }

    let mut out = Vec::new();
    if ctrl {
        out.push("Ctrl".to_string());
    }
    if alt {
        out.push("Alt".to_string());
    }
    if shift {
        out.push("Shift".to_string());
    }
    out.push(key);
    out.join("+")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_combos_and_ignores_lone_modifiers() {
        assert_eq!(normalize_combo("ctrl+shift+f"), "Ctrl+Shift+F");
        assert_eq!(normalize_combo("alt+left"), "Alt+ArrowLeft");
        assert_eq!(normalize_combo("space"), "Space");
        assert_eq!(normalize_combo("Ctrl+Shift"), "");
    }

    #[test]
    fn backward_compatible_deserialization_fills_missing_defaults() {
        let reg = ShortcutRegistry::load_from_json(Some(r#"{"playPause":"P"}"#));
        assert_eq!(reg.get("playPause"), "P");
        assert_eq!(reg.get("globalSearch"), "Ctrl+F");
        assert_eq!(reg.custom_count(), 1);
    }

    #[test]
    fn detects_conflicts_and_supports_swap_and_replace() {
        let mut reg = ShortcutRegistry::default();
        let conflict = reg.find_conflict("mute", "Space");
        assert_eq!(conflict, Some(("playPause", "Play / Pause")));

        reg.swap_binding("mute", "playPause");
        assert_eq!(reg.get("mute"), "Space");
        assert_eq!(reg.get("playPause"), "M");

        reg.replace_binding("mute", "playPause", "M");
        assert_eq!(reg.get("mute"), "M");
        assert_eq!(reg.get("playPause"), "");
    }

    #[test]
    fn match_action_respects_player_scope() {
        let reg = ShortcutRegistry::default();
        assert_eq!(reg.match_action("A", false), None);
        assert_eq!(reg.match_action("A", true), Some("audioTracks"));
        assert_eq!(reg.match_action("Space", false), Some("playPause"));
    }
}
