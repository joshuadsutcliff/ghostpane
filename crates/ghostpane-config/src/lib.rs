#![forbid(unsafe_code)]

use nexus_glass::NexusGlassParams;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;
use thiserror::Error;

/// Errors returned when loading a Ghostty configuration file from disk.
#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("failed to read config file '{path}': {source}")]
    Io {
        path: String,
        #[source]
        source: std::io::Error,
    },
}

/// Non-fatal diagnostic produced while parsing `config.ghostty` or rendering WezTerm Lua.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConfigWarning {
    pub line: Option<usize>,
    pub key: Option<String>,
    pub message: String,
}

impl ConfigWarning {
    fn new(line: Option<usize>, key: Option<&str>, message: impl Into<String>) -> Self {
        Self {
            line,
            key: key.map(ToOwned::to_owned),
            message: message.into(),
        }
    }
}

impl fmt::Display for ConfigWarning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.line, self.key.as_deref()) {
            (Some(line), Some(key)) => write!(f, "line {line} ({key}): {}", self.message),
            (Some(line), None) => write!(f, "line {line}: {}", self.message),
            (None, Some(key)) => write!(f, "({key}): {}", self.message),
            (None, None) => f.write_str(&self.message),
        }
    }
}

/// Single Ghostty `keybind = <combo>=<action>` entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Keybind {
    pub combo: String,
    pub action: String,
}

/// Parsed `config.ghostty` model combining Ghostty terminal settings and NexusGlass parameters.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GhosttyConfig {
    pub command: Option<String>,
    pub font_family: Option<String>,
    pub font_size: Option<f32>,
    pub palette: BTreeMap<u8, String>,
    pub background: Option<String>,
    pub foreground: Option<String>,
    pub cursor_color: Option<String>,
    pub cursor_text: Option<String>,
    pub selection_background: Option<String>,
    pub selection_foreground: Option<String>,
    pub scrollback_limit: Option<u64>,
    pub window_width: Option<u32>,
    pub window_height: Option<u32>,
    pub mouse_hide_while_typing: Option<bool>,
    pub confirm_close_surface: Option<bool>,
    pub bold_color: Option<String>,
    pub cursor_style: Option<String>,
    pub title: Option<String>,
    pub theme: Option<String>,
    pub keybinds: Vec<Keybind>,
    pub extra_ghostty: BTreeMap<String, String>,
    pub nexusglass_enabled: bool,
    pub nexusglass: NexusGlassParams,
}

impl Default for GhosttyConfig {
    fn default() -> Self {
        Self {
            command: None,
            font_family: None,
            font_size: None,
            palette: BTreeMap::new(),
            background: None,
            foreground: None,
            cursor_color: None,
            cursor_text: None,
            selection_background: None,
            selection_foreground: None,
            scrollback_limit: None,
            window_width: None,
            window_height: None,
            mouse_hide_while_typing: None,
            confirm_close_surface: None,
            bold_color: None,
            cursor_style: None,
            title: None,
            theme: None,
            keybinds: Vec::new(),
            extra_ghostty: BTreeMap::new(),
            nexusglass_enabled: true,
            nexusglass: NexusGlassParams::default(),
        }
    }
}

/// Result of parsing a `config.ghostty` document, including non-fatal warnings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParsedConfig {
    pub config: GhosttyConfig,
    pub warnings: Vec<ConfigWarning>,
}

/// Loads and parses a `config.ghostty` file from disk.
///
/// Syntax issues and unknown keys never fail parsing; they are returned as `warnings`.
pub fn load_ghostty_config(path: &Path) -> Result<ParsedConfig, ConfigError> {
    let raw = std::fs::read_to_string(path).map_err(|source| ConfigError::Io {
        path: path.display().to_string(),
        source,
    })?;
    Ok(parse_ghostty_config(&raw))
}

/// Parses `config.ghostty` text into a [`GhosttyConfig`] and deterministic [`ConfigWarning`] list.
///
/// Unknown keys and malformed lines never return an error; they record a warning and skip cleanly.
pub fn parse_ghostty_config(input: &str) -> ParsedConfig {
    let mut config = GhosttyConfig::default();
    let mut warnings = Vec::new();

    for (idx, raw_line) in input.lines().enumerate() {
        let line_no = idx + 1;
        let trimmed = raw_line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((raw_key, raw_val)) = trimmed.split_once('=') else {
            warnings.push(ConfigWarning::new(
                Some(line_no),
                None,
                format!("unparseable line: '{trimmed}'"),
            ));
            continue;
        };
        let key = raw_key.trim();
        let val = raw_val.trim();
        if key.is_empty() {
            warnings.push(ConfigWarning::new(
                Some(line_no),
                None,
                format!("missing key before '=': '{trimmed}'"),
            ));
            continue;
        }

        match key {
            "command" => config.command = non_empty(val),
            "font-family" => config.font_family = non_empty(val),
            "font-size" => match val.parse::<f32>() {
                Ok(size) if size.is_finite() && size > 0.0 => config.font_size = Some(size),
                _ => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid font-size '{val}' -- skipped"),
                )),
            },
            "palette" => {
                let Some((idx_str, hex)) = val.split_once('=') else {
                    warnings.push(ConfigWarning::new(
                        Some(line_no),
                        Some(key),
                        format!("invalid palette entry '{val}' (expected N=#hex) -- skipped"),
                    ));
                    continue;
                };
                let idx_trimmed = idx_str.trim();
                let hex_trimmed = hex.trim();
                match idx_trimmed.parse::<u8>() {
                    Ok(slot) if slot <= 15 && !hex_trimmed.is_empty() => {
                        config.palette.insert(slot, hex_trimmed.to_owned());
                    }
                    _ => warnings.push(ConfigWarning::new(
                        Some(line_no),
                        Some(key),
                        format!("invalid palette slot or color '{val}' -- skipped"),
                    )),
                }
            }
            "background" => config.background = non_empty(val),
            "foreground" => config.foreground = non_empty(val),
            "cursor-color" => config.cursor_color = non_empty(val),
            "cursor-text" => config.cursor_text = non_empty(val),
            "selection-background" => config.selection_background = non_empty(val),
            "selection-foreground" => config.selection_foreground = non_empty(val),
            "scrollback-limit" => match val.parse::<u64>() {
                Ok(limit) => config.scrollback_limit = Some(limit),
                Err(_) => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid scrollback-limit '{val}' -- skipped"),
                )),
            },
            "window-width" => match val.parse::<u32>() {
                Ok(w) if w > 0 => config.window_width = Some(w),
                _ => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid window-width '{val}' -- skipped"),
                )),
            },
            "window-height" => match val.parse::<u32>() {
                Ok(h) if h > 0 => config.window_height = Some(h),
                _ => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid window-height '{val}' -- skipped"),
                )),
            },
            "mouse-hide-while-typing" => match parse_bool(val) {
                Some(b) => config.mouse_hide_while_typing = Some(b),
                None => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid boolean '{val}' -- skipped"),
                )),
            },
            "confirm-close-surface" => match parse_bool(val) {
                Some(b) => config.confirm_close_surface = Some(b),
                None => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid boolean '{val}' -- skipped"),
                )),
            },
            "bold-color" => config.bold_color = non_empty(val),
            "cursor-style" => {
                if let Some(style) = non_empty(val) {
                    if !matches!(style.as_str(), "bar" | "block" | "underline") {
                        warnings.push(ConfigWarning::new(
                            Some(line_no),
                            Some(key),
                            format!("unrecognized cursor-style '{style}'"),
                        ));
                    }
                    config.cursor_style = Some(style);
                }
            }
            "title" => config.title = non_empty(val),
            "theme" => config.theme = non_empty(val),
            "keybind" => {
                let Some((combo, action)) = val.split_once('=') else {
                    warnings.push(ConfigWarning::new(
                        Some(line_no),
                        Some(key),
                        format!("keybind unparseable: '{val}'"),
                    ));
                    continue;
                };
                let combo = combo.trim();
                let action = action.trim();
                if combo.is_empty() || action.is_empty() {
                    warnings.push(ConfigWarning::new(
                        Some(line_no),
                        Some(key),
                        format!("keybind unparseable: '{val}'"),
                    ));
                    continue;
                }
                config.keybinds.push(Keybind {
                    combo: combo.to_owned(),
                    action: action.to_owned(),
                });
            }
            "window-subtitle"
            | "window-theme"
            | "window-padding-balance"
            | "window-save-state"
            | "clipboard-read"
            | "copy-on-select"
            | "background-blur" => {
                config
                    .extra_ghostty
                    .insert(key.to_owned(), val.to_owned());
            }
            "nexusglass-enabled" => match parse_bool(val) {
                Some(b) => config.nexusglass_enabled = b,
                None => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid boolean '{val}' -- keeping default"),
                )),
            },
            "nexusglass-frost" => {
                if let Some(v) = parse_percent(val, line_no, key, &mut warnings) {
                    config.nexusglass.frost = v;
                }
            }
            "nexusglass-tint" => {
                if let Some(v) = parse_percent(val, line_no, key, &mut warnings) {
                    config.nexusglass.tint = v;
                }
            }
            "nexusglass-refraction" => {
                if let Some(v) = parse_percent(val, line_no, key, &mut warnings) {
                    config.nexusglass.refraction = v;
                }
            }
            "nexusglass-saturation" => {
                if let Some(v) = parse_percent(val, line_no, key, &mut warnings) {
                    config.nexusglass.saturation = v;
                }
            }
            "nexusglass-surface-wash" => {
                if let Some(v) = parse_percent(val, line_no, key, &mut warnings) {
                    config.nexusglass.surface_wash = v;
                }
            }
            "nexusglass-freeze-behind" => match parse_bool(val) {
                Some(b) => config.nexusglass.freeze_behind = b,
                None => warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("invalid boolean '{val}' -- keeping default"),
                )),
            },
            _ => {
                warnings.push(ConfigWarning::new(
                    Some(line_no),
                    Some(key),
                    format!("unknown key '{key}' -- skipped"),
                ));
            }
        }
    }

    ParsedConfig { config, warnings }
}

/// Renders a deterministic `wezterm.lua` string from [`GhosttyConfig`] for backwards-compatible migration.
pub fn render_wezterm_lua(config: &GhosttyConfig) -> String {
    render_wezterm_lua_with_warnings(config).0
}

/// Renders `wezterm.lua` along with WezTerm migration warnings matching `legacy-ps1/ghostty2wez.ps1`.
pub fn render_wezterm_lua_with_warnings(config: &GhosttyConfig) -> (String, Vec<ConfigWarning>) {
    let mut lines = Vec::new();
    let mut warnings = Vec::new();

    lines.push("-- GENERATED by ghostpane-config from config.ghostty -- DO NOT EDIT BY HAND".to_owned());
    lines.push("local wezterm = require 'wezterm'".to_owned());
    lines.push("local act = wezterm.action".to_owned());
    lines.push("local config = wezterm.config_builder()".to_owned());
    lines.push("config.hide_tab_bar_if_only_one_tab = true".to_owned());

    if let Some(command) = config.command.as_deref() {
        let parts: Vec<String> = command
            .split_whitespace()
            .map(|p| format!("'{}'", escape_lua_single(p)))
            .collect();
        if !parts.is_empty() {
            lines.push(format!("config.default_prog = {{ {} }}", parts.join(", ")));
        }
    }
    if let Some(font) = config.font_family.as_deref() {
        lines.push(format!(
            "config.font = wezterm.font('{}')",
            escape_lua_single(font)
        ));
    }
    if let Some(size) = config.font_size {
        lines.push(format!("config.font_size = {size}"));
    }
    if let Some(limit) = config.scrollback_limit {
        lines.push(format!("config.scrollback_lines = {limit}"));
    }
    if let Some(w) = config.window_width {
        lines.push(format!("config.initial_cols = {w}"));
    }
    if let Some(h) = config.window_height {
        lines.push(format!("config.initial_rows = {h}"));
    }
    if config.mouse_hide_while_typing == Some(true) {
        lines.push("config.hide_mouse_cursor_when_typing = true".to_owned());
    }
    if config.confirm_close_surface == Some(true) {
        lines.push("config.window_close_confirmation = 'AlwaysPrompt'".to_owned());
    }
    if config.bold_color.as_deref() == Some("bright") {
        lines.push("config.bold_brightens_ansi_colors = true".to_owned());
    }
    if let Some(style) = config.cursor_style.as_deref() {
        match style {
            "bar" => lines.push("config.default_cursor_style = 'SteadyBar'".to_owned()),
            "block" => lines.push("config.default_cursor_style = 'SteadyBlock'".to_owned()),
            "underline" => lines.push("config.default_cursor_style = 'SteadyUnderline'".to_owned()),
            other => warnings.push(ConfigWarning::new(
                None,
                Some("cursor-style"),
                format!("cursor-style '{other}' unmapped -- skipped"),
            )),
        }
    }
    if let Some(title) = config.title.as_deref() {
        lines.push(format!(
            "wezterm.on('format-window-title', function() return '{}' end)",
            escape_lua_single(title)
        ));
    }

    let mut color_lines = Vec::new();
    let color_pairs = [
        ("background", config.background.as_deref()),
        ("foreground", config.foreground.as_deref()),
        ("cursor_bg", config.cursor_color.as_deref()),
        ("cursor_fg", config.cursor_text.as_deref()),
        ("selection_bg", config.selection_background.as_deref()),
        ("selection_fg", config.selection_foreground.as_deref()),
    ];
    for (lua_key, val) in color_pairs {
        if let Some(hex) = val {
            color_lines.push(format!("  {lua_key} = '{}',", escape_lua_single(hex)));
        }
    }
    if !config.palette.is_empty() {
        let ansi: Vec<String> = (0..=7)
            .filter_map(|i| config.palette.get(&i))
            .map(|c| format!("'{}'", escape_lua_single(c)))
            .collect();
        if ansi.len() == 8 {
            color_lines.push(format!("  ansi = {{ {} }},", ansi.join(", ")));
        } else {
            warnings.push(ConfigWarning::new(
                None,
                Some("palette"),
                "palette: incomplete ansi set (0-7) -- skipped",
            ));
        }

        let brights: Vec<String> = (8..=15)
            .filter_map(|i| config.palette.get(&i))
            .map(|c| format!("'{}'", escape_lua_single(c)))
            .collect();
        if brights.len() == 8 {
            color_lines.push(format!("  brights = {{ {} }},", brights.join(", ")));
        } else {
            warnings.push(ConfigWarning::new(
                None,
                Some("palette"),
                "palette: incomplete brights set (8-15) -- skipped",
            ));
        }
    }
    if !color_lines.is_empty() {
        lines.push("config.colors = {".to_owned());
        lines.extend(color_lines);
        lines.push("}".to_owned());
    }
    if let Some(theme) = config.theme.as_deref() {
        warnings.push(ConfigWarning::new(
            None,
            Some("theme"),
            format!("theme '{theme}' noted -- explicit colors above carry the look"),
        ));
    }

    let mut key_lines = Vec::new();
    for kb in &config.keybinds {
        let Some(lua_act) = map_ghostty_action(&kb.action) else {
            warnings.push(ConfigWarning::new(
                None,
                Some("keybind"),
                format!("keybind action '{}' unmapped -- skipped", kb.action),
            ));
            continue;
        };
        let parts: Vec<&str> = kb.combo.split('+').map(str::trim).collect();
        let Some((&key, mod_parts)) = parts.split_last() else {
            continue;
        };
        let mods = if mod_parts.is_empty() {
            "NONE".to_owned()
        } else {
            mod_parts
                .iter()
                .map(|m| m.to_ascii_uppercase())
                .collect::<Vec<_>>()
                .join("|")
        };
        key_lines.push(format!(
            "  {{ key = '{}', mods = '{}', action = {lua_act} }},",
            escape_lua_single(key),
            escape_lua_single(&mods)
        ));
    }
    if !key_lines.is_empty() {
        lines.push("config.keys = {".to_owned());
        lines.extend(key_lines);
        lines.push("}".to_owned());
    }

    for k in config.extra_ghostty.keys() {
        let reason = match k.as_str() {
            "window-subtitle" | "window-theme" => "no wezterm equivalent",
            "window-padding-balance" => "wezterm pads automatically",
            "window-save-state" => "wezterm does not persist window state",
            "clipboard-read" => "wezterm clipboard access is unrestricted by default",
            "copy-on-select" => "wezterm copies selection to clipboard by default on Windows",
            "background-blur" => "superseded by native NexusGlass in GhostPane host",
            _ => "no wezterm equivalent",
        };
        warnings.push(ConfigWarning::new(
            None,
            Some(k),
            format!("key '{k}' intentionally skipped: {reason}"),
        ));
    }

    lines.push("return config".to_owned());
    (lines.join("\n") + "\n", warnings)
}

fn map_ghostty_action(action: &str) -> Option<&'static str> {
    match action {
        "new_tab" => Some("act.SpawnTab(\"CurrentPaneDomain\")"),
        "new_window" => Some("act.SpawnWindow"),
        "copy_to_clipboard" => Some("act.CopyTo(\"Clipboard\")"),
        "paste_from_clipboard" => Some("act.PasteFrom(\"Clipboard\")"),
        "reload_config" => Some("act.ReloadConfiguration"),
        "toggle_fullscreen" => Some("act.ToggleFullScreen"),
        "increase_font_size:1" => Some("act.IncreaseFontSize"),
        "decrease_font_size:1" => Some("act.DecreaseFontSize"),
        "reset_font_size" => Some("act.ResetFontSize"),
        _ => None,
    }
}

fn non_empty(s: &str) -> Option<String> {
    if s.is_empty() {
        None
    } else {
        Some(s.to_owned())
    }
}

fn parse_bool(s: &str) -> Option<bool> {
    match s.to_ascii_lowercase().as_str() {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}

fn parse_percent(
    val: &str,
    line_no: usize,
    key: &str,
    warnings: &mut Vec<ConfigWarning>,
) -> Option<u8> {
    match val.parse::<u16>() {
        Ok(n) if n <= 100 => Some(n as u8),
        Ok(n) => {
            warnings.push(ConfigWarning::new(
                Some(line_no),
                Some(key),
                format!("value {n} exceeds 100 -- clamped to 100"),
            ));
            Some(100)
        }
        Err(_) => {
            warnings.push(ConfigWarning::new(
                Some(line_no),
                Some(key),
                format!("invalid percentage '{val}' -- keeping default"),
            ));
            None
        }
    }
}

fn escape_lua_single(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    for ch in input.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '\'' => out.push_str("\\'"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ => out.push(ch),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_CONFIG: &str = r#"
# GhostPane sample config
command = pwsh.exe -NoLogo
font-family = JetBrains Mono
font-size = 13.5
title = GhostPane
theme = catppuccin-mocha

background = #1e1e2e
foreground = #cdd6f4
cursor-color = #f5e0dc
cursor-text = #11111b
selection-background = #585b70
selection-foreground = #cdd6f4

palette = 0=#45475a
palette = 1=#f38ba8
palette = 2=#a6e3a1
palette = 3=#f9e2af
palette = 4=#89b4fa
palette = 5=#f5c2e7
palette = 6=#94e2d5
palette = 7=#bac2de
palette = 8=#585b70
palette = 9=#f38ba8
palette = 10=#a6e3a1
palette = 11=#f9e2af
palette = 12=#89b4fa
palette = 13=#f5c2e7
palette = 14=#94e2d5
palette = 15=#a6adc8

scrollback-limit = 20000
window-width = 120
window-height = 36
mouse-hide-while-typing = true
confirm-close-surface = true
bold-color = bright
cursor-style = bar

keybind = ctrl+shift+c=copy_to_clipboard
keybind = ctrl+shift+v=paste_from_clipboard
keybind = ctrl+t=new_tab
keybind = F11=toggle_fullscreen
"#;

    #[test]
    fn parses_all_ghostty_keys_and_defaults_nexusglass() {
        let parsed = parse_ghostty_config(SAMPLE_CONFIG);
        assert!(parsed.warnings.is_empty(), "unexpected warnings: {:?}", parsed.warnings);

        let c = &parsed.config;
        assert_eq!(c.command.as_deref(), Some("pwsh.exe -NoLogo"));
        assert_eq!(c.font_family.as_deref(), Some("JetBrains Mono"));
        assert_eq!(c.font_size, Some(13.5));
        assert_eq!(c.title.as_deref(), Some("GhostPane"));
        assert_eq!(c.theme.as_deref(), Some("catppuccin-mocha"));
        assert_eq!(c.background.as_deref(), Some("#1e1e2e"));
        assert_eq!(c.foreground.as_deref(), Some("#cdd6f4"));
        assert_eq!(c.cursor_color.as_deref(), Some("#f5e0dc"));
        assert_eq!(c.cursor_text.as_deref(), Some("#11111b"));
        assert_eq!(c.selection_background.as_deref(), Some("#585b70"));
        assert_eq!(c.selection_foreground.as_deref(), Some("#cdd6f4"));
        assert_eq!(c.palette.len(), 16);
        assert_eq!(c.palette.get(&0).map(String::as_str), Some("#45475a"));
        assert_eq!(c.palette.get(&15).map(String::as_str), Some("#a6adc8"));
        assert_eq!(c.scrollback_limit, Some(20000));
        assert_eq!(c.window_width, Some(120));
        assert_eq!(c.window_height, Some(36));
        assert_eq!(c.mouse_hide_while_typing, Some(true));
        assert_eq!(c.confirm_close_surface, Some(true));
        assert_eq!(c.bold_color.as_deref(), Some("bright"));
        assert_eq!(c.cursor_style.as_deref(), Some("bar"));
        assert_eq!(c.keybinds.len(), 4);
        assert!(c.nexusglass_enabled);
        assert_eq!(c.nexusglass, NexusGlassParams::default());
    }

    #[test]
    fn parses_nexusglass_overrides_and_clamps() {
        let input = r#"
nexusglass-enabled = false
nexusglass-frost = 84
nexusglass-tint = 25
nexusglass-refraction = 150
nexusglass-saturation = 90
nexusglass-surface-wash = 40
nexusglass-freeze-behind = true
"#;
        let parsed = parse_ghostty_config(input);
        assert!(!parsed.config.nexusglass_enabled);
        assert_eq!(
            parsed.config.nexusglass,
            NexusGlassParams {
                frost: 84,
                tint: 25,
                refraction: 100,
                saturation: 90,
                surface_wash: 40,
                freeze_behind: true,
            }
        );
        assert_eq!(parsed.warnings.len(), 1);
        assert_eq!(
            parsed.warnings[0].key.as_deref(),
            Some("nexusglass-refraction")
        );
    }

    #[test]
    fn unknown_keys_never_fail_and_collect_deterministic_warnings() {
        let input = r#"
unknown-alpha = 1
font-size = not-a-number
unparseable_line_without_equals
unknown-beta = foo
"#;
        let a = parse_ghostty_config(input);
        let b = parse_ghostty_config(input);
        assert_eq!(a, b);
        assert_eq!(a.warnings.len(), 4);
        assert_eq!(a.warnings[0].key.as_deref(), Some("unknown-alpha"));
        assert_eq!(a.warnings[1].key.as_deref(), Some("font-size"));
        assert_eq!(a.warnings[2].key, None);
        assert_eq!(a.warnings[3].key.as_deref(), Some("unknown-beta"));
    }

    #[test]
    fn render_wezterm_lua_is_deterministic_and_complete() {
        let parsed = parse_ghostty_config(SAMPLE_CONFIG);
        let lua_one = render_wezterm_lua(&parsed.config);
        let lua_two = render_wezterm_lua(&parsed.config);
        assert_eq!(lua_one, lua_two);

        assert!(lua_one.contains("config.default_prog = { 'pwsh.exe', '-NoLogo' }"));
        assert!(lua_one.contains("config.font = wezterm.font('JetBrains Mono')"));
        assert!(lua_one.contains("config.font_size = 13.5"));
        assert!(lua_one.contains("config.scrollback_lines = 20000"));
        assert!(lua_one.contains("config.initial_cols = 120"));
        assert!(lua_one.contains("config.initial_rows = 36"));
        assert!(lua_one.contains("config.hide_mouse_cursor_when_typing = true"));
        assert!(lua_one.contains("config.window_close_confirmation = 'AlwaysPrompt'"));
        assert!(lua_one.contains("config.bold_brightens_ansi_colors = true"));
        assert!(lua_one.contains("config.default_cursor_style = 'SteadyBar'"));
        assert!(lua_one.contains("format-window-title"));
        assert!(lua_one.contains("ansi = { '#45475a', '#f38ba8', '#a6e3a1', '#f9e2af', '#89b4fa', '#f5c2e7', '#94e2d5', '#bac2de' },"));
        assert!(lua_one.contains("brights = { '#585b70', '#f38ba8', '#a6e3a1', '#f9e2af', '#89b4fa', '#f5c2e7', '#94e2d5', '#a6adc8' },"));
        assert!(lua_one.contains("{ key = 'c', mods = 'CTRL|SHIFT', action = act.CopyTo(\"Clipboard\") },"));
        assert!(lua_one.contains("{ key = 'F11', mods = 'NONE', action = act.ToggleFullScreen },"));
        assert!(lua_one.ends_with("return config\n"));
    }
}
