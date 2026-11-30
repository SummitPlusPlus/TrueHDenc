@echo off
rem Double-click to watch the soundbar's input format. Extra arguments are passed on,
rem for example: Watch-ArcInput.bat -Ip 192.168.1.50
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%~dp0Watch-ArcInput.ps1" %*
pause
