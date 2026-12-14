# GhostPane

A pure-Rust Ghostty-compatible terminal host and config engine with integrated NexusGlass optics. Zero Chromium, zero WebView2, zero Tauri, zero Electron, and zero JavaScript.

## Workspace Layout

GhostPane is organized as a Cargo workspace (Rust edition 2024, resolver 2):

- `crates/nexus-glass`: Cross-platform native backdrop crate (`GlassWindowController`, `NexusGlassParams`, `GlassBackendKind`, `BackdropFrame`, `glass_washes`, `glass_bar_wash`). Supports Windows DWM frameless acrylic plus behind-window DXGI desktop capture (`WDA_EXCLUDEFROMCAPTURE`), macOS `NSGlassEffectView` / `NSVisualEffectView`, and Linux compositor glass.
- `crates/ghostpane-config` (`#![forbid(unsafe_code)]`): Pure-Rust `config.ghostty` parser and configuration model. Parses Ghostty terminal keys (`command`, `font-family`, `font-size`, `palette`, `background`, `foreground`, `cursor-color`, `cursor-text`, `selection-background`, `selection-foreground`, `scrollback-limit`, `window-width`, `window-height`, `mouse-hide-while-typing`, `confirm-close-surface`, `bold-color`, `cursor-style`, `title`, `theme`, `keybind`) alongside NexusGlass keys (`nexusglass-enabled`, `nexusglass-frost`, `nexusglass-tint`, `nexusglass-refraction`, `nexusglass-saturation`, `nexusglass-surface-wash`, `nexusglass-freeze-behind`). Unknown keys and malformed lines never abort parsing; they emit deterministic `ConfigWarning` records. Includes `render_wezterm_lua` for backwards-compatible `.wezterm.lua` export.
- `crates/ghostpane-app` (`#![forbid(unsafe_code)]`): Pure-Rust `ghostpane` binary and host library. Embeds `shaders/nexusglass.wgsl`, exposes `GhostPaneState` (backdrop state, surface washes, defaults reset), provides a two-column searchable Settings index (`General`, `Appearance & NexusGlass`, `Terminal`, `Keybindings`), and exposes a CLI.
- `legacy-ps1/`: Archived Windows PowerShell 5.1 scripts (`install-engine.ps1`, `update-ghostpane.ps1`, `ghostty2wez.ps1`, `make-icon.ps1`, `wire-integrations.ps1`) retained for reference from the earlier WezTerm wrapper workflow.

## CLI Usage

```sh
cargo run -p ghostpane-app -- --help
cargo run -p ghostpane-app -- --config path/to/config.ghostty
cargo run -p ghostpane-app -- --config path/to/config.ghostty --print-json
cargo run -p ghostpane-app -- --config path/to/config.ghostty --export-wezterm out.wezterm.lua
```

Pass `--export-wezterm -` to write the generated `wezterm.lua` directly to stdout.

## NexusGlass Configuration Keys

Add any of these keys to `config.ghostty` to tune the native backdrop:

| Key | Type | Default | Description |
|---|---|---|---|
| `nexusglass-enabled` | bool | `true` | Enable native glass and optical shader compositing |
| `nexusglass-frost` | 0..=100 | `52` | Backdrop blur strength |
| `nexusglass-tint` | 0..=100 | `50` | Theme tint blend |
| `nexusglass-refraction` | 0..=100 | `67` | Snell edge refraction and rim highlight intensity |
| `nexusglass-saturation` | 0..=100 | `62` | Rec.709 backdrop color saturation |
| `nexusglass-surface-wash` | 0..=100 | `50` | Window, card, and bar surface wash opacity |
| `nexusglass-freeze-behind` | bool | `false` | Pause DXGI behind-window capture updates when unfocused |

## Build and Verification

```sh
cargo test --offline --workspace
cargo clippy --offline --workspace --all-targets -- -D warnings
cargo clippy --offline -p nexus-glass --target x86_64-pc-windows-msvc --all-targets -- -D warnings
```

## License

MIT. See [LICENSE](LICENSE).
