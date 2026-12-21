<#
.SYNOPSIS
  Build, install and attach to the Android app for verification.
  See .claude/skills/verify-self-manager/SKILL.md (Android section).

.EXAMPLE
  ./scripts/android.ps1 build                    # emulator (x86_64) debug APK
  ./scripts/android.ps1 build -Target aarch64    # real phone (arm64) debug APK
  ./scripts/android.ps1 build -Version 0.1.1     # same, reporting another app version (update tests)
  ./scripts/android.ps1 install                  # install the last built APK on the one adb device
  ./scripts/android.ps1 attach                   # open the app and attach playwright-cli session "phone"
  ./scripts/android.ps1 detach
#>
param(
  [Parameter(Mandatory, Position = 0)][ValidateSet('build', 'install', 'attach', 'detach')][string]$Action,
  [ValidateSet('x86_64', 'aarch64')][string]$Target = 'x86_64',
  [string]$Session = 'phone',
  [int]$Port = 9223,
  [ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
$adb = Join-Path $sdk 'platform-tools\adb.exe'
$package = 'app.selfmanager.android'
$apkOut = Join-Path $root 'crates\app\gen\android\app\build\outputs\apk\universal\debug\app-universal-debug.apk'
$apkDir = Join-Path $root 'target\android'

function Invoke-Native([scriptblock]$cmd) {
  $prev = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try { & $cmd 2>&1 | ForEach-Object { "$_" } } finally { $ErrorActionPreference = $prev }
}

switch ($Action) {
  'build' {
    # Only for this process: nothing is written to the system environment.
    $env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr'
    $env:ANDROID_HOME = $sdk
    $ndk = Get-ChildItem (Join-Path $sdk 'ndk') -Directory | Sort-Object Name | Select-Object -Last 1
    if (-not $ndk) { throw 'No NDK under the Android SDK. Install "NDK (Side by side)".' }
    $env:NDK_HOME = $ndk.FullName
    # Debug info makes the library ~10x larger; the APK only needs symbols-free code.
    $env:CARGO_PROFILE_DEV_DEBUG = '0'
    $env:CARGO_PROFILE_DEV_STRIP = 'symbols'
    # A library left from the other target would be packed too, and the debug APK is
    # repacked in place, keeping dead space. Start both from nothing.
    $other = if ($Target -eq 'x86_64') { 'arm64-v8a' } else { 'x86_64' }
    $stale = Join-Path $root "crates\app\gen\android\app\src\main\jniLibs\$other\libself_manager_app_lib.so"
    foreach ($f in @($stale, $apkOut)) { if (Test-Path $f) { Remove-Item -Confirm:$false $f } }
    $log = Join-Path $root "target\android-build-$Target.log"
    Push-Location (Join-Path $root 'crates\app')
    try {
      $extra = @()
      if ($Version) {
        $cfg = Join-Path $root 'target\android-version.json'
        [IO.File]::WriteAllText($cfg, "{`"version`": `"$Version`"}")
        $extra = @('--config', $cfg)
      }
      Invoke-Native { npx.cmd --prefix ../../ui tauri android build --debug --apk --target $Target --ci @extra } | Set-Content -Encoding utf8 $log
      if ($LASTEXITCODE -ne 0) { throw "Android build failed; see $log" }
    } finally { Pop-Location }
    New-Item -ItemType Directory -Force $apkDir | Out-Null
    $name = if ($Target -eq 'x86_64') { 'SelfManager-emulator-debug.apk' } else { 'SelfManager-arm64-debug.apk' }
    Copy-Item $apkOut (Join-Path $apkDir $name) -Force
    $mb = [math]::Round((Get-Item $apkOut).Length / 1MB, 1)
    Write-Host "BUILT target=$Target apk=$(Join-Path $apkDir $name) size=${mb}MB"
  }

  'install' {
    if (-not (Test-Path $apkOut)) { throw 'No APK yet. Run: ./scripts/android.ps1 build' }
    $out = Invoke-Native { & $adb install -r $apkOut }
    if ($LASTEXITCODE -ne 0 -or -not ($out -match 'Success')) { throw "install failed: $out" }
    Write-Host "INSTALLED $package"
  }

  'attach' {
    Invoke-Native { & $adb shell monkey -p $package -c android.intent.category.LAUNCHER 1 } | Out-Null
    $socket = $null
    for ($i = 0; $i -lt 30 -and -not $socket; $i++) {
      Start-Sleep -Milliseconds 500
      $socket = (Invoke-Native { & $adb shell cat /proc/net/unix }) |
        Select-String -Pattern 'webview_devtools_remote_\d+' | Select-Object -First 1 |
        ForEach-Object { $_.Matches[0].Value }
    }
    if (-not $socket) { throw 'The app WebView exposes no devtools socket (debug build only).' }
    Invoke-Native { & $adb forward "tcp:$Port" "localabstract:$socket" } | Out-Null
    Invoke-Native { playwright-cli attach "--cdp=http://127.0.0.1:$Port" "--session=$Session" } | Out-Null
    Write-Host "ATTACHED session=$Session socket=$socket port=$Port"
  }

  'detach' {
    Invoke-Native { playwright-cli "-s=$Session" detach } | Out-Null
    Invoke-Native { & $adb forward --remove "tcp:$Port" } | Out-Null
    Write-Host "DETACHED session=$Session"
  }
}
