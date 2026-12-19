<#
.SYNOPSIS
    Installs or uninstalls QletManage for the current Windows user (no admin required).
.DESCRIPTION
    Copies qletmanage.exe and its icon to %LOCALAPPDATA%\Programs\QletManage,
    creates Start Menu and Desktop shortcuts, and registers an entry in
    Windows Settings -> Apps (Add/Remove Programs).
#>
param(
    [switch]$Uninstall,
    [switch]$RemoveData,
    [switch]$NoDesktopShortcut,
    [switch]$Launch,
    [string]$ExePath = ""
)

$ErrorActionPreference = "Stop"

$AppName = "QletManage"
$AppVersion = "0.1.0"
$InstallDir = Join-Path $env:LOCALAPPDATA "Programs\QletManage"
$DataDir = Join-Path $env:LOCALAPPDATA "QletManage"
$StartMenuShortcut = Join-Path $env:APPDATA "Microsoft\Windows\Start Menu\Programs\QletManage.lnk"
$DesktopShortcut = Join-Path ([Environment]::GetFolderPath("Desktop")) "QletManage.lnk"
$UninstallRegPath = "HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\QletManage"

if ($Uninstall) {
    Get-Process -Name "qletmanage" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 400

    Remove-Item -Path $StartMenuShortcut -Force -ErrorAction SilentlyContinue
    Remove-Item -Path $DesktopShortcut -Force -ErrorAction SilentlyContinue
    Remove-Item -Path $UninstallRegPath -Force -ErrorAction SilentlyContinue

    if (Test-Path $InstallDir) {
        Remove-Item -Path $InstallDir -Recurse -Force -ErrorAction SilentlyContinue
    }

    if ($RemoveData -and (Test-Path $DataDir)) {
        Remove-Item -Path $DataDir -Recurse -Force -ErrorAction SilentlyContinue
        Write-Host "QletManage and all local app data removed."
    } else {
        Write-Host "QletManage uninstalled. Local settings/history in '$DataDir' were preserved."
    }
    exit 0
}

$RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $ExePath) {
    $ReleaseExe = Join-Path $RepoRoot "target\release\qletmanage.exe"
    $DebugExe = Join-Path $RepoRoot "target\debug\qletmanage.exe"
    if (Test-Path $ReleaseExe) {
        $ExePath = $ReleaseExe
    } elseif (Test-Path $DebugExe) {
        $ExePath = $DebugExe
    } else {
        throw "Could not find qletmanage.exe in target\release or target\debug. Build the app first or pass -ExePath."
    }
}

if (-not (Test-Path $ExePath)) {
    throw "Executable not found at: $ExePath"
}

$IconSource = Join-Path $RepoRoot "assets\icons\qletmanage.ico"
New-Item -ItemType Directory -Path $InstallDir -Force | Out-Null

$TargetExe = Join-Path $InstallDir "qletmanage.exe"
$TargetIcon = Join-Path $InstallDir "qletmanage.ico"
$TargetInstaller = Join-Path $InstallDir "install-qletmanage.ps1"

Get-Process -Name "qletmanage" -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
Start-Sleep -Milliseconds 300

Copy-Item -Path $ExePath -Destination $TargetExe -Force
if (Test-Path $IconSource) {
    Copy-Item -Path $IconSource -Destination $TargetIcon -Force
}
Copy-Item -Path $PSCommandPath -Destination $TargetInstaller -Force

$WshShell = New-Object -ComObject WScript.Shell

$Shortcut = $WshShell.CreateShortcut($StartMenuShortcut)
$Shortcut.TargetPath = $TargetExe
$Shortcut.WorkingDirectory = $InstallDir
$Shortcut.Description = "QletManage - GitHub & Git Workspace"
if (Test-Path $TargetIcon) { $Shortcut.IconLocation = $TargetIcon }
$Shortcut.Save()

if (-not $NoDesktopShortcut) {
    $Desk = $WshShell.CreateShortcut($DesktopShortcut)
    $Desk.TargetPath = $TargetExe
    $Desk.WorkingDirectory = $InstallDir
    $Desk.Description = "QletManage - GitHub & Git Workspace"
    if (Test-Path $TargetIcon) { $Desk.IconLocation = $TargetIcon }
    $Desk.Save()
}

New-Item -Path $UninstallRegPath -Force | Out-Null
$ExeSizeKB = [int]((Get-Item $TargetExe).Length / 1KB)
Set-ItemProperty -Path $UninstallRegPath -Name "DisplayName" -Value $AppName
Set-ItemProperty -Path $UninstallRegPath -Name "DisplayVersion" -Value $AppVersion
Set-ItemProperty -Path $UninstallRegPath -Name "Publisher" -Value "UG88 / QletManage Contributors"
Set-ItemProperty -Path $UninstallRegPath -Name "InstallLocation" -Value $InstallDir
if (Test-Path $TargetIcon) {
    Set-ItemProperty -Path $UninstallRegPath -Name "DisplayIcon" -Value $TargetIcon
}
Set-ItemProperty -Path $UninstallRegPath -Name "EstimatedSize" -Value $ExeSizeKB -Type DWord
Set-ItemProperty -Path $UninstallRegPath -Name "NoModify" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallRegPath -Name "NoRepair" -Value 1 -Type DWord
Set-ItemProperty -Path $UninstallRegPath -Name "UninstallString" -Value "powershell.exe -NoProfile -ExecutionPolicy Bypass -File `"$TargetInstaller`" -Uninstall"

Write-Host "Installed QletManage ($AppVersion) to: $TargetExe"
Write-Host "Start Menu shortcut: $StartMenuShortcut"
if (-not $NoDesktopShortcut) {
    Write-Host "Desktop shortcut: $DesktopShortcut"
}

if ($Launch) {
    Start-Process -FilePath $TargetExe -WorkingDirectory $InstallDir
}
