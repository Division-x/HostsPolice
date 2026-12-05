# Runs in session 1 (interactive user's task): start a command as another local user via the
# secondary logon service, so that process lives in session 1 under a different user.
param([string]$Secret)
$s = Get-Content $Secret; Remove-Item $Secret -Force
foreach ($line in $s) {
  $u, $pw, $cmd = $line -split '\|', 3
  $c = New-Object PSCredential $u, (ConvertTo-SecureString $pw -AsPlainText -Force)
  Start-Process powershell.exe -ArgumentList "-NoProfile -ExecutionPolicy Bypass $cmd" -Credential $c -WorkingDirectory 'C:\ProgramData\hostspd-poc' -WindowStyle Hidden
}
