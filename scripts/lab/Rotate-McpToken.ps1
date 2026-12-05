# Rotates the lab MCP bearer token with automatic rollback. Runs ON the lab, as admin, over SSH
# (`scripts/lab/winlab.sh rotate`). Never prints a token. SSH is never touched, so access survives
# any failure here. Exit: 0 rotated, 3 rolled back (old token still valid), 4 MCP down (see logs).
$ErrorActionPreference = 'Stop'
$cfg = 'C:\AgentLab\Config\windows-mcp.toml'
$bak = "$cfg.prev"
$log = 'C:\AgentLab\Logs\lifecycle.log'
$keyRx = [regex]'(?m)^auth_key\s*=\s*"([^"]*)"'
function NewKey {
  $b = New-Object byte[] 36
  [Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($b)
  [Convert]::ToBase64String($b).Replace('+', '-').Replace('/', '_')   # 48 chars, like the original
}
function RestartMcp {   # the AgentLab-Windows-MCP launcher loop restarts the server ~10 s later
  Get-CimInstance Win32_Process -Filter "Name='python.exe'" | Where-Object CommandLine -match 'windows_mcp\s+serve' |
    ForEach-Object { Stop-Process -Id $_.ProcessId -Force -ErrorAction SilentlyContinue }
}
function Probe($key) {  # HTTP status of an MCP initialize on the lab's loopback
  $body = '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"rotate-check","version":"0"}}}'
  $h = @{ Accept = 'application/json, text/event-stream' }
  if ($key) { $h.Authorization = "Bearer $key" }
  try { (Invoke-WebRequest 'http://127.0.0.1:8000/mcp' -Method Post -Body $body -ContentType 'application/json' -Headers $h -UseBasicParsing -TimeoutSec 10).StatusCode }
  catch { if ($_.Exception.Response) { [int]$_.Exception.Response.StatusCode } else { 0 } }
}
function WaitUp($key) { for ($i = 0; $i -lt 30; $i++) { Start-Sleep 2; if ((Probe $key) -eq 200) { return $true } }; $false }
function WriteCfg($text) {  # in place: keeps the file's ACL; UTF-8 without BOM like the original
  [IO.File]::WriteAllText($cfg, $text, (New-Object Text.UTF8Encoding $false))
}

$old = [IO.File]::ReadAllText($cfg)
$oldKey = $keyRx.Match($old).Groups[1].Value
if (-not $oldKey) { 'auth_key not found; nothing changed'; exit 4 }
if ((Probe $oldKey) -ne 200) { 'MCP not healthy before rotation; nothing changed'; exit 3 }
$newKey = NewKey
Copy-Item $cfg $bak -Force
WriteCfg ($keyRx.Replace($old, "auth_key = `"$newKey`"", 1))
RestartMcp
if ((WaitUp $newKey) -and (Probe $null) -eq 401 -and (Probe $oldKey) -eq 401) {
  Remove-Item $bak -Force
  Add-Content $log "$(Get-Date -Format o) MCP token rotated by $env:USERNAME (winlab.sh rotate)"
  'ROTATED'; exit 0
}
WriteCfg $old
Remove-Item $bak -Force
RestartMcp
if (WaitUp $oldKey) {
  Add-Content $log "$(Get-Date -Format o) MCP token rotation failed verification; rolled back"
  'ROLLED_BACK'; exit 3
}
Add-Content $log "$(Get-Date -Format o) MCP token rotation: rollback written but MCP not answering"
'MCP_DOWN'; exit 4
