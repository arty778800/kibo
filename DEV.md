# Sidekix: developing with hot reload

`dev.cmd` starts Sidekix in dev mode. CSS and React changes appear in the running orb as you
save, with no release build.

## Use it

1. Quit the installed Sidekix. Right-click the tray icon and choose Quit, or run
   `taskkill /im sidekix.exe /f`. `dev.cmd` refuses to start while `sidekix.exe` is running.
2. Double-click `dev.cmd`, or run it from a terminal in this folder.
3. Edit files under `src/`. The window updates on save. Press Ctrl+C in the terminal to stop.
4. Start the installed Sidekix again when you are done.

The first run compiles the Rust side (a few minutes). Later runs start in seconds.

## Things to know

- Dev uses the **same app identifier (`com.sidekix.app`) and the same settings** as the installed
  Sidekix, including your API key in `%APPDATA%`. Settings you change in dev stay changed.
  That is why the installed `sidekix.exe` must be stopped first: both would register the same
  global hotkeys and one of them would lose.
- Front-end changes hot-reload. **Changes to Rust** (`src-tauri/src`) rebuild and restart the
  app automatically, which takes longer.
- Dev runs a debug build, so the orb may use more CPU than the installed one. Measure CPU
  with a release build.
- `dev.cmd` refreshes `PATH` from Windows first, so it works from a terminal that was opened
  before Node or Rust were installed.
- A release build is still `npm run tauri build`. The installer lands in
  `src-tauri\target\release\bundle\`.
