# Mesma geometria de window_icon em src/paint.rs, nas dimensoes exigidas pelo MSIX.
function New-TeleiLogo([int]$Size, [string]$Path) {
    $image = [Drawing.Bitmap]::new($Size, $Size)
    try {
        for ($j = 0; $j -lt $Size; $j++) {
            $y = (($j + 0.5) / $Size - 0.5) * 96 / 1.8
            for ($i = 0; $i -lt $Size; $i++) {
                $x = (($i + 0.5) / $Size - 0.5) * 96 / 1.8 + 18 + $y * 0.355
                $color = if ($x -ge 10 -and $x -lt 23 -and [Math]::Abs($y) -lt 16) {
                    $t = ($y + 16) / 32
                    [Drawing.Color]::FromArgb((248 - 128*$t), (247 - 179*$t), (255 - 8*$t))
                } elseif ($x -ge -1 -and $x -lt 9 -and $y -ge -6 -and $y -lt 8) {
                    [Drawing.Color]::FromArgb(146, 102, 255)
                } elseif ($x -ge 25 -and $x -lt 36 -and $y -ge -12 -and $y -lt 3) {
                    [Drawing.Color]::FromArgb(215, 201, 255)
                } else {
                    [Drawing.Color]::FromArgb(14, 12, 22)
                }
                $image.SetPixel($i, $j, $color)
            }
        }
        $image.Save($Path, [Drawing.Imaging.ImageFormat]::Png)
    } finally { $image.Dispose() }
}
