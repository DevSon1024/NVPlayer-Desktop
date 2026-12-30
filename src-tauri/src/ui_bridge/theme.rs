use std::collections::BTreeMap;

use crate::app::state::AppState;
use crate::windows::TitleBarThemeMode;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedThemeState {
    pub mode_str: String,
    pub theme_mode: TitleBarThemeMode,
    pub is_effective_dark: bool,
    pub is_amoled: bool,
    pub accent_preset: String,
    pub high_contrast: bool,
    pub compact_ui: bool,
    pub caption_hex: &'static str,
    pub text_hex: &'static str,
}

const VALID_PALETTES: &[&str] = &[
    "default",
    "seal",
    "amoled",
    "nord",
    "catppuccin",
    "sunset",
    "ocean",
    "cinematic",
    "blue",
    "emerald",
    "rose",
    "midnight",
];

pub fn normalize_accent_preset(raw: Option<&str>) -> String {
    let candidate = raw.unwrap_or("default").trim().to_ascii_lowercase();
    if VALID_PALETTES.contains(&candidate.as_str()) {
        candidate
    } else {
        "default".to_string()
    }
}

pub fn resolve_theme_state(settings: &BTreeMap<String, String>) -> ResolvedThemeState {
    let mode_str = settings
        .get("theme")
        .or_else(|| settings.get("themeMode"))
        .map(|v| v.as_str())
        .unwrap_or("dark")
        .to_string();

    let is_amoled = settings
        .get("amoledMode")
        .or_else(|| settings.get("isAmoledTheme"))
        .map(|v| v == "true")
        .unwrap_or(false);

    let accent_preset = normalize_accent_preset(
        settings.get("accentPalette").map(|v| v.as_str()),
    );
    let high_contrast = settings
        .get("highContrast")
        .map(|v| v == "true")
        .unwrap_or(false);
    let compact_ui = settings
        .get("compactUi")
        .map(|v| v == "true")
        .unwrap_or(false);

    let theme_mode = TitleBarThemeMode::parse(&mode_str).unwrap_or(TitleBarThemeMode::Dark);
    let is_effective_dark = match theme_mode {
        TitleBarThemeMode::Light => false,
        TitleBarThemeMode::Dark => true,
        TitleBarThemeMode::System => {
            #[cfg(windows)]
            {
                crate::windows::title_bar::query_system_is_dark_mode()
            }
            #[cfg(not(windows))]
            {
                true
            }
        }
    };

    let (caption_hex, text_hex) = if !is_effective_dark {
        ("#f8fafc", "#0f172a")
    } else if is_amoled || accent_preset == "amoled" {
        ("#000000", "#ffffff")
    } else {
        match accent_preset.as_str() {
            "nord" => ("#1d212a", "#eceff4"),
            "catppuccin" => ("#181825", "#f5e0dc"),
            "ocean" => ("#070910", "#e0f2fe"),
            _ => ("#12141a", "#e2e2e9"),
        }
    };

    ResolvedThemeState {
        mode_str,
        theme_mode,
        is_effective_dark,
        is_amoled,
        accent_preset,
        high_contrast,
        compact_ui,
        caption_hex,
        text_hex,
    }
}

pub fn sync_dwm_title_bar(state: &AppState, resolved: &ResolvedThemeState) {
    let _ = state.windows().set_title_bar_theme_with_colors(
        resolved.theme_mode,
        resolved.is_amoled,
        Some(resolved.caption_hex),
        Some(resolved.text_hex),
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolves_dark_light_amoled_and_palette_dwm_colors() {
        let mut map = BTreeMap::new();
        map.insert("theme".to_string(), "dark".to_string());
        map.insert("accentPalette".to_string(), "nord".to_string());
        let dark_nord = resolve_theme_state(&map);
        assert!(dark_nord.is_effective_dark);
        assert_eq!(dark_nord.caption_hex, "#1d212a");

        map.insert("amoledMode".to_string(), "true".to_string());
        let amoled = resolve_theme_state(&map);
        assert_eq!(amoled.caption_hex, "#000000");

        map.insert("theme".to_string(), "light".to_string());
        let light = resolve_theme_state(&map);
        assert!(!light.is_effective_dark);
        assert_eq!(light.caption_hex, "#f8fafc");
        assert_eq!(light.text_hex, "#0f172a");
    }

    #[test]
    fn normalizes_unknown_accent_preset_to_default() {
        assert_eq!(normalize_accent_preset(Some("catppuccin")), "catppuccin");
        assert_eq!(normalize_accent_preset(Some("nonexistent")), "default");
        assert_eq!(normalize_accent_preset(None), "default");
    }
}
