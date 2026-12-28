# Cursor Spider RS — MCP Server & Upgrade-Only Rule

Zero-dependency stdio MCP server (`mcp/server.py`) letting any AI agent (Antigravity, Cursor, Claude, etc.) inspect, control, code with, and upgrade `cursor-spider-rs`.

## Upgrade-Only Policy (Enforced via `spider_upgrade_guard`)
Any AI agent modifying this project **may only upgrade it — regressions are NOT allowed**:
- Latest GitHub Actions CI (`cargo test` + `build-std` release) must be **green**.
- Release `.exe` size must stay **≤ 220 KB** (current: ~172 KB).
- Private RAM usage must stay **≤ 12 MB** (current: ~4 MB).
- Do not delete existing features, hotkeys, themes, or tests.

## Available MCP Tools
- `spider_status` — binary size, SHA-256, running PID, RAM, config, and budgets
- `spider_launch` / `spider_stop` — start or stop `CursorSpiderRS.exe`
- `spider_set_config` — update `%APPDATA%\CursorSpiderRS\config.ini`
- `spider_ask` — query connected local Ollama model
- `spider_run_python` — run Python in `~/CursorSpiderWorkspace/spider_task.py` (15 s timeout)
- `spider_upgrade_guard` — check CI + size + RAM before approving any change

## Registration (`mcp_config.json`)
```json
"cursor-spider": {
  "command": "python",
  "args": ["<path-to-repo>/mcp/server.py"]
}
```
