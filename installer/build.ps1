# Builds the installer: target\installer\Klybbi-Setup.exe
# and what an update needs: target\installer\packed.
# Needs Rust, Visual Studio Build Tools and .NET. Nothing is published.
#Requires -Version 7
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$repo = Split-Path $PSScriptRoot
$target = Join-Path $repo 'target\installer'
$files = Join-Path $target 'files'
$packed = Join-Path $target 'packed'
$programs = 'klybbi-engine.exe', 'klybbi-panel.exe'

# Rust writes the full path of source files into programs, and that path has the name of
# the person who built it. So the start of each path is replaced.
$cargo = $env:CARGO_HOME ?? (Join-Path $HOME '.cargo')
$flags = @(
    "--remap-path-prefix=$HOME=home"
    "--remap-path-prefix=$cargo=cargo"
    "--remap-path-prefix=$repo=klybbi"
    # Puts Microsoft's C++ files inside the programs, because not every PC has them.
    '-Ctarget-feature=+crt-static'
)

Push-Location $repo
$before = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]0x1f
    cargo build --release --locked -p klybbi-engine -p klybbi-panel --target-dir $target

    foreach ($folder in $files, $packed) {
        if (Test-Path $folder) { Remove-Item $folder -Recurse }
    }
    New-Item -ItemType Directory "$files\licenses" | Out-Null
    foreach ($program in $programs) { Copy-Item "$target\release\$program" $files }
    Copy-Item LICENSE "$files\licenses\Klybbi-GPL-3.0.txt"
    Copy-Item CREDITS.md "$files\licenses"
    Copy-Item panel\fonts\OFL.txt "$files\licenses\Figtree-OFL.txt"
    Copy-Item profiles\custard\LICENSE-kbsim.md "$files\licenses\kbsim-MIT.md"
    Copy-Item profiles\plum\LICENSE-mechvibes.txt "$files\licenses\Mechvibes-CC-BY-4.0.txt"
    & "$PSScriptRoot\licenses.ps1" -Out "$files\licenses\Libraries.txt"

    foreach ($program in $programs) {
        $bytes = [IO.File]::ReadAllBytes("$files\$program")
        foreach ($encoding in [Text.Encoding]::Latin1, [Text.Encoding]::Unicode) {
            $text = $encoding.GetString($bytes)
            if ($text -match '(?i)[a-z]:[\\/]+users[\\/]') { throw "$program has the path of a user folder in it" }
            if ($text -match '(?i)(vcruntime|msvcp)\d+\.dll') { throw "$program needs $($Matches[0]), which not every PC has" }
            # The engine hears the keys, so it must not be able to go online.
            if ($program -eq 'klybbi-engine.exe' -and $text -match '(?i)winhttp|wininet|ws2_32|urlmon') {
                throw "$program has internet code: $($Matches[0])"
            }
        }
    }

    $version = (cargo metadata --no-deps --format-version 1 | ConvertFrom-Json).packages.Where({ $_.name -eq 'klybbi-engine' }).version
    dotnet tool restore | Out-Null
    dotnet vpk pack --packId Klybbi --runtime win-x64 --packVersion $version --packTitle Klybbi --packAuthors Klybbi `
        --packDir $files --mainExe klybbi-engine.exe --icon installer\klybbi.ico `
        --splashImage installer\splash.gif --splashProgressColor None `
        --shortcuts StartMenuRoot --delta None --noPortable --outputDir $packed
    $setup = Join-Path $target 'Klybbi-Setup.exe'
    Copy-Item "$packed\Klybbi-win-Setup.exe" $setup
    "{0}`nVersion {1}, {2:n1} MB`nSHA-256 {3}" -f $setup, $version, ((Get-Item $setup).Length / 1MB), (Get-FileHash $setup).Hash
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $before
    Pop-Location
}
