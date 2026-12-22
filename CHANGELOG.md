# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [2.0.0] - 2026-12-22

### Changed
- **Rewritten from Electron to Rust (Tauri 2).** The backend (`pubg-overlay/src/main.rs`) now handles window/tray/overlay mode, single-instance lock, update check, config storage and all PUBG API requests. The UI (`pubg-overlay/ui/`) is visually unchanged. The release is a single small `.exe` using the system WebView2 instead of a ~200 MB Electron bundle.
- Config (API key, player, platform) is now stored in the OS credential store (Windows Credential Manager) via `keyring`. **Settings from 1.x are not migrated — enter your API key once after updating.**
- PUBG API requests go through the Rust backend; the webview itself has no network access except fonts.
- Node.js/npm are no longer needed to build: `cargo build --release`.

### Security
- Bumped Electron from `^31.0.0` to `^41.7.1`, resolving all previously flagged high-severity Electron CVEs (ASAR integrity bypass, multiple use-after-free issues, context isolation bypasses, and others — see prior `npm audit` output).
- Known, currently unfixable: `extract-zip` (pulled in transitively by `electron-packager`, build-tooling only, not shipped in the built app) has an unpatched symlink path-traversal advisory ([GHSA-jmr9-qjv8-65gv](https://github.com/advisories/GHSA-jmr9-qjv8-65gv)) with no fixed release available upstream as of this writing. Re-check on future `electron-packager` updates.
- Fixed reflected-content injection: PUBG API error bodies were inserted into the DOM via `innerHTML`/`outerHTML` without escaping; now escaped, and map/mode strings from the API are escaped defensively as well.
- API key is no longer stored in renderer `localStorage`. Config is now persisted by the main process via Electron `safeStorage` (OS keychain-backed encryption at rest).
- Tightened Content-Security-Policy: removed `'unsafe-inline'` from `script-src` (all inline `onclick=""` handlers moved to `addEventListener` in an external `app.js`); added `object-src 'none'` and `base-uri 'none'`.
- Added `setWindowOpenHandler` and a `will-navigate` guard in the main process: all external links now open in the OS default browser (https only), never inside an Electron window. Previously, links had no handler and likely failed to open at all.
- Enabled renderer sandboxing (`sandbox: true`).

### Added
- Automatic update check on startup: compares the running version against the latest GitHub Release and shows an in-app banner with a link to download it. No auto-install — the app never downloads or replaces itself.
- `assets/icon.ico` (was referenced by `main.js` but missing from the repo, so the app ran without a window icon).

### Changed
- Renderer script split out of `index.html` into `src/app.js`.

## [1.0.0] - 2026-05-24

### Added
- Initial release of PUBG/DSO Desktop Stats Overlay
- Season stats view (K/D, Wins, Kills, Avg DMG, Top 10%, Headshots, Assists, Distance, Longest Kill)
- Last 3 matches view (Placement, Kills, DMG, Assists, Survival, Headshots, Knocks, Map, Date, Duration)
- Lifetime best-of stats (Longest Kill Ever, Max DMG/Match, Kill Streak Record, Longest Survival, Totals)
- Compact always-on-top overlay mode
- Windows x64 build via electron-packager

[Unreleased]: https://github.com/Pol4rFuchs/PUBG-DSO-Desktop-Stats-Overlay/compare/v2.0.0...HEAD
[2.0.0]: https://github.com/Pol4rFuchs/PUBG-DSO-Desktop-Stats-Overlay/compare/v1.0.6...v2.0.0
[1.0.0]: https://github.com/Pol4rFuchs/PUBG-DSO-Desktop-Stats-Overlay/releases/tag/v1.0.0
