# Installs, starts and uninstalls Klybbi, and checks that nothing is left behind, except the
# sounds that the user made.
# Only for a PC without Klybbi, because it would delete your settings.
#Requires -Version 7
param([Parameter(Mandatory)][string]$Setup, [string]$Id = 'Klybbi')
$ErrorActionPreference = 'Stop'
$installed = Join-Path $env:LOCALAPPDATA $Id
$settings = Join-Path $env:APPDATA $Id
$shortcut = Join-Path ([Environment]::GetFolderPath('Programs')) "$Id.lnk"
$entry = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\$Id"
$places = $installed, $settings, $shortcut, $entry
$sounds = Join-Path ([Environment]::GetFolderPath('MyDocuments')) "$Id Sounds"
$startup = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'

function Test-Within([string]$what, [int]$seconds, [scriptblock]$check) {
    $end = (Get-Date).AddSeconds($seconds)
    while (-not (& $check)) {
        if ((Get-Date) -gt $end) { throw "Failed: $what" }
        Start-Sleep -Milliseconds 200
    }
    "OK: $what"
}
function Get-Programs([string]$name = '*') {
    Get-Process "klybbi-$name" -ErrorAction Ignore | Where-Object { $_.Path -like "$installed\*" }
}

foreach ($place in $places + $sounds) {
    if (Test-Path $place) { throw "$place exists. Use a PC without Klybbi." }
}

Start-Process $Setup '--silent' -Wait
Test-Within 'installed, with a shortcut and a line in the list of apps' 5 {
    (Test-Path "$installed\current\klybbi-engine.exe") -and (Test-Path $shortcut) -and (Test-Path $entry)
}
if (Test-Path $settings) { throw 'Failed: Klybbi started while it was being installed' }

Start-Process $shortcut
Test-Within 'starts from the Start menu' 20 { Get-Programs 'engine' }
Test-Within 'opens the panel the first time' 20 { Get-Programs 'panel' }
Test-Within 'saves its settings' 5 { Test-Path "$settings\settings.toml" }

# As if the user made a sound.
New-Item "$sounds\Mine.zip" -Force | Out-Null

# As if "Start with Windows" was turned on in the menu.
# A new Windows may not have this list yet. Klybbi makes it too.
if (!(Test-Path $startup)) { New-Item $startup -Force | Out-Null }
Set-ItemProperty $startup $Id "`"$installed\current\klybbi-engine.exe`""

# Uninstalls while Klybbi runs, as most people would.
Start-Process "$installed\Update.exe" '--silent', '--uninstall' -Wait
Test-Within 'stops when it is uninstalled' 15 { -not (Get-Programs) }
Test-Within 'leaves nothing behind' 15 { -not ($places | Where-Object { Test-Path $_ }) }
if (!(Test-Path "$sounds\Mine.zip")) { throw 'Failed: a sound that the user made is gone' }
'OK: keeps the sounds that the user made'
Remove-Item $sounds -Recurse
Test-Within 'does not start with Windows any more' 5 {
    -not (Get-ItemProperty $startup $Id -ErrorAction Ignore)
}
