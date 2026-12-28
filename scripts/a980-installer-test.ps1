# a980-installer-test.ps1 — end-to-end test of the Inno Setup installer (per-user + all-users)
#   1. silent /CURRENTUSER install to the default per-user dir, check files, shortcuts, HKCU Uninstall entry
#   2. run the installed exe (--print-snapshot) and confirm it runs from Program Files copy
#   3. silent uninstall, check files / HKCU Uninstall entry / %APPDATA%\a980-driver / autostart value are gone
#   4. /ALLUSERS silent install (needs elevation; if not elevated the UAC prompt is triggered by the
#      installer itself — Start-Process -Verb RunAs is only used when needed)
#   5. silent uninstall all-users, check program files / HKLM Uninstall entry / autostart gone
# Writes out/installer-test.json
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$setup = Join-Path $Root 'out\installer\A980-Driver-Setup-1.0.0.exe'
$outDir = Join-Path $Root 'out'
$outJson = Join-Path $outDir 'installer-test.json'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
if (-not (Test-Path $setup)) { throw "setup not built: $setup" }

$AppName = 'A980 驱动中心'
$AppDataDir = Join-Path $env:APPDATA 'a980-driver'
$appDataBackup = $null
if (Test-Path $AppDataDir) {
    $tmp = Join-Path $env:TEMP ('a980-appdata-backup-' + [guid]::NewGuid().ToString('N'))
    Copy-Item $AppDataDir $tmp -Recurse -Force
    $appDataBackup = $tmp
}
$autostartKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$autostartBackup = (Get-ItemProperty -Path $autostartKey -Name 'A980Driver' -ErrorAction SilentlyContinue).A980Driver

function Find-UninstallKey([string]$root) {
    if (-not (Test-Path $root)) { return $null }
    Get-ChildItem $root -ErrorAction SilentlyContinue | ForEach-Object {
        $p = Get-ItemProperty $_.PSPath -ErrorAction SilentlyContinue
        if ($p -and $p.DisplayName -eq $AppName) { $p }
    } | Select-Object -First 1
}
function Stop-App {
    Get-Process -Name 'a980-driver' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 500
}
function Invoke-Setup([string]$exe, [string[]]$arguments) {
    $argLine = ($arguments | ForEach-Object { if ($_ -match '\s') { '"' + $_ + '"' } else { $_ } }) -join ' '
    $p = Start-Process -FilePath $exe -ArgumentList $argLine -PassThru -Wait
    return $p.ExitCode
}

$r = [ordered]@{}
try {
    # ---------- 1. per-user install ----------
    Stop-App
    $rc = Invoke-Setup $setup @('/VERYSILENT', '/CURRENTUSER', '/SUPPRESSMSGBOXES', '/NORESTART')
    $r.currentuser_exit = $rc
    $r.currentuser_dir = Join-Path $env:LOCALAPPDATA 'Programs\A980 Driver Center'
    $r.currentuser_exe_ok = Test-Path (Join-Path $r.currentuser_dir 'a980-driver.exe')
    $r.currentuser_uninstaller_ok = Test-Path (Join-Path $r.currentuser_dir 'unins000.exe')
    $r.currentuser_hkcu_entry = $null -ne (Find-UninstallKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
    $r.currentuser_hklm_entry = $null -ne (Find-UninstallKey 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
    $startMenu = Join-Path $env:APPDATA 'Microsoft\Windows\Start Menu\Programs'
    $r.currentuser_startmenu_ok = (Test-Path (Join-Path $startMenu ($AppName + '.lnk')))

    # run installed exe
    $snapTmp = Join-Path $outDir 'installed-snapshot.tmp.json'
    $installedExe = Join-Path $r.currentuser_dir 'a980-driver.exe'
    $sp = Start-Process -FilePath $installedExe -ArgumentList '--print-snapshot' -PassThru -NoNewWindow -RedirectStandardOutput $snapTmp -RedirectStandardError (Join-Path $outDir 'installed-snapshot.tmp.err')
    if (-not $sp.WaitForExit(30000)) { $sp.Kill() }
    $snap = Get-Content $snapTmp -Raw -Encoding UTF8 | ConvertFrom-Json
    $r.currentuser_exe_runs = [bool]$snap.connected
    Remove-Item $snapTmp -ErrorAction SilentlyContinue

    # make sure appdata + autostart exist so uninstall cleanup can be observed
    New-Item -ItemType Directory -Force -Path $AppDataDir | Out-Null
    Set-Content -Path (Join-Path $AppDataDir 'settings.json') -Value '{"appearance":"dark"}' -Encoding UTF8
    Set-ItemProperty -Path $autostartKey -Name 'A980Driver' -Value ('"' + $installedExe + '" --tray')

    # ---------- 2. per-user uninstall ----------
    $unins = Join-Path $r.currentuser_dir 'unins000.exe'
    $rc = Invoke-Setup $unins @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
    $r.currentuser_uninstall_exit = $rc
    Start-Sleep -Seconds 1
    $r.currentuser_dir_removed = -not (Test-Path $r.currentuser_dir)
    $r.currentuser_hkcu_entry_removed = $null -eq (Find-UninstallKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
    $r.currentuser_startmenu_removed = -not (Test-Path (Join-Path $startMenu ($AppName + '.lnk')))
    $r.currentuser_appdata_removed = -not (Test-Path $AppDataDir)
    $r.currentuser_autostart_removed = [string]::IsNullOrEmpty((Get-ItemProperty -Path $autostartKey -Name 'A980Driver' -ErrorAction SilentlyContinue).A980Driver)

    # ---------- 3. all-users install ----------
    $rc = Invoke-Setup $setup @('/VERYSILENT', '/ALLUSERS', '/SUPPRESSMSGBOXES', '/NORESTART')
    $r.allusers_exit = $rc
    $r.allusers_dir = Join-Path $env:ProgramFiles 'A980 Driver Center'
    $r.allusers_exe_ok = Test-Path (Join-Path $r.allusers_dir 'a980-driver.exe')
    $r.allusers_hklm_entry = $null -ne (Find-UninstallKey 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
    $r.allusers_hkcu_entry = $null -ne (Find-UninstallKey 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
    $r.allusers_startmenu_ok = (Test-Path (Join-Path $env:ProgramData ('Microsoft\Windows\Start Menu\Programs\' + $AppName + '.lnk')))

    if ($r.allusers_exe_ok) {
        New-Item -ItemType Directory -Force -Path $AppDataDir | Out-Null
        Set-Content -Path (Join-Path $AppDataDir 'settings.json') -Value '{"appearance":"dark"}' -Encoding UTF8
        Set-ItemProperty -Path $autostartKey -Name 'A980Driver' -Value ('"' + (Join-Path $r.allusers_dir 'a980-driver.exe') + '" --tray')

        # ---------- 4. all-users uninstall ----------
        $unins = Join-Path $r.allusers_dir 'unins000.exe'
        $rc = Invoke-Setup $unins @('/VERYSILENT', '/SUPPRESSMSGBOXES', '/NORESTART')
        $r.allusers_uninstall_exit = $rc
        Start-Sleep -Seconds 1
        $r.allusers_dir_removed = -not (Test-Path $r.allusers_dir)
        $r.allusers_hklm_entry_removed = $null -eq (Find-UninstallKey 'HKLM:\Software\Microsoft\Windows\CurrentVersion\Uninstall')
        $r.allusers_appdata_removed = -not (Test-Path $AppDataDir)
        $r.allusers_autostart_removed = [string]::IsNullOrEmpty((Get-ItemProperty -Path $autostartKey -Name 'A980Driver' -ErrorAction SilentlyContinue).A980Driver)
    }
} finally {
    Stop-App
    # restore appdata & autostart backup
    if (Test-Path $AppDataDir) { Remove-Item $AppDataDir -Recurse -Force -ErrorAction SilentlyContinue }
    if ($null -ne $appDataBackup -and (Test-Path $appDataBackup)) {
        Copy-Item $appDataBackup $AppDataDir -Recurse -Force -ErrorAction SilentlyContinue
        Remove-Item $appDataBackup -Recurse -Force -ErrorAction SilentlyContinue
    }
    if ($null -ne $autostartBackup) {
        Set-ItemProperty -Path $autostartKey -Name 'A980Driver' -Value $autostartBackup -ErrorAction SilentlyContinue
    } else {
        Remove-ItemProperty -Path $autostartKey -Name 'A980Driver' -ErrorAction SilentlyContinue
    }
}

$checks = [ordered]@{
    currentuser_install = ($r.currentuser_exit -eq 0 -and $r.currentuser_exe_ok -and $r.currentuser_uninstaller_ok -and $r.currentuser_hkcu_entry -and -not $r.currentuser_hklm_entry -and $r.currentuser_startmenu_ok)
    currentuser_exe_runs = [bool]$r.currentuser_exe_runs
    currentuser_uninstall = ($r.currentuser_uninstall_exit -eq 0 -and $r.currentuser_dir_removed -and $r.currentuser_hkcu_entry_removed -and $r.currentuser_startmenu_removed -and $r.currentuser_appdata_removed -and $r.currentuser_autostart_removed)
    allusers_install = ($r.allusers_exit -eq 0 -and $r.allusers_exe_ok -and $r.allusers_hklm_entry -and -not $r.allusers_hkcu_entry -and $r.allusers_startmenu_ok)
    allusers_uninstall = ($r.allusers_uninstall_exit -eq 0 -and $r.allusers_dir_removed -and $r.allusers_hklm_entry_removed -and $r.allusers_appdata_removed -and $r.allusers_autostart_removed)
}
$out = [ordered]@{ passed = (@($checks.Values | Where-Object { -not $_ }).Count -eq 0); checks = $checks; details = $r }
$out | ConvertTo-Json -Depth 4 | Set-Content -Path $outJson -Encoding UTF8
Write-Output ("installer-test passed={0}" -f $out.passed)
$checks.GetEnumerator() | ForEach-Object { Write-Output ("  {0,-22} {1}" -f $_.Key, $_.Value) }
if (-not $out.passed) { exit 1 } else { exit 0 }
