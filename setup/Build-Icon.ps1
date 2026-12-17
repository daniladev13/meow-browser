param([string]$PreviewPath)

$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$repoRoot = Split-Path -Parent $PSScriptRoot
$sourcePath = Join-Path $repoRoot 'assets\meow.png'
$iconPath = Join-Path $repoRoot 'assets\icon.ico'
$source = [System.Drawing.Bitmap]::FromFile($sourcePath)
$crop = New-Object System.Drawing.Rectangle(0, 0, $source.Width, $source.Width)
$sizes = @(16, 24, 32, 48, 64, 128, 256)
$frames = @()

try {
    foreach ($size in $sizes) {
        $bitmap = New-Object System.Drawing.Bitmap($size, $size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
        try {
            $graphics.Clear([System.Drawing.Color]::Transparent)
            $graphics.CompositingQuality = [System.Drawing.Drawing2D.CompositingQuality]::HighQuality
            $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
            $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
            $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
            $graphics.DrawImage($source, (New-Object System.Drawing.Rectangle(0, 0, $size, $size)),
                $crop, [System.Drawing.GraphicsUnit]::Pixel)

            if ($PreviewPath -and $size -eq 256) {
                $bitmap.Save($PreviewPath, [System.Drawing.Imaging.ImageFormat]::Png)
            }

            $frameStream = New-Object System.IO.MemoryStream
            $frameWriter = New-Object System.IO.BinaryWriter($frameStream)
            try {
                $maskRowBytes = [int]([Math]::Ceiling($size / 32.0) * 4)
                $imageBytes = $size * $size * 4
                $frameWriter.Write([UInt32]40)
                $frameWriter.Write([Int32]$size)
                $frameWriter.Write([Int32]($size * 2))
                $frameWriter.Write([UInt16]1)
                $frameWriter.Write([UInt16]32)
                $frameWriter.Write([UInt32]0)
                $frameWriter.Write([UInt32]$imageBytes)
                $frameWriter.Write([Int32]0)
                $frameWriter.Write([Int32]0)
                $frameWriter.Write([UInt32]0)
                $frameWriter.Write([UInt32]0)

                for ($y = $size - 1; $y -ge 0; $y--) {
                    for ($x = 0; $x -lt $size; $x++) {
                        $pixel = $bitmap.GetPixel($x, $y)
                        $frameWriter.Write([byte]$pixel.B)
                        $frameWriter.Write([byte]$pixel.G)
                        $frameWriter.Write([byte]$pixel.R)
                        $frameWriter.Write([byte]$pixel.A)
                    }
                }

                for ($y = $size - 1; $y -ge 0; $y--) {
                    $mask = New-Object byte[] $maskRowBytes
                    for ($x = 0; $x -lt $size; $x++) {
                        if ($bitmap.GetPixel($x, $y).A -lt 128) {
                            $index = [int][Math]::Floor($x / 8.0)
                            $mask[$index] = $mask[$index] -bor [byte](1 -shl (7 - ($x % 8)))
                        }
                    }
                    $frameWriter.Write($mask)
                }
                $frameWriter.Flush()
                $frames += ,@{ Size = $size; Data = $frameStream.ToArray() }
            }
            finally {
                $frameWriter.Dispose()
                $frameStream.Dispose()
            }
        }
        finally {
            $graphics.Dispose()
            $bitmap.Dispose()
        }
    }

    $stream = New-Object System.IO.FileStream($iconPath, [System.IO.FileMode]::Create, [System.IO.FileAccess]::Write)
    $writer = New-Object System.IO.BinaryWriter($stream)
    try {
        $writer.Write([UInt16]0)
        $writer.Write([UInt16]1)
        $writer.Write([UInt16]$frames.Count)
        $offset = 6 + 16 * $frames.Count

        foreach ($frame in $frames) {
            $entrySize = if ($frame.Size -eq 256) { 0 } else { [byte]$frame.Size }
            $writer.Write([byte]$entrySize)
            $writer.Write([byte]$entrySize)
            $writer.Write([byte]0)
            $writer.Write([byte]0)
            $writer.Write([UInt16]1)
            $writer.Write([UInt16]32)
            $writer.Write([UInt32]$frame.Data.Length)
            $writer.Write([UInt32]$offset)
            $offset += $frame.Data.Length
        }
        foreach ($frame in $frames) {
            $writer.Write([byte[]]$frame.Data)
        }
    }
    finally {
        $writer.Dispose()
        $stream.Dispose()
    }
}
finally {
    $source.Dispose()
}

Write-Output "Windows icon created: $iconPath"
