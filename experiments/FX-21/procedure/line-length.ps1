# FX-21 follow-up: longest hosts line the resolver still reads. Elevated, lab lock held.
# Each case appends one line (one address, $Count names of equal length) by an in-place write,
# which keeps the security descriptor (run.ps1), and restores the baseline bytes after it.
param([Parameter(Mandatory)][string]$Out, [int[]]$Lengths = @(480, 520, 600, 760, 1000), [int]$Count = 4)
$ErrorActionPreference = 'Stop'
$Hosts = "$env:SystemRoot\System32\drivers\etc\hosts"
$Baseline = '2D6BDFB341BE3A6234B24742377F93AA7C7CFB0D9FD64EFA9282C87852E57085'
if ((Get-FileHash $Hosts).Hash -ne $Baseline) { throw 'hosts not at baseline' }
$base = [IO.File]::ReadAllBytes($Hosts); $sddl = (Get-Acl $Hosts).Sddl
function Resolves([string]$n) { try { @([Net.Dns]::GetHostAddresses($n) | ForEach-Object { $_.IPAddressToString }) -join ',' } catch { '' } }
# A name of exactly $len characters: 63-character labels, then the suffix.
function Name([int]$i, [int]$j, [int]$len) {
    $suffix = ".l$i-$j.hostspd.test"; $body = $len - $suffix.Length; $labels = @()
    while ($body -gt 0) { $n = [Math]::Min(63, $body); if ($body - $n -eq 1) { $n-- }; $labels += ('x' * $n); $body -= $n + 1 }
    ($labels -join '.') + $suffix
}
"case`tresult" | Set-Content "$Out\line-length.tsv"
$i = 100
try {
    foreach ($L in $Lengths) {
        $i++; $ip = "192.0.2.$i"; $nl = [int](($L - $ip.Length - $Count) / $Count)
        $names = 1..$Count | ForEach-Object { Name $i $_ $nl }
        $line = "$ip $($names -join ' ')"
        [IO.File]::WriteAllBytes($Hosts, $base + [Text.Encoding]::ASCII.GetBytes("$line`r`n"))
        Start-Sleep -Milliseconds 300
        $ok = @($names | Where-Object { (Resolves $_) -eq $ip }).Count
        "line $($line.Length) chars (names $nl)`tresolved=$ok/$Count" | Add-Content "$Out\line-length.tsv"
        [IO.File]::WriteAllBytes($Hosts, $base); ipconfig /flushdns | Out-Null
    }
} finally {
    [IO.File]::WriteAllBytes($Hosts, $base); ipconfig /flushdns | Out-Null
    "final`thash_ok=$((Get-FileHash $Hosts).Hash -eq $Baseline) sd_identical=$((Get-Acl $Hosts).Sddl -eq $sddl)" | Add-Content "$Out\line-length.tsv"
}
