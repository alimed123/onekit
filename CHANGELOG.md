# Changelog

## 0.3.0

- In-app updates. OneKit checks on startup and every 6 hours, then shows the version and release notes with Update now and Later. Update now downloads with a progress bar, installs, and relaunches.
- Tagged builds can sign updater artifacts and attach `latest.json` when `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` are set. Missing secrets still publish the installers. Releases are full releases so `/releases/latest` works.
- Pro licensing. A 14-day trial starts at first launch. A pasted license key is activated, validated, and deactivated through Lemon Squeezy, behind a provider interface. The activation is cached for 7 days offline.
- License page with status, Buy Pro, and Deactivate this device. Locked Pro tools show a badge and a short upgrade note. Free tools stay free.
- Offline screen OCR on Windows, with Ctrl Shift T, a region grab, an image page, installed languages, and line breaks. macOS uses Apple Vision in accurate mode, with the languages Vision supports. Linux uses Tesseract when it is installed.
- Text expander. Snippets live in SQLite with a trigger, replacement, folder, and enabled flag. Windows uses a low-level hook and macOS uses a CGEvent tap. A trigger such as `;addr` expands, including `{date}`, `{time}`, `{clipboard}`, and `{cursor}`. Pause it from the tray.
- macOS 13.4 is the minimum. The universal disk image still includes Intel, and Cutout on that slice says it needs Apple silicon because ONNX Runtime has no Intel Mac binary.
- Slack delivery for reminders, as a Pro feature. Settings stores an incoming webhook sealed on this computer, with a test message and a link to Slack's webhook docs. Each reminder can go to the desktop, Slack, or both. Task due dates follow the default. The Rust side posts a Block Kit message and keeps unsent posts in SQLite, retrying with backoff when the network returns.
- macOS build. CI uploads a universal dmg. Shortcuts use Command and Option. Screen Recording and Accessibility explain themselves and open System Settings. The menu-bar icon is a template image. Concealed and transient pasteboard items from password managers are not stored. Reminder notifications include Snooze and Done. Tagged releases can sign and notarize when the Apple secrets are present, and otherwise stay ad-hoc signed. `latest.json` includes the darwin entries for that universal build.

## 0.2.0

- Quick launcher, clipboard history, screenshot annotation, and reminders.
- Per-user NSIS upgrade from 0.1.0.

## 0.1.0

- First desktop build: cutout, convert, notes, tasks, PDF, QR, utilities, color, units, and focus.
