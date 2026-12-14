# make-icon.ps1 -- GhostPane icon: Sakura-magenta ghost peeking through a 4-pane window grid.
# PNG-entry ICO (Win10/11 shell handles PNG entries at all sizes). PowerShell 5.1 + GDI+.
param([string]$Out = 'C:\Apps\GhostPane\ghostpane.ico')
Add-Type -AssemblyName System.Drawing

function New-GhostBitmap([int]$Px) {
  $bmp = New-Object System.Drawing.Bitmap($Px, $Px)
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::AntiAlias
  $g.ScaleTransform($Px / 256.0, $Px / 256.0)   # draw everything in 256-space

  $cTile  = [System.Drawing.Color]::FromArgb(255, 24, 19, 30)     # tile = config background #18131e
  $cGrid  = [System.Drawing.Color]::FromArgb(255, 192, 92, 191)   # frame = selection magenta #c05cbf
  $cGlow  = [System.Drawing.Color]::FromArgb(70, 255, 101, 253)   # glow = cursor #ff65fd @ alpha
  $cGhost = [System.Drawing.Color]::FromArgb(255, 247, 214, 240)  # pale sakura body
  $cEye   = [System.Drawing.Color]::FromArgb(255, 36, 36, 46)     # eyes = #24242e

  # rounded tile
  $tile = New-Object System.Drawing.Drawing2D.GraphicsPath
  $r = 56
  $tile.AddArc(0, 0, $r, $r, 180, 90); $tile.AddArc(256 - $r, 0, $r, $r, 270, 90)
  $tile.AddArc(256 - $r, 256 - $r, $r, $r, 0, 90); $tile.AddArc(0, 256 - $r, $r, $r, 90, 90)
  $tile.CloseFigure()
  $g.FillPath((New-Object System.Drawing.SolidBrush($cTile)), $tile)

  # 4-pane window grid (behind the ghost)
  $pen = New-Object System.Drawing.Pen($cGrid, 12)
  $pen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
  $g.DrawRectangle($pen, 36, 36, 184, 184)
  $g.DrawLine($pen, 128, 36, 128, 220)
  $g.DrawLine($pen, 36, 128, 220, 128)

  # ghost body path (classic ghostty silhouette: dome + straight sides + 3 scallops)
  $ghost = New-Object System.Drawing.Drawing2D.GraphicsPath
  $ghost.AddArc(96, 84, 124, 124, 180, 180)        # dome: x 96..220, top y 84
  $ghost.AddLine(220, 146, 220, 216)               # right side down
  $ghost.AddArc(178, 196, 42, 40, 0, 180)          # scallop 1 (right)
  $ghost.AddArc(137, 196, 42, 40, 0, 180)          # scallop 2 (middle)
  $ghost.AddArc(96, 196, 42, 40, 0, 180)           # scallop 3 (left)
  $ghost.AddLine(96, 216, 96, 146)                 # left side up
  $ghost.CloseFigure()

  # glow: same path stroked fat + translucent, then body, then eyes
  $glowPen = New-Object System.Drawing.Pen($cGlow, 22)
  $glowPen.LineJoin = [System.Drawing.Drawing2D.LineJoin]::Round
  $g.DrawPath($glowPen, $ghost)
  $g.FillPath((New-Object System.Drawing.SolidBrush($cGhost)), $ghost)
  $eyeB = New-Object System.Drawing.SolidBrush($cEye)
  $g.FillEllipse($eyeB, 132, 138, 17, 26)
  $g.FillEllipse($eyeB, 168, 138, 17, 26)

  $g.Dispose()
  return $bmp
}

# NOTE: no byte[]-returning helper functions -- PowerShell enumerates arrays at
# function boundaries, which silently turned the PNG payloads into single bytes
# (first run produced a 74-byte ICO). Build payloads inline into a typed List.
$sizes = 256, 48, 32, 16
$pngs = New-Object 'System.Collections.Generic.List[Object]'
foreach ($s in $sizes) {
  $bmp = New-GhostBitmap $s
  $ms = New-Object System.IO.MemoryStream
  $bmp.Save($ms, [System.Drawing.Imaging.ImageFormat]::Png)
  $pngs.Add($ms.ToArray())
  $ms.Dispose(); $bmp.Dispose()
}
foreach ($p in $pngs) {
  if ($p.Length -lt 100) { throw "PNG payload suspiciously small ($($p.Length) bytes) -- aborting" }
}

# ICO container: ICONDIR + ICONDIRENTRY per image + raw PNG payloads
$fs = [System.IO.File]::Create($Out)
$w = New-Object System.IO.BinaryWriter($fs)
$w.Write([uint16]0); $w.Write([uint16]1); $w.Write([uint16]$sizes.Count)
$offset = 6 + 16 * $sizes.Count
for ($i = 0; $i -lt $sizes.Count; $i++) {
  $dim = if ($sizes[$i] -ge 256) { 0 } else { $sizes[$i] }
  $w.Write([byte]$dim); $w.Write([byte]$dim); $w.Write([byte]0); $w.Write([byte]0)
  $w.Write([uint16]1); $w.Write([uint16]32)
  $w.Write([uint32]$pngs[$i].Length); $w.Write([uint32]$offset)
  $offset += $pngs[$i].Length
}
foreach ($p in $pngs) { $w.Write($p) }
$w.Close()

# also drop the 256px PNG next to the ico for preview/eyeball purposes
[System.IO.File]::WriteAllBytes(($Out -replace '\.ico$', '-256.png'), $pngs[0])
Write-Output "OK $Out ($((Get-Item $Out).Length) bytes, $($sizes.Count) sizes)"
