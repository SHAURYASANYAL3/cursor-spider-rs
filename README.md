# cursor-spider-rs

A **172 KB** native Rust Windows desktop overlay: a **614-cursor** brutal arachnid swarm with 2-bone IK legs, snapping crimson scythe fangs, 8 pulsing eyes, silk draglines, sprint afterimages, and 4 AI modes.

## Benchmarks (614 live cursors, 12-core Windows 11)
| Metric | Before (float blitter) | After (zero-copy + 16.16 FP) |
|---|---:|---:|
| **Release `.exe` size** | `172.5 KB` | **`140.0 KB`** *(vs. `33.5 MB` PyInstaller)* |
| **Private RAM** | `11.3 MB` | **`3.7 MB`** *(–67%)* |
| **CPU (total / 1 core)** | `8.4%` / `100.3%` | **`1.8%` / `21.3%`** *(–79%)* |

## Highlights
- **614 live cursors:** 240 spiked body cursors, 8×40 serrated Bezier IK legs, 16 leg thorn spines, 16 snapping scythe fangs, 14 scurrying strays, and 8 pulsing eyes
- **Zero-copy Win32 DIB renderer** with 64px-quantized buffer reuse and a 16.16 fixed-point integer sprite blitter
- **Silk draglines & sprint afterimages** during stalking, cursor hijack, and `Ambush` lunges
- **System tray icon** with right-click menu + all 8 global hotkeys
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
| `Ctrl + Shift + G` | Talk to the spider (AI + Windows TTS voice) |
| `Ctrl + Shift + ↑ / ↓` | Resize spider live |

## AI Voice / TTS (`src/ai.rs`)
Press `Ctrl + Shift + G` (or right-click tray → **Talk to Spider**) to type a message:
- **OpenAI-compatible API** (optional): set `SPIDER_AI_KEY` (and optional `SPIDER_AI_URL`, `SPIDER_AI_MODEL`) in your environment. Works with OpenAI, Gemini OpenAI-compat, Groq, OpenRouter, LM Studio, etc.
- **Local Ollama** (default when running): `http://127.0.0.1:11434/api/generate` (model: `llama3.2` or `SPIDER_OLLAMA_MODEL`).
- **Offline fallback**: speaks built-in creepy lines via Windows `System.Speech` TTS so voice always works immediately.

Enabling Chaos Mode (`Ctrl + Shift + Alt + X`) also triggers a spoken taunt in a slower, deeper voice.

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
All Rights Reserved — see [LICENSE](LICENSE). Viewing, issues, and pull requests are welcome; copying or redistribution requires written permission.
