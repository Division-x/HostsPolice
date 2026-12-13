#!/usr/bin/env bash
# UPD-00 lab check (ADR-0028 validation): the CI-built MSI installed, hostspd-user-a's agent run
# three times for 330 s each (the first check is due 5 minutes after the start):
#   on, never checked     -> one request: update_checked set, api.github.com queried
#   off                   -> no request: update_checked stays 0, api.github.com not resolved
#   on, checked 60 s ago  -> no request (once a day): update_checked unchanged, not resolved
# No release exists yet, so no notice can show; that part waits for REL-01's first preview.
# Reuses LAB-014's lab.sh and ed.ps1. Usage: run.sh <run> <ci-run-id>
set -uo pipefail
grep() { LC_ALL=C command grep "$@"; }
RUN=${1:?run name}; CI=${2:?CI run id with the msi artefact}
cd "$(git rev-parse --show-toplevel)"
L=experiments/LAB-014/procedure/lab.sh; OUT=experiments/UPD-00/raw/$RUN
mkdir -p "$OUT"; LOG=$OUT/log.txt; : > "$LOG"; FAILS=0
say() { echo "$*" | tee -a "$LOG"; }
ed() { "$L" ed "$@" 2>&1 | grep -av 'CLIXML\|<Objs'; }
check() { if grep -Eq -- "$3" <<<"$2"; then say "PASS $1"; else say "FAIL $1 [$(tr '\n' ' ' <<<"$2" | cut -c1-200)]"; FAILS=$((FAILS+1)); fi; }
CFG='C:\Users\hostspd-user-a\AppData\Roaming\hostspd\settings.ini'
# The request is seen as the DNS client's query for api.github.com (its Operational log, enabled
# for the run and put back): the cache was not evidence, its entry lives 60 s (run1).
DNSLOG='Microsoft-Windows-DNS-Client/Operational'
put() { "$L" ps "New-Item -ItemType Directory -Force (Split-Path '$CFG') | Out-Null; [IO.File]::WriteAllText('$CFG', \"version = 1\`nupdate_check = $1\`nupdate_checked = $2\`n\"); 'ok'" >/dev/null; }
look() { "$L" ps "\$c = Get-Content '$CFG' -EA 0 | Select-String '^update_checked' | % { \$_.Line }; 'checked: ' + \$c; 'dns: ' + @(Get-WinEvent -FilterHashtable @{LogName='$DNSLOG'; Id=3006; StartTime=[DateTime]'$1'} -EA 0 | ? { \$_.Message -match 'api\.github\.com' }).Count"; }
pass_run() { ed agent-stop >/dev/null; sleep 3; put "$1" "$2"; local t; t=$("$L" ps "(Get-Date).ToString('s')" | tr -d '\r\n'); ed agent >/dev/null; sleep 330; look "$t"; }

say "UPD-00 $RUN commit $(git rev-parse HEAD) $(date -Iseconds)"
say "releases on GitHub: $(gh release list --limit 5 | wc -l)"
rm -rf "$OUT/ci"; gh run download "$CI" -n msi -D "$OUT/ci" >/dev/null || { say "FAIL no msi artefact"; exit 1; }
MSI=$(cd "$OUT/ci" && ls *.msi)
[[ $MSI =~ ^HostsPolice-[0-9]+\.[0-9]+\.[0-9]+-x64\.msi$ ]] || { say "FAIL unexpected artefact name"; exit 1; }
"$L" ps "\$l='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$l) { 'busy'; exit 3 }; Set-Content \$l '{\"owner\":\"Division-x\",\"item\":\"UPD-00\",\"run\":\"$RUN\",\"changes\":\"HostsPolice MSI installed, hostspd-user-a settings and agent, DNS client cache cleared\"}'; 'LOCKED'" | grep -q LOCKED || { say "lock not acquired: not executed"; exit 3; }
STATE=$(cat experiments/LAB-014/procedure/state.ps1)
"$L" ps "$STATE" | tail -1 > "$OUT/state-before.json"
WAS=$("$L" ps "(Get-WinEvent -ListLog '$DNSLOG').IsEnabled" | tr -d '\r\n'); say "dns log enabled before: $WAS"
"$L" ps "wevtutil sl '$DNSLOG' /e:true" >/dev/null
"$L" push >/dev/null
# ed.ps1's teardown writes state\hosts.orig back over hosts: make it today's copy, never an old one.
"$L" ps "New-Item -ItemType Directory -Force 'C:\\AgentLab\\Workspace\\hostspd\\LAB-014\\state' | Out-Null; Copy-Item -Force 'C:\\Windows\\System32\\drivers\\etc\\hosts' 'C:\\AgentLab\\Workspace\\hostspd\\LAB-014\\state\\hosts.orig'; 'saved'" >/dev/null
"$L" ps "New-Item -ItemType Directory -Force 'C:\\AgentLab\\Workspace\\hostspd\\LAB-014\\msi' | Out-Null" >/dev/null
scp -q -o LogLevel=ERROR "$OUT/ci/$MSI" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/msi/$MSI"
ed switch hostspd-user-a >/dev/null
check "console is hostspd-user-a" "$(ed product; "$L" ps '(Get-CimInstance Win32_ComputerSystem).UserName')" 'hostspd-user-a'
check "install" "$(ed install "'C:\\AgentLab\\Workspace\\hostspd\\LAB-014\\msi\\$MSI'")" 'msiexec exit 0'

say "== on, never checked"; R=$(pass_run on 0); say "$R"
check "on: the check ran and its time was kept" "$R" 'checked: update_checked = [1-9][0-9]{9}'
check "on: api.github.com was resolved (the request)" "$R" 'dns: [1-9]'
say "== off"; R=$(pass_run off 0); say "$R"
check "off: no time kept" "$R" 'checked: update_checked = 0$'
check "off: api.github.com not resolved" "$R" 'dns: 0'
NOW=$("$L" ps '[DateTimeOffset]::UtcNow.ToUnixTimeSeconds() - 60' | tr -dc 0-9)
say "== on, checked 60 s ago"; R=$(pass_run on "$NOW"); say "$R"
check "once a day: the kept time unchanged" "$R" "checked: update_checked = $NOW\$"
check "once a day: api.github.com not resolved" "$R" 'dns: 0'

say "== teardown"
ed agent-stop >/dev/null; ed teardown >/dev/null
[ "$WAS" = True ] || "$L" ps "wevtutil sl '$DNSLOG' /e:false" >/dev/null
check "dns log back as it was" "$("$L" ps "(Get-WinEvent -ListLog '$DNSLOG').IsEnabled")" "^$WAS"
"$L" ps "$STATE" | tail -1 > "$OUT/state-after.json"
if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
  say "PASS restore"; "$L" ps "Remove-Item 'C:\\AgentLab\\Workspace\\hostspd.lab.lock'" >/dev/null
else say "FAIL restore: lock KEPT"; FAILS=$((FAILS+1)); fi
rm -rf "$OUT/ci"
sed -i 's/192\.168\.[0-9.]*/<lab>/g' "$LOG"
[ $FAILS -eq 0 ] && say "RESULT: PASS" || say "RESULT: FAIL ($FAILS)"
