$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$path = Join-Path $root 'Cargo.toml'
$text = [System.IO.File]::ReadAllText($path)
$pattern = '(?ms)(^\[workspace\.package\]\r?\n(?:(?!^\[).*\r?\n)*?^version = ")(\d+)\.(\d+)\.(\d+)(")'
$m = [regex]::Match($text, $pattern)
if (-not $m.Success) { throw 'version not found under [workspace.package] in Cargo.toml' }
$new = '{0}.{1}.{2}' -f $m.Groups[2].Value, $m.Groups[3].Value, ([int]$m.Groups[4].Value + 1)
$replacement = $m.Groups[1].Value + $new + $m.Groups[5].Value
$text = $text.Substring(0, $m.Index) + $replacement + $text.Substring($m.Index + $m.Length)
[System.IO.File]::WriteAllText($path, $text, [System.Text.UTF8Encoding]::new($false))
Write-Output $new
