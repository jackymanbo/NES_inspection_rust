@echo off
setlocal
set "NES_BAT_ACTION=%~1"
if not defined NES_BAT_ACTION set "NES_BAT_ACTION=toggle"
powershell.exe -NoProfile -File "%~dp0scripts\control.ps1" -Action "%NES_BAT_ACTION%"
set "rc=%errorlevel%"
if not "%rc%"=="0" if "%~1"=="" pause
exit /b %rc%
