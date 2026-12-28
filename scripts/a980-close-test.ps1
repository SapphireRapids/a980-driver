# a980-close-test.ps1 — verify close-button behavior for the three close_action modes
#   ask  : pressing Close (WM_CLOSE) keeps the process alive (prompt dialog)
#   tray : pressing Close hides the window to tray, process stays alive
#   quit : pressing Close exits the process
# Restores the original %APPDATA%\a980-driver\settings.json afterwards.
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$exe = Join-Path $Root 'target\release\a980-driver.exe'
$outDir = Join-Path $Root 'out'
$outJson = Join-Path $outDir 'close-test.json'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null
if (-not (Test-Path $exe)) { throw "exe not built: $exe" }

$appDir = Join-Path $env:APPDATA 'a980-driver'
$settingsFile = Join-Path $appDir 'settings.json'
$saved = $null
if (Test-Path $settingsFile) { $saved = Get-Content $settingsFile -Raw -Encoding UTF8 }

function Stop-App {
    Get-Process -Name 'a980-driver' -ErrorAction SilentlyContinue | Stop-Process -Force -ErrorAction SilentlyContinue
    Start-Sleep -Milliseconds 600
}

$results = [ordered]@{}
try {
    foreach ($mode in @('ask', 'tray', 'quit')) {
        Stop-App
        New-Item -ItemType Directory -Force -Path $appDir | Out-Null
        $json = "{`"close_action`":`"$mode`",`"notifications`":false}"
        Set-Content -Path $settingsFile -Value $json -Encoding UTF8

        $p = Start-Process -FilePath $exe -PassThru
        # wait for main window
        $deadline = (Get-Date).AddSeconds(20)
        $hwnd = 0
        do {
            Start-Sleep -Milliseconds 400
            $gp = Get-Process -Id $p.Id -ErrorAction SilentlyContinue
            if ($null -eq $gp) { break }
            $gp.Refresh()
            $hwnd = $gp.MainWindowHandle
        } while ($hwnd -eq 0 -and (Get-Date) -lt $deadline)

        $r = [ordered]@{ window_seen = ($hwnd -ne 0) }
        if ($hwnd -ne 0) {
            # send WM_CLOSE like clicking the X
            Add-Type -Namespace Win32 -Name U -MemberDefinition '[DllImport("user32.dll")] public static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);'
            [Win32.U]::PostMessage([IntPtr]$hwnd, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) | Out-Null
            Start-Sleep -Seconds 2
        }
        $alive = $null -ne (Get-Process -Id $p.Id -ErrorAction SilentlyContinue)
        $r.alive_after_close = $alive
        if ($alive) {
            Add-Type -Namespace Win32 -Name V -MemberDefinition '[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);' -ErrorAction SilentlyContinue
            # 托盘图标会创建自己的隐藏消息窗口，Get-Process 的 MainWindowHandle 可能指向它；
            # 这里直接看原来那个主窗口句柄是否还可见 / 还存在
            $visible = $false
            try { $visible = [Win32.V]::IsWindowVisible([IntPtr]$hwnd) } catch { $visible = $false }
            $gp = Get-Process -Id $p.Id
            $gp.Refresh()
            $r.main_window_visible_after_close = $visible
            $r.window_hidden_after_close = (-not $visible)
        }
        $results[$mode] = $r
        Stop-App
        Start-Sleep -Milliseconds 400
    }
} finally {
    Stop-App
    if ($null -ne $saved) {
        Set-Content -Path $settingsFile -Value $saved -Encoding UTF8
    }
}

$checks = [ordered]@{
    ask_keeps_alive = [bool]($results['ask'].alive_after_close -and $results['ask'].window_seen)
    tray_hides_window = [bool]($results['tray'].alive_after_close -and $results['tray'].window_hidden_after_close)
    quit_exits = [bool](-not $results['quit'].alive_after_close)
}
$out = [ordered]@{ passed = (@($checks.Values | Where-Object { -not $_ }).Count -eq 0); checks = $checks; modes = $results }
$out | ConvertTo-Json -Depth 6 | Set-Content -Path $outJson -Encoding UTF8
Write-Output ("close-test passed={0}" -f $out.passed)
$checks.GetEnumerator() | ForEach-Object { Write-Output ("  {0,-20} {1}" -f $_.Key, $_.Value) }
if (-not $out.passed) { exit 1 } else { exit 0 }
