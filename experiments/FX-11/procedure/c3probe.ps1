# FX-11 follow-up: why some AF_UNSPEC hosts answers for c3 (hosts == DNS, A only) lack the S1
# companion. 100 x GetHostAddresses with a full DNS-Client capture. Lab lock required.
param([Parameter(Mandatory)][string]$Out, [int]$N = 100)
$hosts = 'C:\Windows\System32\drivers\etc\hosts'
$backup = 'C:\AgentLab\Backups\hostspd\FX-02-baseline.hosts'
New-Item -ItemType Directory -Force $Out | Out-Null
try {
  [IO.File]::WriteAllText($hosts, [IO.File]::ReadAllText($backup) + "`r`n192.0.2.50 c3.hostspd.test`r`n192.0.2.10 h4.hostspd.test`r`n", [Text.Encoding]::ASCII)
  Start-Sleep 2; ipconfig /flushdns | Out-Null
  logman start hostspd-fx11c -p '{1c95126e-7eea-49a9-a3fe-a378b03ddb4d}' 0xffffffffffffffff 0xff -o "$Out\c3.etl" -ets | Out-Null
  for ($i = 0; $i -lt $N; $i++) { foreach ($nm in 'h4.hostspd.test', 'c3.hostspd.test') { [Net.Dns]::GetHostAddresses($nm) | Out-Null; Start-Sleep -Milliseconds 120 } }
} finally {
  logman stop hostspd-fx11c -ets | Out-Null
  Copy-Item $backup $hosts -Force; ipconfig /flushdns | Out-Null
}
Get-WinEvent -Path "$Out\c3.etl" -Oldest | ? { $_.Id -in 3016, 3018, 3019, 3020 -and $_.Version -ge 2 } | % {
  $x = [xml]$_.ToXml(); $d = [ordered]@{}; foreach ($e in $x.Event.EventData.Data) { $d[$e.Name] = $e.'#text' }
  if ("$($d['QueryName'])" -notlike '*.hostspd.test') { return }
  [ordered]@{ ms = ([DateTimeOffset]$_.TimeCreated).ToUnixTimeMilliseconds(); id = $_.Id; data = $d } | ConvertTo-Json -Compress -Depth 4
} | Set-Content "$Out\events.jsonl" -Encoding utf8
