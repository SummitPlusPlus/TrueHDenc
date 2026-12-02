@echo off
rem Double-click to run the Arc test. Extra arguments are passed on,
rem for example: Start-Arc-Test.bat -Ip 192.168.1.50   or   Start-Arc-Test.bat -WatchOnly
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Watch-ArcInput.ps1" %*
pause
