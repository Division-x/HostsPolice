# SVC-02 client identity: connects to the service pipe with the lab client, then resolves its own
# hosts fixture name 20 times while connected. Runs as a test identity in a chosen session.
# `<Label>.who` holds the SID: run.ps1 moves it to the private folder and keeps a labelled copy.
param([string]$Label, [string]$Name, [string]$W)
$out = "$W\out"
$p = Start-Process -FilePath "$W\bin\pipe_client.exe" -ArgumentList 45 -NoNewWindow -PassThru -RedirectStandardOutput "$out\$Label.txt"
Start-Sleep 5
1..20 | ForEach-Object { try { [Net.Dns]::GetHostAddresses($Name) | Out-Null } catch {}; Start-Sleep -Milliseconds 500 }
$id = [Security.Principal.WindowsIdentity]::GetCurrent()
"$Label|$($id.User.Value)|$((Get-Process -Id $PID).SessionId)" | Set-Content "$out\$Label.who"
$p.WaitForExit()
'done' | Set-Content "$out\$Label.done"
