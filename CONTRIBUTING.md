# Contributing to Sidekix

Thanks for your interest in Sidekix. Sidekix is proprietary software (see [LICENSE](LICENSE)); changes are made by, or with the permission of, the maintainer.

## Setup

```powershell
npm install
```

Run the app with hot reload using `dev.cmd` (see [DEV.md](DEV.md)).

## Before you open a pull request

1. Check the frontend types: `npx tsc --noEmit`.
2. Run the Rust tests: `cargo test --manifest-path src-tauri/Cargo.toml --lib`.
3. Make sure a release build works: `npm run tauri build -- --no-bundle`.
4. Keep the version the same in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`, and add a line to [CHANGELOG.md](CHANGELOG.md).

## Rules

- **Never commit secrets**: no API keys, tokens, `settings.json`, `history.json`, logs or `.env` files.
- Keep the dark glass look and the existing motion style.
- Keep idle CPU low (under 5%).
