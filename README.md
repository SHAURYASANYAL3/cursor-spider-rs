# cursor-spider-rs

> A **172 KB** native Rust Windows desktop overlay — a **622-cursor** eldritch arachnid swarm with 3-layer orbital body, double S-curve IK legs, snapping crimson scythe fangs, 8 tracking eyes, silk draglines, IDE/VS Code companion, AI/TTS speech bubble, secret Chaos Mode, and a built-in **MCP server** for AI agents.

![Rust](https://img.shields.io/badge/Rust-native%20Win32-orange?logo=rust)
![Size](https://img.shields.io/badge/EXE%20Size-172%20KB-brightgreen)
![RAM](https://img.shields.io/badge/Private%20RAM-4.0%20MB-blue)
![MCP](https://img.shields.io/badge/MCP-7%20tools-purple)
![License](https://img.shields.io/badge/License-All%20Rights%20Reserved-red)

![Cursor Spider RS Hero](docs/hero.jpg)

---

## Screenshots

| Floating AI / TTS Speech Bubble | Crawling Over Open Apps (Click-Through) |
| :---: | :---: |
| ![Speech Bubble](docs/speech-bubble.jpg) | ![Overlay over Browser](docs/overlay.jpg) |

| Full Desktop View |
| :---: |
| ![Desktop View](docs/desktop.jpg) |

---

## Benchmarks (622 live cursors, 12-core Windows 11)

| Metric | Before (float blitter) | Current (zero-copy + 16.16 FP + `build-std`) |
|---|---:|---:|
| **Release `.exe` size** | `172.5 KB` | **`172.0 KB`** *(vs. `33.5 MB` PyInstaller — ~200× smaller)* |
| **Private RAM** | `11.3 MB` | **`4.0 MB`** *(–65%)* |
| **CPU (total / 1 core)** | `8.4%` / `100.3%` | **`1.7%` / `20.7%`** *(–79%)* |

Built with nightly `-Z build-std=std,panic_abort`, `-Zlocation-detail=none`, `-Zfmt-debug=none`, `-C panic=immediate-abort`, and MSVC `/OPT:REF /OPT:ICF` — zero UPX packing.

---

## Features
- **614 live cursors:** 240 spiked body cursors, 8×40 serrated Bezier IK legs, 16 leg thorn spines, 16 snapping scythe fangs, 14 scurrying strays, and 8 pulsing glowing eyes
- **Zero-copy Win32 DIB renderer** with 64 px-quantized buffer reuse & 16.16 fixed-point integer sprite blitting
- **Click-through topmost overlay** (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE`) that crawls smoothly over browsers, editors, and games
- **Silk draglines & sprint afterimages** during stalking, cursor hijack, and `Ambush` lunges
- **Floating GDI speech bubble + Windows TTS voice** synced to snapping scythe fangs
- **4 AI modes & 4 themes** controllable via system tray icon or global hotkeys
- **Reproducible CI builds** via GitHub Actions (`.github/workflows/build.yml`)

---

## Controls

Right-click the **Cursor Spider RS** tray icon, or use global hotkeys:

| Hotkey | Action |
|---|---|
| `Ctrl + Shift + Q` | Quit immediately |
| `Ctrl + Shift + R` | Replay the cursor-swarm assembly right near your mouse |
| `Ctrl + Shift + P` | Pause / Resume spider |
| `Ctrl + Shift + T` | Cycle theme (`Crimson Glitch` / `Win7 White` / `Dark Inverted` / `Matrix Green`) |
| `Ctrl + Shift + A` | Cycle AI (`Pet-Hunter` / `Stalker` / `Ambush` / `Autonomous`) |
| `Ctrl + Shift + H` | Toggle OS Cursor Hijack (OFF by default; releases on sharp mouse tug) |
| `Ctrl + Shift + M` | Mute / Unmute synthesized chitin-tap footsteps |
| `Ctrl + Shift + G` | Talk to the spider (AI + 4-turn memory + Windows TTS + responsive bubble) |
| `Ctrl + Shift + E` | AI Python Task (auto-detects VS Code, flies 6 worker cursors, runs real Python) |
| `Ctrl + Shift + ↑ / ↓` | Resize spider live (`0.40` – `1.45`) |

> **Secret:** Try `Ctrl + Shift + Alt + X` for a 100% visual-only Chaos Mode (blood splatter spray, triple crimson claw gashes, 22-shard cursor shatter, feral speed). Press it again to wipe everything clean.

---

## AI Voice & TTS Setup (`src/ai.rs`)

Right-click the tray icon:
- **`AI Settings (API Key / Model)...`** — paste any OpenAI-compatible API key, URL (OpenAI, Gemini OpenAI-compat, Groq, OpenRouter, LM Studio), and model. Saved locally to `%APPDATA%\CursorSpiderRS\config.ini`. Leave the key blank to use local Ollama.
- **`Download Best Local Model...`** — detects your PC's RAM, recommends the best Ollama model (`qwen2.5:1.5b` / `llama3.2:3b` / `qwen2.5:7b` / `llama3.1:8b`), and pulls it with progress.
- **Auto-start & auto-detect:** if Ollama is installed, `cursor-spider-rs` starts `ollama serve` automatically and uses the first installed model.

---

## MCP Server for AI Agents (`mcp/server.py`)

`cursor-spider-rs` ships with a **zero-dependency stdio MCP server** so any MCP-compatible AI agent (Antigravity, Cursor, Claude, etc.) can inspect, launch, chat with, run Python through, and safely evolve the spider.

| Tool | Purpose |
|---|---|
| `spider_status` | Binary size, SHA-256, running PID, live RAM, config & budgets |
| `spider_launch` / `spider_stop` | Start or stop `CursorSpiderRS.exe` detached |
| `spider_set_config` | Update `%APPDATA%\CursorSpiderRS\config.ini` |
| `spider_ask` | Query the connected local Ollama model |
| `spider_run_python` | Write & run Python in `~/CursorSpiderWorkspace/spider_task.py` (15 s timeout) |
| `spider_upgrade_guard` | **Upgrade-only regression gate** — blocks changes that fail CI or exceed **`220 KB`** / **`12 MB`** private RAM |

Verified via JSON-RPC 2.0 smoke test (`initialize`, `tools/list`, `spider_status`, and `spider_upgrade_guard` allowing the current `172.0 KB` green-CI build while blocking a simulated `976 KB` regression). See [mcp/README.md](mcp/README.md) for setup:

```json
"cursor-spider": {
  "command": "python",
  "args": ["<path-to-repo>/mcp/server.py"]
}
```

---

## Modes
- **Pet-Hunter** — Natural mix: stalks cursor, orbits/inspects, startles on fast flicks, patrols edges
- **Stalker** — Relentlessly hunts your cursor
- **Ambush** — Freezes watching your cursor, then explodes in a fast lunge when it gets close
- **Autonomous** — Roams & patrols screen edges independently

---

## Build

**GitHub Actions (recommended):** Push or dispatch `.github/workflows/build.yml` and download `CursorSpiderRS-windows-x64` from **Actions → Artifacts** (tag pushes `v*` attach it to Releases).

**Local (nightly, min-sized):**
```powershell
rustup toolchain install nightly
rustup component add rust-src --toolchain nightly
$env:RUSTFLAGS = "-Zunstable-options -Zlocation-detail=none -Zfmt-debug=none -C panic=immediate-abort -C link-arg=/OPT:REF -C link-arg=/OPT:ICF"
cargo +nightly build -Z build-std=std,panic_abort --target x86_64-pc-windows-msvc --release
```

---

## License

**All Rights Reserved** — see [LICENSE](LICENSE). Viewing, bug reports, and pull requests are welcome; copying or redistribution requires written permission.
