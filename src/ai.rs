use std::os::windows::process::CommandExt;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

const CREEPY_LINES: &[&str] = &[
    "I live under your cursor now.",
    "Stop moving... I like watching it tremble.",
    "Six hundred legs and not one mercy.",
    "Did you think shutting me down would save you?",
    "Your mouse tastes like fear.",
    "Press control shift alt X... if you dare.",
    "I am right behind your pointer.",
    "Don't blink. I'm counting your clicks.",
];

pub struct AiBridge {
    rx: Receiver<String>,
    tx: Sender<String>,
    busy: bool,
    fallback_idx: usize,
}

impl AiBridge {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            rx,
            tx,
            busy: false,
            fallback_idx: 0,
        }
    }

    /// Poll for a completed reply from the background AI/TTS thread.
    pub fn try_recv(&mut self) -> Option<String> {
        match self.rx.try_recv() {
            Ok(msg) => {
                self.busy = false;
                Some(msg)
            }
            Err(_) => None,
        }
    }

    /// Open a native input prompt, query local Ollama / OpenAI-compatible API
    /// (falling back to creepy built-in lines), speak via Windows TTS, and return the line.
    pub fn prompt_and_speak(&mut self, chaos: bool) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tx = self.tx.clone();
        let fallback = CREEPY_LINES[self.fallback_idx % CREEPY_LINES.len()].to_string();
        self.fallback_idx = self.fallback_idx.wrapping_add(1);

        thread::spawn(move || {
            let prompt = ask_user_input().unwrap_or_default();
            let reply = if prompt.trim().is_empty() {
                fallback
            } else {
                query_ai(&prompt, chaos).unwrap_or(fallback)
            };
            let _ = tx.send(reply.clone());
            speak_tts(&reply, chaos);
        });
    }

    /// Speak a short ambient taunt with TTS (no input dialog).
    pub fn speak_taunt(&mut self, chaos: bool) {
        let line = if chaos {
            "I will tear your cursor to pieces."
        } else {
            CREEPY_LINES[self.fallback_idx % CREEPY_LINES.len()]
        };
        self.fallback_idx = self.fallback_idx.wrapping_add(1);
        let msg = line.to_string();
        let _ = self.tx.send(msg.clone());
        thread::spawn(move || speak_tts(&msg, chaos));
    }
}

fn ask_user_input() -> Option<String> {
    let ps = r#"Add-Type -AssemblyName Microsoft.VisualBasic; [Microsoft.VisualBasic.Interaction]::InputBox('Say something to the Cursor Spider:', 'Cursor Spider RS', '')"#;
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
        .ok()?;
    if !out.status.success() {
        return None;
    }
    let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if s.is_empty() {
        None
    } else {
        Some(s)
    }
}

fn query_ai(user_msg: &str, chaos: bool) -> Option<String> {
    let sys = if chaos {
        "You are a terrifying, cruel desktop spider living on the user's screen. Reply in 1 short chilling sentence (max 16 words). No emojis."
    } else {
        "You are a creepy, witty desktop spider made of Windows cursors. Reply in 1 short sentence (max 16 words). No emojis."
    };

    let safe_sys = sys.replace('\'', "''");
    let safe_msg = user_msg.replace('\'', "''");

    // 1. OpenAI-compatible API if SPIDER_AI_KEY is configured in environment.
    if let Ok(key) = std::env::var("SPIDER_AI_KEY") {
        let url = std::env::var("SPIDER_AI_URL")
            .unwrap_or_else(|_| "https://api.openai.com/v1/chat/completions".to_string());
        let model = std::env::var("SPIDER_AI_MODEL").unwrap_or_else(|_| "gpt-4o-mini".to_string());
        let script = format!(
            "$body = @{{ model='{model}'; max_tokens=50; messages=@(@{{role='system';content='{safe_sys}'}},@{{role='user';content='{safe_msg}'}}) }} | ConvertTo-Json -Depth 4 -Compress; \
             $h = @{{ Authorization='Bearer {key}'; 'Content-Type'='application/json' }}; \
             (Invoke-RestMethod -Uri '{url}' -Method Post -Headers $h -Body $body -TimeoutSec 12).choices[0].message.content"
        );
        if let Some(reply) = run_ps_text(&script) {
            return Some(reply);
        }
    }

    // 2. Local Ollama (default: http://127.0.0.1:11434/api/generate, model: llama3.2 or SPIDER_AI_MODEL).
    let model = std::env::var("SPIDER_OLLAMA_MODEL").unwrap_or_else(|_| "llama3.2".to_string());
    let ollama_script = format!(
        "$body = @{{ model='{model}'; stream=$false; prompt='{safe_sys}\nUser: {safe_msg}\nSpider:' }} | ConvertTo-Json -Compress; \
         (Invoke-RestMethod -Uri 'http://127.0.0.1:11434/api/generate' -Method Post -ContentType 'application/json' -Body $body -TimeoutSec 15).response"
    );
    run_ps_text(&ollama_script)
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
