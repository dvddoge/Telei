# Mesma silhueta e tons neutros de mark() em src/paint.rs.
# Para atualizar o recurso do Windows, carregue este script e execute New-TeleiIcon.
Add-Type -AssemblyName System.Drawing
function New-TeleiLogo([int]$Size, [string]$Path) {
    $image = [Drawing.Bitmap]::new($Size, $Size)
    $g = [Drawing.Graphics]::FromImage($image)
    $left = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(158,158,158))
    $right = [Drawing.SolidBrush]::new([Drawing.Color]::FromArgb(220,220,220))
    $center = [Drawing.Drawing2D.LinearGradientBrush]::new(
        [Drawing.PointF]::new(0,-16), [Drawing.PointF]::new(0,16),
        [Drawing.Color]::White, [Drawing.Color]::FromArgb(178,178,178))
    try {
        $g.Clear([Drawing.Color]::FromArgb(22,22,22))
        $g.SmoothingMode = [Drawing.Drawing2D.SmoothingMode]::AntiAlias
        $g.PixelOffsetMode = [Drawing.Drawing2D.PixelOffsetMode]::Half
        $scale = $Size / 54.0
        $g.TranslateTransform($Size / 2.0, $Size / 2.0)
        $g.ScaleTransform($scale, $scale)
        $g.TranslateTransform(-18.5, 0)
        function Draw-TeleiPart($Brush, [int[]]$Coords) {
            $points = for ($i=0; $i -lt $Coords.Count; $i+=2) {
                [Drawing.PointF]::new($Coords[$i], $Coords[$i+1])
            }
            $g.FillPolygon($Brush, [Drawing.PointF[]]$points)
        }
        Draw-TeleiPart $left @(0,-6, 12,-6, 7,8, -2,8, -4,7, -4,4)
        Draw-TeleiPart $right @(31,-12, 39,-12, 41,-11, 41,-8, 37,3, 26,3)
        Draw-TeleiPart $center @(15,-12, 17,-15, 20,-16, 29,-16, 19,12, 17,15, 14,16, 5,16)
        $image.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally {
        $center.Dispose()
        $right.Dispose()
        $left.Dispose()
        $g.Dispose()
        $image.Dispose()
    }
}

function New-TeleiIcon {
    $work = (New-Item -ItemType Directory -Force -Path "$PSScriptRoot\..\target\telei-logo").FullName
    $sizes = 16,24,32,48,64,128,256
    $ico = [IO.BinaryWriter]::new([IO.File]::Create("$work\Telei.ico"))
    try {
        $ico.Write([uint16]0)
        $ico.Write([uint16]1)
        $ico.Write([uint16]$sizes.Count)
        $offset=6+16*$sizes.Count
        foreach ($size in $sizes) {
            New-TeleiLogo $size "$work\$size.png"
            $len=(Get-Item -LiteralPath "$work\$size.png").Length
            $ico.Write([byte]($size%256))
            $ico.Write([byte]($size%256))
            $ico.Write([uint16]0)
            $ico.Write([uint16]1)
            $ico.Write([uint16]32)
            $ico.Write([uint32]$len)
            $ico.Write([uint32]$offset)
            $offset+=$len
        }
        foreach ($size in $sizes) { $ico.Write([IO.File]::ReadAllBytes("$work\$size.png")) }
    } finally { $ico.Dispose() }
    Copy-Item -LiteralPath "$work\Telei.ico" -Destination "$PSScriptRoot\assets\Telei.ico" -Force
}
