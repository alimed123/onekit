# OneKit

One lightweight, private desktop app for the jobs that should not need an account.

Background removal, image conversion, notes, tasks, reminders, a clipboard history, screenshots, PDFs, QR codes, and a few developer utilities are free. Pro adds offline screen OCR and a text expander, after a 14-day trial. Everything runs on your computer. There is no account and no telemetry.

![OneKit home](docs/images/home.png)

## Install on Windows

The installer is the NSIS setup executable. It does not need administrator rights. It installs for the current user, adds a Desktop shortcut and a Start menu shortcut, and includes the OneKit icon.

0.3.0 uses the same app id as 0.1.0 and 0.2.0 (`com.alimed.onekit`), so running `OneKit_0.3.0_x64-setup.exe` upgrades the existing per-user install in place. Notes, tasks, and the database stay where they are. Quit OneKit from the tray icon first if it is still running, so the installer can replace the executable.

1. Download `OneKit_0.3.0_x64-setup.exe` from the **onekit-windows-installer** artifact on the pull request's Windows installer check, or from the GitHub release after `v0.3.0` is tagged.
2. Windows SmartScreen will warn because the build is unsigned. Choose **More info**, then **Run anyway**.
3. Step through the installer. Leave the desktop shortcut checked. A per-user install does not show a UAC prompt.
4. Launch **OneKit** from the Desktop shortcut or from the Start menu.

If WebView2 is missing (unusual on Windows 10 from April 2018 onward, and on Windows 11), the installer downloads Microsoft's per-user bootstrapper silently. No separate runtime install is required.

An MSI is produced beside the `.exe`. The NSIS installer is the one that stays per-user. The MSI follows WiX's usual per-machine layout and may ask for administrator rights.

### After this pull request is merged

The release workflow publishes a full GitHub release when a tag is pushed, so the in-app updater can read `/releases/latest`. Add `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` as repository secrets before tagging if the update files should be signed. When either secret is missing, the workflow still builds the installers and skips signing.

```bash
git checkout main
git pull
git tag v0.3.0
git push origin v0.3.0
```

That attaches the Windows NSIS and MSI installers, a macOS dmg, Linux deb and AppImage builds, and, when the signing secrets are set, `latest.json`.

You can also run the Windows installer job without merging: the CI workflow has a **Run workflow** button (`workflow_dispatch`), and it runs on every pull request. The artifact name is `onekit-windows-installer`.

## Free and Pro

The trial starts at first launch and lasts 14 days. During the trial every Pro tool is unlocked. After that, free tools stay free. A license key is checked with Lemon Squeezy and cached for 7 days offline. Buy Pro uses a checkout link you can change in License; the default is a placeholder.

| Tool | Plan | What it does |
| --- | --- | --- |
| Home, launcher, settings, updates | Free | Today view, Alt Space launcher, tray, and an update check on startup and every 6 hours |
| Cutout | Free | Offline background removal with U²-Net-p. The 4.4 MB model downloads once |
| Convert | Free | PNG, JPEG, WebP, BMP, GIF, and ICO, with resize and EXIF stripped |
| Color, units, utilities, focus | Free | Color spaces, unit conversion, JSON and hashes, and a local timer |
| Notes, tasks, reminders | Free | SQLite notebook, tasks, and toasts that still fire from the tray |
| Clipboard | Free | Local text and image history, with search, pins, and a privacy pause |
| Screenshot | Free | Region, window, or full screen, then arrows, pen, blur, crop, and export |
| PDF, QR | Free | Merge, split, images to PDF, and draw or read a QR code |
| OCR | Pro | Ctrl Shift T, or drop an image. Windows OCR, offline, with line breaks kept |
| Snippets | Pro | Type `;addr` and the expander replaces it. `{date}`, `{time}`, `{clipboard}`, `{cursor}` |
| Batch tools | Pro, planned | Several files through one action |
| PDF suite | Pro, planned | More than merge, split, and images-to-PDF |
| Transcription | Pro, planned | Local speech to text |
| Recorder | Pro, planned | Local audio capture |

Ctrl K opens the command palette. Type `ocr` there to read a region of the screen. Ctrl 1 through 9 and Ctrl 0 still switch the original tools. Ctrl Shift D toggles the theme. The global shortcuts are Alt Space (launcher), Ctrl Shift V (clipboard picker), Ctrl Shift S (screenshot), and Ctrl Shift T (OCR). Change them in Settings. If a shortcut is already taken, OneKit shows the error instead of failing quietly.

Closing the window hides OneKit in the tray so reminders and the clipboard watcher keep running. Turn that off in Settings, or quit from the tray menu. Launch on startup is off until you opt in. It starts hidden in the tray.

![Quick launcher](docs/images/launcher.png)

![Reminders](docs/images/reminders.png)

![Clipboard](docs/images/clipboard.png)

![Annotate](docs/images/annotate.png)

![Settings](docs/images/settings.png)

![Command palette](docs/images/palette.png)

![Cutout](docs/images/cutout.png)

![Notes](docs/images/notes.png)

![Tasks](docs/images/tasks.png)

![QR](docs/images/qr.png)

Light theme uses the same layout.

![OneKit in the light theme](docs/images/home-light.png)

## Why it exists

Small tools keep growing accounts, uploads, and installers that want administrator rights. OneKit is the opposite: one window, local files, a small installer, and the heavy work in Rust so the interface stays quick.

## Build

Requirements: Node 22, pnpm 10, Rust 1.100 (pinned in `rust-toolchain.toml`).

```bash
pnpm install
pnpm tauri dev
```

```bash
pnpm typecheck
pnpm lint
cargo test --manifest-path src-tauri/Cargo.toml
pnpm tauri build
```

On Linux the webview needs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, and `patchelf`. Screen capture also needs `libpipewire-0.3-dev`, `libgbm-dev`, `libxcb1-dev`, `libxcb-randr0-dev`, and `libclang-dev`. Windows and macOS use the system webview. The first release build also downloads the ONNX Runtime library that `ort` links against.

## Architecture

The interface is React, TypeScript, and Tailwind, bundled by Vite. Tauri 2 hosts it. Each tool is a Rust command under `src-tauri/src/tools`. Notes, tasks, reminders, clipboard history, snippets, the trial, and settings live in a SQLite file in the app data directory. Existing databases gain the new tables on launch. Image, PDF, and hash work is synchronous on Tauri's blocking pool so a bad file returns an error instead of freezing the window. Library panics in those paths are caught and shown as a message.

Updates come from `https://github.com/alimed123/onekit/releases/latest/download/latest.json`. The public signing key is in `src-tauri/tauri.conf.json`. Pull-request and unsigned release builds set `createUpdaterArtifacts` to false, so they still produce the NSIS installer without the private key. License checks go through a small provider interface; Lemon Squeezy is the first provider. OCR on Windows uses `Windows.Media.Ocr` through the `windows` crate. Other systems try the `tesseract` command. The text expander is a low-level keyboard hook on Windows. It keeps only the recent trigger in memory, ignores keys it injected itself, and does not write or upload keystrokes.

The tray icon, global shortcuts, clipboard watcher, and reminder scheduler start with the process. Screenshot overlays are one window per monitor, and the selection is mapped from that window's CSS pixels onto the monitor bitmap so a high-DPI or secondary display crops the right region. Blur, pixelate, crop, and PNG/JPEG export run in Rust. Arrows, pen, text, and numbered steps are drawn in the editor and flattened when you copy or save.

The background model is not in the repository. On first cutout, OneKit downloads `u2netp.onnx` from the rembg release, checks SHA-256 `309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8`, and stores it under the app data directory. ONNX Runtime telemetry is turned off.

The Windows NSIS script uses Tauri's per-user install mode. A hook in `src-tauri/windows/hooks.nsh` creates the Desktop shortcut during install, including silent installs. Tauri creates the Start menu shortcut itself.

## Limits in 0.3.0

- U²-Net-p is a small model. Fine hair, glass, and busy backgrounds are softer than a large model such as BiRefNet. The weights are the rembg conversion of U²-Net (Apache-2.0 code; the onnx file is from the MIT rembg project). RMBG is not used.
- AVIF is not in this build. PNG, JPEG, WebP, BMP, GIF, and ICO are.
- GIF export keeps the first frame. ICO is padded to a square up to 256 px.
- WebP below 100 is lossy. WebP at 100 is lossless. JPEG uses the quality slider. Other formats ignore it. Re-encoding strips EXIF.
- Images are limited to 80 MB and 40 megapixels. PDFs are limited to 150 MB. Encrypted PDFs are refused.
- The installers are unsigned, so Windows SmartScreen and macOS Gatekeeper will warn.
- Pasting a clipboard item back into the previous window works on Windows when OneKit can focus that window and send Ctrl V. It does not land in an elevated app, many games, or a window that refuses focus. In that case the item is still copied and you press Ctrl V yourself. On macOS and Linux, choosing an item copies it and does not synthesize a paste.
- Password-manager copies are skipped on Windows when the clipboard carries `ExcludeClipboardContentFromMonitorProcessing`, or when the owner process name matches a known manager. Other systems do not expose that mark, so a password can be stored there unless you pause history.
- Reminder toasts can show Snooze and Done while the toast is on screen, on an installed build. Windows does not report those buttons once the toast has moved to Action Center. Clicks are also not delivered for a debug build running from `target\debug` or `target\release`, because Windows only attaches them to the installed app id. Linux depends on the desktop's notification server.
- A daily or weekly reminder advances by 24 hours or 7 days in UTC. Across a daylight-saving change, the local time of day can shift by an hour.
- Closing the window hides OneKit by default. Quit is on the tray menu.
- The updater can install a release only after a signed `latest.json` is attached to a full GitHub release. Until the signing secrets are set and a tag is pushed, Check for updates has nothing to install.
- The 14-day trial is stored on this computer. Deleting OneKit's app data starts a new trial. Changing the stored trial without its seal locks Pro instead of extending it.
- A license stays Pro offline for 7 days after the last successful check. After that it shows Expired until Lemon Squeezy confirms it again.
- Screen OCR recognizes text with the languages installed in Windows. On macOS and Linux it uses Tesseract when that command exists.
- The text expander runs on Windows. It does not expand inside OneKit, a classic password field, or a window this process cannot inspect, which is usually an elevated window. Browser password fields often do not use the classic password style, so pause the expander from the tray before typing one. `{cursor}` is placed by sending Left after the paste, which some apps ignore.

## License

MIT, Copyright (c) 2026 Mohamed Ali Saboundji. Third-party crates, fonts, and the background model are credited in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Roadmap

- AVIF encode and decode
- A larger optional cutout model, still downloaded and cached locally
- Signed Windows and macOS application builds
- Polar as a second license provider
- Batch tools, a larger PDF suite, transcription, and a recorder, as Pro features
