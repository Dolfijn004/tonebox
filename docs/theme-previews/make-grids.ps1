# Generate visual review sheets from the native offline fixture. Windows PowerShell / pwsh.
# Run from the repository root after setting TONEBOX_MARKETPLACE_PREVIEWS and running the capture test.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$dir = $PSScriptRoot
function Write-Grid($out, $items, [int]$cols = 2) {
    $width=620; $height=414; $pad=14; $head=72
    $rows=[int][Math]::Ceiling($items.Length / [double]$cols)
    $img=[System.Drawing.Bitmap]::new($cols*$width,$head+$rows*$height)
    $g=[System.Drawing.Graphics]::FromImage($img)
    $brush=[System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(228,235,240))
    $sub=[System.Drawing.SolidBrush]::new([System.Drawing.Color]::FromArgb(170,186,192))
    $title=[System.Drawing.Font]::new('Segoe UI',21,[System.Drawing.FontStyle]::Bold)
    $label=[System.Drawing.Font]::new('Segoe UI',14,[System.Drawing.FontStyle]::Regular)
    try{
       $g.Clear([System.Drawing.Color]::FromArgb(21,27,32))
       $g.InterpolationMode=[System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
       $g.DrawString('ToneBox  /  Native Marketplace theme previews',$title,$brush,14,4)
       $g.DrawString('Actual Rust UI rendered with fictional music and artwork. Not a signed-in Spotify capture.',$label,$sub,15,41)
       for ($i=0; $i -lt $items.Length; $i++){
          $src=[System.Drawing.Image]::FromFile((Join-Path $dir ($items[$i][0]+'.png')))
          try {
              $x=($i % $cols)*$width+$pad;$y=$head+[int][Math]::Floor($i/$cols)*$height
              $g.DrawString($items[$i][1],$label,$brush,$x,$y)
              $scale=[Math]::Min(($width-2*$pad)/$src.Width,($height-42)/$src.Height)
              $g.DrawImage($src,[System.Drawing.Rectangle]::new($x,$y+29,[int]($scale*$src.Width),[int]($scale*$src.Height)))
          }finally{$src.Dispose()}
       }
       $img.Save((Join-Path $dir $out),[System.Drawing.Imaging.ImageFormat]::Jpeg)
    }finally{$title.Dispose();$label.Dispose();$brush.Dispose();$sub.Dispose();$g.Dispose();$img.Dispose()}
}
Write-Grid 'marketplace-native-grid.jpg' @(
 @('ziro-desktop','Ziro'),@('terminal-desktop','Terminal: native shell / ASCII cover'),
 @('text-desktop','text (darkthemer)'),@('flow-ocean-desktop','Flow / Ocean'),
 @('turntable-desktop','Turntable'),@('dribbblish-desktop','Dribbblish'),
 @('starrynight-desktop','StarryNight'),@('burntsienna-desktop','BurntSienna')
)
Write-Grid 'community-native-grid.jpg' @(
 @('winamp-desktop','Winamp Classic'),@('pioneer-desktop','PioneerVFD'),
 @('aero-desktop','Frutiger Aero / Classic'),@('aero-bliss-desktop','Frutiger Aero / Bliss'),
 @('rhythia-desktop','Rhythia'),@('mirage-desktop','Mirage'),
 @('retrograde-desktop','Retrograde'),@('mcloud-desktop','mcloud'),
 @('dynamic-desktop','Dribbblish Dynamic'),@('aero-teal-desktop','Frutiger Aero / Teal')
)
Write-Grid 'responsive-native-grid.jpg' @(
 @('flow-compact','Flow / 960 px'),@('flow-wide','Flow / 1920 px'),
 @('text-compact','text / 960 px'),@('text-wide','text / 1920 px')
)
