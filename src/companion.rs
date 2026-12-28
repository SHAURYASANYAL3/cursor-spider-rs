use std::fs;
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use crate::sim::Vec2;
use windows_sys::Win32::Foundation::RECT;
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetWindowRect, GetWindowTextW,
};

const CREATE_NO_WINDOW: u32 = 0x0800_0000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppKind {
    None,
    Ide,
    Terminal,
}

#[derive(Clone, Debug)]
pub enum CompanionEvent {
    IdeFocused { anchor: Vec2, name: &'static str },
    TerminalFocused { anchor: Vec2, name: &'static str },
    DesktopFocused,
    ExecutionStarted(String),
    ExecutionSucceeded(String),
    ExecutionFailed(String),
    Status(String),
}

/// Classify a foreground window title into IDE, Terminal, or None.
pub fn classify_window_title(title: &str) -> (AppKind, &'static str) {
    let low = title.to_ascii_lowercase();
    if low.contains("visual studio code") {
        (AppKind::Ide, "VS Code")
    } else if low.contains("cursor") && !low.contains("cursor spider") && !low.contains("cursorspider") {
        (AppKind::Ide, "Cursor IDE")
    } else if low.contains("windows terminal") || low.contains("wt.exe") {
        (AppKind::Terminal, "Windows Terminal")
    } else if low.contains("powershell") {
        (AppKind::Terminal, "PowerShell")
    } else if low.contains("command prompt") || low.contains("cmd.exe") {
        (AppKind::Terminal, "Command Prompt")
    } else {
        (AppKind::None, "")
    }
}

pub struct CompanionManager {
    tx: Sender<CompanionEvent>,
    rx: Receiver<CompanionEvent>,
    last_poll: Instant,
    last_app: AppKind,
    last_hwnd: isize,
    pub enabled: bool,
    busy: bool,
}

impl CompanionManager {
    pub fn new() -> Self {
        let (tx, rx) = mpsc::channel();
        Self {
            tx,
            rx,
            last_poll: Instant::now() - Duration::from_secs(2),
            last_app: AppKind::None,
            last_hwnd: 0,
            enabled: true,
            busy: false,
        }
    }

    /// Gently poll foreground window every 500ms (zero blocking, minimal Win32 calls).
    pub fn poll(&mut self) -> Vec<CompanionEvent> {
        let mut out = Vec::new();
        while let Ok(ev) = self.rx.try_recv() {
            match ev {
                CompanionEvent::ExecutionSucceeded(_) | CompanionEvent::ExecutionFailed(_) => {
                    self.busy = false;
                }
                _ => {}
            }
            out.push(ev);
        }

        if !self.enabled {
            return out;
        }
        if self.last_poll.elapsed() < Duration::from_millis(500) {
            return out;
        }
        self.last_poll = Instant::now();

        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.is_null() {
                if self.last_app != AppKind::None {
                    self.last_app = AppKind::None;
                    self.last_hwnd = 0;
                    out.push(CompanionEvent::DesktopFocused);
                }
                return out;
            }
            let hwnd_val = hwnd as isize;
            let mut buf = [0u16; 256];
            let len = GetWindowTextW(hwnd, buf.as_mut_ptr(), buf.len() as i32);
            if len <= 0 {
                return out;
            }
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            let (kind, name) = classify_window_title(&title);

            if kind == self.last_app && hwnd_val == self.last_hwnd {
                return out;
            }
            self.last_app = kind;
            self.last_hwnd = hwnd_val;

            let mut rect = RECT {
                left: 0,
                top: 0,
                right: 0,
                bottom: 0,
            };
            GetWindowRect(hwnd, &mut rect);
            // Perch calmly near the top-right corner of the IDE/terminal window.
            let anchor = Vec2::new((rect.right - 150).max(rect.left + 120) as f32, (rect.top + 130) as f32);

            match kind {
                AppKind::Ide => out.push(CompanionEvent::IdeFocused { anchor, name }),
                AppKind::Terminal => out.push(CompanionEvent::TerminalFocused { anchor, name }),
                AppKind::None => out.push(CompanionEvent::DesktopFocused),
            }
        }
        out
    }

    /// Safe, user-confirmed Python file creation & execution in a dedicated workspace folder.
    /// Never executes silently; displays directory, code, and command before running.
    pub fn run_python_task(&mut self) {
        if self.busy {
            return;
        }
        self.busy = true;
        let tx = self.tx.clone();

        thread::spawn(move || {
            let prompt = ask_input(
                "Describe what to build OR paste Python code directly:",
                "Cursor Spider — AI Python Task",
                "print('Hello from Cursor Spider RS!')",
            );
            let Some(raw_input) = prompt else {
                let _ = tx.send(CompanionEvent::ExecutionFailed("Cancelled".to_string()));
                return;
            };
            let raw_input = raw_input.trim().to_string();
            if raw_input.is_empty() {
                let _ = tx.send(CompanionEvent::ExecutionFailed("Empty input".to_string()));
                return;
            }

            // If the user typed natural English instead of Python code, ask AI to generate it!
            let code = if looks_like_python(&raw_input) {
                raw_input
            } else {
                let _ = tx.send(CompanionEvent::Status("Generating Python code...".to_string()));
                match crate::ai::generate_python_code(&raw_input) {
                    Some(gen) => gen,
                    None => {
                        let _ = tx.send(CompanionEvent::ExecutionFailed(
                            "Could not generate code (Ollama/API offline)".to_string(),
                        ));
                        return;
                    }
                }
            };

            let workspace = match std::env::var_os("USERPROFILE") {
                Some(home) => PathBuf::from(home).join("CursorSpiderWorkspace"),
                None => PathBuf::from("CursorSpiderWorkspace"),
            };
            let _ = fs::create_dir_all(&workspace);
            let file_path = workspace.join("spider_task.py");
            if let Err(e) = fs::write(&file_path, &code) {
                let _ = tx.send(CompanionEvent::ExecutionFailed(format!("Write failed: {e}")));
                return;
            }

            // Explicit user confirmation before creating/opening/executing any code.
            let confirm_msg = format!(
                "Open in VS Code and run this Python file?\n\nDirectory: {}\nCommand: python spider_task.py\n\nCode:\n{}",
                workspace.display(),
                code.chars().take(240).collect::<String>()
            );
            if !confirm_dialog(&confirm_msg, "Cursor Spider — Confirm Execution") {
                let _ = tx.send(CompanionEvent::ExecutionFailed("Execution cancelled".to_string()));
                return;
            }

            let _ = tx.send(CompanionEvent::Status("Searching for VS Code...".to_string()));

            // Let worker cursors dart down to the taskbar/search bar first!
            thread::sleep(Duration::from_millis(1200));

            let _ = tx.send(CompanionEvent::ExecutionStarted("Opening editor & coding...".to_string()));

            // Open the file in the first available editor: VS Code -> Cursor -> Antigravity -> Notepad++ -> Notepad.
            open_in_best_editor(&file_path);

            // Give the worker cursors a clear moment to fly over and "write" before executing.
            thread::sleep(Duration::from_millis(2000));

            let output = Command::new("python")
                .arg(&file_path)
                .current_dir(&workspace)
                .creation_flags(CREATE_NO_WINDOW)
                .output();

            match output {
                Ok(out) => {
                    let stdout = String::from_utf8_lossy(&out.stdout).trim().replace('\n', " ");
                    let stderr = String::from_utf8_lossy(&out.stderr).trim().replace('\n', " ");
                    if out.status.success() {
                        let summary = if stdout.is_empty() {
                            "Executed OK (no output)".to_string()
                        } else {
                            format!("OK: {}", stdout.chars().take(120).collect::<String>())
                        };
                        let _ = tx.send(CompanionEvent::ExecutionSucceeded(summary));
                    } else {
                        let err = if stderr.is_empty() {
                            format!("Exit {:?}", out.status.code())
                        } else {
                            format!("ERR: {}", stderr.chars().take(120).collect::<String>())
                        };
                        let _ = tx.send(CompanionEvent::ExecutionFailed(err));
                    }
                }
                Err(e) => {
                    let _ = tx.send(CompanionEvent::ExecutionFailed(format!("Python not found: {e}")));
                }
            }
        });
    }
}

/// Heuristic: distinguish actual Python code from a natural-language request.
fn looks_like_python(s: &str) -> bool {
    let low = s.to_ascii_lowercase();
    s.contains('\n')
        || low.contains("print(")
        || low.contains("import ")
        || low.contains("from ")
        || low.contains("def ")
        || low.contains("class ")
        || low.contains("for ")
        || low.contains("while ")
        || s.contains('=')
}

fn find_vscode_exe() -> Option<PathBuf> {
    // 1. Check standard per-user / system install paths.
    if let Some(la) = std::env::var_os("LOCALAPPDATA") {
        let p = PathBuf::from(la).join(r"Programs\Microsoft VS Code\Code.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    if let Some(pf) = std::env::var_os("ProgramFiles") {
        let p = PathBuf::from(pf).join(r"Microsoft VS Code\Code.exe");
        if p.is_file() {
            return Some(p);
        }
    }
    // 2. Check root of common drives (e.g. D:\Microsoft VS Code\Code.exe).
    for drv in ['C', 'D', 'E', 'F'] {
        let p = PathBuf::from(format!(r"{drv}:\Microsoft VS Code\Code.exe"));
        if p.is_file() {
            return Some(p);
        }
    }
    None
}

fn open_in_best_editor(file_path: &PathBuf) {
    let target = file_path.to_string_lossy();
    // Try explicit VS Code executable first (works even when not on PATH).
    if let Some(code_exe) = find_vscode_exe() {
        let _ = Command::new(code_exe).arg(target.as_ref()).spawn();
        return;
    }
    let candidates = ["code", "cursor", "agy", "notepad++", "notepad"];
    for cmd in candidates {
        let probe = Command::new("where")
            .arg(cmd)
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        if let Ok(out) = probe {
            if out.status.success() {
                if cmd == "notepad" {
                    let _ = Command::new("notepad").arg(target.as_ref()).spawn();
                } else {
                    let _ = Command::new("cmd")
                        .args(["/C", cmd, target.as_ref()])
                        .creation_flags(CREATE_NO_WINDOW)
                        .spawn();
                }
                return;
            }
        }
    }
    let _ = Command::new("notepad").arg(target.as_ref()).spawn();
}

fn ask_input(prompt: &str, title: &str, default: &str) -> Option<String> {
    let sp = prompt.replace('\'', "''");
    let st = title.replace('\'', "''");
    let sd = default.replace('\'', "''");
    let ps = format!(
        "Add-Type -AssemblyName Microsoft.VisualBasic; \
         [Microsoft.VisualBasic.Interaction]::InputBox('{sp}', '{st}', '{sd}')"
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

fn confirm_dialog(msg: &str, title: &str) -> bool {
    let sm = msg.replace('\'', "''");
    let st = title.replace('\'', "''");
    let ps = format!(
        "Add-Type -AssemblyName System.Windows.Forms; \
         [System.Windows.Forms.MessageBox]::Show('{sm}', '{st}', 'YesNo', 'Warning')"
    );
    let out = Command::new("powershell")
        .args(["-NoProfile", "-WindowStyle", "Hidden", "-Command", &ps])
        .creation_flags(CREATE_NO_WINDOW)
        .output();
    match out {
        Ok(o) => String::from_utf8_lossy(&o.stdout).trim() == "Yes",
        Err(_) => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_supported_ides_and_terminals() {
        assert_eq!(classify_window_title("main.rs - cursor-spider-rs - Visual Studio Code"), (AppKind::Ide, "VS Code"));
        assert_eq!(classify_window_title("app.py - Cursor"), (AppKind::Ide, "Cursor IDE"));
        assert_eq!(classify_window_title("CursorSpiderRS"), (AppKind::None, ""));
        assert_eq!(classify_window_title("Windows PowerShell"), (AppKind::Terminal, "PowerShell"));
        assert_eq!(classify_window_title("Administrator: Command Prompt"), (AppKind::Terminal, "Command Prompt"));
        assert_eq!(classify_window_title("YouTube - Brave"), (AppKind::None, ""));
    }
}
