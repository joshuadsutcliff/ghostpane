# GhostPane, design notes

> A ghost in your window pane. A stable "ghostty-flavored" terminal experience for Windows 11:
> a battle-tested native engine (WezTerm) wearing your existing ghostty config, with custom
> GhostPane branding. Built to replace a community Windows ghostty port that hung repeatedly
> (`AppHangB1`) even after config-level fixes.

**Decision drivers:**

- Stability first. The bar was one week of daily use without a hang.
- Visual parity: the ghostty config you already use (and like) should carry over, not be
  rebuilt from scratch in a new config language.
- Support for the usual ways people actually open a terminal: from a Start Menu / taskbar
  shortcut, from a hotkey, from another app that shells out to "open a terminal here," and
  as a local interactive shell.
- Upstream ghostty has no Windows target and has explicitly declined WSL2 support. A
  community Win32 ghostty port exists but is a single-maintainer fork with an opaque bug
  pipeline. Running ghostty under WSLg has documented, unresolved rendering issues.

**Non-goals:** running upstream ghostty code on Windows (infeasible today), WSL2.

## Components

| Component | Path | Purpose |
|---|---|---|
| Engine | `C:\Apps\GhostPane\` | WezTerm **nightly** channel, portable zip (not winget) |
| Branded exe | `C:\Apps\GhostPane\GhostPane.exe` | Copy of `wezterm-gui.exe` with its icon resource swapped via `rcedit`, so the taskbar, Alt-Tab, and title bar all show GhostPane instead of WezTerm |
| Icon | `C:\Apps\GhostPane\ghostpane.ico` | Generated programmatically (`make-icon.ps1`, GDI+): a ghost silhouette peeking through a 4-pane window grid, multi-size 256/48/32/16 |
| Config (source of truth) | `%LOCALAPPDATA%\GhostPane\config.ghostty` | Your ghostty-syntax config, unchanged |
| Converter | `C:\Apps\GhostPane\ghostty2wez.ps1` | Compiles `config.ghostty` into `%USERPROFILE%\.wezterm.lua` (generated file, never hand-edited). PowerShell 5.1-compatible |
| Updater | `C:\Apps\GhostPane\update-ghostpane.ps1` | Re-downloads the latest WezTerm nightly, re-extracts, re-brands the exe. Updates are a deliberate, manual step, not automatic |
| Start Menu | `%APPDATA%\Microsoft\Windows\Start Menu\Programs\GhostPane.lnk` | Points at `GhostPane.exe` with the GhostPane icon |

**Why the default config path (`~/.wezterm.lua`) instead of `--config-file`:** every launch
surface (Start Menu, taskbar pin, hotkeys, any app integration) then works with zero
arguments, as long as no other WezTerm install exists on the machine to conflict with it.

## Converter mapping

| ghostty key | wezterm.lua output |
|---|---|
| `command = powershell.exe` | `default_prog = {'powershell.exe', ...}` |
| `font-family` / `font-size` | `font = wezterm.font(...)` / `font_size` |
| `palette = N=#hex` (x16), `background`, `foreground`, `cursor-color`, `selection-*` | `colors = { ansi / brights / background / foreground / cursor_bg / selection_* }`, explicit colors translated directly, no theme-file dependency |
| `theme = ...` | not translated; noted as a warning since the explicit color overrides above already carry the look |
| `scrollback-limit` | `scrollback_lines` |
| `window-width` / `window-height` | `initial_cols` / `initial_rows` |
| `mouse-hide-while-typing`, `confirm-close-surface`, `bold-color`, `cursor-style`, `title` | mapped to the closest WezTerm equivalent |
| `keybind = ...` | `keys = { ... }`, via a fixed action-name mapping table; unmapped actions warn and are skipped |
| a small set of ghostty keys with no WezTerm equivalent (window save-state, clipboard-read toggle, background-blur, etc.) | intentionally skipped, with a `WARN key '<x>' intentionally skipped: <reason>` line so real gaps stand out from known, accepted ones |

Converter behavior: an unknown key always warns and skips, it never fails the run. Output is
deterministic, the same input produces byte-identical Lua, so reruns are idempotent and safe.
WezTerm hot-reloads `.wezterm.lua` on save, so running the converter is effectively "apply my
changes live."

## Integration points

1. **Anything that shells out to a terminal** (a note-taking app's "open terminal here"
   plugin, a launcher, a hotkey binding, etc.) just needs its target executable path updated
   to `C:\Apps\GhostPane\GhostPane.exe`. `wire-integrations.ps1` includes a commented-out
   template for this rather than a specific integration, since everyone's setup differs.
2. **A "run fastfetch (or similar) on interactive shell launch" guard**, if your PowerShell
   profile has one gated on `$env:TERM_PROGRAM -eq 'ghostty'`, needs `WezTerm` added as an
   accepted value, since WezTerm sets `TERM_PROGRAM=WezTerm`, not `ghostty`.
3. **Custom shell functions or aliases** in your profile are engine-agnostic and need no
   changes.

## Error handling and rollback

- Whatever terminal you're replacing should be left installed and untouched during a burn-in
  period; rollback is just "launch the old terminal again."
- Every file `wire-integrations.ps1` edits gets a `.pre-ghostpane.bak` sibling before any
  write.
- Converter output is validated before first use: `wezterm-gui.exe --config-file <generated>
  ls-fonts` must exit 0.
- After a burn-in period passes with no hangs, uninstall the old terminal and update your own
  notes to make GhostPane the doc of record.

## Verification checklist

- [ ] Start Menu launch shows the GhostPane name and icon (window, taskbar, Alt-Tab)
- [ ] Theme matches your reference config (colors, palette overrides)
- [ ] Local PowerShell opens; any shell-launch guard (fastfetch or similar) fires correctly
- [ ] Custom shell functions/aliases still behave as expected
- [ ] Any app integration you wired up opens GhostPane at the expected working directory
- [ ] Converter idempotence: running it twice produces an identical `.wezterm.lua`; editing a
      color in `config.ghostty` and re-running hot-applies the change
- [ ] Burn-in period: zero hangs/crashes logged for the engine over about a week of normal use
