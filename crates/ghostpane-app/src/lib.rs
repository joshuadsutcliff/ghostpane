#![forbid(unsafe_code)]

use ghostpane_config::{
    ConfigError, ConfigWarning, GhosttyConfig, ParsedConfig, load_ghostty_config,
    parse_ghostty_config, render_wezterm_lua,
};
pub use nexus_glass::{
    BackdropFrame, GlassBackendKind, GlassWindowController, NexusGlassParams, glass_bar_wash,
    glass_washes,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use thiserror::Error;

/// Embedded unified NexusGlass WGSL shader (`nexusglassVertex`, `nexusglassDown`, `nexusglassFragment`).
pub const NEXUSGLASS_WGSL: &str = include_str!("../shaders/nexusglass.wgsl");

/// Left-column categories for GhostPane's two-column searchable Settings surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum SettingsCategory {
    General,
    AppearanceAndNexusGlass,
    Terminal,
    Keybindings,
}

impl SettingsCategory {
    pub const ALL: [Self; 4] = [
        Self::General,
        Self::AppearanceAndNexusGlass,
        Self::Terminal,
        Self::Keybindings,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Self::General => "General",
            Self::AppearanceAndNexusGlass => "Appearance & NexusGlass",
            Self::Terminal => "Terminal",
            Self::Keybindings => "Keybindings",
        }
    }

    pub fn description(self) -> &'static str {
        match self {
            Self::General => "Shell command, window dimensions, title, and close confirmation",
            Self::AppearanceAndNexusGlass => {
                "NexusGlass backdrop optics, font, cursor style, and theme colors"
            }
            Self::Terminal => "Scrollback buffer, mouse behavior, and palette definitions",
            Self::Keybindings => "Ghostty-compatible keyboard shortcuts and actions",
        }
    }
}

/// Right-column searchable item within GhostPane Settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsItem {
    pub id: String,
    pub category: SettingsCategory,
    pub key: String,
    pub title: String,
    pub description: String,
    pub value_display: String,
    pub keywords: Vec<String>,
}

impl SettingsItem {
    fn matches_query(&self, terms: &[String]) -> bool {
        if terms.is_empty() {
            return true;
        }
        let cat = self.category.label().to_ascii_lowercase();
        let id = self.id.to_ascii_lowercase();
        let key = self.key.to_ascii_lowercase();
        let title = self.title.to_ascii_lowercase();
        let desc = self.description.to_ascii_lowercase();
        let val = self.value_display.to_ascii_lowercase();
        let kws: Vec<String> = self
            .keywords
            .iter()
            .map(|k| k.to_ascii_lowercase())
            .collect();

        terms.iter().all(|term| {
            cat.contains(term)
                || id.contains(term)
                || key.contains(term)
                || title.contains(term)
                || desc.contains(term)
                || val.contains(term)
                || kws.iter().any(|k| k.contains(term))
        })
    }
}

/// Pure-Rust GhostPane host state combining Ghostty configuration and NexusGlass backdrop state.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GhostPaneState {
    pub config: GhosttyConfig,
    pub warnings: Vec<ConfigWarning>,
    pub nexusglass_enabled: bool,
    pub nexusglass: NexusGlassParams,
    pub glass_backend: GlassBackendKind,
    pub config_source: Option<String>,
}

impl Default for GhostPaneState {
    fn default() -> Self {
        Self::from_config(GhosttyConfig::default())
    }
}

impl GhostPaneState {
    pub fn from_config(config: GhosttyConfig) -> Self {
        let nexusglass_enabled = config.nexusglass_enabled;
        let nexusglass = config.nexusglass.clamped();
        Self {
            config,
            warnings: Vec::new(),
            nexusglass_enabled,
            nexusglass,
            glass_backend: GlassBackendKind::default(),
            config_source: None,
        }
    }

    pub fn from_parsed(parsed: ParsedConfig) -> Self {
        let mut state = Self::from_config(parsed.config);
        state.warnings = parsed.warnings;
        state
    }

    pub fn from_config_str(input: &str) -> Self {
        Self::from_parsed(parse_ghostty_config(input))
    }

    pub fn load_from_path(path: &Path) -> Result<Self, ConfigError> {
        let parsed = load_ghostty_config(path)?;
        let mut state = Self::from_parsed(parsed);
        state.config_source = Some(path.display().to_string());
        Ok(state)
    }

    /// Returns `(window_wash, card_wash, bar_wash)` alphas in `0.0..=1.0`, or `(1.0, 1.0, 1.0)`
    /// when `nexusglass_enabled` is `false`.
    pub fn surface_washes(&self, is_dark: bool) -> (f32, f32, f32) {
        if !self.nexusglass_enabled {
            return (1.0, 1.0, 1.0);
        }
        let (window_wash, card_wash) = glass_washes(is_dark, self.nexusglass.surface_wash);
        let bar_wash = glass_bar_wash(is_dark, self.nexusglass.surface_wash);
        (window_wash, card_wash, bar_wash)
    }

    pub fn set_nexusglass_enabled(&mut self, enabled: bool) {
        self.nexusglass_enabled = enabled;
        self.config.nexusglass_enabled = enabled;
    }

    pub fn set_nexusglass_params(&mut self, params: NexusGlassParams) {
        let clamped = params.clamped();
        self.nexusglass = clamped;
        self.config.nexusglass = clamped;
    }

    pub fn set_glass_backend(&mut self, backend: GlassBackendKind) {
        self.glass_backend = backend;
    }

    pub fn reset_nexusglass(&mut self) {
        self.nexusglass.reset_defaults();
        self.config.nexusglass = self.nexusglass;
    }

    /// Builds the full Settings index across all four categories reflecting live state.
    pub fn settings_items(&self) -> Vec<SettingsItem> {
        let mut items = Vec::new();

        // General
        items.push(SettingsItem {
            id: "general.command".into(),
            category: SettingsCategory::General,
            key: "command".into(),
            title: "Shell Command".into(),
            description: "Default program launched inside new terminal surfaces".into(),
            value_display: self
                .config
                .command
                .clone()
                .unwrap_or_else(|| "(system default shell)".into()),
            keywords: vec!["shell".into(), "prog".into(), "pwsh".into(), "startup".into()],
        });
        items.push(SettingsItem {
            id: "general.title".into(),
            category: SettingsCategory::General,
            key: "title".into(),
            title: "Window Title".into(),
            description: "Custom window title override for the GhostPane host".into(),
            value_display: self
                .config
                .title
                .clone()
                .unwrap_or_else(|| "GhostPane".into()),
            keywords: vec!["window".into(), "caption".into()],
        });
        items.push(SettingsItem {
            id: "general.window-size".into(),
            category: SettingsCategory::General,
            key: "window-width / window-height".into(),
            title: "Initial Window Grid".into(),
            description: "Initial terminal columns and rows at launch".into(),
            value_display: format!(
                "{}x{}",
                self.config.window_width.unwrap_or(120),
                self.config.window_height.unwrap_or(34)
            ),
            keywords: vec!["cols".into(), "rows".into(), "dimensions".into(), "size".into()],
        });
        items.push(SettingsItem {
            id: "general.confirm-close-surface".into(),
            category: SettingsCategory::General,
            key: "confirm-close-surface".into(),
            title: "Confirm Close Surface".into(),
            description: "Prompt before closing a surface with a running child process".into(),
            value_display: opt_bool_display(self.config.confirm_close_surface, false),
            keywords: vec!["prompt".into(), "exit".into(), "quit".into()],
        });

        // Appearance & NexusGlass
        items.push(SettingsItem {
            id: "glass.enabled".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-enabled".into(),
            title: "Enable NexusGlass".into(),
            description: "Use native OS glass and optical shader compositing".into(),
            value_display: self.nexusglass_enabled.to_string(),
            keywords: vec![
                "glass".into(),
                "acrylic".into(),
                "vibrancy".into(),
                "liquid".into(),
                "backdrop".into(),
            ],
        });
        items.push(SettingsItem {
            id: "glass.backend".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "glass-backend".into(),
            title: "Glass Backend".into(),
            description: "Active platform backdrop implementation".into(),
            value_display: self.glass_backend.label().to_owned(),
            keywords: vec!["dwm".into(), "dxgi".into(), "appkit".into(), "compositor".into()],
        });
        items.push(SettingsItem {
            id: "glass.frost".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-frost".into(),
            title: "Frost (Blur Strength)".into(),
            description: "Backdrop blur radius percentage (0-100)".into(),
            value_display: self.nexusglass.frost.to_string(),
            keywords: vec!["blur".into(), "sigma".into(), "mip".into()],
        });
        items.push(SettingsItem {
            id: "glass.tint".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-tint".into(),
            title: "Tint".into(),
            description: "Theme color tint blend percentage (0-100)".into(),
            value_display: self.nexusglass.tint.to_string(),
            keywords: vec!["color".into(), "opacity".into()],
        });
        items.push(SettingsItem {
            id: "glass.refraction".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-refraction".into(),
            title: "Refraction".into(),
            description: "Snell rim refraction depth and specular highlight intensity (0-100)"
                .into(),
            value_display: self.nexusglass.refraction.to_string(),
            keywords: vec!["snell".into(), "rim".into(), "ior".into(), "specular".into()],
        });
        items.push(SettingsItem {
            id: "glass.saturation".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-saturation".into(),
            title: "Saturation".into(),
            description: "Rec.709 backdrop color saturation level (0-100)".into(),
            value_display: self.nexusglass.saturation.to_string(),
            keywords: vec!["vibrance".into(), "chroma".into()],
        });
        items.push(SettingsItem {
            id: "glass.surface-wash".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-surface-wash".into(),
            title: "Surface Wash".into(),
            description: "Window, card, and bar surface wash opacity over live glass (0-100)"
                .into(),
            value_display: self.nexusglass.surface_wash.to_string(),
            keywords: vec!["wash".into(), "contrast".into(), "readability".into()],
        });
        items.push(SettingsItem {
            id: "glass.freeze-behind".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "nexusglass-freeze-behind".into(),
            title: "Freeze Behind Window".into(),
            description: "Pause behind-window DXGI capture updates when unfocused".into(),
            value_display: self.nexusglass.freeze_behind.to_string(),
            keywords: vec!["dxgi".into(), "battery".into(), "performance".into()],
        });
        items.push(SettingsItem {
            id: "appearance.font-family".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "font-family".into(),
            title: "Font Family".into(),
            description: "Primary monospace font family".into(),
            value_display: self
                .config
                .font_family
                .clone()
                .unwrap_or_else(|| "(system monospace)".into()),
            keywords: vec!["typeface".into(), "typography".into()],
        });
        items.push(SettingsItem {
            id: "appearance.font-size".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "font-size".into(),
            title: "Font Size".into(),
            description: "Font size in points".into(),
            value_display: self
                .config
                .font_size
                .map(|s| s.to_string())
                .unwrap_or_else(|| "12".into()),
            keywords: vec!["pt".into(), "scale".into(), "zoom".into()],
        });
        items.push(SettingsItem {
            id: "appearance.cursor-style".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "cursor-style".into(),
            title: "Cursor Style".into(),
            description: "Terminal cursor shape (bar, block, underline)".into(),
            value_display: self
                .config
                .cursor_style
                .clone()
                .unwrap_or_else(|| "block".into()),
            keywords: vec!["caret".into(), "beam".into()],
        });
        items.push(SettingsItem {
            id: "appearance.theme-colors".into(),
            category: SettingsCategory::AppearanceAndNexusGlass,
            key: "background / foreground".into(),
            title: "Theme & Surface Colors".into(),
            description: "Explicit Ghostty theme, background, foreground, and cursor colors".into(),
            value_display: format!(
                "bg={} fg={}",
                self.config.background.as_deref().unwrap_or("default"),
                self.config.foreground.as_deref().unwrap_or("default")
            ),
            keywords: vec!["theme".into(), "selection".into(), "cursor-color".into()],
        });

        // Terminal
        items.push(SettingsItem {
            id: "terminal.scrollback-limit".into(),
            category: SettingsCategory::Terminal,
            key: "scrollback-limit".into(),
            title: "Scrollback Limit".into(),
            description: "Maximum lines retained in terminal scrollback history".into(),
            value_display: self
                .config
                .scrollback_limit
                .map(|n| n.to_string())
                .unwrap_or_else(|| "10000".into()),
            keywords: vec!["history".into(), "buffer".into(), "lines".into()],
        });
        items.push(SettingsItem {
            id: "terminal.mouse-hide".into(),
            category: SettingsCategory::Terminal,
            key: "mouse-hide-while-typing".into(),
            title: "Hide Mouse While Typing".into(),
            description: "Automatically hide pointer when typing in the terminal".into(),
            value_display: opt_bool_display(self.config.mouse_hide_while_typing, false),
            keywords: vec!["cursor".into(), "pointer".into()],
        });
        items.push(SettingsItem {
            id: "terminal.bold-color".into(),
            category: SettingsCategory::Terminal,
            key: "bold-color".into(),
            title: "Bold Color Behavior".into(),
            description: "Controls whether bold text brightens ANSI colors".into(),
            value_display: self
                .config
                .bold_color
                .clone()
                .unwrap_or_else(|| "default".into()),
            keywords: vec!["ansi".into(), "bright".into()],
        });
        items.push(SettingsItem {
            id: "terminal.palette".into(),
            category: SettingsCategory::Terminal,
            key: "palette".into(),
            title: "ANSI 16-Color Palette".into(),
            description: "Configured palette slots (0-7 normal, 8-15 bright)".into(),
            value_display: format!("{} / 16 slots", self.config.palette.len()),
            keywords: vec!["ansi".into(), "colors".into(), "hex".into()],
        });

        // Keybindings
        if self.config.keybinds.is_empty() {
            items.push(SettingsItem {
                id: "keybindings.none".into(),
                category: SettingsCategory::Keybindings,
                key: "keybind".into(),
                title: "Keybindings".into(),
                description: "No custom keybindings configured in config.ghostty".into(),
                value_display: "0 bindings".into(),
                keywords: vec!["shortcut".into(), "hotkey".into(), "remap".into()],
            });
        } else {
            for (idx, kb) in self.config.keybinds.iter().enumerate() {
                items.push(SettingsItem {
                    id: format!("keybindings.{idx}"),
                    category: SettingsCategory::Keybindings,
                    key: "keybind".into(),
                    title: kb.combo.clone(),
                    description: format!("Bound action: {}", kb.action),
                    value_display: kb.action.clone(),
                    keywords: vec!["shortcut".into(), "hotkey".into(), kb.action.clone()],
                });
            }
        }

        items
    }

    /// Filters settings by optional left-column category and whitespace-separated search terms.
    pub fn search_settings(
        &self,
        category: Option<SettingsCategory>,
        query: &str,
    ) -> Vec<SettingsItem> {
        let terms: Vec<String> = query
            .split_whitespace()
            .map(|t| t.to_ascii_lowercase())
            .collect();
        self.settings_items()
            .into_iter()
            .filter(|item| category.is_none_or(|c| item.category == c))
            .filter(|item| item.matches_query(&terms))
            .collect()
    }

    /// Returns per-category match counts for the left-column navigation rail.
    pub fn category_counts(&self, query: &str) -> Vec<(SettingsCategory, usize)> {
        let matched = self.search_settings(None, query);
        SettingsCategory::ALL
            .iter()
            .map(|&cat| {
                let count = matched.iter().filter(|i| i.category == cat).count();
                (cat, count)
            })
            .collect()
    }
}

fn opt_bool_display(val: Option<bool>, default: bool) -> String {
    match val {
        Some(v) => v.to_string(),
        None => format!("{default} (default)"),
    }
}

/// CLI errors for the `ghostpane` binary.
#[derive(Debug, Error)]
pub enum CliError {
    #[error("{0}")]
    Args(String),
    #[error(transparent)]
    Config(#[from] ConfigError),
    #[error("failed to write output '{path}': {source}")]
    OutputIo {
        path: String,
        #[source]
        source: std::io::Error,
    },
    #[error("failed to serialize JSON output: {0}")]
    Json(#[from] serde_json::Error),
}

/// Parsed command-line options for `ghostpane`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CliOptions {
    pub config_path: Option<PathBuf>,
    pub export_wezterm: Option<PathBuf>,
    pub print_json: bool,
    pub show_help: bool,
}

pub fn parse_cli_args<I>(args: I) -> Result<CliOptions, CliError>
where
    I: IntoIterator<Item = String>,
{
    let mut opts = CliOptions::default();
    let mut iter = args.into_iter();
    while let Some(arg) = iter.next() {
        match arg.as_str() {
            "-h" | "--help" => opts.show_help = true,
            "--print-json" => opts.print_json = true,
            "--config" => {
                let Some(val) = iter.next() else {
                    return Err(CliError::Args("--config requires a path".into()));
                };
                opts.config_path = Some(PathBuf::from(val));
            }
            "--export-wezterm" => {
                let Some(val) = iter.next() else {
                    return Err(CliError::Args("--export-wezterm requires an output path".into()));
                };
                opts.export_wezterm = Some(PathBuf::from(val));
            }
            other => {
                return Err(CliError::Args(format!("unknown argument: '{other}'")));
            }
        }
    }
    Ok(opts)
}

pub fn help_text() -> &'static str {
    "ghostpane - Pure-Rust Ghostty-compatible terminal host with NexusGlass\n\nUSAGE:\n  ghostpane [OPTIONS]\n\nOPTIONS:\n  --config <path>           Load config.ghostty from <path>\n  --export-wezterm <out>    Render wezterm.lua to <out> (or '-' for stdout)\n  --print-json              Print full GhostPaneState summary as JSON\n  -h, --help                Show this help text\n"
}

#[derive(Serialize)]
struct JsonSummary<'a> {
    state: &'a GhostPaneState,
    surface_washes_dark: (f32, f32, f32),
    surface_washes_light: (f32, f32, f32),
    shader_bytes: usize,
    settings_item_count: usize,
}

/// Executes the `ghostpane` CLI flow and returns the formatted stdout output.
pub fn run_cli<I>(args: I) -> Result<String, CliError>
where
    I: IntoIterator<Item = String>,
{
    let opts = parse_cli_args(args)?;
    if opts.show_help {
        return Ok(help_text().to_owned());
    }

    let state = if let Some(path) = opts.config_path.as_deref() {
        GhostPaneState::load_from_path(path)?
    } else {
        GhostPaneState::default()
    };

    if let Some(out_path) = opts.export_wezterm.as_deref() {
        let lua = render_wezterm_lua(&state.config);
        if out_path == Path::new("-") {
            return Ok(lua);
        }
        std::fs::write(out_path, lua.as_bytes()).map_err(|source| CliError::OutputIo {
            path: out_path.display().to_string(),
            source,
        })?;
        return Ok(format!(
            "Exported WezTerm config to {} ({} bytes)\n",
            out_path.display(),
            lua.len()
        ));
    }

    if opts.print_json {
        let summary = JsonSummary {
            state: &state,
            surface_washes_dark: state.surface_washes(true),
            surface_washes_light: state.surface_washes(false),
            shader_bytes: NEXUSGLASS_WGSL.len(),
            settings_item_count: state.settings_items().len(),
        };
        let mut json = serde_json::to_string_pretty(&summary)?;
        json.push('\n');
        return Ok(json);
    }

    let (dw, dc, db) = state.surface_washes(true);
    let counts = state
        .category_counts("")
        .into_iter()
        .map(|(cat, n)| format!("{} ({n})", cat.label()))
        .collect::<Vec<_>>()
        .join(", ");

    let mut out = String::new();
    out.push_str(&format!(
        "GhostPane pure-Rust host ready (backend={}, nexusglass={})\n",
        state.glass_backend.label(),
        if state.nexusglass_enabled {
            "enabled"
        } else {
            "disabled"
        }
    ));
    out.push_str(&format!(
        "Config: {}\n",
        state.config_source.as_deref().unwrap_or("defaults")
    ));
    out.push_str(&format!(
        "NexusGlass: frost={}, tint={}, refraction={}, saturation={}, surface_wash={}, freeze_behind={} (dark washes: win={dw:.2}, card={dc:.2}, bar={db:.2})\n",
        state.nexusglass.frost,
        state.nexusglass.tint,
        state.nexusglass.refraction,
        state.nexusglass.saturation,
        state.nexusglass.surface_wash,
        state.nexusglass.freeze_behind
    ));
    out.push_str(&format!(
        "Shader: nexusglass.wgsl embedded ({} bytes)\n",
        NEXUSGLASS_WGSL.len()
    ));
    out.push_str(&format!("Settings categories: {counts}\n"));
    if !state.warnings.is_empty() {
        out.push_str(&format!("Config warnings: {}\n", state.warnings.len()));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shader_is_embedded_with_nexusglass_entry_points() {
        assert!(NEXUSGLASS_WGSL.contains("fn nexusglassVertex"));
        assert!(NEXUSGLASS_WGSL.contains("fn nexusglassDown"));
        assert!(NEXUSGLASS_WGSL.contains("fn nexusglassFragment"));
    }

    #[test]
    fn state_initializes_from_config_and_resets_nexusglass() {
        let raw = r#"
font-family = Cascadia Mono
font-size = 14
nexusglass-enabled = true
nexusglass-frost = 88
nexusglass-surface-wash = 100
nexusglass-freeze-behind = true
keybind = ctrl+t=new_tab
"#;
        let mut state = GhostPaneState::from_config_str(raw);
        assert!(state.nexusglass_enabled);
        assert_eq!(state.glass_backend, GlassBackendKind::Solid);
        assert_eq!(state.nexusglass.frost, 88);
        assert_eq!(state.nexusglass.surface_wash, 100);
        assert!(state.nexusglass.freeze_behind);

        let (dw, dc, db) = state.surface_washes(true);
        assert!((dw - 0.40).abs() < 1e-6);
        assert!((dc - 0.45).abs() < 1e-6);
        assert!((db - 0.70).abs() < 1e-6);

        state.set_nexusglass_enabled(false);
        assert_eq!(state.surface_washes(true), (1.0, 1.0, 1.0));

        state.reset_nexusglass();
        assert_eq!(state.nexusglass, NexusGlassParams::default());
        assert_eq!(state.config.nexusglass, NexusGlassParams::default());
    }

    #[test]
    fn settings_search_and_category_filtering() {
        let raw = r#"
font-family = JetBrains Mono
nexusglass-frost = 72
keybind = ctrl+shift+c=copy_to_clipboard
keybind = ctrl+t=new_tab
"#;
        let state = GhostPaneState::from_config_str(raw);

        let counts = state.category_counts("");
        assert_eq!(counts.len(), 4);
        assert_eq!(counts[0], (SettingsCategory::General, 4));
        assert_eq!(counts[1], (SettingsCategory::AppearanceAndNexusGlass, 12));
        assert_eq!(counts[2], (SettingsCategory::Terminal, 4));
        assert_eq!(counts[3], (SettingsCategory::Keybindings, 2));

        let glass_matches = state.search_settings(None, "frost");
        assert_eq!(glass_matches.len(), 1);
        assert_eq!(glass_matches[0].key, "nexusglass-frost");
        assert_eq!(glass_matches[0].value_display, "72");

        let snell_matches = state.search_settings(
            Some(SettingsCategory::AppearanceAndNexusGlass),
            "snell",
        );
        assert_eq!(snell_matches.len(), 1);
        assert_eq!(snell_matches[0].key, "nexusglass-refraction");

        let kb_matches = state.search_settings(Some(SettingsCategory::Keybindings), "clipboard");
        assert_eq!(kb_matches.len(), 1);
        assert_eq!(kb_matches[0].title, "ctrl+shift+c");

        assert!(
            state
                .search_settings(Some(SettingsCategory::Terminal), "frost")
                .is_empty()
        );
    }

    #[test]
    fn loads_config_file_and_exports_wezterm_via_cli() {
        let dir = std::env::temp_dir().join(format!("ghostpane-app-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();

        let cfg_path = dir.join("config.ghostty");
        let lua_path = dir.join("wezterm.lua");
        std::fs::write(
            &cfg_path,
            "font-family = Fira Code\nnexusglass-tint = 30\nunknown-opt = 1\n",
        )
        .unwrap();

        let state = GhostPaneState::load_from_path(&cfg_path).expect("load config");
        assert_eq!(state.config.font_family.as_deref(), Some("Fira Code"));
        assert_eq!(state.nexusglass.tint, 30);
        assert_eq!(state.warnings.len(), 1);

        let export_msg = run_cli([
            "--config".to_owned(),
            cfg_path.display().to_string(),
            "--export-wezterm".to_owned(),
            lua_path.display().to_string(),
        ])
        .expect("export wezterm");
        assert!(export_msg.contains("Exported WezTerm config"));
        let lua = std::fs::read_to_string(&lua_path).unwrap();
        assert!(lua.contains("wezterm.font('Fira Code')"));

        let json_out = run_cli([
            "--config".to_owned(),
            cfg_path.display().to_string(),
            "--print-json".to_owned(),
        ])
        .expect("print json");
        let parsed_json: serde_json::Value = serde_json::from_str(&json_out).expect("valid json");
        assert_eq!(parsed_json["state"]["nexusglass"]["tint"], 30);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
