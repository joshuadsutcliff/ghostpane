# GhostPane

A ghost in your window pane: a ghostty-flavored terminal for Windows, built on top of
[WezTerm](https://wezterm.org/).

## Why this exists

[Ghostty](https://ghostty.org/) does not have an official Windows build. The core team has
not committed to one, and has explicitly declined to support running it under WSL2 either. If
you like ghostty's config format and look but need a terminal on Windows, your options are
limited: a community Win32 port (single-maintainer, can be unstable), or running ghostty under
WSLg (which has its own documented, unresolved rendering issues).

GhostPane takes a different approach: don't try to run ghostty itself on Windows. Instead,
keep your ghostty config as the source of truth, and compile it onto a mature, actively
developed, native Windows terminal engine, WezTerm, with custom branding layered on top so it
still feels like your terminal (its own name, its own icon, in the Start Menu, taskbar, and
Alt-Tab) rather than a generic WezTerm window.

It was built after a community Windows ghostty port kept hanging (`AppHangB1`, a UI
message-pump stall) under normal use, even after chasing down config-level causes.

## Architecture

GhostPane is a handful of small PowerShell scripts, not an application in its own right:

- **`install-engine.ps1`**, the engine installer. Downloads the latest WezTerm **nightly**
  build (portable zip, not the winget package, so the exe can be rebranded), and downloads
  [rcedit](https://github.com/electron/rcedit) if it isn't already present. Copies
  `wezterm-gui.exe` to `GhostPane.exe` and uses rcedit to swap in a custom icon, so every
  Windows surface (taskbar, Alt-Tab, title bar) shows GhostPane branding.
- **`make-icon.ps1`**, the icon generator. Draws a ghost silhouette peeking through a
  four-pane window grid entirely with GDI+ (`System.Drawing`), then hand-assembles a
  multi-size (256/48/32/16) `.ico` file. No image editor or external asset required.
- **`ghostty2wez.ps1`**, the config compiler. Reads your ghostty-syntax config file and
  translates the keys it understands (font, colors/palette, scrollback, cursor style,
  keybindings, and more) into a generated `wezterm.lua`. Unknown keys are never a hard
  failure, they're logged as warnings and skipped, so the compiler is safe to run against a
  config that's still evolving. Output is deterministic: the same input always produces the
  same Lua, so reruns are idempotent and WezTerm hot-reloads the result on save.
- **`update-ghostpane.ps1`**, the updater. Re-fetches the current WezTerm nightly, re-extracts
  it, and re-brands `GhostPane.exe`. Updating is a deliberate, manual step. There is no
  auto-update.
- **`wire-integrations.ps1`**, integration wiring. Creates the Start Menu shortcut (with the
  generated icon), optionally patches a PowerShell profile's "run a system-info tool on
  interactive launch" guard so it also recognizes WezTerm, and includes a commented-out
  template for repointing any other app that shells out to a terminal (a note-taking app's
  "open terminal here" plugin, a launcher, etc.) at `GhostPane.exe`.
- **`DESIGN.md`** has the full design rationale, the config-key mapping table, and a
  verification checklist, if you want more detail than the summary above.

Everything downloads from the two upstream GitHub release feeds (WezTerm nightly and rcedit)
directly. Nothing here is a fork or modification of either project.

## Requirements

- Windows 11 (Windows 10 should work too, but is untested)
- Windows PowerShell 5.1 (the version that ships with Windows). No PowerShell 7 dependency,
  everything here is written to be 5.1-compatible.
- Internet access to `github.com` and `api.github.com`, to fetch WezTerm and rcedit releases
- An existing ghostty config file (`config.ghostty`), if you want to carry over your look and
  keybindings. Without one, the converter simply produces a minimal default config.

## Install and usage

1. Create the install directory: `C:\Apps\GhostPane\`
2. Generate the icon:
   ```powershell
   powershell -File make-icon.ps1
   ```
   Produces `C:\Apps\GhostPane\ghostpane.ico`.
3. Install and brand the engine:
   ```powershell
   powershell -File install-engine.ps1
   ```
   Downloads the latest WezTerm nightly, extracts it into `C:\Apps\GhostPane\`, and brands
   `GhostPane.exe` with the icon from step 2.
4. Put your ghostty config at `%LOCALAPPDATA%\GhostPane\config.ghostty`. If you don't have one,
   the converter will still produce a usable default.
5. Compile it to WezTerm's config format:
   ```powershell
   powershell -File ghostty2wez.ps1
   ```
   Writes `%USERPROFILE%\.wezterm.lua` and prints a `WARN` line for every config key it
   doesn't understand or intentionally skips. Review those, most are expected (macOS-only
   keys, things WezTerm has no equivalent for), but an `UNMAPPED` warning on a key you
   actually rely on means the converter needs a new mapping.
6. Wire up the Start Menu shortcut (and, optionally, any other app integrations you use):
   ```powershell
   powershell -File wire-integrations.ps1
   ```
7. Launch **GhostPane** from the Start Menu.
8. Whenever you change `config.ghostty`, re-run `ghostty2wez.ps1`. WezTerm hot-reloads the
   generated Lua file immediately, no restart needed.
9. To update the underlying WezTerm engine (and re-apply the branding), run:
   ```powershell
   powershell -File update-ghostpane.ps1
   ```

All scripts accept a `-Dest`, `-In`, or `-Out` parameter (see each script's `param()` block)
if you want to install somewhere other than `C:\Apps\GhostPane\`.

## A note on the scripts themselves

They're deliberately plain, ASCII-only PowerShell 5.1: no external modules, no build step.
PowerShell 5.1 reads unmarked `.ps1` files as ANSI, so non-ASCII punctuation (smart quotes, em
dashes) silently corrupts strings if you edit these files on Windows with an editor that
likes to "helpfully" auto-correct punctuation. Keep edits ASCII-only.

## Status

Personal tooling, shared as-is. It works for the config and workflow it was built against, but
it hasn't been tested across the full range of ghostty configs or Windows setups out there.
Use at your own risk, and read the scripts before running them, as with any script you find on
the internet that downloads and executes binaries.

## License

MIT, see `LICENSE`.
