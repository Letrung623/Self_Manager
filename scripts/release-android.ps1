<#
.SYNOPSIS
  Build a signed release APK for real phones and the android-latest.json the app checks.
  Run it yourself: it asks for the keystore password, which never leaves this process.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\scripts\release-android.ps1 -Version 0.2.0

  -SkipBuild reuses the APK from the last build (no password asked) and only checks, copies
  and writes the manifest.

  Then on GitHub: Releases > Draft a new release > tag v0.2.0, attach both files printed at the
  end, publish it and keep "Set as the latest release" ticked. Phones with self-update on pick
  it up within a day, on Wi-Fi.
#>
param(
  [Parameter(Mandatory)][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
  [string]$Keystore = 'D:\Self_Manager\Keys\selfmanager-release.jks',
  [string]$Alias = 'selfmanager',
  [switch]$SkipBuild
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$sdk = Join-Path $env:LOCALAPPDATA 'Android\Sdk'
$repo = 'Letrung623/Self_Manager'
$apkOut = Join-Path $root 'crates\app\gen\android\app\build\outputs\apk\universal\release\app-universal-release.apk'
$outDir = Join-Path $root "target\release-android\$Version"

if (-not (Test-Path $Keystore)) { throw "Keystore not found: $Keystore" }

# The app compares versions, so the number in tauri.conf.json is the release number. Commit it.
$conf = Join-Path $root 'crates\app\tauri.conf.json'
$text = [IO.File]::ReadAllText($conf)
$text = [regex]::Replace($text, '"version":\s*"[^"]*"', "`"version`": `"$Version`"", 1)
[IO.File]::WriteAllText($conf, $text, (New-Object Text.UTF8Encoding $false))

# The build and apksigner both need Android Studio's Java.
$env:JAVA_HOME = 'C:\Program Files\Android\Android Studio\jbr'
$env:ANDROID_HOME = $sdk

if ($SkipBuild) {
  if (-not (Test-Path $apkOut)) { throw "No APK from an earlier build: $apkOut" }
} else {
$secure = Read-Host -AsSecureString "Keystore password for $Keystore"
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
try {
  # Only for this process and the build it starts; nothing is saved.
  $env:SM_KEYSTORE = $Keystore
  $env:SM_KEY_ALIAS = $Alias
  $env:SM_KEYSTORE_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
  $ndk = Get-ChildItem (Join-Path $sdk 'ndk') -Directory | Sort-Object Name | Select-Object -Last 1
  if (-not $ndk) { throw 'No NDK under the Android SDK.' }
  $env:NDK_HOME = $ndk.FullName
  foreach ($abi in 'x86_64', 'arm64-v8a') {
    $so = Join-Path $root "crates\app\gen\android\app\src\main\jniLibs\$abi\libself_manager_app_lib.so"
    if (Test-Path $so) { Remove-Item -Confirm:$false $so }
  }
  if (Test-Path $apkOut) { Remove-Item -Confirm:$false $apkOut }

  Push-Location (Join-Path $root 'crates\app')
  try {
    & npx.cmd --prefix ../../ui tauri android build --apk --target aarch64 --ci
    if ($LASTEXITCODE -ne 0) { throw 'Android release build failed' }
  } finally { Pop-Location }
} finally {
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
  Remove-Item Env:SM_KEYSTORE_PASSWORD, Env:SM_KEYSTORE, Env:SM_KEY_ALIAS -ErrorAction SilentlyContinue
}
}

# Refuse to publish an APK that is not signed with the release key.
$apksigner = Get-ChildItem (Join-Path $sdk 'build-tools') -Directory | Sort-Object Name | Select-Object -Last 1 |
  ForEach-Object { Join-Path $_.FullName 'apksigner.bat' }
# cmd merges apksigner's stderr warnings; in PowerShell 5.1 they would stop the script.
$certs = cmd /c "`"$apksigner`" verify --print-certs `"$apkOut`" 2>&1" | Out-String
if ($LASTEXITCODE -ne 0) { throw "APK signature check failed:`n$certs" }
if ($certs -match 'Android Debug') { throw 'The APK is signed with the debug key, not the release key.' }

New-Item -ItemType Directory -Force $outDir | Out-Null
$apkName = "SelfManager-$Version.apk"
$apk = Join-Path $outDir $apkName
Copy-Item $apkOut $apk -Force
$sha = (Get-FileHash -Algorithm SHA256 $apk).Hash.ToLowerInvariant()
$manifest = [ordered]@{
  version = $Version
  apk_url = "https://github.com/$repo/releases/download/v$Version/$apkName"
  sha256  = $sha
} | ConvertTo-Json
$json = Join-Path $outDir 'android-latest.json'
[IO.File]::WriteAllText($json, $manifest, (New-Object Text.UTF8Encoding $false))

$mb = [math]::Round((Get-Item $apk).Length / 1MB, 1)
Write-Host ''
Write-Host "RELEASE v$Version ready (${mb}MB, signed with the release key)"
Write-Host "  $apk"
Write-Host "  $json"
Write-Host "Create GitHub release tag v$Version, attach both files, publish as latest."
Write-Host "Commit crates/app/tauri.conf.json (version $Version)."
