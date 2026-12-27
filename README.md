# cursor-spider-rs

A tiny, native Rust Windows desktop overlay featuring a procedural 8-leg spider built out of arrow cursors.

## Improvements over Python/PyInstaller overlays
- Native Windows binary (~1 MB release build, no bundled Python runtime)
- Pure-Rust software rasterizer with premultiplied per-pixel alpha shadows (zero GPU driver quirks)
- Click-through topmost layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`)
- **System tray icon** with right-click menu: AI mode, theme, size, replay intro, cursor tug toggle (off by default), pause, quit
- **Reproducible CI builds** via GitHub Actions (`.github/workflows/build.yml`)

## Controls
Right-click the **cursor-spider-rs** tray icon, or use global hotkeys:

| Hotkey | Action |
|---|---|
| `Ctrl + Shift + Q` | Quit immediately |
| `Ctrl + Shift + R` | Replay the cursor-swarm assembly right near your mouse |
| `Ctrl + Shift + P` | Pause / Resume spider |
| `Ctrl + Shift + T` | Cycle theme (`Crimson Glitch` / `Win7 White` / `Dark Inverted` / `Matrix Green`) |
| `Ctrl + Shift + A` | Cycle AI (`Pet-Hunter` / `Stalker` / `Ambush` / `Autonomous`) |
| `Ctrl + Shift + H` | Toggle OS Cursor Hijack (OFF by default; releases on sharp mouse tug) |
| `Ctrl + Shift + M` | Mute / Unmute subtle Windows click footsteps |
| `Ctrl + Shift + ↑ / ↓` | Resize spider live |

## Modes
- **Pet-Hunter** — Natural mix: stalks cursor, orbits/inspects, startles on fast flicks, patrols edges
- **Stalker** — Relentlessly hunts your cursor
- **Ambush** — Freezes watching your cursor, then explodes in a fast lunge when it gets close
- **Autonomous** — Roams & patrols screen edges independently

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
