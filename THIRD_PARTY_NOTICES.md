# Third-party notices

OneKit is MIT licensed. The tools below are shipped as dependencies, not copied into this repository. Their licenses stay with their authors.

## Background model

The cutout tool downloads [U²-Net-p](https://github.com/xuebinqin/U-2-Net) on first use (about 4.4 MB) from the rembg release archive and checks it against a pinned SHA-256. The weights are not vendored in this repository.

- U²-Net: Xuebin Qin et al. The paper code is Apache-2.0. See https://github.com/xuebinqin/U-2-Net
- The `u2netp.onnx` file used here is the conversion published by [rembg](https://github.com/danielgatis/rembg) (MIT).
- This build does not use RMBG or other models with a non-commercial license.

## Runtime

- [Tauri](https://tauri.app) 2 — Apache-2.0 OR MIT
- [ONNX Runtime](https://onnxruntime.ai) via the `ort` crate — MIT
- WebView2 on Windows, WebKitGTK on Linux, WKWebView on macOS — platform components, installed or already present
- SQLite via `rusqlite` (bundled) — Public Domain
- `image`, `image-webp`, `lopdf`, `qrcode`, `rqrr`, `serde`, `tokio`, `reqwest` — MIT or Apache-2.0, as published on crates.io
- `arboard` for the clipboard, `xcap` for screen capture — MIT or Apache-2.0
- Tauri plugins `global-shortcut`, `autostart`, and `notification` — Apache-2.0 OR MIT

## Interface

- Outfit and Fraunces variable fonts, IBM Plex Mono — SIL Open Font License, via Fontsource
- Lucide icons — ISC
