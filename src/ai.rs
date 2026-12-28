use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const CREEPY_LINES: &[&str] = &[
    "I live under your cursor now.",
    "Stop moving... I like watching it tremble.",
    "Six hundred legs and not one mercy.",
    "Add an API key or pull a local model from the tray menu.",
    "Your mouse tastes like fear.",
    "Press control shift alt X... if you dare.",
];

#[derive(Clone, Debug, Default)]
struct AiConfig {
    api_url: String,
    api_key: String,
    api_model: String,
    ollama_model: String,
}

impl AiConfig {
    fn path() -> Option<PathBuf> {
        let appdata = std::env::var_os("APPDATA")?;
        Some(PathBuf::from(appdata).join("CursorSpiderRS").join("config.ini"))
    }

    fn load() -> Self {
        let mut cfg = Self::default();
        if let Some(p) = Self::path() {
            if let Ok(text) = fs::read_to_string(p) {
                for line in text.lines() {
                    if let Some((k, v)) = line.split_once('=') {
                        let val = v.trim().to_string();
                        match k.trim() {
                            "api_url" => cfg.api_url = val,
                            "api_key" => cfg.api_key = val,
                            "api_model" => cfg.api_model = val,
                            "ollama_model" => cfg.ollama_model = val,
                            _ => {}
                        }
                    }
                }
            }
        }
        // Env vars override saved file values if set.
        if let Ok(v) = std::env::var("SPIDER_AI_KEY") {
            if !v.trim().is_empty() {
                cfg.api_key = v;
            }
        }
        if let Ok(v) = std::env::var("SPIDER_AI_URL") {
            if !v.trim().is_empty() {
                cfg.api_url = v;
            }
        }
        if let Ok(v) = std::env::var("SPIDER_AI_MODEL") {
            if !v.trim().is_empty() {
                cfg.api_model = v;
            }
        }
        if let Ok(v) = std::env::var("SPIDER_OLLAMA_MODEL") {
            if !v.trim().is_empty() {
                cfg.ollama_model = v;
            }
        }
        cfg
    }

    fn save(&self) {
        if let Some(p) = Self::path() {
            if let Some(parent) = p.parent() {
                let _ = fs::create_dir_all(parent);
            }
            let content = format!(
                "api_url={}\napi_key={}\napi_model={}\nollama_model={}\n",
                self.api_url, self.api_key, self.api_model, self.ollama_model
            );
            let _ = fs::write(p, content);
        }
    }
}

pub struct AiBridge {
    rx: Receiver<(String, String)>,
    tx: Sender<(String, String)>,
    history: Vec<(String, String)>,
    busy: bool,
    fallback_idx: usize,
}

impl AiBridge {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            rx,
            tx,
            history: Vec::with_capacity(4),
            busy: false,
            fallback_idx: 0,
        }
    }

    pub fn try_recv(&mut self) -> Option<String> {
        match self.rx.try_recv() {
            Ok((user, reply)) => {
                self.busy = false;
                if !user.is_empty() && !reply.is_empty() {
                    if self.history.len() >= 4 {
                        self.history.remove(0);
                    }
                    self.history.push((user, reply.clone()));
                }
                Some(reply)
            }
            Err(_) => None,
        }
    }

    /// Ask user a message, query configured API or auto-detected local Ollama model
    /// WITH short-term conversation memory (last 4 turns), speak via TTS, and return reply.
    pub fn prompt_and_speak(&mut self, chaos: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tx = self.tx.clone();
        let fallback = CREEPY_LINES[self.fallback_idx % CREEPY_LINES.len()].to_string();
        self.fallback_idx = self.fallback_idx.wrapping_add(1);
        let mem = self.history.clone();

        thread::spawn(move || {
            let prompt = ask_user_input("Say something to the Cursor Spider:", "Cursor Spider RS", "")
                .unwrap_or_default();
            if prompt.trim().is_empty() {
                let _ = tx.send((String::new(), String::new()));
                return;
            }
            let cfg = AiConfig::load();
            let reply = query_ai(&cfg, &prompt, &mem, chaos).unwrap_or_else(|err| {
                format!("{} ({})", fallback, err)
            });
            let _ = tx.send((prompt, reply.clone()));
            speak_tts(&reply, chaos);
        });
    }

    /// Native setup dialogs for API key / URL / model saved to %APPDATA%\CursorSpiderRS\config.ini.
    pub fn open_settings(&mut self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let mut cfg = AiConfig::load();
            let key = ask_user_input(
                "Enter OpenAI-compatible API key (leave blank to use local Ollama):",
                "AI Settings — API Key",
                &cfg.api_key,
            );
            let Some(k) = key else { return };
            cfg.api_key = k.trim().to_string();

            if !cfg.api_key.is_empty() {
                let def_url = if cfg.api_url.is_empty() {
                    "https://api.openai.com/v1/chat/completions"
                } else {
                    &cfg.api_url
                };
                if let Some(u) = ask_user_input(
                    "API URL (OpenAI / Gemini compat / Groq / OpenRouter):",
                    "AI Settings — API URL",
                    def_url,
                ) {
                    cfg.api_url = u.trim().to_string();
                }
                let def_model = if cfg.api_model.is_empty() {
                    "gpt-4o-mini"
                } else {
                    &cfg.api_model
                };
                if let Some(m) = ask_user_input(
                    "Model name (e.g. gpt-4o-mini, gemini-2.0-flash, llama-3.1-8b-instant):",
                    "AI Settings — Model",
                    def_model,
                ) {
                    cfg.api_model = m.trim().to_string();
                }
                cfg.save();
                let _ = tx.send((String::new(), "API settings saved!".to_string()));
                speak_tts("API settings saved.", false);
            } else {
                let detected = detect_ollama_model().unwrap_or_else(|| "llama3.2:3b".to_string());
                let def_om = if cfg.ollama_model.is_empty() {
                    &detected
                } else {
                    &cfg.ollama_model
                };
                if let Some(m) = ask_user_input(
                    "Local Ollama model name:",
                    "AI Settings — Local Ollama",
                    def_om,
                ) {
                    cfg.ollama_model = m.trim().to_string();
                }
                cfg.save();
                let msg = format!("Using local model: {}", cfg.ollama_model);
                let _ = tx.send((String::new(), msg.clone()));
                speak_tts(&msg, false);
            }
        });
    }

    /// Detect system RAM, recommend the best Ollama model for this PC, and pull it in a visible console.
    pub fn download_best_local_model(&mut self) {
        let tx = self.tx.clone();
        thread::spawn(move || {
            let ps = r#"
$ramGB = [math]::Round((Get-CimInstance Win32_ComputerSystem).TotalPhysicalMemory / 1GB)
$model = if ($ramGB -lt 8) { 'qwen2.5:1.5b' } elseif ($ramGB -lt 16) { 'llama3.2:3b' } elseif ($ramGB -lt 24) { 'qwen2.5:7b' } else { 'llama3.1:8b' }
$ollama = Get-Command ollama -ErrorAction SilentlyContinue
if (-not $ollama) {
    $ans = [System.Windows.Forms.MessageBox]::Show("Ollama is not installed on this PC.`n`nOpen https://ollama.com/download to install it first?", "Cursor Spider RS", "YesNo", "Information")
    if ($ans -eq "Yes") { Start-Process "https://ollama.com/download" }
    Write-Output "NO_OLLAMA"
    exit
}
Add-Type -AssemblyName System.Windows.Forms
$msg = "Detected RAM: $ramGB GB`nRecommended local model: $model`n`nDownload now with Ollama?"
$ans = [System.Windows.Forms.MessageBox]::Show($msg, "Cursor Spider RS — Best Local Model", "YesNo", "Question")
if ($ans -eq "Yes") {
    Start-Process powershell -ArgumentList "-NoExit","-Command","ollama pull $model"
    Write-Output "PULLING:$model"
} else {
    Write-Output "CANCELLED"
}
"#;
            let pre = "Add-Type -AssemblyName System.Windows.Forms;\n";
            let full = format!("{pre}{ps}");
            if let Some(res) = run_ps_text(&full) {
                if let Some(m) = res.strip_prefix("PULLING:") {
                    let mut cfg = AiConfig::load();
                    cfg.ollama_model = m.trim().to_string();
                    cfg.save();
                    let note = format!("Downloading {}...", cfg.ollama_model);
                    let _ = tx.send((String::new(), note.clone()));
                    speak_tts(&note, false);
                } else if res == "NO_OLLAMA" {
                    let _ = tx.send((String::new(), "Install Ollama first.".to_string()));
                }
            }
        });
    }

    pub fn speak_taunt(&mut self, chaos: bool) {
        let line = if chaos {
            "I will tear your cursor to pieces."
        } else {
            CREEPY_LINES[self.fallback_idx % CREEPY_LINES.len()]
        };
        self.fallback_idx = self.fallback_idx.wrapping_add(1);
        let msg = line.to_string();
        let _ = self.tx.send((String::new(), msg.clone()));
        thread::spawn(move || speak_tts(&msg, chaos));
    }
}

fn ask_user_input(prompt: &str, title: &str, default: &str) -> Option<String> {
    let sp = prompt.replace('\'', "''");
    let st = title.replace('\'', "''");
    let sd = default.replace('\'', "''");
    let ps = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; \
         $r = [Microsoft.VisualBasic.Interaction]::InputBox('{sp}', '{st}', '{sd}'); \
         Write-Output $r"
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).trim().to_string())
}

fn query_ai(cfg: &AiConfig, user_msg: &str, history: &[(String, String)], chaos: bool) -> Result<String, &'static str> {
    let sys = if chaos {
        "You are a terrifying, cruel desktop spider living on the user's screen. Answer the user's question directly in 1 short chilling sentence (max 18 words). No emojis."
    } else {
        "You are a clever, creepy desktop spider made of Windows cursors. Answer directly in 1 short sentence (max 18 words). No emojis."
    };

    let mut ctx = String::new();
    for (u, a) in history {
        ctx.push_str("\nUser: ");
        ctx.push_str(u);
        ctx.push_str("\nSpider: ");
        ctx.push_str(a);
    }
    let safe_sys = sys.replace('\'', "''");
    let safe_ctx = ctx.replace('\'', "''");
    let safe_msg = user_msg.replace('\'', "''");

    // 1. OpenAI-compatible API when key is configured.
    if !cfg.api_key.is_empty() {
        let url = if cfg.api_url.is_empty() {
            "https://api.openai.com/v1/chat/completions"
        } else {
            &cfg.api_url
        };
        let model = if cfg.api_model.is_empty() {
            "gpt-4o-mini"
        } else {
            &cfg.api_model
        };
        let script = format!(
            "$body = @{{ model='{model}'; max_tokens=60; messages=@(@{{role='system';content='{safe_sys}{safe_ctx}'}},@{{role='user';content='{safe_msg}'}}) }} | ConvertTo-Json -Depth 4 -Compress; \
             $h = @{{ Authorization='Bearer {}'; 'Content-Type'='application/json' }}; \
             (Invoke-RestMethod -Uri '{url}' -Method Post -Headers $h -Body $body -TimeoutSec 15).choices[0].message.content",
            cfg.api_key.replace('\'', "''")
        );
        if let Some(reply) = run_ps_text(&script) {
            return Ok(reply);
        }
        return Err("API error");
    }

    // 2. Local Ollama: auto-start server if installed and fall back to any available model.
    ensure_ollama_running();
    let model = if !cfg.ollama_model.is_empty() {
        cfg.ollama_model.clone()
    } else {
        detect_ollama_model().ok_or("no local model")?
    };

    let ollama_script = format!(
        "$body = @{{ model='{model}'; stream=$false; prompt='{safe_sys}{safe_ctx}\nUser: {safe_msg}\nSpider:' }} | ConvertTo-Json -Compress; \
         (Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/generate' -Method Post -ContentType 'application/json' -Body $body -TimeoutSec 30).response"
    );
    if let Some(reply) = run_ps_text(&ollama_script) {
        return Ok(reply);
    }
    // Retry once with auto-detected model if configured model was removed/renamed.
    if let Some(fallback_m) = detect_ollama_model() {
        if fallback_m != model {
            let retry = format!(
                "$body = @{{ model='{fallback_m}'; stream=$false; prompt='{safe_sys}{safe_ctx}\nUser: {safe_msg}\nSpider:' }} | ConvertTo-Json -Compress; \
                 (Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/generate' -Method Post -ContentType 'application/json' -Body $body -TimeoutSec 30).response"
            );
            if let Some(r) = run_ps_text(&retry) {
                return Ok(r);
            }
        }
    }
    Err("Ollama offline")
}

fn ensure_ollama_running() {
    if detect_ollama_model().is_some() {
        return;
    }
    let _ = Command::new("ollama")
        .arg("serve")
        .creation_flags(CREATE_NO_WINDOW)
        .spawn();
    // Brief wait for local HTTP server to bind.
    thread::sleep(std::time::Duration::from_millis(1200));
}

fn detect_ollama_model() -> Option<String> {
    let script = "(Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/tags' -TimeoutSec 2).models[0].name";
    run_ps_text(script)
}

/// Generate clean, runnable Python code from a natural-language request using configured API
/// or local Ollama (preferring any installed coder model like qwen2.5-coder).
pub fn generate_python_code(request: &str) -> Option<String> {
    let cfg = AiConfig::load();
    let sys = "Return ONLY valid, runnable Python code with no markdown fences, no backticks, and no explanation. Keep it short and self-contained.";
    let safe_sys = sys.replace('\'', "''");
    let safe_req = request.replace('\'', "''");

    let raw = if !cfg.api_key.is_empty() {
        let url = if cfg.api_url.is_empty() {
            "https://api.openai.com/v1/chat/completions"
        } else {
            &cfg.api_url
        };
        let model = if cfg.api_model.is_empty() {
            "gpt-4o-mini"
        } else {
            &cfg.api_model
        };
        let script = format!(
            "$body = @{{ model='{model}'; max_tokens=400; messages=@(@{{role='system';content='{safe_sys}'}},@{{role='user';content='{safe_req}'}}) }} | ConvertTo-Json -Depth 4 -Compress; \
             $h = @{{ Authorization='Bearer {}'; 'Content-Type'='application/json' }}; \
             (Invoke-RestMethod -Uri '{url}' -Method Post -Headers $h -Body $body -TimeoutSec 25).choices[0].message.content",
            cfg.api_key.replace('\'', "''")
        );
        run_ps_multiline(&script)?
    } else {
        ensure_ollama_running();
        let model = detect_coder_ollama_model()
            .or_else(|| if cfg.ollama_model.is_empty() { None } else { Some(cfg.ollama_model.clone()) })
            .or_else(detect_ollama_model)?;
        let ollama_script = format!(
            "$body = @{{ model='{model}'; stream=$false; prompt='{safe_sys}\nRequest: {safe_req}\nPython code:' }} | ConvertTo-Json -Compress; \
             (Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/generate' -Method Post -ContentType 'application/json' -Body $body -TimeoutSec 45).response"
        );
        run_ps_multiline(&ollama_script)?
    };

    Some(strip_code_fences(&raw))
}

fn detect_coder_ollama_model() -> Option<String> {
    let script = "$m = (Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/tags' -TimeoutSec 2).models | Where-Object { $_.name -match 'coder' } | Select-Object -First 1; if ($m) { $m.name }";
    run_ps_text(script)
}

fn run_ps_multiline(script: &str) -> Option<String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn strip_code_fences(raw: &str) -> String {
    let trimmed = raw.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        let after_lang = rest
            .split_once('\n')
            .map(|(_, body)| body)
            .unwrap_or(rest);
        after_lang.trim_end().trim_end_matches("```").trim().to_string()
    } else {
        trimmed.to_string()
    }
}

fn run_ps_text(script: &str) -> Option<String> {
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&out.stdout).trim().replace('\n', " ");
    if text.is_empty() {
        None
    } else {
        Some(text)
    }
}

fn speak_tts(text: &str, chaos: bool) {
    let safe = text.replace('\'', "''");
    let rate = if chaos { -3 } else { -1 };
    let script = format!(
        "Add-Type -AssemblyName System.Speech; \
         $s = New-Object System.Speech.Synthesis.SpeechSynthesizer; \
         try {{ $s.SelectVoice('Microsoft David Desktop') }} catch {{}}; \
         $s.Rate = {rate}; $s.Volume = 100; \
         $s.Speak('{safe}');"
    );
    let _ = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &script])
        .creation_flags(CREATE_NO_WINDOW)
        .status();
}
