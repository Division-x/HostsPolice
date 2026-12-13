# Dumps every table of an MSI as sorted text, through Windows Installer's own API (the decompiler
# drops MsiLockPermissionsEx rows, WIX1059). Stream columns are written as "<stream>".
# Usage: dump-tables.ps1 <msi> <out.txt>
param([Parameter(Mandatory)][string]$Msi, [Parameter(Mandatory)][string]$Out)
$ErrorActionPreference = 'Stop'
$Out = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Out)
function Call($o, $m, $a) { $o.GetType().InvokeMember($m, 'InvokeMethod', $null, $o, $a) }
function Get($o, $p, $a) { $o.GetType().InvokeMember($p, 'GetProperty', $null, $o, $a) }
$inst = New-Object -ComObject WindowsInstaller.Installer
$db = Call $inst 'OpenDatabase' @((Resolve-Path $Msi).Path, 0)
function Rows($sql) {
  $v = Call $db 'OpenView' @($sql); Call $v 'Execute' $null | Out-Null
  $names = Get $v 'ColumnInfo' @(0); $types = Get $v 'ColumnInfo' @(1)
  $n = Get $names 'FieldCount' $null
  $cols = 1..$n | ForEach-Object { [pscustomobject]@{ Name = (Get $names 'StringData' @([int]$_)); Stream = ((Get $types 'StringData' @([int]$_)) -match '^[vV]') } }
  $out = @()
  while ($r = Call $v 'Fetch' $null) {
    $out += ((1..$n | ForEach-Object { if ($cols[$_ - 1].Stream) { '<stream>' } else { Get $r 'StringData' @([int]$_) } }) -join "`t")
  }
  Call $v 'Close' $null | Out-Null
  , @($cols.Name -join "`t") + ($out | Sort-Object)
}
$tables = (Rows 'SELECT `Name` FROM `_Tables`') | Select-Object -Skip 1 | Sort-Object
$text = foreach ($t in $tables) { "## $t"; Rows "SELECT * FROM ``$t``" }
[IO.File]::WriteAllLines($Out, [string[]]$text, [Text.UTF8Encoding]::new($false))
