# install-engine.ps1 -- fetch latest WezTerm portable zip + rcedit, extract, brand GhostPane.exe.
# ASCII only: PS 5.1 reads unmarked files as ANSI; multi-byte punctuation corrupts strings.
param([string]$Dest = 'C:\Apps\GhostPane')
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'

# DECISION 2026-07-02: use the nightly channel. Last stable (20240203) is 2.5 years
# old and predates many Windows fixes; nightly assets are refreshed continuously on
# the canonical repo (wezterm/wezterm). Updates stay deliberate via update-ghostpane.ps1.
$rel = Invoke-RestMethod 'https://api.github.com/repos/wezterm/wezterm/releases/tags/nightly'
$asset = $rel.assets | Where-Object { $_.name -eq 'WezTerm-windows-nightly.zip' } | Select-Object -First 1
if (-not $asset) { throw 'WezTerm-windows-nightly.zip asset not found' }
Write-Output "WezTerm nightly (asset updated $($asset.updated_at)) -> $($asset.name)"
$zip = 'C:\Temp\ghostpane\wezterm.zip'
Invoke-WebRequest $asset.browser_download_url -OutFile $zip
if (Test-Path C:\Temp\ghostpane\wez) { Remove-Item C:\Temp\ghostpane\wez -Recurse -Force }
Expand-Archive $zip -DestinationPath C:\Temp\ghostpane\wez -Force
$inner = Get-ChildItem C:\Temp\ghostpane\wez -Directory | Select-Object -First 1
Copy-Item "$($inner.FullName)\*" $Dest -Recurse -Force

$rc = "$Dest\rcedit.exe"
if (-not (Test-Path $rc)) {
  Invoke-WebRequest 'https://github.com/electron/rcedit/releases/latest/download/rcedit-x64.exe' -OutFile $rc
}
Copy-Item "$Dest\wezterm-gui.exe" "$Dest\GhostPane.exe" -Force
& $rc "$Dest\GhostPane.exe" --set-icon "$Dest\ghostpane.ico"
if ($LASTEXITCODE -ne 0) { throw "rcedit failed: $LASTEXITCODE" }
& "$Dest\wezterm.exe" --version
Write-Output 'OK branded GhostPane.exe'
