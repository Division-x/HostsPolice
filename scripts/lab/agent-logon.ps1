# Start the hostspd agent at logon on a lab machine, until the installer does it (Phase 4,
# AGT-01). Run it as the user whose logon should start the agent, without elevation:
#
#   powershell -NoProfile -ExecutionPolicy Bypass -File agent-logon.ps1 -Register <path to hostspd-agent.exe> [-AgentArgs '--lang es']
#   powershell -NoProfile -ExecutionPolicy Bypass -File agent-logon.ps1 -Remove
#   powershell -NoProfile -ExecutionPolicy Bypass -File agent-logon.ps1          # shows the state
#
# It writes one value, HKCU\Software\Microsoft\Windows\CurrentVersion\Run\hostspd-agent, and
# nothing else. The agent keeps one instance per session, so a second start is harmless.
param([string]$Register, [string]$AgentArgs = '', [switch]$Remove)
$ErrorActionPreference = 'Stop'
$key = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$value = 'hostspd-agent'
if ($Register -and $Remove) { throw 'use -Register or -Remove, not both' }
if ($Register) {
    $exe = (Resolve-Path -LiteralPath $Register).Path
    if ((Split-Path -Leaf $exe) -ne 'hostspd-agent.exe') { throw "not hostspd-agent.exe: $exe" }
    New-ItemProperty -Path $key -Name $value -Value ("`"$exe`" $AgentArgs").Trim() -PropertyType String -Force | Out-Null
} elseif ($Remove) {
    Remove-ItemProperty -Path $key -Name $value -ErrorAction SilentlyContinue
}
$now = (Get-ItemProperty -Path $key -Name $value -ErrorAction SilentlyContinue).$value
if ($now) { "registered: $now" } else { 'not registered' }
