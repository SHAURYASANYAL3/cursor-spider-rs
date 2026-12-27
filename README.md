# cursor-spider-rs

A tiny, native Rust Windows desktop overlay featuring a procedural 8-leg spider built out of arrow cursors.

## Improvements over Python/PyInstaller overlays
- Native Windows binary (~1 MB release build, no bundled Python runtime)
- Pure-Rust software rasterizer with premultiplied per-pixel alpha shadows (zero GPU driver quirks)
- Click-through topmost layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`)
- **System tray icon** with right-click menu: AI mode, theme, size, replay intro, cursor tug toggle (off by default), pause, quit
- **Reproducible CI builds** via GitHub Actions (`.github/workflows/build.yml`)

## Controls
Right-click the **cursor-spider-rs** tray icon, or use hotkeys:
- `Ctrl + Shift + Q` — Quit
- `Ctrl + Shift + R` — Replay swarm assembly intro

## Modes
- **Hunter** — Chases the mouse cursor around the desktop
- **Stalker** — Creeps cautiously behind the cursor from a distance
- **Wander** — Autonomous roaming inside the virtual screen

## Build (GitHub Actions)
Push this folder to a GitHub repo. The workflow runs `cargo test`, builds `CursorSpiderRS.exe`, and uploads it under **Actions → Artifacts** (and attaches it to Releases when you push a `v*` tag).

## Build (local)
```powershell
winget install Rustlang.Rustup
cargo test
cargo build --release
```

## License
MIT
