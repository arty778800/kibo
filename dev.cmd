@echo off
rem Fast UI iteration for Sidekix: hot-reloading React/CSS with no release build.
rem Stop the installed Sidekix (sidekix.exe) first. Dev uses the same app identifier and settings,
rem and both would fight over the global hotkeys. See DEV.md.
setlocal
for /f "usebackq delims=" %%P in (`powershell -NoProfile -Command "[Environment]::GetEnvironmentVariable('Path','Machine') + ';' + [Environment]::GetEnvironmentVariable('Path','User')"`) do set "PATH=%%P"
cd /d "%~dp0"
tasklist /fi "imagename eq sidekix.exe" | find /i "sidekix.exe" >nul && (
  echo Sidekix is running. Quit it from the tray icon or run: taskkill /im sidekix.exe /f
  echo Then run dev.cmd again.
  exit /b 1
)
call npm run tauri dev
