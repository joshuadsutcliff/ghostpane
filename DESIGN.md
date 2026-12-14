# GhostPane Design Notes

GhostPane keeps `config.ghostty` as the single source of truth while running a 100% pure-Rust workspace with native NexusGlass backdrop compositing.

## Design Drivers

1. **Zero web runtime overhead.** No Chromium, WebView2, Tauri, Electron, or JavaScript runtime ships in the workspace.
2. **Non-failing, deterministic config parsing.** `ghostpane-config` parses `config.ghostty` into typed fields, preserves `BTreeMap` ordering for palettes and extra keys, and records non-fatal `ConfigWarning` entries for unknown or malformed lines.
3. **NexusGlass optical standard.** `nexus-glass` manages native OS glass surfaces (`NSGlassEffectView` / `NSVisualEffectView` on macOS, DWM acrylic plus `WDA_EXCLUDEFROMCAPTURE` DXGI desktop capture on Windows, and compositor backdrop state on Linux), paired with the embedded `nexusglass.wgsl` shader in `ghostpane-app`.
4. **Searchable two-column Settings model.** `GhostPaneState` indexes settings into four categories (`General`, `Appearance & NexusGlass`, `Terminal`, `Keybindings`) with multi-term case-insensitive search and per-category match counts.
5. **Backwards-compatible migration.** `render_wezterm_lua` preserves deterministic `.wezterm.lua` generation matching the original PowerShell compiler rules.

## Crate Architecture

| Crate | Safety | Responsibility |
|---|---|---|
| `crates/nexus-glass` | Scoped FFI `unsafe` | Platform window backdrop controller, DXGI capture worker, `NexusGlassParams`, and wash curves |
| `crates/ghostpane-config` | `#![forbid(unsafe_code)]` | `config.ghostty` parser, NexusGlass keys, `ConfigWarning` diagnostics, and `render_wezterm_lua` |
| `crates/ghostpane-app` | `#![forbid(unsafe_code)]` | `GhostPaneState`, embedded `shaders/nexusglass.wgsl`, searchable Settings index, and `ghostpane` CLI |

## Legacy Reference Scripts

The original five PowerShell 5.1 scripts live in `legacy-ps1/`:

- `legacy-ps1/install-engine.ps1`: Portable WezTerm nightly fetcher and `rcedit` branding script.
- `legacy-ps1/update-ghostpane.ps1`: Manual WezTerm nightly refresh script.
- `legacy-ps1/ghostty2wez.ps1`: Original `config.ghostty` to `.wezterm.lua` compiler whose key mappings `ghostpane-config` preserves.
- `legacy-ps1/make-icon.ps1`: GDI+ `.ico` generator.
- `legacy-ps1/wire-integrations.ps1`: Start Menu shortcut and PowerShell profile integration script.

## Config Key Mapping

| `config.ghostty` Key | `GhosttyConfig` Field | WezTerm Lua Output |
|---|---|---|
| `command` | `command` | `config.default_prog` |
| `font-family` / `font-size` | `font_family` / `font_size` | `config.font` / `config.font_size` |
| `palette = N=#hex` | `palette` (`BTreeMap<u8, String>`) | `config.colors.ansi` / `config.colors.brights` |
| `background`, `foreground`, `cursor-color`, `cursor-text`, `selection-*` | Color fields | `config.colors` |
| `scrollback-limit` | `scrollback_limit` | `config.scrollback_lines` |
| `window-width` / `window-height` | `window_width` / `window_height` | `config.initial_cols` / `config.initial_rows` |
| `mouse-hide-while-typing` | `mouse_hide_while_typing` | `config.hide_mouse_cursor_when_typing` |
| `confirm-close-surface` | `confirm_close_surface` | `config.window_close_confirmation` |
| `bold-color` | `bold_color` | `config.bold_brightens_ansi_colors` |
| `cursor-style` | `cursor_style` | `config.default_cursor_style` |
| `title` | `title` | `format-window-title` event |
| `keybind` | `keybinds` (`Vec<Keybind>`) | `config.keys` |
| `nexusglass-*` | `nexusglass_enabled`, `nexusglass` | Native NexusGlass host state only |
