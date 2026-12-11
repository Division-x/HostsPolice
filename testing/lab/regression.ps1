# hostspd per-build regression run: LAB-004. See testing/lab/README.md.
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File regression.ps1 `
#     -Source <git URL, repo path or bundle> -Commit <40-hex sha> -WorkDir <new dir> [-Python <python.exe>]
#
# Builds hostspd-service (lab-sink) from one commit and runs that commit's SVC-01 procedure
# (experiments/SVC-01/procedure/run.ps1, unchanged): the service installed with ADR-0016's identity,
# the FX-11 protocol against the LAB-003 ground truth, FX-06-style isolation, Dnscache restart,
# crash recovery and SCM stop, then the restore check. verdict.py scores the result against OD-08
# with FX-11's budget.py. Exits 0 only on PASS. Needs an elevated admin, an interactive owner
# logon (the isolation tasks) and AC power. ASCII only (PowerShell 5.1).
param(
    [Parameter(Mandatory)][string]$Source,
    [Parameter(Mandatory)][ValidatePattern('^[0-9a-f]{40}$')][string]$Commit,
    [Parameter(Mandatory)][string]$WorkDir,
    [string]$Python = 'C:\AgentLab\Tools\python\cpython-3.14.10-windows-x86_64-none\python.exe',
    [int]$IdleSec = 600,
    [switch]$Quick   # short FX-11, to try the procedure; verdict.py fails it on the trial counts
)
$ErrorActionPreference = 'Continue'
$Src = Join-Path $WorkDir 'src'; $Bin = Join-Path $WorkDir 'bin'; $Out = Join-Path $WorkDir 'run'
$Logs = Join-Path $WorkDir 'logs'
function Fail([string]$why) { $l = "precondition failed: $why"; $l | Set-Content -Encoding ASCII (Join-Path $WorkDir 'summary.txt'); $l; exit 1 }

$os = Get-CimInstance Win32_OperatingSystem
$cv = Get-ItemProperty 'HKLM:\SOFTWARE\Microsoft\Windows NT\CurrentVersion'
$isAdmin = ([Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()).IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)
if ((Test-Path $WorkDir) -and @(Get-ChildItem -Force $WorkDir).Count -gt 0) { Write-Output 'WorkDir is not empty'; exit 1 }
New-Item -ItemType Directory -Force $Src, $Bin, $Logs | Out-Null
if ($os.ProductType -ne 1) { Fail 'not a Windows desktop' }
if ([int]$os.BuildNumber -ne 26300) { Fail "build $($os.BuildNumber) not supported (ADR-0014)" }
if (-not $isAdmin) { Fail 'needs an elevated admin' }
if (-not (Test-Path $Python)) { Fail 'Python not found' }
if (-not (Get-CimInstance Win32_ComputerSystem).UserName) { Fail 'no interactive logon (the isolation identities need one)' }
# SVC-01's isolation step takes the console user as the owner and launches its iso-std stimulus
# from that user's session with a secret only administrators can read (LAB-012, 2026-12-11: a
# standard console user gave 4/5 identities). Use experiments/LAB-012/procedure/lab004.sh then.
$cu = (Get-CimInstance Win32_ComputerSystem).UserName
# Get-LocalGroupMember throws on an orphaned SID in the group: then nothing is decided here.
$admins = try { @(Get-LocalGroupMember -SID 'S-1-5-32-544' -ErrorAction Stop | ForEach-Object Name) } catch { $null }
if ($cu -and $null -ne $admins -and $admins -notcontains $cu) { Fail 'console user is not an administrator (the isolation identities need one)' }
if ((Get-CimInstance Win32_Battery -ErrorAction SilentlyContinue | Where-Object BatteryStatus -eq 1)) { Fail 'on battery' }

git -C $Src init -q 2>&1 | Out-Null
git -C $Src fetch -q $Source $Commit 2>&1 | Out-Null
if ($LASTEXITCODE -ne 0) { git -C $Src fetch -q $Source '+refs/*:refs/regression-src/*' 2>&1 | Out-Null }
git -C $Src -c advice.detachedHead=false checkout -q --detach $Commit 2>&1 | Out-Null
if ((git -C $Src rev-parse HEAD 2>$null) -ne $Commit) { Fail 'commit not found in the source' }

$env:CARGO_TARGET_DIR = Join-Path $WorkDir 'target'; $env:CARGO_TERM_COLOR = 'never'
# Not -Wait: it also waits for descendants such as MSVC's lingering VCTIP.EXE (LAB-009).
$p = Start-Process cargo -ArgumentList 'build -p hostspd-service --release --locked --features lab-sink' -WorkingDirectory $Src `
    -NoNewWindow -PassThru -RedirectStandardOutput "$Logs\build.log" -RedirectStandardError "$Logs\build.log.err"
$null = $p.Handle; $p.WaitForExit()
if ($p.ExitCode -ne 0) { Fail "build exit $($p.ExitCode), logs\build.log.err" }
Copy-Item "$env:CARGO_TARGET_DIR\release\hostspd-service.exe" $Bin

# run.ps1 expects <Root>\src and <Root>\bin, and restores and checks the state itself.
$extra = if ($Quick) { @{ Quick = $true } } else { @{ IdleSec = $IdleSec } }
& "$Src\experiments\SVC-01\procedure\run.ps1" -Root $WorkDir -Out $Out -Python $Python @extra *>&1 | Set-Content "$Logs\run.log"

$header = @(
    'hostspd per-build regression run (LAB-004)',
    "script    sha256 $((Get-FileHash $PSCommandPath).Hash.ToLower())",
    "commit    $Commit",
    "windows   $($os.Caption) $($cv.DisplayVersion) $($os.BuildNumber).$($cv.UBR) $($os.OSArchitecture)",
    "service   sha256 $((Get-FileHash "$Bin\hostspd-service.exe").Hash.ToLower())",
    "date      $((Get-Date).ToString('yyyy-MM-ddTHH:mm:ssK'))",
    ''
)
$body = & $Python "$PSScriptRoot\verdict.py" $Out "$Src\experiments\FX-11\analysis\budget.py"
$rc = $LASTEXITCODE
($header + $body) | Set-Content -Encoding ASCII (Join-Path $WorkDir 'summary.txt')
$header + $body | Write-Output
# The private folder (raw sink, SIDs) stays on the lab; sources and build tree do not.
Remove-Item -Recurse -Force $Src, $env:CARGO_TARGET_DIR -ErrorAction SilentlyContinue
exit $rc
