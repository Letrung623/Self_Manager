<#
.SYNOPSIS
  Build the Windows installer, sign it for self-update and write the windows-latest.json the app checks.
  Run it yourself: it asks for the update key's password, which never leaves this process.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\scripts\release-windows.ps1 -NewKey
  Once only: makes the update key pair. Back the key up; without it installed apps get no more updates.

.EXAMPLE
  powershell -ExecutionPolicy Bypass -File .\scripts\release-windows.ps1 -Version 0.4.2
  Then attach both files printed at the end to the GitHub release v0.4.2.
#>
param(
  [Parameter(Mandatory, ParameterSetName = 'Build')][ValidatePattern('^\d+\.\d+\.\d+$')][string]$Version,
  [Parameter(Mandatory, ParameterSetName = 'Key')][switch]$NewKey,
  [string]$Key = 'D:\Self_Manager\Keys\selfmanager-update.key'
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$repo = 'Letrung623/Self_Manager'
$conf = Join-Path $root 'crates\app\tauri.conf.json'
$tauri = Join-Path $root 'ui\node_modules\.bin\tauri.cmd'
if (-not (Test-Path $tauri)) { throw 'Run "npm --prefix ui ci" first.' }

function Set-Conf([string]$Pattern, [string]$Value) {
  $text = [IO.File]::ReadAllText($conf)
  if ($text -notmatch $Pattern) { throw "tauri.conf.json has no $Pattern" }
  $text = ([regex]$Pattern).Replace($text, $Value, 1)
  [IO.File]::WriteAllText($conf, $text, (New-Object Text.UTF8Encoding $false))
}

if ($NewKey) {
  if (Test-Path $Key) { throw "There is a key already: $Key. A new one would cut off every installed app." }
  & $tauri signer generate -w $Key
  if ($LASTEXITCODE -ne 0 -or -not (Test-Path "$Key.pub")) { throw 'No key was made.' }
  $public = [IO.File]::ReadAllText("$Key.pub").Trim()
  Set-Conf '"pubkey":\s*"[^"]*"' "`"pubkey`": `"$public`""
  Write-Host "Key ready: $Key (back it up). Commit crates/app/tauri.conf.json."
  return
}

if (-not (Test-Path $Key)) { throw "Update key not found: $Key" }
$public = [IO.File]::ReadAllText("$Key.pub").Trim()
if (-not [IO.File]::ReadAllText($conf).Contains($public)) { throw 'The public key in tauri.conf.json is not the one of this key.' }
Set-Conf '"version":\s*"[^"]*"' "`"version`": `"$Version`""

$secure = Read-Host -AsSecureString "Password for $Key"
$bstr = [Runtime.InteropServices.Marshal]::SecureStringToBSTR($secure)
try {
  $env:TAURI_SIGNING_PRIVATE_KEY = [IO.File]::ReadAllText($Key).Trim()
  $env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [Runtime.InteropServices.Marshal]::PtrToStringBSTR($bstr)
  Push-Location (Join-Path $root 'crates\app')
  try {
    # Only release builds sign, so other builds need no key.
    & $tauri build --config windows/release.conf.json
    if ($LASTEXITCODE -ne 0) { throw 'Windows release build failed' }
  } finally { Pop-Location }
} finally {
  [Runtime.InteropServices.Marshal]::ZeroFreeBSTR($bstr)
  Remove-Item Env:TAURI_SIGNING_PRIVATE_KEY, Env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD -ErrorAction SilentlyContinue
}

$built = Join-Path $root "target\release\bundle\nsis\Self Manager_${Version}_x64-setup.exe"
$outDir = Join-Path $root "target\release-windows\$Version"
New-Item -ItemType Directory -Force $outDir | Out-Null
# GitHub turns spaces into dots; name the file that way already so the address is certain.
$name = "Self.Manager_${Version}_x64-setup.exe"
Copy-Item $built (Join-Path $outDir $name) -Force
$manifest = [ordered]@{
  version   = $Version
  platforms = @{ 'windows-x86_64' = [ordered]@{
    url       = "https://github.com/$repo/releases/download/v$Version/$name"
    signature = [IO.File]::ReadAllText("$built.sig").Trim()
  } }
} | ConvertTo-Json -Depth 4
[IO.File]::WriteAllText((Join-Path $outDir 'windows-latest.json'), $manifest, (New-Object Text.UTF8Encoding $false))

Write-Host "RELEASE v$Version ready:"
Write-Host "  $outDir\$name"
Write-Host "  $outDir\windows-latest.json"
