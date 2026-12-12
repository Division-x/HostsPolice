#!/usr/bin/env bash
# LAB-014: the MSI on the lab, from the repository root:
#   experiments/LAB-014/procedure/run.sh <run-name> <ci-run-id>
# Takes the lab lock; installs the MSI CI built (run <ci-run-id>, artefact "msi"); a standard user
# (hostspd-user-a) and a temporary administrator (hostspd-admin-t) start the installed agent and
# save through it (LAB-012's U1, U6 and A1); upgrade to a 0.0.1 package built on the lab from the
# same binaries (version and ProductCode changed in the lab's copy only), repair, downgrade
# refused, uninstall; then teardown. Every check prints PASS or FAIL to raw/<run>/log.txt.
grep() { LC_ALL=C command grep "$@"; }
RUN=${1:?run name}; CI=${2:?CI run id with the msi artefact}
cd "$(git rev-parse --show-toplevel)"
P=experiments/LAB-014/procedure; L=$P/lab.sh; OUT=experiments/LAB-014/raw/$RUN
mkdir -p "$OUT"; LOG=$OUT/log.txt; : > "$LOG"
SHA=$(git rev-parse HEAD); FAILS=0
W='C:\AgentLab\Workspace\hostspd\LAB-014'
say() { echo "$*" | tee -a "$LOG"; }
ed() { "$L" ed "$@" 2>&1 | grep -av 'CLIXML\|<Objs' | tee -a "$LOG"; }
probe() { "$L" ed probe "'$1'" 2>&1 | grep -av 'CLIXML\|<Objs'; }
check() { if grep -Eq -- "$3" <<<"$2"; then say "PASS $1"; else say "FAIL $1 [$(tr '\n' ' ' <<<"$2" | cut -c1-300)]"; FAILS=$((FAILS+1)); fi; }
ui_wait() { local d t=0; while :; do d=$(probe uia); grep -Eq -- "$1" <<<"$d" && break; t=$((t+3)); [ $t -ge 30 ] && break; sleep 3; done; echo "$d"; }
press_with_uac() { probe "front::Archivo hosts" >> "$LOG"; "$L" ed uac "$1" > "$OUT/uac.tmp" 2>&1 & local u=$!; sleep 4; probe "act::$2" >/dev/null; wait $u; grep -E 'pressed|still' "$OUT/uac.tmp" >> "$LOG"; }
add_entry() {
    probe "act::＋ Añadir entrada" >/dev/null
    ui_wait 'Edit\|Direcc' >/dev/null
    local f v i
    for f in "Dirección=$1" "Nombres=$2" ${3:+"Comentario=$3"}; do
        v=${f#*=}
        for i in 1 2 3; do probe "set::$f" | grep -qF "set: $v" && break; sleep 2; done
    done
    ui_wait 'Button\|Guardar\|focusable=True\|enabled=True' >/dev/null
}
# Waits up to 90 s until <user> has an installed agent running (a first sign-in is slow; run1 asked
# for the editor before the administrator's agent existed).
wait_agent() { local t=0; while ! "$L" ed product | grep -aq "user $1 path"; do t=$((t+5)); [ $t -ge 90 ] && break; sleep 5; done; sleep 3; }
hostsha() { "$L" ed state 2>&1 | grep -a '^hosts' | sed 's/^hosts //; s/ .*//; s/sha256=//'; }

say "LAB-014 $RUN commit $SHA $(date -Iseconds)"
rm -rf "$OUT/ci"; gh run download "$CI" -n msi -D "$OUT/ci" >/dev/null || { say "FAIL no msi artefact in CI run $CI"; exit 1; }
MSI0=$(cd "$OUT/ci" && ls *.msi); say "msi $MSI0 from CI run $CI sha256 $(sha256sum "$OUT/ci/$MSI0" | cut -c1-64)"
"$L" ps "\$lock='C:\\AgentLab\\Workspace\\hostspd.lab.lock'; if (Test-Path \$lock) { 'lab busy: ' + (Get-Content \$lock); exit 3 }; \$info=@{owner='Division-x';item='LAB-014';run='$RUN';commit='$SHA';started=(Get-Date).ToString('o');expires=(Get-Date).AddHours(3).ToString('o');changes='LAB-014: HostsPolice MSI installed/upgraded/repaired/uninstalled (service hostspd-detector, Program Files/ProgramData hostspd), hosts fixture and saves, temporary admin hostspd-admin-t and its session, per-user settings'} | ConvertTo-Json -Compress; \$fs=[IO.File]::Open(\$lock,[IO.FileMode]::CreateNew,[IO.FileAccess]::Write); \$w=[IO.StreamWriter]::new(\$fs); \$w.Write(\$info); \$w.Close(); 'LOCKED'" | grep -q LOCKED || { say "lock not acquired: not executed"; exit 3; }
STATE="\$h='C:\\Windows\\System32\\drivers\\etc\\hosts'; \$a=Get-Acl \$h; [ordered]@{ hosts=(Get-FileHash \$h).Hash; sddl=\$a.Sddl; attrs=[string](Get-Item -Force \$h).Attributes; pf=(Test-Path \"\$env:ProgramFiles\\hostspd\"); pd=(Test-Path \"\$env:ProgramData\\hostspd\"); product=@(Get-ChildItem HKLM:\\SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Uninstall | ? { (Get-ItemProperty \$_.PSPath).DisplayName -eq 'HostsPolice' }).Count; shortcut=(Test-Path \"\$env:ProgramData\\Microsoft\\Windows\\Start Menu\\Programs\\HostsPolice.lnk\"); usera=(Test-Path 'C:\\Users\\hostspd-user-a\\AppData\\Roaming\\hostspd'); admin=[bool](Get-LocalUser hostspd-admin-t -EA 0); services=@(Get-Service hostspd* -EA 0).Count; tasks=@(Get-ScheduledTask hostspd* -EA 0).Count; agents=@(Get-Process hostspd-agent,hostspd-writer -EA 0).Count; threats=@(Get-MpThreatDetection -EA 0 | ? { \$_.ThreatStatusID -eq 1 }).Count; narrator=@(Get-Process Narrator -EA 0).Count; console=((Get-CimInstance Win32_ComputerSystem).UserName -replace '^.*\\\\','') } | ConvertTo-Json -Compress"
"$L" ps "$STATE" | tail -1 > "$OUT/state-before.json"; cat "$OUT/state-before.json" >> "$LOG"

say "== packages"
"$L" sync >/dev/null 2>&1; "$L" push >/dev/null
"$L" ps "New-Item -ItemType Directory -Force '$W\\msi' | Out-Null" >/dev/null
scp -q -o LogLevel=ERROR "$OUT/ci/$MSI0" "winlab:C:/AgentLab/Workspace/hostspd/LAB-014/msi/$MSI0"
"$L" build 2>&1 | grep -aoE 'exit [0-9]+' | tee -a "$LOG" | grep -q 'exit 0' || { say "FAIL build"; FAILS=$((FAILS+1)); }
# The upgrade package: version 0.0.1 and a throwaway ProductCode in the lab's copy only, binaries
# rebuilt with that version so that they differ from 0.0.0's (run4: identical files were not
# replaced, so the running agents were never in the way). Not --locked: the version is in Cargo.lock.
"$L" ps "Set-Location '$W\\src'; (Get-Content Cargo.toml) -replace '^version = \"0.0.0\"\$','version = \"0.0.1\"' | Set-Content Cargo.toml; Add-Content installer\\product-codes.tsv \"0.0.1\`t\$([guid]::NewGuid())\"; \$env:CARGO_TARGET_DIR='$W\\target-up'; cargo build --release -p hostspd-agent -p hostspd-service -p hostspd-writer 2>&1 | Select-Object -Last 1; Remove-Item Env:CARGO_TARGET_DIR; 'agent differs from 0.0.0: ' + ((Get-FileHash target\\release\\hostspd-agent.exe).Hash -ne (Get-FileHash '$W\\target-up\\release\\hostspd-agent.exe').Hash); powershell -NoProfile -ExecutionPolicy Bypass -File installer\\build.ps1 -BinDir '$W\\target-up\\release' -OutDir '$W\\msi\\up' 2>&1 | Select-String 'INSTALLER'; git checkout -q -- Cargo.toml Cargo.lock installer\\product-codes.tsv; Remove-Item -Recurse -Force (Join-Path \$env:USERPROFILE '.nuget\\packages\\wix'),(Join-Path \$env:USERPROFILE '.nuget\\packages\\wixtoolset.util.wixext') -EA 0" 2>&1 | grep -aE 'INSTALLER|differs|Finished|error' | tee -a "$LOG"
MSI1="$W\\msi\\up\\HostsPolice-0.0.1-x64.msi"; M0="$W\\msi\\$MSI0"

say "== install ($MSI0)"
S=$(ed setup "'$M0'"); check "install: smoke checks (service, DACL, files, shortcut, no sign-in entry, no agent)" "$S" 'SMOKE: PASS'
ed admin-create >/dev/null; ed switch hostspd-user-a
FIX=$("$L" ed fixture | tail -1 | tr -d '\r')

say "== standard user (hostspd-user-a, credential prompt)"
ed agent; wait_agent hostspd-user-a; "$L" ed show editor >/dev/null; sleep 3
check "user: installed agent runs from Program Files" "$("$L" ed product)" 'agent pid .* user hostspd-user-a path C:.Program Files.hostspd.hostspd-agent.exe'
check "user: editor opens, reads hosts" "$(ui_wait 'lab014-fx-a')" 'Activa: lab014-fx-a'
add_entry 192.0.2.70 lab014-u.hostspd.test 'lab014 user'
press_with_uac credentials Guardar
check "U1 saved through the installed writer (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
check "U1 line written" "$("$L" ed has '192.0.2.70 lab014-u.hostspd.test')" 'has 1'
check "U1 one backup in ProgramData" "$("$L" ed state)" 'backups: 1'
check "U1 flush: a later resolution sees it" "$(probe resolve::lab014-u.hostspd.test)" 'addrs 192\.0\.2\.70'
check "U1 the installed service detects it (card)" "$(probe card::lab014-u.hostspd.test)" 'Confirmado.*lab014-u|lab014-u.*Confirmado'
"$L" ed probe "'capture'" >/dev/null; "$L" pull capture-0.png "$OUT/user-saved.png" 2>/dev/null

say "== administrator (hostspd-admin-t, consent prompt)"
if ! ed switch hostspd-admin-t | grep -q 'console user: hostspd-admin-t'; then
    say "FAIL administrator part: hostspd-admin-t did not reach the console (skipped)"; FAILS=$((FAILS+1))
else
    sleep 10; ed esc >/dev/null; sleep 2
    ed agent; wait_agent hostspd-admin-t; "$L" ed show editor >/dev/null; sleep 3
    check "admin: editor opens" "$(ui_wait 'lab014-fx-a')" 'Activa: lab014-fx-a'
    add_entry 192.0.2.72 lab014-adm.hostspd.test
    press_with_uac yes Guardar
    check "A1 saved (banner)" "$(ui_wait 'Guardado\. Se hizo')" 'Guardado\. Se hizo'
    check "A1 one more backup" "$("$L" ed state)" 'backups: 2'
fi
# A settings file for hostspd-user-a (a valid one, language = es), so the upgrade has one to keep.
"$L" ps "\$d='C:\\Users\\hostspd-user-a\\AppData\\Roaming\\hostspd'; New-Item -ItemType Directory -Force \$d | Out-Null; [IO.File]::WriteAllText(\"\$d\\settings.ini\", \"version = 1\`r\`nlanguage = es\`r\`n\")" >/dev/null
BEFORE=$("$L" ed product); echo "$BEFORE" >> "$LOG"

say "== upgrade to 0.0.1 (agents running in two sessions)"
U=$(ed install "'$MSI1'")
check "upgrade: msiexec succeeded" "$U" 'msiexec exit (0|3010)'
check "upgrade: version 0.0.1, service running" "$U" 'version: 0.0.1' 
check "upgrade: service running" "$U" 'service: Running'
NB=$(grep -ao 'backups: [0-9]*' <<<"$BEFORE")
check "upgrade: backups kept ($NB)" "$U" "^$NB\$"
SETA=$(grep -a 'settings hostspd-user-a' <<<"$BEFORE")
check "upgrade: user settings kept" "$U" "${SETA:-no settings file before the upgrade}"
say "note upgrade: agents before: $(grep -a 'agent pid' <<<"$BEFORE" | tr '\n' ';')"
say "note upgrade: agents right after msiexec: $(grep -a 'agent pid' <<<"$U" | tr '\n' ';')"
# ADR-0027: each agent restarts into the new executable (10 s stable + 5 s poll); allow 60 s.
pids() { grep -ao "agent pid [0-9]* user $1 " <<<"$2" | awk '{print $3}'; }
t=0; while :; do A=$("$L" ed product); n=0
  for u in hostspd-user-a hostspd-admin-t; do b=$(pids $u "$BEFORE"); a=$(pids $u "$A"); [ -n "$a" ] && [ "$a" != "$b" ] && n=$((n+1)); done
  [ $n -eq 2 ] && break; t=$((t+5)); [ $t -ge 60 ] && break; sleep 5; done
say "note upgrade: agents ${t}s later: $(grep -a 'agent pid' <<<"$A" | tr '\n' ';')"
for u in hostspd-user-a hostspd-admin-t; do
  check "upgrade: $u's agent restarted into the installed executable (ADR-0027)" "$(grep -a "user $u " <<<"$A")" "agent pid [0-9]+ user $u path C:.Program Files.hostspd.hostspd-agent.exe"
  [ "$(pids $u "$A")" != "$(pids $u "$BEFORE")" ] || { say "FAIL upgrade: $u's agent kept its PID"; FAILS=$((FAILS+1)); }
done
check "upgrade: the installed agent is 0.0.1's" "$("$L" ps "(Get-FileHash 'C:\\Program Files\\hostspd\\hostspd-agent.exe').Hash -eq (Get-FileHash '$W\\target-up\\release\\hostspd-agent.exe').Hash")" 'True'
say "note upgrade: restart pending (PendingFileRenameOperations mentions hostspd): $("$L" ps "@((Get-ItemProperty 'HKLM:\\SYSTEM\\CurrentControlSet\\Control\\Session Manager' -Name PendingFileRenameOperations -EA 0).PendingFileRenameOperations | ? { \$_ -like '*hostspd*' }).Count")"

say "== repair"
R=$(ed repair "'$MSI1'")
check "repair: deleted writer restored" "$R" 'writer back: True same hash: True'
# Agents in other sessions hold the executable: a restart may be asked (3010), never started (1641).
check "repair: exit 0 or 3010, no restart started (ADR-0027 §6)" "$R" 'msiexec exit (0|3010)$'

say "== downgrade refused"
D=$(ed install "'$M0'")
check "downgrade: refused" "$D" 'msiexec exit 1603'
check "downgrade: 0.0.1 still installed" "$D" 'version: 0.0.1'

say "== uninstall (agents left running: they must exit on their own, ADR-0027)"
X=$(ed uninstall "'$MSI1'")
check "uninstall: smoke checks (service, folder, shortcut, Installed apps gone)" "$X" 'SMOKE: PASS'
check "uninstall: hosts not touched" "$X" 'hosts unchanged by the uninstall: True'
t=0; while "$L" ed product | grep -aq 'agent pid'; do t=$((t+10)); [ $t -ge 180 ] && break; sleep 10; done
if "$L" ed product | grep -aq 'agent pid'; then say "FAIL uninstall: agents still running after ${t}s"; FAILS=$((FAILS+1)); else say "PASS uninstall: the agents exited on their own (within ${t}s)"; fi
check "uninstall: backups kept (ADR-0025 §7)" "$X" 'backups kept: ([1-9][0-9]*) before, \1 after'

say "== teardown"
ed switch hostspd-user-a >/dev/null; ed logoff hostspd-admin-t; sleep 10
ed teardown
"$L" ps "Remove-Item -Recurse -Force '$W\\msi','$W\\target-up' -EA 0" >/dev/null
"$L" ps "$STATE" | tail -1 > "$OUT/state-after.json"; cat "$OUT/state-after.json" >> "$LOG"
if cmp -s "$OUT/state-before.json" "$OUT/state-after.json"; then
    say "PASS restore (state after == state before)"
    "$L" ps "Remove-Item 'C:\\AgentLab\\Workspace\\hostspd.lab.lock'; 'lock released'" >> "$LOG"
else
    say "FAIL restore: state differs, lock KEPT (docs/lab/windows-lab.md §6)"; FAILS=$((FAILS+1))
fi
rm -rf "$OUT/uac.tmp" "$OUT/ci"
say "RESULT: $([ $FAILS -eq 0 ] && echo PASS || echo "FAIL ($FAILS)")"
