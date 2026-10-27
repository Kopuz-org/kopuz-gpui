//! Live colors: the palette matugen or pywal writes for the wallpaper, followed as it is rewritten, as the Dioxus app's live theme.

use std::collections::HashMap;
use std::path::PathBuf;

use gpui_kit::{App, Window};

use crate::{Colors, apply, palette};

/// The theme id `Ui::theme` stores for it.
pub const LIVE: &str = "live";

/// What `data/matugen/kopuz.json` is registered to write, beside the daemon's own config.
const MATUGEN_FILE: &str = "matugen.json";

/// Pywal's sixteen colours onto the palette tokens, the Dioxus app's `PYWAL_MAP`.
const PYWAL_MAP: &[(&str, &str, &str)] = &[
    ("bg", "special", "background"),
    ("text", "special", "foreground"),
    ("text-muted", "colors", "color8"),
    ("surface", "colors", "color7"),
    ("progress", "colors", "color2"),
    ("accent-soft", "colors", "color12"),
    ("accent", "colors", "color4"),
    ("accent-alt", "colors", "color6"),
    ("accent-deep", "colors", "color0"),
    ("highlight", "colors", "color13"),
    ("highlight-dark", "colors", "color5"),
    ("danger", "colors", "color1"),
    ("raised", "colors", "color0"),
];

/// The configured palette file, else matugen's when it exists, else pywal's, else where matugen would write.
pub fn live_path(configured: &str) -> PathBuf {
    if !configured.is_empty() {
        return PathBuf::from(configured);
    }
    let matugen = directories::ProjectDirs::from("moe", "kopuz", "kopuz")
        .map(|dirs| dirs.config_dir().join(MATUGEN_FILE))
        .unwrap_or_else(|| PathBuf::from(MATUGEN_FILE));
    if matugen.exists() {
        return matugen;
    }
    pywal_path().filter(|path| path.exists()).unwrap_or(matugen)
}

/// Pywal follows XDG on every platform it runs on, so this skips `directories`.
fn pywal_path() -> Option<PathBuf> {
    let cache = match std::env::var_os("XDG_CACHE_HOME") {
        Some(dir) if !dir.is_empty() => PathBuf::from(dir),
        _ => PathBuf::from(std::env::var_os("HOME")?).join(".cache"),
    };
    Some(cache.join("wal").join("colors.json"))
}

/// The palette a rendered template or pywal's `colors.json` describes; tokens it leaves out keep the default's.
pub fn live_colors(raw: &str) -> Option<Colors> {
    let value: serde_json::Value = serde_json::from_str(raw).ok()?;
    let vars = pywal_vars(&value).unwrap_or_else(|| flat_vars(&value));
    let mut colors: Colors = palette("default")?.into();
    colors.overlay(&vars);
    Some(colors)
}

/// Both groups together are what tells pywal's file from a flat matugen render.
fn pywal_vars(value: &serde_json::Value) -> Option<HashMap<String, String>> {
    let has_group = |key| value.get(key).is_some_and(serde_json::Value::is_object);
    if !(has_group("special") && has_group("colors")) {
        return None;
    }
    Some(
        PYWAL_MAP
            .iter()
            .filter_map(|(token, group, key)| {
                let hex = value.get(group)?.get(key)?.as_str()?;
                Some((token.to_string(), hex.to_string()))
            })
            .collect(),
    )
}

fn flat_vars(value: &serde_json::Value) -> HashMap<String, String> {
    value
        .as_object()
        .map(|object| {
            object
                .iter()
                .filter_map(|(key, value)| Some((key.clone(), value.as_str()?.to_string())))
                .collect()
        })
        .unwrap_or_default()
}

/// The file text the live theme was last built from; `None` until it is first read.
#[derive(Default)]
struct LiveSeed(Option<Option<String>>);

impl gpui_kit::Global for LiveSeed {}

/// Recolor when the palette file's text changed since the last call; cheap enough to poll.
pub fn follow_live(configured: &str, window: Option<&mut Window>, cx: &mut App) {
    let path = live_path(configured);
    // Every palette is the same length of fixed-width hex, so the text is compared rather than an mtime.
    let raw = std::fs::read_to_string(&path).ok();
    let seed = cx.default_global::<LiveSeed>();
    if seed.0.as_ref() == Some(&raw) {
        return;
    }
    seed.0 = Some(raw.clone());
    let colors = match raw {
        Some(raw) => match live_colors(&raw) {
            Some(colors) => colors,
            // A matugen render is not atomic, and a broken template is the user's to fix: keep what is showing.
            None => {
                tracing::warn!(path = %path.display(), "the live palette is not valid JSON");
                return;
            }
        },
        None => match palette("default") {
            Some(palette) => palette.into(),
            None => return,
        },
    };
    apply(LIVE, &colors, window, cx);
}

/// Forget the palette last read, so the next follow applies it again.
pub fn reset_live(cx: &mut App) {
    cx.default_global::<LiveSeed>().0 = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rendered_template_sets_the_tokens_it_names() {
        let colors = live_colors(r##"{"bg": "#f8f9ff", "accent": "#3a608f"}"##).expect("parses");
        assert_eq!(colors.bg, "#f8f9ff");
        assert_eq!(colors.accent, "#3a608f");
        assert!(!colors.dark);
    }

    #[test]
    fn missing_tokens_keep_the_default() {
        let default: Colors = palette("default").expect("default theme").into();
        let colors = live_colors(r##"{"bg": "#101010", "alpha": 100}"##).expect("parses");
        assert_eq!(colors.danger, default.danger);
        assert!(colors.dark);
    }

    #[test]
    fn malformed_json_is_refused() {
        assert!(live_colors("{ not json").is_none());
    }

    #[test]
    fn pywal_colors_json_is_mapped_without_a_template() {
        let colors = live_colors(
            r##"{
                "wallpaper": "/home/me/wall.png",
                "special": {"background": "#1d2021", "foreground": "#d4be98"},
                "colors": {"color0": "#1b1b1b", "color1": "#ea6962", "color4": "#7daea3"}
            }"##,
        )
        .expect("parses");
        assert_eq!(colors.bg, "#1d2021");
        assert_eq!(colors.text, "#d4be98");
        assert_eq!(colors.danger, "#ea6962");
        assert_eq!(colors.accent, "#7daea3");
    }

    #[test]
    fn the_shipped_template_names_all_thirteen_tokens() {
        let template = include_str!("../../../data/matugen/kopuz.json");
        let rendered = template.replace(['{', '}'], "");
        let keys: Vec<&str> = rendered
            .lines()
            .filter_map(|line| line.trim().strip_prefix('"')?.split('"').next())
            .collect();
        for token in PYWAL_MAP.iter().map(|(token, _, _)| *token) {
            assert!(keys.contains(&token), "{token} missing from the template");
        }
    }
}
