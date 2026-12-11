#!/usr/bin/env bash
# LAB-012: LAB-004's regression run (scripts/lab/winlab.sh regression, unchanged) with an
# administrator at the console. SVC-01's isolation step takes the console user as the owner and
# needs it to be an administrator: with the standard test user at the console its iso-std
# stimulus cannot read its secret file (lab004-run1: 4/5 identities, 0 leaks). Here the temporary
# administrator hostspd-admin-t holds the console during the run, then everything goes back.
#   lab004.sh <run-name>   evidence in experiments/LAB-012/raw/<run-name>/
set -uo pipefail
cd "$(git rev-parse --show-toplevel)"
L=experiments/LAB-012/procedure/lab.sh
OUT=experiments/LAB-012/raw/${1:?usage: lab004.sh <run-name>}
LOCK='C:\AgentLab\Workspace\hostspd.lab.lock'
lock() { "$L" ps "if (Test-Path '$LOCK') { 'busy'; exit 3 }; Set-Content '$LOCK' '{\"owner\":\"Division-x\",\"item\":\"LAB-012\",\"changes\":\"temporary admin hostspd-admin-t at the console for LAB-004\"}'; 'locked'" | grep -q locked; }
unlock() { "$L" ps "Remove-Item '$LOCK'"; }
lock || { echo "lab busy: not executed"; exit 3; }
"$L" push >/dev/null
"$L" ed admin-create | tail -1
"$L" ed switch hostspd-admin-t | tail -1 | grep -q 'console user: hostspd-admin-t' || { echo "switch failed"; "$L" ed teardown >/dev/null; unlock; exit 1; }
sleep 10; "$L" ed esc >/dev/null
# winlab.sh takes the lock itself: hand it over.
unlock
scripts/lab/winlab.sh regression "$(git rev-parse HEAD)" "$OUT"; rc=$?
lock || { echo "lab busy after the run: restore the console by hand"; exit 3; }
"$L" ed switch hostspd-user-a | tail -1
"$L" ed logoff hostspd-admin-t | tail -1
"$L" ed teardown 2>&1 | grep -a 'left:'
unlock
exit $rc
