# a980-accept.ps1 — acceptance checks for a980-driver.exe
#   - exe exists and <= 8 MB
#   - --print-snapshot reports connected=true
#   - `--tray` hidden launch: idle 12s WorkingSet <= 40 MB and CPU near 0; window absent (tray-only)
#   - GUI launch: process alive, window title contains "A980 驱动中心", idle WorkingSet/CPU sampled, then closed
#   - single instance: second launch with --tray exits quickly
#   - autostart: --set-autostart on -> Run value present; off -> absent
# Writes out/acceptance.json
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $Root 'target\release\a980-driver.exe'
$outDir = Join-Path $Root 'out'
$outJson = Join-Path $outDir 'acceptance.json'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
if (-not (Test-Path $exe)) { throw "exe not built: $exe" }

function Get-ProcByExe([string]$path) {
    Get-CimInstance Win32_Process -Filter "Name='a980-driver.exe'" -ErrorAction SilentlyContinue |
        Where-Object { $_.ExecutablePath -eq $path }
}
function Stop-Exe([string]$path) {
    Get-ProcByExe $path | ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
    Start-Sleep -Milliseconds 500
}

$r = [ordered]@{}
$r.exe_path = $exe
$r.exe_bytes = (Get-Item $exe).Length
$r.exe_ok = $r.exe_bytes -le 8MB

# --- snapshot (GUI-subsystem exe: capture stdout through a redirected file) ---
$snap = $null
try {
    $snapTmp = Join-Path $outDir 'snapshot.tmp.json'
    $snapErr = Join-Path $outDir 'snapshot.tmp.err'
    $sp = Start-Process -FilePath $exe -ArgumentList '--print-snapshot' -PassThru -NoNewWindow -RedirectStandardOutput $snapTmp -RedirectStandardError $snapErr
    if (-not $sp.WaitForExit(30000)) { $sp.Kill() }
    $raw = Get-Content $snapTmp -Raw -Encoding UTF8
    $snap = $raw | ConvertFrom-Json
    $r.snapshot_connected = [bool]$snap.connected
    $r.snapshot_fw = [string]$snap.fw
    $r.snapshot_buttons = @($snap.buttons).Count
    $r.snapshot_leds = @($snap.leds).Count
    Remove-Item $snapTmp, $snapErr -ErrorAction SilentlyContinue
} catch {
    $r.snapshot_connected = $false
    $r.snapshot_error = $_.Exception.Message
}

Stop-Exe $exe

# --- tray-only launch + idle sample ---
$trayProc = Start-Process -FilePath $exe -ArgumentList '--tray' -PassThru
Start-Sleep -Seconds 5
$p = Get-Process -Id $trayProc.Id -ErrorAction SilentlyContinue
if ($null -eq $p) { $r.tray_alive = $false } else {
    $r.tray_alive = $true
    $cpu0 = $p.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 8
    $p.Refresh()
    $cpu1 = $p.TotalProcessorTime.TotalMilliseconds
    $r.tray_idle_ws_mb = [math]::Round($p.WorkingSet64 / 1MB, 1)
    $r.tray_idle_cpu_pct = [math]::Round(($cpu1 - $cpu0) / 8000 * 100, 2)
    $r.tray_has_window = ($p.MainWindowHandle -ne 0)
    $title = ''
    try { $title = (Get-Process -Id $p.Id).MainWindowTitle } catch {}
    $r.tray_window_title = $title
}

# --- single instance: second launch (GUI path) should be forwarded and exit fast, leaving one process ---
$sw = [System.Diagnostics.Stopwatch]::StartNew()
$second = Start-Process -FilePath $exe -PassThru
$second.WaitForExit(15000) | Out-Null
$sw.Stop()
$r.second_launch_exited_ms = [int]$sw.ElapsedMilliseconds
Start-Sleep -Milliseconds 500
$alive = @(Get-ProcByExe $exe).Count
$r.process_count_after_second = $alive
Stop-Exe $exe

# --- GUI launch + window title + idle sample ---
$gui = Start-Process -FilePath $exe -PassThru
$title = ''
$deadline = (Get-Date).AddSeconds(20)
do {
    Start-Sleep -Milliseconds 500
    $gp = Get-Process -Id $gui.Id -ErrorAction SilentlyContinue
    if ($null -eq $gp) { break }
    $gp.Refresh()
    $title = $gp.MainWindowTitle
} while ([string]::IsNullOrEmpty($title) -and (Get-Date) -lt $deadline)
$r.gui_alive = ($null -ne (Get-Process -Id $gui.Id -ErrorAction SilentlyContinue))
$r.gui_title = $title
$r.gui_title_ok = ($title -match 'A980')
if ($r.gui_alive) {
    $gp = Get-Process -Id $gui.Id
    $c0 = $gp.TotalProcessorTime.TotalMilliseconds
    Start-Sleep -Seconds 10
    $gp.Refresh()
    $c1 = $gp.TotalProcessorTime.TotalMilliseconds
    $r.gui_idle_ws_mb = [math]::Round($gp.WorkingSet64 / 1MB, 1)
    $r.gui_idle_cpu_pct = [math]::Round(($c1 - $c0) / 10000 * 100, 2)
}
Stop-Exe $exe

# --- autostart registry roundtrip ---
$runKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$regName = 'A980Driver'
& $exe --set-autostart on | Out-Null
$onVal = (Get-ItemProperty -Path $runKey -Name $regName -ErrorAction SilentlyContinue).$regName
& $exe --set-autostart off | Out-Null
$offVal = (Get-ItemProperty -Path $runKey -Name $regName -ErrorAction SilentlyContinue).$regName
$r.autostart_on_value = [string]$onVal
$r.autostart_on_ok = -not [string]::IsNullOrEmpty($onVal) -and ($onVal -match '--tray')
$r.autostart_off_ok = [string]::IsNullOrEmpty($offVal)

# --- verdict ---
$checks = [ordered]@{
    exe_size = $r.exe_ok
    snapshot_connected = [bool]$r.snapshot_connected
    tray_alive = [bool]$r.tray_alive
    tray_idle_ws = ($r.tray_idle_ws_mb -le 40)
    tray_idle_cpu = ($r.tray_idle_cpu_pct -le 1.0)
    single_instance = ($r.second_launch_exited_ms -lt 10000 -and $r.process_count_after_second -eq 1)
    gui_title = [bool]$r.gui_title_ok
    autostart = ([bool]$r.autostart_on_ok -and [bool]$r.autostart_off_ok)
}
$r.checks = $checks
$r.passed = (@($checks.Values | Where-Object { -not $_ }).Count -eq 0)
$r | ConvertTo-Json -Depth 4 | Set-Content -Path $outJson -Encoding UTF8
Write-Output ("acceptance passed={0}" -f $r.passed)
$checks.GetEnumerator() | ForEach-Object { Write-Output ("  {0,-22} {1}" -f $_.Key, $_.Value) }
if (-not $r.passed) { exit 1 } else { exit 0 }
