@echo off
rem Fast UI iteration for Kibo: hot-reloading React/CSS with no release build.
rem Stop the installed Kibo (kibo.exe) first. Dev uses the same app identifier and settings,
rem and both would fight over the global hotkeys. See DEV.md.
setlocal
for /f "usebackq delims=" %%P in (`powershell -NoProfile -Command "[Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')"`) do set "PATH=%%P"
cd /d "%~dp0"
tasklist /fi "imagename eq kibo.exe" | find /i "kibo.exe" >nul && (
  echo Kibo is running. Quit it from the tray icon or run: taskkill /im kibo.exe /f
  echo Then run dev.cmd again.
  exit /b 1
)
call npm run tauri dev
