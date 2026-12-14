# update-ghostpane.ps1 -- deliberate engine update: fetch current WezTerm nightly, re-extract, re-brand.
# Run manually when an update is wanted; there is no auto-update by design.
# ASCII only (PS 5.1 reads unmarked files as ANSI).
$ErrorActionPreference = 'Stop'
[Net.ServicePointManager]::SecurityProtocol = 'Tls12'
$Dest = 'C:\Apps\GhostPane'

$cur = (& "$Dest\wezterm.exe" --version) 2>$null
Write-Output "current: $cur"
$rel = Invoke-RestMethod 'https://api.github.com/repos/wezterm/wezterm/releases/tags/nightly'
$asset = $rel.assets | Where-Object { $_.name -eq 'WezTerm-windows-nightly.zip' } | Select-Object -First 1
if (-not $asset) { throw 'WezTerm-windows-nightly.zip asset not found' }
Write-Output "nightly asset updated: $($asset.updated_at)"

$zip = "$env:TEMP\ghostpane-update.zip"
Invoke-WebRequest $asset.browser_download_url -OutFile $zip
$tmp = "$env:TEMP\ghostpane-update"
if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
Expand-Archive $zip -DestinationPath $tmp
$inner = Get-ChildItem $tmp -Directory | Select-Object -First 1

Get-Process GhostPane -ErrorAction SilentlyContinue | Stop-Process
Start-Sleep 2
Copy-Item "$($inner.FullName)\*" $Dest -Recurse -Force
Copy-Item "$Dest\wezterm-gui.exe" "$Dest\GhostPane.exe" -Force
& "$Dest\rcedit.exe" "$Dest\GhostPane.exe" --set-icon "$Dest\ghostpane.ico"
if ($LASTEXITCODE -ne 0) { throw "rcedit failed: $LASTEXITCODE" }
$new = (& "$Dest\wezterm.exe" --version)
Write-Output "OK updated: $new (re-branded)"
