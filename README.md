# OneKit

One lightweight, private desktop app for the jobs that should not need an account.

Background removal, image conversion, notes, tasks, PDFs, QR codes, and a few developer utilities. Everything runs on your computer. There is no sign-in and no telemetry.

![OneKit home](docs/images/home.png)

## Install on Windows

The installer Ali can run is the NSIS setup executable. It does not need administrator rights. It installs for the current user, adds a Desktop shortcut and a Start menu shortcut, and includes the OneKit icon.

1. Download `OneKit_0.1.0_x64-setup.exe` from the **onekit-windows-installer** artifact on the pull request's Windows installer check, or from the GitHub release after `v0.1.0` is tagged.
2. Windows SmartScreen will warn because the build is unsigned. Choose **More info**, then **Run anyway**.
3. Step through the installer. Leave the desktop shortcut checked. A per-user install does not show a UAC prompt.
4. Launch **OneKit** from the Desktop shortcut or from the Start menu.

If WebView2 is missing (unusual on Windows 10 from April 2018 onward, and on Windows 11), the installer downloads Microsoft's per-user bootstrapper silently. No separate runtime install is required.

An MSI is produced beside the `.exe`. The NSIS installer is the one that stays per-user. The MSI follows WiX's usual per-machine layout and may ask for administrator rights.

### After this pull request is merged

The release workflow publishes installers when a tag is pushed. `v0.*` tags are marked as pre-releases:

```bash
git checkout main
git pull
git tag v0.1.0
git push origin v0.1.0
```

That attaches the Windows NSIS and MSI installers, a macOS dmg, and Linux deb and AppImage builds to the GitHub release.

You can also run the Windows installer job without merging: the CI workflow has a **Run workflow** button (`workflow_dispatch`), and it runs on every pull request. The artifact name is `onekit-windows-installer`.

## What it does

- **Cutout.** Offline background removal with U²-Net-p. The 4.4 MB model downloads once, with a progress bar, and is cached after a checksum check. A before/after slider and a transparent PNG export.
- **Convert.** PNG, JPEG, WebP, BMP, GIF, and ICO. Batch drop, resize, JPEG/WebP quality, and EXIF stripped by re-encoding.
- **Notes.** Markdown notebook in SQLite. Folders, tags, search, pin, autosave, live preview.
- **Tasks.** Due dates, priorities, projects, a today view, and a list or board. The board moves cards with the pointer.
- **PDF.** Merge, split by page range (`1-3,5` or `each`), and images to PDF (A4, Letter, or match the image).
- **QR.** Draw a code or read one from a picture.
- **Utilities.** JSON format and minify, Base64, URL encode, MD5/SHA-1/SHA-256/SHA-512 (text or file), UUID v4 and v7, timestamps.
- **Color and units.** Hex, RGB, HSL, and OKLCH, plus a palette sampled from an image. Length, mass, temperature, data, and time.
- **Focus.** A local Pomodoro timer kept in this window.

Ctrl K opens the command palette. Ctrl 1 through 9 and Ctrl 0 switch tools. Ctrl Shift D toggles the theme.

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

On Linux the webview needs `libwebkit2gtk-4.1-dev`, `libgtk-3-dev`, `libayatana-appindicator3-dev`, `librsvg2-dev`, and `patchelf`. Windows and macOS use the system webview. The first release build also downloads the ONNX Runtime library that `ort` links against.

## Architecture

The interface is React, TypeScript, and Tailwind, bundled by Vite. Tauri 2 hosts it. Each tool is a Rust command under `src-tauri/src/tools`. Notes and tasks live in a SQLite file in the app data directory. Image, PDF, and hash work is synchronous on Tauri's blocking pool so a bad file returns an error instead of freezing the window. Library panics in those paths are caught and shown as a message.

The background model is not in the repository. On first cutout, OneKit downloads `u2netp.onnx` from the rembg release, checks SHA-256 `309c8469258dda742793dce0ebea8e6dd393174f89934733ecc8b14c76f4ddd8`, and stores it under the app data directory. ONNX Runtime telemetry is turned off.

The Windows NSIS script uses Tauri's per-user install mode. A hook in `src-tauri/windows/hooks.nsh` creates the Desktop shortcut during install, including silent installs. Tauri creates the Start menu shortcut itself.

## Limits in 0.1.0

- U²-Net-p is a small model. Fine hair, glass, and busy backgrounds are softer than a large model such as BiRefNet. The weights are the rembg conversion of U²-Net (Apache-2.0 code; the onnx file is from the MIT rembg project). RMBG is not used.
- AVIF is not in this build. PNG, JPEG, WebP, BMP, GIF, and ICO are.
- GIF export keeps the first frame. ICO is padded to a square up to 256 px.
- WebP below 100 is lossy. WebP at 100 is lossless. JPEG uses the quality slider. Other formats ignore it. Re-encoding strips EXIF.
- Images are limited to 80 MB and 40 megapixels. PDFs are limited to 150 MB. Encrypted PDFs are refused.
- The installers are unsigned, so Windows SmartScreen and macOS Gatekeeper will warn.
- Clipboard history is not in this version.

## License

MIT, Copyright (c) 2026 Mohamed Ali Saboundji. Third-party crates, fonts, and the background model are credited in [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

## Roadmap

- AVIF encode and decode
- A larger optional cutout model, still downloaded and cached locally
- Clipboard history
- Signed Windows and macOS builds
