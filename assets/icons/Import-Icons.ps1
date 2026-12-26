# 将参考库的 SVG 转为路径表和原始 PNG 资源，日常构建不需要运行此脚本。
[CmdletBinding()]
param([Parameter(Mandatory)][string]$ReferenceRoot)

$ErrorActionPreference = 'Stop'
$root = (Resolve-Path -LiteralPath $ReferenceRoot).Path
$inputDir = Join-Path $root 'src/assets/icons'
$rows = [System.Collections.Generic.List[string]]::new()
$bitmap = [System.IO.MemoryStream]::new()
$xmlSettings = [System.Xml.XmlReaderSettings]::new()
$xmlSettings.DtdProcessing = [System.Xml.DtdProcessing]::Prohibit

function Read-Icon([string]$Source) {
    $document = [System.Xml.XmlDocument]::new()
    $reader = [System.Xml.XmlReader]::Create($Source, $xmlSettings)
    try {
        $document.Load($reader)
        return $document.DocumentElement
    } finally {
        $reader.Dispose()
    }
}

function Rotate-ChevronPath([string]$Path, [int]$CanvasWidth) {
    # 左箭头由 2×2 色块组成，绕画布中心逆时针旋转 90°。
    $pixel = 'M(?<x>\d+) (?<y>\d+)h2v2H\k<x>z'
    if ($Path -cnotmatch "\A(?:$pixel)+\z") {
        throw '左箭头路径已变更，无法生成下箭头。'
    }
    return [regex]::Replace($Path, $pixel, {
        param($match)
        $x = [int]$match.Groups['y'].Value
        $y = $CanvasWidth - [int]$match.Groups['x'].Value - 2
        "M$x ${y}h2v2H${x}z"
    })
}

function Format-IconPath([System.Xml.XmlElement]$Shape, [bool]$Tintable, [string]$Source) {
    $path = $Shape.GetAttribute('d')
    if ($path -cnotmatch '^[Mm][0-9 .,+\-MmZzLlHhVvCcSsQqTtAaEe]+$') {
        throw "不支持的 SVG 路径：$Source"
    }
    $style = $Shape.GetAttribute('style')
    if ($style -notmatch '^fill:(?<color>#[0-9a-f]{3}(?:[0-9a-f]{3})?)(?:;fill-opacity:(?<opacity>[\d.]+))?$') {
        throw "不支持的 SVG 路径样式：$Source"
    }
    $color = $Matches.color.Substring(1)
    if ($color.Length -eq 3) {
        $color = -join ($color.ToCharArray() | ForEach-Object { "$_$_" })
    }
    $opacity = if ($Matches.opacity) {
        [double]::Parse($Matches.opacity, [System.Globalization.CultureInfo]::InvariantCulture)
    } else {
        1.0
    }
    if ($opacity -lt 0 -or $opacity -gt 1) {
        throw "SVG 不透明度超出范围：$Source"
    }
    $opacityByte = [int][Math]::Round($opacity * 255)
    $fill = if ($Tintable -and $color -ieq 'ffffff') {
        'None'
    } else {
        'Some(0xff' + $color.ToLowerInvariant() + ')'
    }
    return "        PathLayer::new(`"$path`", $fill, $opacityByte),"
}

$groups = [ordered]@{ normal = 'NORMAL_ICONS'; key = 'KEY_ICONS'; x = 'COLOR_ICONS' }
$rows.Add('/* 由 Import-Icons.ps1 生成。 */')
try {
    foreach ($group in $groups.Keys) {
        $rows.Add("static $($groups[$group]): &[IconEntry] = &[")
        $directory = Join-Path $inputDir $group
        $sources = [System.Collections.Generic.Dictionary[string,string]]::new([StringComparer]::Ordinal)
        foreach ($file in Get-ChildItem -LiteralPath $directory -File -Filter '*.svg') {
            $sources.Add($file.BaseName, $file.FullName)
        }
        $deriveChevronDown = $group -eq 'normal' -and -not $sources.ContainsKey('chevron-down')
        if ($deriveChevronDown) {
            $sources.Add('chevron-down', $sources['chevron-left'])
        }
        $names = [string[]]@($sources.Keys)
        [Array]::Sort($names, [StringComparer]::Ordinal)
        foreach ($name in $names) {
            $path = $sources[$name]
            if ($name -cnotmatch '^[a-z0-9][a-z0-9-]+$') {
                throw "不支持的图标文件名：$path"
            }
            $svg = Read-Icon $path
            $width = $svg.GetAttribute('width')
            $height = $svg.GetAttribute('height')
            $size = "($width, $height)"
            if ($svg.LocalName -cne 'svg' -or $width -notmatch '^[1-9]\d*$' -or
                $height -notmatch '^[1-9]\d*$' -or $svg.GetAttribute('viewBox') -cne "0 0 $width $height") {
                throw "不支持的 SVG 视口：$path"
            }
            $children = @($svg.ChildNodes)
            if ($children.Count -eq 1 -and $children[0].LocalName -ceq 'image') {
                $image = $children[0]
                $href = $image.GetAttribute('href')
                if ($image.GetAttribute('width') -cne $width -or $image.GetAttribute('height') -cne $height -or
                    $image.HasAttribute('x') -or $image.HasAttribute('y') -or
                    $href -cnotmatch '^data:image/png;base64,[A-Za-z0-9+/]+=*$') {
                    throw "不支持的 SVG 内嵌图片：$path"
                }
                $png = [Convert]::FromBase64String($href.Substring('data:image/png;base64,'.Length))
                $pngWidth = [System.Net.IPAddress]::NetworkToHostOrder([BitConverter]::ToInt32($png, 16))
                $pngHeight = [System.Net.IPAddress]::NetworkToHostOrder([BitConverter]::ToInt32($png, 20))
                if ($pngWidth -ne [int]$width -or $pngHeight -ne [int]$height) {
                    throw "PNG 原始尺寸与视口不同：$path"
                }
                $start = $bitmap.Position
                $bitmap.Write($png, 0, $png.Length)
                $rows.Add("    IconEntry::bitmap(`"$name`", $size, $start, $($bitmap.Position)),")
            } else {
                if ($children.Count -eq 0 -or $svg.GetAttribute('shape-rendering') -cne 'crispEdges') {
                    throw "预期像素风格的 SVG 路径：$path"
                }
                $rotateChevron = $deriveChevronDown -and $name -ceq 'chevron-down'
                if ($rotateChevron) {
                    $rows.Add('    /* 由左箭头旋转生成。 */')
                }
                $rows.Add("    IconEntry::vector(`"$name`", $size, &[")
                foreach ($child in $children) {
                    if ($child.LocalName -cne 'path' -or $child.Attributes.Count -ne 2) {
                        throw "不支持的 SVG 子元素：$path"
                    }
                    if ($rotateChevron) {
                        $child.SetAttribute('d', (Rotate-ChevronPath ($child.GetAttribute('d')) ([int]$width)))
                    }
                    $rows.Add((Format-IconPath $child ($group -eq 'normal') $path))
                }
                $rows.Add('    ]),')
            }
        }
        $rows.Add('];')
        $rows.Add('')
        Write-Output "$($names.Length) $group"
    }
    [System.IO.File]::WriteAllText((Join-Path $PSScriptRoot 'icon_data.rs'), ($rows -join "`n"), [Text.UTF8Encoding]::new($false))
    [System.IO.File]::WriteAllBytes((Join-Path $PSScriptRoot 'icons.pngpack'), $bitmap.ToArray())
    Copy-Item -LiteralPath (Join-Path $root 'LICENSE') -Destination (Join-Path $PSScriptRoot '../licenses/mcui-icons-MIT.txt')
} finally {
    $bitmap.Dispose()
}
