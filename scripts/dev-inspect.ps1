<#
.SYNOPSIS
  Start the debug desktop app with its WebView2 page open to inspection tools.

.DESCRIPTION
  Starts the Vite dev server (if it is not already up), then the debug build of
  the app with a Chrome DevTools Protocol (CDP) port. The app uses a throwaway
  data folder and its own keyring entries, so real data is never touched.

  Then read the screen as an accessibility tree, which costs far fewer tokens
  than a screenshot:
    playwright-cli attach --cdp=http://127.0.0.1:9222 --session=sm
    playwright-cli -s=sm snapshot

  Debug builds only: release builds ignore SELF_MANAGER_TEST_DIR.

.EXAMPLE
  ./scripts/dev-inspect.ps1
  ./scripts/dev-inspect.ps1 -Port 9333 -DataDir "$env:TEMP\sm-b"   # a second instance, e.g. for pairing tests
#>
param(
  [int]$Port = 9222,
  [string]$DataDir = (Join-Path $env:TEMP 'self-manager-inspect')
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\debug\self_manager_app.exe'

if (-not (Test-Path $exe)) {
  Write-Host 'Building the debug app (first run only)...'
  & cargo build -p self_manager_app --manifest-path (Join-Path $root 'Cargo.toml')
  if ($LASTEXITCODE -ne 0) { throw 'cargo build failed' }
}

function Test-Url([string]$url) {
  try { Invoke-WebRequest -UseBasicParsing -TimeoutSec 1 $url | Out-Null; return $true } catch { return $false }
}

function Wait-Url([string]$url) {
  for ($i = 0; $i -lt 60; $i++) {
    if (Test-Url $url) { return $true }
    Start-Sleep -Milliseconds 500
  }
  return $false
}

if (-not (Test-Url 'http://localhost:1420')) {
  Write-Host 'Starting the Vite dev server on port 1420...'
  Start-Process -WindowStyle Hidden -FilePath 'npm.cmd' -ArgumentList '--prefix', (Join-Path $root 'ui'), 'run', 'dev'
  if (-not (Wait-Url 'http://localhost:1420')) { throw 'Vite dev server did not start' }
}

New-Item -ItemType Directory -Force -Path $DataDir | Out-Null
$env:SELF_MANAGER_TEST_DIR = $DataDir
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $DataDir 'webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"

$app = Start-Process -PassThru -FilePath $exe -WorkingDirectory $root
if (-not (Wait-Url "http://127.0.0.1:$Port/json/version")) { throw "CDP port $Port did not open" }

Write-Host "App running (pid $($app.Id)), data in $DataDir"
Write-Host "Attach:   playwright-cli attach --cdp=http://127.0.0.1:$Port --session=sm"
Write-Host "Read UI:  playwright-cli -s=sm snapshot"
Write-Host "Stop:     Stop-Process -Id $($app.Id)"
