# wire-integrations.ps1 -- Start Menu shortcut, fastfetch guard, and a template for wiring
# up any third-party app that shells out to a terminal.
# ASCII only (PS 5.1 reads unmarked files as ANSI; multi-byte punctuation corrupts strings).
# [IO.File]::WriteAllText = UTF-8 without BOM (Set-Content -Encoding UTF8 adds a BOM in PS 5.1,
# which some JSON-based config parsers reject).
$ErrorActionPreference = 'Stop'
$exe = 'C:\Apps\GhostPane\GhostPane.exe'

function Edit-File([string]$Path, [hashtable]$Replacements) {
  Copy-Item $Path "$Path.pre-ghostpane.bak" -Force
  $c = [IO.File]::ReadAllText($Path)
  foreach ($from in $Replacements.Keys) {
    if ($c.Contains($from)) {
      $c = $c.Replace($from, $Replacements[$from])
      Write-Output "OK  $(Split-Path $Path -Leaf): replaced '$from'"
    } else {
      Write-Output "WARN $(Split-Path $Path -Leaf): pattern NOT FOUND: '$from'"
    }
  }
  [IO.File]::WriteAllText($Path, $c)
}

# 1. Start Menu shortcut
$ws = New-Object -ComObject WScript.Shell
$lnk = $ws.CreateShortcut("$env:APPDATA\Microsoft\Windows\Start Menu\Programs\GhostPane.lnk")
$lnk.TargetPath = $exe
$lnk.WorkingDirectory = $env:USERPROFILE
$lnk.IconLocation = 'C:\Apps\GhostPane\ghostpane.ico,0'
$lnk.Description = 'GhostPane -- a ghost in your window pane'
$lnk.Save()
Write-Output 'OK  Start Menu shortcut'

# 2. fastfetch guard: accept WezTerm alongside ghostty. Only relevant if your PowerShell
# profile already gates a "run fastfetch on interactive launch" block on
# $env:TERM_PROGRAM -eq 'ghostty' (a common pattern for Ghostty-on-other-OS setups).
# Adjust the pattern below to match your actual profile.ps1 line if it differs.
Edit-File "$env:USERPROFILE\Documents\WindowsPowerShell\profile.ps1" @{
  "`$env:TERM_PROGRAM -eq 'ghostty' -and" = "(`$env:TERM_PROGRAM -eq 'ghostty' -or `$env:TERM_PROGRAM -eq 'WezTerm') -and"
}

# 3. Template: rewire any external app that shells out to a terminal (a note-taking app's
# "open terminal here" plugin, a launcher, a task runner, etc). This is a pattern, not a
# working call -- fill in the actual config file path the app reads and the exact
# old/new strings it stores, then uncomment.
#
# Edit-File '<PATH-TO-YOUR-APP-CONFIG-FILE>' @{
#   'C:\\Program Files\\your-old-terminal\\your-old-terminal.exe' = 'C:\\Apps\\GhostPane\\GhostPane.exe';
#   '"--working-directory=$PWD"' = '"start", "--cwd", "$PWD"'
# }

Write-Output 'DONE wire-integrations'
