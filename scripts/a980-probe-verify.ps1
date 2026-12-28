# a980-probe-verify.ps1 — run the real-device write-path self-check and write out/probe-verify.json
# Usage: pwsh -File scripts\a980-probe-verify.ps1
param(
    [string]$Root = (Split-Path -Parent $PSScriptRoot)
)
$ErrorActionPreference = 'Stop'
$probe = Join-Path $Root 'target\release\a980-probe.exe'
$outDir = Join-Path $Root 'out'
$outJson = Join-Path $outDir 'probe-verify.json'
New-Item -ItemType Directory -Force -Path $outDir | Out-Null

if (-not (Test-Path $probe)) { throw "probe not built: $probe" }

$logFile = Join-Path $outDir 'probe-verify.log'
$errFile = Join-Path $outDir 'probe-verify.err.log'
$stdout = & $probe --verify --verify-json $outJson 2> $errFile
$code = $LASTEXITCODE
$stdout | Set-Content -Path $logFile -Encoding UTF8

$result = $null
if (Test-Path $outJson) {
    try { $result = Get-Content $outJson -Raw -Encoding UTF8 | ConvertFrom-Json } catch { }
}
if ($null -eq $result) {
    $result = [pscustomobject]@{ passed = $false; reason = 'no-result-file'; failed = -1; skipped = -1; total = 0; items = @() }
}

Write-Output ("probe --verify exit={0} passed={1} failed={2} skipped={3} total={4}" -f $code, $result.passed, $result.failed, $result.skipped, $result.total)
if ($result.PSObject.Properties.Name -contains 'reason' -and $result.reason) {
    Write-Output ("reason: " + $result.reason)
}
if ($code -ne 0 -or -not $result.passed) {
    Write-Output "---- tail of log ----"
    if (Test-Path $logFile) { Get-Content $logFile -Tail 30 }
    exit 1
}
exit 0
