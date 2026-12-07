# Runs in the owner's interactive session (a task): starts the stimulus as the temporary user
# through the secondary logon service, so that process lives in this session under another user.
param([string]$Secret)
$u, $pw, $cmd = (Get-Content $Secret) -split '\|', 3; Remove-Item $Secret -Force
$c = New-Object PSCredential $u, (ConvertTo-SecureString $pw -AsPlainText -Force)
Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass $cmd" -Credential $c -WorkingDirectory $env:SystemRoot -WindowStyle Hidden
