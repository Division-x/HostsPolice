@echo off
rem FX-07 probe, run under the identity being tested. %1 = label.
set O=C:\ProgramData\hostspd-poc\out\%1
whoami /groups /fo csv > %O%-groups.csv 2>&1
whoami /priv /fo csv > %O%-priv.csv 2>&1
logman start hostspd-fx07-%1 -p {1c95126e-7eea-49a9-a3fe-a378b03ddb4d} 0x8000000000000000 4 -rt -ets > %O%-logman.txt 2>&1
echo start_exit=%errorlevel% >> %O%-logman.txt
logman stop hostspd-fx07-%1 -ets >> %O%-logman.txt 2>&1
C:\ProgramData\hostspd-poc\poc-hostspd-monitor.exe --console --for 4 > %O%-monitor.out 2> %O%-monitor.err
echo monitor_exit=%errorlevel% >> %O%-monitor.err
echo done > %O%-done.txt
