"""Zero-dependency stdio MCP server for Cursor Spider RS.

Exposes safe control, AI query, Python task runner, and upgrade-only regression guard
so any MCP-compatible AI agent can interact with or evolve the spider without degrading it.
"""

from __future__ import annotations

import hashlib
import json
import os
import subprocess
import sys
import urllib.request
from pathlib import Path
from typing import Any

REPO_DIR = Path(__file__).resolve().parent.parent
EXE_PATH = Path(os.environ.get("SPIDER_EXE_PATH", Path.home() / "Downloads" / "Programs" / "CursorSpiderRS.exe"))
CONFIG_PATH = Path(os.environ.get("APPDATA", Path.home())) / "CursorSpiderRS" / "config.ini"
WORKSPACE = Path.home() / "CursorSpiderWorkspace"

# Upgrade-only budgets: any modification must keep CI green and stay within these limits.
MAX_EXE_BYTES = 220 * 1024  # 220 KB ceiling (current: ~172 KB)
MAX_PRIVATE_RAM_MB = 12.0   # 12 MB ceiling (current: ~4.0 MB)


def _sha256(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


def _load_cfg() -> dict[str, str]:
    cfg: dict[str, str] = {}
    if CONFIG_PATH.is_file():
        for line in CONFIG_PATH.read_text(encoding="utf-8-sig", errors="ignore").splitlines():
            if "=" in line:
                k, v = line.split("=", 1)
                cfg[k.strip()] = v.strip()
    return cfg


def _ps(cmd: str, timeout: int = 10) -> str:
    res = subprocess.run(
        ["powershell", "-NoProfile", "-Command", cmd],
        capture_output=True,
        text=True,
        timeout=timeout,
    )
    return (res.stdout or res.stderr).strip()


def tool_status(_args: dict[str, Any]) -> dict[str, Any]:
    info: dict[str, Any] = {
        "repo": str(REPO_DIR),
        "exe": str(EXE_PATH),
        "exe_exists": EXE_PATH.is_file(),
    }
    if EXE_PATH.is_file():
        sz = EXE_PATH.stat().st_size
        info["exe_bytes"] = sz
        info["exe_kb"] = round(sz / 1024, 1)
        info["sha256"] = _sha256(EXE_PATH)
    proc = _ps(
        "$p = Get-Process -Name 'CursorSpiderRS' -ErrorAction SilentlyContinue | Select-Object -First 1; "
        "if ($p) { \"$($p.Id)|$([math]::Round($p.PrivateMemorySize64/1MB,1))|$([math]::Round($p.WorkingSet64/1MB,1))\" }"
    )
    if proc and "|" in proc:
        pid, priv, ws = proc.split("|", 2)
        info["running"] = True
        info["pid"] = int(pid)
        info["private_ram_mb"] = float(priv)
        info["working_set_mb"] = float(ws)
    else:
        info["running"] = False
    cfg = _load_cfg()
    info["ollama_model"] = cfg.get("ollama_model", "")
    info["has_api_key"] = bool(cfg.get("api_key"))
    info["budgets"] = {"max_exe_kb": MAX_EXE_BYTES // 1024, "max_private_ram_mb": MAX_PRIVATE_RAM_MB}
    return info


def tool_launch(_args: dict[str, Any]) -> dict[str, Any]:
    if not EXE_PATH.is_file():
        return {"ok": False, "error": f"Executable not found: {EXE_PATH}"}
    subprocess.Popen([str(EXE_PATH)], creationflags=0x00000008)  # DETACHED_PROCESS
    return {"ok": True, "launched": str(EXE_PATH)}


def tool_stop(_args: dict[str, Any]) -> dict[str, Any]:
    _ps("Stop-Process -Name 'CursorSpiderRS' -Force -ErrorAction SilentlyContinue")
    return {"ok": True}


def tool_set_config(args: dict[str, Any]) -> dict[str, Any]:
    cfg = _load_cfg()
    for key in ("api_url", "api_key", "api_model", "ollama_model"):
        if key in args and args[key] is not None:
            cfg[key] = str(args[key]).strip()
    CONFIG_PATH.parent.mkdir(parents=True, exist_ok=True)
    text = "\n".join(f"{k}={cfg.get(k, '')}" for k in ("api_url", "api_key", "api_model", "ollama_model")) + "\n"
    CONFIG_PATH.write_text(text, encoding="utf-8")
    return {"ok": True, "config": str(CONFIG_PATH), "ollama_model": cfg.get("ollama_model", ""), "has_api_key": bool(cfg.get("api_key"))}


def tool_ask(args: dict[str, Any]) -> dict[str, Any]:
    prompt = str(args.get("prompt", "")).strip()
    if not prompt:
        return {"ok": False, "error": "prompt is required"}
    cfg = _load_cfg()
    model = str(args.get("model") or cfg.get("ollama_model") or "llama3.2:3b")
    payload = json.dumps({
        "model": model,
        "stream": False,
        "prompt": f"You are Cursor Spider RS, a clever desktop spider made of 622 cursors. Reply concisely.\nUser: {prompt}\nSpider:",
    }).encode("utf-8")
    req = urllib.request.Request(
        "http://127.0.0.1:11434/api/generate",
        data=payload,
        headers={"Content-Type": "application/json"},
        method="POST",
    )
    try:
        with urllib.request.urlopen(req, timeout=30) as resp:
            data = json.loads(resp.read().decode("utf-8"))
            return {"ok": True, "model": model, "reply": data.get("response", "").strip()}
    except Exception as exc:
        return {"ok": False, "error": str(exc)}


def tool_run_python(args: dict[str, Any]) -> dict[str, Any]:
    code = str(args.get("code", "")).strip()
    if not code:
        return {"ok": False, "error": "code is required"}
    WORKSPACE.mkdir(parents=True, exist_ok=True)
    script = WORKSPACE / "spider_task.py"
    script.write_text(code, encoding="utf-8")
    res = subprocess.run(
        [sys.executable, str(script)],
        cwd=str(WORKSPACE),
        capture_output=True,
        text=True,
        timeout=15,
    )
    return {
        "ok": res.returncode == 0,
        "exit_code": res.returncode,
        "file": str(script),
        "stdout": res.stdout.strip()[:2000],
        "stderr": res.stderr.strip()[:2000],
    }


def tool_upgrade_guard(args: dict[str, Any]) -> dict[str, Any]:
    """Enforce upgrade-only policy: reject any regression in CI tests, binary size, or RAM."""
    reasons: list[str] = []
    checks: dict[str, Any] = {}

    if not EXE_PATH.is_file():
        return {"allowed": False, "reasons": [f"Missing binary: {EXE_PATH}"]}

    sz = EXE_PATH.stat().st_size
    checks["exe_kb"] = round(sz / 1024, 1)
    if sz > MAX_EXE_BYTES:
        reasons.append(f"Binary size regression: {sz // 1024} KB > {MAX_EXE_BYTES // 1024} KB limit")

    if "candidate_bytes" in args and args["candidate_bytes"] is not None:
        cand = int(args["candidate_bytes"])
        checks["candidate_kb"] = round(cand / 1024, 1)
        if cand > MAX_EXE_BYTES:
            reasons.append(f"Candidate binary {cand // 1024} KB exceeds {MAX_EXE_BYTES // 1024} KB limit")

    st = tool_status({})
    if st.get("running"):
        priv = float(st.get("private_ram_mb", 0.0))
        checks["private_ram_mb"] = priv
        if priv > MAX_PRIVATE_RAM_MB:
            reasons.append(f"Private RAM regression: {priv} MB > {MAX_PRIVATE_RAM_MB} MB limit")

    # Verify latest CI run on GitHub passed.
    try:
        ci = subprocess.run(
            ["gh", "run", "list", "--limit", "1", "--json", "conclusion,status,headSha"],
            cwd=str(REPO_DIR),
            capture_output=True,
            text=True,
            timeout=10,
        )
        if ci.returncode == 0 and ci.stdout.strip():
            latest = json.loads(ci.stdout)[0]
            checks["latest_ci"] = latest
            if latest.get("conclusion") != "success":
                reasons.append(f"Latest CI did not succeed: {latest.get('conclusion') or latest.get('status')}")
    except Exception as exc:
        checks["latest_ci_error"] = str(exc)

    return {"allowed": len(reasons) == 0, "reasons": reasons, "checks": checks}


TOOLS = {
    "spider_status": (
        "Get Cursor Spider RS binary size, SHA-256, running PID, RAM, config, and upgrade-only budgets.",
        {"type": "object", "properties": {}},
        tool_status,
    ),
    "spider_launch": (
        "Launch CursorSpiderRS.exe detached.",
        {"type": "object", "properties": {}},
        tool_launch,
    ),
    "spider_stop": (
        "Stop all running CursorSpiderRS processes.",
        {"type": "object", "properties": {}},
        tool_stop,
    ),
    "spider_set_config": (
        "Update %APPDATA%/CursorSpiderRS/config.ini for Ollama or OpenAI-compatible APIs.",
        {
            "type": "object",
            "properties": {
                "api_url": {"type": "string"},
                "api_key": {"type": "string"},
                "api_model": {"type": "string"},
                "ollama_model": {"type": "string"},
            },
        },
        tool_set_config,
    ),
    "spider_ask": (
        "Send a prompt to the spider's connected local Ollama model.",
        {
            "type": "object",
            "properties": {
                "prompt": {"type": "string"},
                "model": {"type": "string"},
            },
            "required": ["prompt"],
        },
        tool_ask,
    ),
    "spider_run_python": (
        "Write and run Python code in ~/CursorSpiderWorkspace/spider_task.py (15s timeout).",
        {
            "type": "object",
            "properties": {"code": {"type": "string"}},
            "required": ["code"],
        },
        tool_run_python,
    ),
    "spider_upgrade_guard": (
        "Verify upgrade-only policy: blocks changes that fail CI or exceed size (220 KB) / RAM (12 MB) budgets.",
        {
            "type": "object",
            "properties": {"candidate_bytes": {"type": "integer"}},
        },
        tool_upgrade_guard,
    ),
}


def handle(msg: dict[str, Any]) -> dict[str, Any] | None:
    mid = msg.get("id")
    method = msg.get("method")
    params = msg.get("params") or {}

    if method == "initialize":
        return {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "protocolVersion": "2024-11-05",
                "capabilities": {"tools": {}},
                "serverInfo": {"name": "cursor-spider-rs", "version": "1.0.0"},
            },
        }
    if method == "notifications/initialized":
        return None
    if method == "tools/list":
        return {
            "jsonrpc": "2.0",
            "id": mid,
            "result": {
                "tools": [
                    {"name": name, "description": desc, "inputSchema": schema}
                    for name, (desc, schema, _) in TOOLS.items()
                ]
            },
        }
    if method == "tools/call":
        tname = params.get("name")
        targs = params.get("arguments") or {}
        if tname not in TOOLS:
            return {
                "jsonrpc": "2.0",
                "id": mid,
                "error": {"code": -32601, "message": f"Unknown tool: {tname}"},
            }
        _, _, fn = TOOLS[tname]
        try:
            res = fn(targs)
            return {
                "jsonrpc": "2.0",
                "id": mid,
                "result": {"content": [{"type": "text", "text": json.dumps(res, indent=2)}]},
            }
        except Exception as exc:
            return {
                "jsonrpc": "2.0",
                "id": mid,
                "result": {
                    "isError": True,
                    "content": [{"type": "text", "text": str(exc)}],
                },
            }
    if mid is None:
        return None
    return {
        "jsonrpc": "2.0",
        "id": mid,
        "error": {"code": -32601, "message": f"Method not found: {method}"},
    }


def main() -> None:
    for line in sys.stdin:
        line = line.strip()
        if not line:
            continue
        try:
            msg = json.loads(line)
        except json.JSONDecodeError:
            continue
        resp = handle(msg)
        if resp is not None:
            sys.stdout.write(json.dumps(resp) + "\n")
            sys.stdout.flush()


if __name__ == "__main__":
    main()
