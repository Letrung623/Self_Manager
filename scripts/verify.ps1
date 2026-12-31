<#
.SYNOPSIS
  Start, check, query and stop throwaway instances of the debug desktop app
  for verification. See .claude/skills/verify-self-manager/SKILL.md.

.EXAMPLE
  ./scripts/verify.ps1 start                    # instance "a", CDP port 9222
  ./scripts/verify.ps1 start -Name b -Port 9333 # second instance, e.g. pairing
  ./scripts/verify.ps1 start -Data <folder> -Hidden  # open earlier data again, as after a Windows restart
  ./scripts/verify.ps1 doctor
  ./scripts/verify.ps1 db "select title, quadrant from task"
  ./scripts/verify.ps1 focus                    # bring this instance's window to the front
  ./scripts/verify.ps1 mcp calls.jsonl          # act as an AI app through the real MCP bridge
  ./scripts/verify.ps1 stop                     # or: stop -Name b, stop -All
#>
param(
  [Parameter(Mandatory, Position = 0)][ValidateSet('start', 'doctor', 'db', 'focus', 'mcp', 'stop')][string]$Action,
  [Parameter(Position = 1)][string]$Sql,
  [string]$Client = 'Claude Desktop',
  [string]$Name = 'a',
  [int]$Port = 9222,
  [switch]$All,
  [string]$Data,
  [switch]$Hidden
)

$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$exe = Join-Path $root 'target\debug\self_manager_app.exe'
$base = Join-Path $env:TEMP 'self-manager-verify'
$viteFile = Join-Path $base 'vite.json'

# Native tools write warnings to stderr. Under 'Stop', PowerShell 5.1 turns
# those into terminating errors when output is redirected, so run them under
# 'Continue' and judge them by exit code only.
function Invoke-Native([scriptblock]$cmd) {
  $prev = $ErrorActionPreference
  $ErrorActionPreference = 'Continue'
  try { & $cmd 2>&1 | ForEach-Object { "$_" } } finally { $ErrorActionPreference = $prev }
}

function Get-InstanceDir([string]$n) { Join-Path $base $n }
function Get-StateFile([string]$n) { Join-Path (Get-InstanceDir $n) 'instance.json' }

function Test-Url([string]$url) {
  try { Invoke-WebRequest -UseBasicParsing -TimeoutSec 1 $url | Out-Null; return $true } catch { return $false }
}

function Wait-Until([scriptblock]$check, [int]$seconds = 30) {
  for ($i = 0; $i -lt $seconds * 2; $i++) {
    if (& $check) { return $true }
    Start-Sleep -Milliseconds 500
  }
  return $false
}

function Get-Proc([int]$id) { Get-CimInstance Win32_Process -Filter "ProcessId=$id" -ErrorAction SilentlyContinue }

function Test-OurApp($state) {
  $p = Get-Proc $state.appPid
  return $p -and $p.ExecutablePath -and ((Resolve-Path $p.ExecutablePath).Path -eq (Resolve-Path $exe).Path)
}

function Test-OurVite([int]$id) {
  $p = Get-Proc $id
  return $p -and $p.Name -eq 'node.exe' -and $p.CommandLine -like '*vite*'
}

function Invoke-Db([string]$dir, [string]$query) {
  $db = (Join-Path $dir 'selfmanager.db') -replace '\\', '/'
  $py = @'
import json, sqlite3, sys
sys.stdout.reconfigure(encoding='utf-8')
con = sqlite3.connect('file:' + sys.argv[1] + '?mode=ro', uri=True)
cur = con.execute(sys.argv[2])
cols = [c[0] for c in cur.description or []]
print(json.dumps([dict(zip(cols, r)) for r in cur.fetchall()], ensure_ascii=False, default=str))
'@
  [Console]::OutputEncoding = [Text.Encoding]::UTF8
  $out = Invoke-Native { python -I -c $py $db $query }
  if ($LASTEXITCODE -ne 0) { throw "database query failed: $out" }
  $out
}

switch ($Action) {
  'start' {
    $dir = Get-InstanceDir $Name
    $stateFile = Get-StateFile $Name
    if (Test-Path $stateFile) {
      $old = Get-Content $stateFile -Raw | ConvertFrom-Json
      if (Test-OurApp $old) { throw "Instance '$Name' is already running (pid $($old.appPid)). Stop it first." }
    }
    if (Test-Url "http://127.0.0.1:$Port/json/version") { throw "Port $Port is already in use by something else." }

    if (-not (Test-Path (Join-Path $root 'ui\node_modules'))) {
      Invoke-Native { npm.cmd --prefix (Join-Path $root 'ui') ci } | Out-Null
      if ($LASTEXITCODE -ne 0) { throw 'npm ci failed' }
    }
    $build = Invoke-Native { cargo build -q -p self_manager_app --manifest-path (Join-Path $root 'Cargo.toml') }
    if ($LASTEXITCODE -ne 0) { throw "cargo build failed:`n$($build -join "`n")" }

    if ($Data) {
      $dataDir = (Resolve-Path $Data).Path
      if (-not $dataDir.StartsWith("$base\", 'OrdinalIgnoreCase')) { throw "-Data takes only a folder that an earlier start made under $base" }
    } else {
      $dataDir = Join-Path $dir ('run-' + (Get-Date -Format 'yyyyMMdd-HHmmss'))
    }
    New-Item -ItemType Directory -Force -Path $dataDir | Out-Null
    if (-not (Test-Url 'http://localhost:1420')) {
      Start-Process -WindowStyle Hidden -FilePath 'npm.cmd' -ArgumentList '--prefix', (Join-Path $root 'ui'), 'run', 'dev' `
        -RedirectStandardOutput (Join-Path $base 'vite.log') -RedirectStandardError (Join-Path $base 'vite.err.log') | Out-Null
      if (-not (Wait-Until { Test-Url 'http://localhost:1420' })) { throw 'Vite dev server did not start' }
      $vitePid = (Get-NetTCPConnection -LocalPort 1420 -State Listen | Select-Object -First 1).OwningProcess
      @{ pid = $vitePid } | ConvertTo-Json | Set-Content -Encoding utf8 $viteFile
    }

    $env:SELF_MANAGER_TEST_DIR = $dataDir
    $env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $dataDir 'webview'
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = "--remote-debugging-port=$Port"
    $appArgs = @{}
    if ($Hidden) { $appArgs.ArgumentList = '--hidden' }
    $app = Start-Process -PassThru -FilePath $exe -WorkingDirectory $root @appArgs `
      -RedirectStandardOutput (Join-Path $dataDir 'app.log') -RedirectStandardError (Join-Path $dataDir 'app.err.log')
    @{ name = $Name; appPid = $app.Id; port = $Port; dataDir = $dataDir } | ConvertTo-Json | Set-Content -Encoding utf8 $stateFile

    $pageReady = {
      try {
        $pages = Invoke-RestMethod -TimeoutSec 1 "http://127.0.0.1:$Port/json/list"
        return [bool]($pages | Where-Object { $_.type -eq 'page' -and $_.title -eq 'Self Manager' })
      } catch { return $false }
    }
    if (-not (Wait-Until $pageReady 60)) { throw "App page did not load on CDP port $Port" }

    # attach leaves a background daemon running; give it log files, not our stdout.
    $attach = Start-Process -PassThru -WindowStyle Hidden -FilePath 'playwright-cli.cmd' `
      -ArgumentList 'attach', "--cdp=http://127.0.0.1:$Port", "--session=$Name" `
      -RedirectStandardOutput (Join-Path $dataDir 'playwright.log') -RedirectStandardError (Join-Path $dataDir 'playwright.err.log')
    $null = $attach.Handle   # keep the handle so ExitCode is readable after exit
    # Wait for attach itself only: Start-Process -Wait would also wait for the daemon.
    if (-not $attach.WaitForExit(60000)) { throw 'playwright-cli attach timed out' }
    if ($attach.ExitCode -ne 0) { throw "playwright-cli attach failed; see $dataDir\playwright.err.log" }
    $tabs = Invoke-Native { playwright-cli "-s=$Name" tab-list } | Out-String
    if ($tabs -match '(?m)^- (\d+):.*\(http://localhost:1420/\)') { Invoke-Native { playwright-cli "-s=$Name" tab-select $Matches[1] } | Out-Null }
    $uiReady = { (Invoke-Native { playwright-cli "-s=$Name" eval "!!document.querySelector('[data-id=thanh-ben],[data-id=thanh-tab]')" } | Out-String) -match 'true' }
    if (-not (Wait-Until $uiReady 30)) { throw 'App UI did not render' }

    Write-Host "READY instance=$Name pid=$($app.Id) port=$Port session=$Name"
    Write-Host "data: $dataDir"
  }

  'doctor' {
    $stateFile = Get-StateFile $Name
    $ok = $true
    function Report([bool]$pass, [string]$what) {
      Write-Host ("{0} {1}" -f ($(if ($pass) { 'ok  ' } else { 'FAIL' })), $what)
      if (-not $pass) { $script:ok = $false }
    }
    if (-not (Test-Path $stateFile)) { Report $false "no instance '$Name' was started by verify.ps1"; exit 1 }
    $s = Get-Content $stateFile -Raw | ConvertFrom-Json

    Report (Test-OurApp $s) "app pid $($s.appPid) is this repo's debug build"

    $newest = Get-ChildItem -Recurse -File (Join-Path $root 'crates') -Include *.rs, *.sql, *.toml |
      Where-Object { $_.Name -ne 'tests.rs' -and $_.FullName -notmatch '\\tests\\' } |
      Sort-Object LastWriteTime -Descending | Select-Object -First 1
    $built = (Get-Item $exe).LastWriteTime
    Report ($built -ge $newest.LastWriteTime) "binary built after newest Rust source ($($newest.Name))"

    $owner = Get-NetTCPConnection -LocalPort $s.port -State Listen -ErrorAction SilentlyContinue | Select-Object -First 1
    $ownerProc = if ($owner) { Get-Proc $owner.OwningProcess }
    Report ([bool]($ownerProc -and $ownerProc.CommandLine -like "*$($s.dataDir)*")) "CDP port $($s.port) belongs to this instance's WebView2"

    try { $pages = Invoke-RestMethod -TimeoutSec 2 "http://127.0.0.1:$($s.port)/json/list" } catch { $pages = @() }
    $page = $pages | Where-Object { $_.type -eq 'page' } | Select-Object -First 1
    Report ([bool]($page -and $page.url -like 'http://localhost:1420/*' -and $page.title -eq 'Self Manager')) "page is Self Manager on the dev server ($($page.url))"

    try {
      $m = Invoke-Db $s.dataDir 'select count(*) as n, sum(success) as ok from _sqlx_migrations' | ConvertFrom-Json
      Report ($m[0].n -gt 0 -and $m[0].n -eq $m[0].ok) "database migrated ($($m[0].n) migrations)"
    } catch { Report $false 'database readable' }

    if (-not $ok) { exit 1 }
  }

  'db' {
    if (-not $Sql) { throw 'Give a SELECT query.' }
    if ($Sql -notmatch '^\s*(select|with|pragma)\b') { throw 'Read-only: only SELECT, WITH or PRAGMA.' }
    $s = Get-Content (Get-StateFile $Name) -Raw | ConvertFrom-Json
    Invoke-Db $s.dataDir $Sql
  }

  'mcp' {
    # A file, because PowerShell 5.1 mangles quotes in arguments to native programs.
    if (-not $Sql -or -not (Test-Path $Sql)) { throw 'Give a file of calls, one JSON object per line.' }
    $s = Get-Content (Get-StateFile $Name) -Raw | ConvertFrom-Json
    if (-not (Test-OurApp $s)) { throw "instance '$Name' is not running this repo's debug app" }
    $out = Invoke-Native { cargo build -q -p self_manager_mcp }
    if ($LASTEXITCODE -ne 0) { throw "cargo build -p self_manager_mcp failed: $out" }
    $bridge = Join-Path $root 'target\debug\self-manager-mcp.exe'
    $py = @'
import json, subprocess, sys
sys.stdout.reconfigure(encoding='utf-8')
bridge, data_dir, calls, client = sys.argv[1:5]
p = subprocess.Popen([bridge, '--data-dir', data_dir], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True, encoding='utf-8')
n = 0
def req(method, params):
    global n
    n += 1
    p.stdin.write(json.dumps({'jsonrpc': '2.0', 'id': n, 'method': method, 'params': params}, ensure_ascii=False) + '\n')
    p.stdin.flush()
    while True:
        line = p.stdout.readline()
        if not line:
            sys.exit('bridge closed')
        msg = json.loads(line)
        if msg.get('id') == n:
            return msg
init = req('initialize', {'protocolVersion': '2025-06-18', 'capabilities': {}, 'clientInfo': {'name': client, 'version': '1'}})
print(json.dumps({'app': init['result']['serverInfo'].get('version'), 'instructions': init['result'].get('instructions', '')[:60]}, ensure_ascii=False))
tools = req('tools/list', {})['result']['tools']
print(json.dumps({'tools': len(tools)}))
for raw in open(calls, encoding='utf-8-sig'):
    if not raw.strip():
        continue
    c = json.loads(raw)
    r = req('tools/call', {'name': c['tool'], 'arguments': c.get('arguments', {})})
    if 'error' in r:
        out = {'tool': c['tool'], 'ok': False, 'error': r['error']['message']}
    elif r['result']['isError']:
        out = {'tool': c['tool'], 'ok': False, 'error': r['result']['content'][0]['text']}
    else:
        out = {'tool': c['tool'], 'ok': True, 'result': r['result']['structuredContent']}
    print(json.dumps(out, ensure_ascii=False))
p.stdin.close()
p.wait()
'@
    [Console]::OutputEncoding = [Text.Encoding]::UTF8
    Invoke-Native { python -I -c $py $bridge $s.dataDir (Resolve-Path $Sql).Path $Client }
    if ($LASTEXITCODE -ne 0) { exit 1 }
  }

  'focus' {
    $s = Get-Content (Get-StateFile $Name) -Raw | ConvertFrom-Json
    if (-not (Test-OurApp $s)) { throw "instance '$Name' is not running this repo's debug app" }
    Add-Type -Namespace Verify -Name Win -MemberDefinition @'
[DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
[DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr h, int cmd);
[DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
[DllImport("user32.dll")] public static extern void keybd_event(byte vk, byte scan, uint flags, UIntPtr extra);
[DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string cls, string title);
[DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
[DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
'@
    # By title, not Process.MainWindowHandle: that can be a floating note.
    $hwnd = [IntPtr]::Zero
    do {
      $owner = 0
      $hwnd = [Verify.Win]::FindWindowEx([IntPtr]::Zero, $hwnd, [NullString]::Value, 'Self Manager')
      [Verify.Win]::GetWindowThreadProcessId($hwnd, [ref]$owner) | Out-Null
    } until ($hwnd -eq [IntPtr]::Zero -or ($owner -eq $s.appPid -and [Verify.Win]::IsWindowVisible($hwnd)))
    if ($hwnd -eq [IntPtr]::Zero) { throw "instance '$Name' has no main window on screen" }
    $SW_RESTORE = 9
    [Verify.Win]::ShowWindow($hwnd, $SW_RESTORE) | Out-Null
    # Windows only lets the process that last had input change the foreground;
    # a synthetic key tap counts as input. Shift, not Alt: an Alt tap on a window
    # that is already in front puts it in menu mode, and CDP input then hangs.
    [Verify.Win]::keybd_event(0x10, 0, 0, [UIntPtr]::Zero)
    [Verify.Win]::keybd_event(0x10, 0, 2, [UIntPtr]::Zero)
    [Verify.Win]::SetForegroundWindow($hwnd) | Out-Null
    if ([Verify.Win]::GetForegroundWindow() -ne $hwnd) { throw "could not bring instance '$Name' to the front" }
    Write-Host "focused instance '$Name' (pid $($s.appPid))"
  }

  'stop' {
    $names = if ($All) { Get-ChildItem -Directory $base -ErrorAction SilentlyContinue | ForEach-Object Name } else { @($Name) }
    foreach ($n in $names) {
      $stateFile = Get-StateFile $n
      if (-not (Test-Path $stateFile)) { continue }
      $s = Get-Content $stateFile -Raw | ConvertFrom-Json
      Invoke-Native { playwright-cli "-s=$n" detach } | Out-Null
      if (Test-OurApp $s) { Stop-Process -Id $s.appPid -Confirm:$false; Write-Host "stopped app '$n' (pid $($s.appPid))" }
      Remove-Item -Confirm:$false $stateFile
    }
    $stillRunning = Get-ChildItem -Directory $base -ErrorAction SilentlyContinue |
      Where-Object { Test-Path (Join-Path $_.FullName 'instance.json') }
    if (-not $stillRunning -and (Test-Path $viteFile)) {
      $v = Get-Content $viteFile -Raw | ConvertFrom-Json
      if (Test-OurVite $v.pid) { Stop-Process -Id $v.pid -Confirm:$false; Write-Host "stopped Vite (pid $($v.pid))" }
      Remove-Item -Confirm:$false $viteFile
    }
  }
}
