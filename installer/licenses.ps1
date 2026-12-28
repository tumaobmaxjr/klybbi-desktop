# Writes the license texts of all libraries inside Klybbi to one file, because most of them
# ask for that. It stops if a library has no text.
#Requires -Version 7
param([Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path $PSScriptRoot

# These come without a text, so it was copied from their own site to `installer\licenses`.
$copied = @{
    egui = 'egui', 'ecolor', 'eframe', 'egui-winit', 'egui_glow', 'emath', 'epaint'
    accesskit = 'accesskit', 'accesskit_consumer', 'accesskit_windows'
    accesskit_winit = , 'accesskit_winit'
    'clipboard-win' = , 'clipboard-win'
    harfrust = , 'harfrust'
    profiling = , 'profiling'
}

Push-Location $repo
try {
    $all = @{}
    foreach ($package in (cargo metadata --locked --format-version 1 | ConvertFrom-Json).packages) {
        $all["$($package.name) v$($package.version)"] = $package
    }
    $used = cargo tree --locked -p klybbi-engine -p klybbi-panel --target x86_64-pc-windows-msvc `
        --edges normal --prefix none --format '{p}' |
        ForEach-Object { ($_ -split ' ')[0..1] -join ' ' } |
        Where-Object { $_.Trim() -and $_ -notlike 'klybbi-*' } | Sort-Object -Unique
} finally { Pop-Location }

$libraries = [Collections.Generic.List[string]]::new()
$missing = [Collections.Generic.List[string]]::new()
$texts = [ordered]@{}
function Add-Text([string]$library, [string]$path) {
    $text = (Get-Content $path -Raw).ReplaceLineEndings("`r`n").Trim()
    if (!$texts.Contains($text)) { $texts[$text] = [Collections.Generic.List[string]]::new() }
    $texts[$text].Add($library)
}

foreach ($library in $used) {
    $package = $all[$library]
    $libraries.Add("$library, $($package.license), $($package.repository)")
    $found = @(Get-ChildItem (Split-Path $package.manifest_path) -File |
        Where-Object Name -Match '^(licen[sc]e|copying|copyright|notice|unlicense)' |
        # Some only hold the name of a file that isn't there.
        Where-Object Length -GT 200)
    # Where we may choose, MIT is the shortest.
    if ($package.license -match '\bMIT\b' -and $package.license -notmatch '\bAND\b') {
        $mit = @($found | Where-Object Name -Match 'MIT|notice')
        if ($mit -match 'MIT') { $found = $mit }
    }
    if (!$found) {
        $name = $copied.Keys.Where({ $copied[$_] -contains $package.name })
        if (!$name) { $missing.Add("$library, $($package.license), $($package.repository)"); continue }
        $found = @(Get-Item "$PSScriptRoot\licenses\$name.txt")
    }
    foreach ($file in $found) { Add-Text $library $file.FullName }
}
if ($missing) { throw "Add the license texts of these to installer\licenses:`n$($missing -join "`n")" }
$libraries.Add('The Rust standard library, MIT OR Apache-2.0, https://github.com/rust-lang/rust')
Add-Text 'The Rust standard library' "$PSScriptRoot\licenses\rust.txt"
$libraries.Add('Velopack, MIT, https://github.com/velopack/velopack')
Add-Text 'Velopack, which installs and updates Klybbi' "$PSScriptRoot\licenses\velopack.txt"

$line = '=' * 80
$parts = @("Klybbi uses these libraries. Thank you to everyone who made them.`r`n`r`n" + ($libraries -join "`r`n"))
foreach ($text in $texts.Keys) { $parts += "$line`r`n$($texts[$text] -join "`r`n")`r`n$line`r`n`r`n$text" }
Set-Content $Out ($parts -join "`r`n`r`n") -Encoding utf8
"$($libraries.Count) libraries, $($texts.Count) texts"
