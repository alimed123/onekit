# Changelog

## 0.3.0

- In-app updates. OneKit checks on startup and every 6 hours, then shows the version and release notes with Update now and Later. Update now downloads with a progress bar, installs, and relaunches.
- Tagged builds can sign updater artifacts and attach `latest.json` when `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` are set. Missing secrets still publish the installers. Releases are full releases so `/releases/latest` works.
- Pro licensing. A 14-day trial starts at first launch. A pasted license key is activated, validated, and deactivated through Lemon Squeezy, behind a provider interface. The activation is cached for 7 days offline.
- License page with status, Buy Pro, and Deactivate this device. Locked Pro tools show a badge and a short upgrade note. Free tools stay free.
- Offline screen OCR on Windows, with Ctrl Shift T, a region grab, an image page, installed languages, and line breaks. Other systems use Tesseract when it is installed.
- Text expander. Snippets live in SQLite with a trigger, replacement, folder, and enabled flag. On Windows a low-level hook expands a trigger such as `;addr`, including `{date}`, `{time}`, `{clipboard}`, and `{cursor}`. Pause it from the tray.

## 0.2.0

- Quick launcher, clipboard history, screenshot annotation, and reminders.
- Per-user NSIS upgrade from 0.1.0.

## 0.1.0

- First desktop build: cutout, convert, notes, tasks, PDF, QR, utilities, color, units, and focus.
