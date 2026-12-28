#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ai;
mod anim;
mod companion;
mod render;
mod sim;

use std::cell::Cell;
use std::ffi::c_void;
use std::ptr::{null, null_mut};
use std::thread;
use std::time::{Duration, Instant};

use ai::AiBridge;
use companion::{CompanionEvent, CompanionManager};
use render::Renderer;
use sim::{AiMode, IdeState, SpiderSim, Theme, Vec2};

use windows_sys::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows_sys::Win32::Graphics::Gdi::{
    CreateCompatibleDC, CreateDIBSection, CreateFontW, CreatePen, CreateSolidBrush, DeleteDC,
    DeleteObject, DrawTextW, GetDC, ReleaseDC, RoundRect, SelectObject, SetBkMode, SetTextColor,
    AC_SRC_ALPHA, AC_SRC_OVER, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, BLENDFUNCTION,
    DIB_RGB_COLORS, DT_CALCRECT, DT_CENTER, DT_VCENTER, DT_WORDBREAK, HBITMAP, HDC, HGDIOBJ,
    PS_SOLID, TRANSPARENT,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, VK_CONTROL, VK_DOWN, VK_MENU, VK_SHIFT, VK_UP,
};
use windows_sys::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    DispatchMessageW, GetCursorPos, GetSystemMetrics, LoadIconW, PeekMessageW, PostQuitMessage,
    RegisterClassExW, SetCursorPos, SetForegroundWindow, SetWindowPos, ShowWindow, TrackPopupMenu,
    TranslateMessage, UpdateLayeredWindow, CS_HREDRAW, CS_VREDRAW, HWND_TOPMOST, IDI_APPLICATION,
    MF_CHECKED, MF_SEPARATOR, MF_STRING, MF_UNCHECKED, MSG, PM_REMOVE, SM_CXVIRTUALSCREEN,
    SM_CYVIRTUALSCREEN, SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN, SWP_NOACTIVATE, SWP_NOMOVE,
    SWP_NOSIZE, SWP_SHOWWINDOW, SW_SHOWNA, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY,
    TPM_RETURNCMD, ULW_ALPHA, WM_APP, WM_DESTROY, WM_RBUTTONUP, WNDCLASSEXW, WS_EX_LAYERED,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP, WS_VISIBLE,
};

const WM_TRAY: u32 = WM_APP + 1;
const ID_MODE_HUNTER: usize = 1001;
const ID_MODE_STALKER: usize = 1002;
const ID_MODE_AMBUSH: usize = 1003;
const ID_MODE_AUTO: usize = 1004;
const ID_THEME_CRIMSON: usize = 1010;
const ID_THEME_WIN7: usize = 1011;
const ID_THEME_DARK: usize = 1012;
const ID_THEME_MATRIX: usize = 1013;
const ID_SIZE_SMALL: usize = 1021;
const ID_SIZE_MEDIUM: usize = 1022;
const ID_SIZE_LARGE: usize = 1023;
const ID_TOGGLE_TUG: usize = 1031;
const ID_TOGGLE_PAUSE: usize = 1032;
const ID_TOGGLE_MUTE: usize = 1034;
const ID_TALK: usize = 1035;
const ID_TAUNT: usize = 1036;
const ID_AI_SETTINGS: usize = 1037;
const ID_AI_DOWNLOAD: usize = 1038;
const ID_RUN_PYTHON: usize = 1039;
const ID_TOGGLE_IDE: usize = 1040;
const ID_REPLAY: usize = 1033;
const ID_QUIT: usize = 1099;

const VK_A: i32 = 0x41;
const VK_E: i32 = 0x45;
const VK_G: i32 = 0x47;
const VK_H: i32 = 0x48;
const VK_M: i32 = 0x4D;
const VK_P: i32 = 0x50;
const VK_Q: i32 = 0x51;
const VK_R: i32 = 0x52;
const VK_T: i32 = 0x54;
const VK_X: i32 = 0x58;

const SND_ASYNC: u32 = 0x0001;
const SND_NODEFAULT: u32 = 0x0002;
const SND_MEMORY: u32 = 0x0004;

#[link(name = "winmm")]
extern "system" {
    fn PlaySoundW(psz_sound: *const u16, hmod: *mut c_void, fdw_sound: u32) -> i32;
}

thread_local! {
    static TRAY_CMD: Cell<u32> = const { Cell::new(0) };
    static UI_MODE: Cell<u8> = const { Cell::new(0) };
    static UI_THEME: Cell<u8> = const { Cell::new(0) };
    static UI_SIZE: Cell<u8> = const { Cell::new(1) };
    static UI_TUG: Cell<bool> = const { Cell::new(false) };
    static UI_PAUSED: Cell<bool> = const { Cell::new(false) };
    static UI_MUTED: Cell<bool> = const { Cell::new(false) };
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

fn key_down(vk: i32) -> bool {
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

fn virtual_screen() -> (f32, f32, f32, f32) {
    unsafe {
        let x = GetSystemMetrics(SM_XVIRTUALSCREEN) as f32;
        let y = GetSystemMetrics(SM_YVIRTUALSCREEN) as f32;
        let w = GetSystemMetrics(SM_CXVIRTUALSCREEN) as f32;
        let h = GetSystemMetrics(SM_CYVIRTUALSCREEN) as f32;
        (x, y, x + w, y + h)
    }
}

fn cursor_pos() -> Vec2 {
    let mut pt = POINT { x: 0, y: 0 };
    unsafe {
        GetCursorPos(&mut pt);
    }
    Vec2::new(pt.x as f32, pt.y as f32)
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            if (lparam as u32) == WM_RBUTTONUP {
                show_tray_menu(hwnd);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_tray_menu(hwnd: HWND) {
    let menu = CreatePopupMenu();
    if menu.is_null() {
        return;
    }

    let check = |cond: bool| if cond { MF_STRING | MF_CHECKED } else { MF_STRING | MF_UNCHECKED };
    let mode = UI_MODE.with(|c| c.get());
    let theme = UI_THEME.with(|c| c.get());
    let size = UI_SIZE.with(|c| c.get());
    let tug = UI_TUG.with(|c| c.get());
    let paused = UI_PAUSED.with(|c| c.get());
    let muted = UI_MUTED.with(|c| c.get());

    AppendMenuW(menu, check(mode == 0), ID_MODE_HUNTER, wide("AI: Pet-Hunter").as_ptr());
    AppendMenuW(menu, check(mode == 1), ID_MODE_STALKER, wide("AI: Stalker").as_ptr());
    AppendMenuW(menu, check(mode == 2), ID_MODE_AMBUSH, wide("AI: Ambush").as_ptr());
    AppendMenuW(menu, check(mode == 3), ID_MODE_AUTO, wide("AI: Autonomous").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    AppendMenuW(menu, check(theme == 0), ID_THEME_CRIMSON, wide("Theme: Crimson Glitch").as_ptr());
    AppendMenuW(menu, check(theme == 1), ID_THEME_WIN7, wide("Theme: Win7 White").as_ptr());
    AppendMenuW(menu, check(theme == 2), ID_THEME_DARK, wide("Theme: Dark Inverted").as_ptr());
    AppendMenuW(menu, check(theme == 3), ID_THEME_MATRIX, wide("Theme: Matrix Green").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    AppendMenuW(menu, check(size == 0), ID_SIZE_SMALL, wide("Size: Small").as_ptr());
    AppendMenuW(menu, check(size == 1), ID_SIZE_MEDIUM, wide("Size: Medium").as_ptr());
    AppendMenuW(menu, check(size == 2), ID_SIZE_LARGE, wide("Size: Large").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());

    AppendMenuW(menu, check(tug), ID_TOGGLE_TUG, wide("Cursor Hijack (Ctrl+Shift+H)").as_ptr());
    AppendMenuW(menu, check(muted), ID_TOGGLE_MUTE, wide("Mute Footsteps (Ctrl+Shift+M)").as_ptr());
    AppendMenuW(menu, check(paused), ID_TOGGLE_PAUSE, wide("Pause (Ctrl+Shift+P)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TALK, wide("Talk to Spider (Ctrl+Shift+G)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TAUNT, wide("Speak Taunt (TTS)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_AI_SETTINGS, wide("AI Settings (API Key / Model)...").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_AI_DOWNLOAD, wide("Download Best Local Model...").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_RUN_PYTHON, wide("Run Python Task (Ctrl+Shift+E)").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_TOGGLE_IDE, wide("Toggle IDE Companion Mode").as_ptr());
    AppendMenuW(menu, MF_STRING, ID_REPLAY, wide("Replay Assembly (Ctrl+Shift+R)").as_ptr());
    AppendMenuW(menu, MF_SEPARATOR, 0, null());
    AppendMenuW(menu, MF_STRING, ID_QUIT, wide("Quit (Ctrl+Shift+Q)").as_ptr());

    let mut pt = POINT { x: 0, y: 0 };
    GetCursorPos(&mut pt);
    SetForegroundWindow(hwnd);
    let cmd = TrackPopupMenu(
        menu,
        TPM_LEFTALIGN | TPM_BOTTOMALIGN | TPM_NONOTIFY | TPM_RETURNCMD,
        pt.x,
        pt.y,
        0,
        hwnd,
        null(),
    );
    DestroyMenu(menu);
    if cmd != 0 {
        TRAY_CMD.with(|c| c.set(cmd as u32));
    }
}

struct DibSurface {
    screen_dc: HDC,
    mem_dc: HDC,
    bmp: HBITMAP,
    old_obj: HGDIOBJ,
    bits: *mut u8,
    width: usize,
    height: usize,
}

impl DibSurface {
    unsafe fn new(width: usize, height: usize) -> Option<Self> {
        let screen_dc = GetDC(null_mut());
        let mem_dc = CreateCompatibleDC(screen_dc);
        let (bmp, bits) = create_dib(mem_dc, width, height)?;
        let old_obj = SelectObject(mem_dc, bmp as HGDIOBJ);
        Some(Self {
            screen_dc,
            mem_dc,
            bmp,
            old_obj,
            bits,
            width,
            height,
        })
    }

    unsafe fn resize_if_needed(&mut self, width: usize, height: usize) {
        // Quantize up to multiples of 64px to avoid per-frame DIB recreation churn.
        let need_w = (width + 63) & !63;
        let need_h = (height + 63) & !63;
        if self.width >= need_w && self.height >= need_h && self.width <= need_w + 192 && self.height <= need_h + 192 {
            return;
        }
        if let Some((bmp, bits)) = create_dib(self.mem_dc, need_w, need_h) {
            SelectObject(self.mem_dc, bmp as HGDIOBJ);
            DeleteObject(self.bmp as HGDIOBJ);
            self.bmp = bmp;
            self.bits = bits;
            self.width = need_w;
            self.height = need_h;
        }
    }

    unsafe fn bits_mut(&mut self) -> &mut [u8] {
        std::slice::from_raw_parts_mut(self.bits, self.width * self.height * 4)
    }

    /// Draw a responsive dark-crimson floating speech bubble sized to fit the message text.
    unsafe fn draw_speech_bubble(&mut self, text: &str, cx: i32, top_y: i32, chaos: bool) {
        if self.width < 120 || self.height < 120 {
            return;
        }
        let max_bw = 420i32.min(self.width as i32 - 16);
        let pad_x = 12i32;
        let pad_y = 10i32;

        let font = CreateFontW(
            -15,
            0,
            0,
            0,
            700,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            wide("Segoe UI").as_ptr(),
        );
        let old_font = SelectObject(self.mem_dc, font as HGDIOBJ);
        let mut wtext = wide(text);
        let text_len = (wtext.len().saturating_sub(1)) as i32;

        // Measure wrapped text height/width dynamically with DT_CALCRECT.
        let mut calc = RECT {
            left: 0,
            top: 0,
            right: (max_bw - pad_x * 2).max(120),
            bottom: 0,
        };
        DrawTextW(
            self.mem_dc,
            wtext.as_mut_ptr(),
            text_len,
            &mut calc,
            DT_CALCRECT | DT_WORDBREAK | DT_CENTER,
        );

        let bw = (calc.right - calc.left + pad_x * 2).clamp(150, max_bw);
        let bh = (calc.bottom - calc.top + pad_y * 2).clamp(44, (self.height as i32 - 24).max(44));
        let x0 = (cx - bw / 2).clamp(8, self.width as i32 - bw - 8);
        let y0 = (top_y - bh - 10).clamp(8, self.height as i32 - bh - 8);
        let x1 = x0 + bw;
        let y1 = y0 + bh;

        let border_col = if chaos { 0x0024_18EE } else { 0x0050_50E8 }; // BGR crimson
        let bg_col = 0x0010_0C14; // dark obsidian BGR
        let text_col = if chaos { 0x00CC_CCFF } else { 0x00F6_F6FF };

        let pen = CreatePen(PS_SOLID as i32, 2, border_col);
        let brush = CreateSolidBrush(bg_col);
        let old_pen = SelectObject(self.mem_dc, pen as HGDIOBJ);
        let old_brush = SelectObject(self.mem_dc, brush as HGDIOBJ);
        RoundRect(self.mem_dc, x0, y0, x1, y1, 14, 14);
        SelectObject(self.mem_dc, old_pen);
        SelectObject(self.mem_dc, old_brush);
        DeleteObject(pen as HGDIOBJ);
        DeleteObject(brush as HGDIOBJ);

        SetBkMode(self.mem_dc, TRANSPARENT as i32);
        SetTextColor(self.mem_dc, text_col);
        let mut rect = RECT {
            left: x0 + pad_x,
            top: y0 + pad_y,
            right: x1 - pad_x,
            bottom: y1 - pad_y,
        };
        DrawTextW(
            self.mem_dc,
            wtext.as_mut_ptr(),
            text_len,
            &mut rect,
            DT_CENTER | DT_VCENTER | DT_WORDBREAK,
        );
        SelectObject(self.mem_dc, old_font);
        DeleteObject(font as HGDIOBJ);

        // GDI zeroes alpha bytes on 32-bit DIBs — force opaque alpha inside the bubble rect.
        let sw = self.width as i32;
        let sh = self.height as i32;
        let stride = self.width * 4;
        let bits = self.bits_mut();
        for y in y0.max(0) as usize..y1.min(sh) as usize {
            for x in x0.max(0) as usize..x1.min(sw) as usize {
                let idx = y * stride + x * 4;
                if bits[idx] != 0 || bits[idx + 1] != 0 || bits[idx + 2] != 0 {
                    bits[idx + 3] = 255;
                }
            }
        }
    }

    unsafe fn present(&self, hwnd: HWND, win_x: i32, win_y: i32) {
        let pt_dst = POINT { x: win_x, y: win_y };
        let pt_src = POINT { x: 0, y: 0 };
        let sz = SIZE {
            cx: self.width as i32,
            cy: self.height as i32,
        };
        let blend = BLENDFUNCTION {
            BlendOp: AC_SRC_OVER as u8,
            BlendFlags: 0,
            SourceConstantAlpha: 255,
            AlphaFormat: AC_SRC_ALPHA as u8,
        };
        UpdateLayeredWindow(
            hwnd,
            self.screen_dc,
            &pt_dst,
            &sz,
            self.mem_dc,
            &pt_src,
            0,
            &blend,
            ULW_ALPHA,
        );
    }
}

impl Drop for DibSurface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.mem_dc, self.old_obj);
            DeleteObject(self.bmp as HGDIOBJ);
            DeleteDC(self.mem_dc);
            ReleaseDC(null_mut(), self.screen_dc);
        }
    }
}

unsafe fn create_dib(mem_dc: HDC, width: usize, height: usize) -> Option<(HBITMAP, *mut u8)> {
    let mut bi: BITMAPINFO = std::mem::zeroed();
    bi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
    bi.bmiHeader.biWidth = width as i32;
    // Negative height = top-down DIB matching our row-major pixel buffer.
    bi.bmiHeader.biHeight = -(height as i32);
    bi.bmiHeader.biPlanes = 1;
    bi.bmiHeader.biBitCount = 32;
    bi.bmiHeader.biCompression = BI_RGB;

    let mut bits: *mut c_void = null_mut();
    let bmp = CreateDIBSection(mem_dc, &bi, DIB_RGB_COLORS, &mut bits, null_mut(), 0);
    if bmp.is_null() || bits.is_null() {
        None
    } else {
        Some((bmp, bits as *mut u8))
    }
}

fn add_tray_icon(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut nid: NOTIFYICONDATAW = unsafe { std::mem::zeroed() };
    nid.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    nid.hWnd = hwnd;
    nid.uID = 1;
    nid.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    nid.uCallbackMessage = WM_TRAY;
    nid.hIcon = unsafe { LoadIconW(null_mut(), IDI_APPLICATION) };

    let tip = wide("Cursor Spider RS (Right-click for menu)");
    let len = tip.len().min(nid.szTip.len());
    nid.szTip[..len].copy_from_slice(&tip[..len]);

    unsafe {
        Shell_NotifyIconW(NIM_ADD, &nid);
    }
    nid
}

/// Synthesize a crisp 85 ms chitin-tap (shatter=false) or 150 ms crunch-slash (shatter=true).
fn build_wav(shatter: bool) -> Vec<u8> {
    const SR: u32 = 44_100;
    let samples: u32 = if shatter { 6_615 } else { 3_748 };
    let data_bytes = samples * 2;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);

    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&SR.to_le_bytes());
    wav.extend_from_slice(&(SR * 2).to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    let mut noise_state: u32 = if shatter { 0xCAFE_BABE } else { 0x1357_9BDF };
    for i in 0..samples {
        let t = i as f32 / SR as f32;
        noise_state = noise_state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        let noise = ((noise_state >> 16) as f32 / 32_768.0) - 1.0;

        let s = if shatter {
            // Harsh bone/cursor shatter crunch + descending slash sweep.
            let freq = 1_800.0 * (-t * 14.0).exp() + 180.0;
            noise * 0.72 * (-t * 24.0).exp()
                + (t * freq * std::f32::consts::TAU).sin() * 0.45 * (-t * 30.0).exp()
        } else {
            let click_env = (-t * 220.0).exp();
            let tap_env = (-t * 52.0).exp();
            (t * 2_400.0 * std::f32::consts::TAU).sin() * 0.45 * click_env
                + noise * 0.35 * (-t * 360.0).exp()
                + (t * 380.0 * std::f32::consts::TAU).sin() * 0.55 * tap_env
        };
        let sample = (s * 24_000.0).clamp(-30_000.0, 30_000.0) as i16;
        wav.extend_from_slice(&sample.to_le_bytes());
    }
    wav
}

fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        let hinstance = GetModuleHandleW(null());
        let class_name = wide("CursorSpiderRSWindow");

        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_HREDRAW | CS_VREDRAW,
            lpfnWndProc: Some(wnd_proc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: hinstance,
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: null(),
            lpszClassName: class_name.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);

        let ex_style = WS_EX_LAYERED
            | WS_EX_TRANSPARENT
            | WS_EX_TOPMOST
            | WS_EX_TOOLWINDOW
            | WS_EX_NOACTIVATE;
        let hwnd = CreateWindowExW(
            ex_style,
            class_name.as_ptr(),
            wide("CursorSpiderRS").as_ptr(),
            WS_POPUP | WS_VISIBLE,
            0,
            0,
            320,
            320,
            null_mut(),
            null_mut(),
            hinstance,
            null(),
        );
        if hwnd.is_null() {
            return;
        }
        ShowWindow(hwnd, SW_SHOWNA);

        let nid = add_tray_icon(hwnd);
        let Some(mut surface) = DibSurface::new(320, 320) else {
            Shell_NotifyIconW(NIM_DELETE, &nid);
            DestroyWindow(hwnd);
            return;
        };

        let bounds = virtual_screen();
        let start = cursor_pos();
        let mut sim = SpiderSim::new(start, bounds);
        let mut renderer = Renderer::new();
        let mut ai = AiBridge::new();
        let mut companion = CompanionManager::new();
        let mut speech_text: Option<(String, Instant)> = None;

        // Pre-synthesize footstep + shatter crunch WAVs in memory (zero external files).
        let step_wav_bytes = build_wav(false);
        let shatter_wav_bytes = build_wav(true);
        // Play once on launch so audio output is immediately verifiable.
        PlaySoundW(
            step_wav_bytes.as_ptr() as *const u16,
            null_mut(),
            SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
        );
        let mut muted = false;
        let mut last_step = Instant::now();
        let mut last_topmost = Instant::now();
        let mut msg: MSG = std::mem::zeroed();
        let mut last = Instant::now();
        let mut accumulator: f32 = 0.0;
        const FIXED_DT: f32 = 1.0 / 60.0;
        let frame_budget = Duration::from_micros(16_667);
        let mut prev_keys = [false; 9]; // R, P, T, A, H, M, Up, G, E
        let mut prev_down = false;
        let mut prev_chaos = false;
        let mut running = true;

        while running {
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }

            // Global hotkeys (edge-triggered) with Ctrl + Shift.
            if key_down(VK_CONTROL as i32) && key_down(VK_SHIFT as i32) {
                if key_down(VK_Q) {
                    running = false;
                }
                let r = key_down(VK_R);
                if r && !prev_keys[0] {
                    sim.replay_intro(Some(cursor_pos()));
                }
                prev_keys[0] = r;

                let p = key_down(VK_P);
                if p && !prev_keys[1] {
                    sim.paused = !sim.paused;
                    UI_PAUSED.with(|c| c.set(sim.paused));
                }
                prev_keys[1] = p;

                let t = key_down(VK_T);
                if t && !prev_keys[2] {
                    sim.theme = sim.theme.next();
                    UI_THEME.with(|c| c.set(sim.theme.idx()));
                }
                prev_keys[2] = t;

                let a = key_down(VK_A);
                if a && !prev_keys[3] {
                    sim.mode = sim.mode.next();
                    UI_MODE.with(|c| c.set(sim.mode.idx()));
                }
                prev_keys[3] = a;

                let h = key_down(VK_H);
                if h && !prev_keys[4] {
                    sim.cursor_tug = !sim.cursor_tug;
                    UI_TUG.with(|c| c.set(sim.cursor_tug));
                }
                prev_keys[4] = h;

                let m = key_down(VK_M);
                if m && !prev_keys[5] {
                    muted = !muted;
                    UI_MUTED.with(|c| c.set(muted));
                }
                prev_keys[5] = m;

                let up = key_down(VK_UP as i32);
                if up && !prev_keys[6] {
                    sim.scale = (sim.scale + 0.08).min(1.45);
                }
                prev_keys[6] = up;

                let g = key_down(VK_G);
                if g && !prev_keys[7] {
                    ai.prompt_and_speak(sim.chaos);
                }
                prev_keys[7] = g;

                let e = key_down(VK_E);
                if e && !prev_keys[8] {
                    companion.run_python_task();
                }
                prev_keys[8] = e;

                let dn = key_down(VK_DOWN as i32);
                if dn && !prev_down {
                    sim.scale = (sim.scale - 0.08).max(0.40);
                }
                prev_down = dn;

                // Secret visual-only Chaos Mode toggle: Ctrl + Shift + Alt + X
                let chaos_combo = key_down(VK_MENU as i32) && key_down(VK_X);
                if chaos_combo && !prev_chaos {
                    sim.toggle_chaos(cursor_pos());
                    if sim.chaos {
                        ai.speak_taunt(true);
                    }
                }
                prev_chaos = chaos_combo;
            } else {
                prev_keys = [false; 9];
                prev_down = false;
                prev_chaos = false;
            }

            // Drain tray menu selection.
            let cmd = TRAY_CMD.with(|c| c.replace(0));
            match cmd as usize {
                ID_MODE_HUNTER => {
                    sim.mode = AiMode::PetHunter;
                    UI_MODE.with(|c| c.set(0));
                }
                ID_MODE_STALKER => {
                    sim.mode = AiMode::Stalker;
                    UI_MODE.with(|c| c.set(1));
                }
                ID_MODE_AMBUSH => {
                    sim.mode = AiMode::Ambush;
                    UI_MODE.with(|c| c.set(2));
                }
                ID_MODE_AUTO => {
                    sim.mode = AiMode::Autonomous;
                    UI_MODE.with(|c| c.set(3));
                }
                ID_THEME_CRIMSON => {
                    sim.theme = Theme::CrimsonGlitch;
                    UI_THEME.with(|c| c.set(0));
                }
                ID_THEME_WIN7 => {
                    sim.theme = Theme::Win7White;
                    UI_THEME.with(|c| c.set(1));
                }
                ID_THEME_DARK => {
                    sim.theme = Theme::DarkInverted;
                    UI_THEME.with(|c| c.set(2));
                }
                ID_THEME_MATRIX => {
                    sim.theme = Theme::MatrixGreen;
                    UI_THEME.with(|c| c.set(3));
                }
                ID_SIZE_SMALL => {
                    sim.scale = 0.55;
                    UI_SIZE.with(|c| c.set(0));
                }
                ID_SIZE_MEDIUM => {
                    sim.scale = 0.78;
                    UI_SIZE.with(|c| c.set(1));
                }
                ID_SIZE_LARGE => {
                    sim.scale = 1.05;
                    UI_SIZE.with(|c| c.set(2));
                }
                ID_TOGGLE_TUG => {
                    sim.cursor_tug = !sim.cursor_tug;
                    UI_TUG.with(|c| c.set(sim.cursor_tug));
                }
                ID_TOGGLE_MUTE => {
                    muted = !muted;
                    UI_MUTED.with(|c| c.set(muted));
                }
                ID_TOGGLE_PAUSE => {
                    sim.paused = !sim.paused;
                    UI_PAUSED.with(|c| c.set(sim.paused));
                }
                ID_TALK => ai.prompt_and_speak(sim.chaos),
                ID_TAUNT => ai.speak_taunt(sim.chaos),
                ID_AI_SETTINGS => ai.open_settings(),
                ID_AI_DOWNLOAD => ai.download_best_local_model(),
                ID_RUN_PYTHON => companion.run_python_task(),
                ID_TOGGLE_IDE => {
                    companion.enabled = !companion.enabled;
                    let note = if companion.enabled {
                        "IDE Companion ON"
                    } else {
                        sim.set_ide_event(IdeState::None, None, 0.0);
                        "IDE Companion OFF"
                    };
                    speech_text = Some((note.to_string(), Instant::now() + Duration::from_secs(3)));
                }
                ID_REPLAY => sim.replay_intro(Some(cursor_pos())),
                ID_QUIT => running = false,
                _ => {}
            }

            // Poll event-driven IDE/terminal companion & execution results.
            for ev in companion.poll() {
                match ev {
                    CompanionEvent::IdeFocused { anchor, name } => {
                        sim.set_ide_event(IdeState::IdeIdle, Some(anchor), 0.0);
                        speech_text = Some((format!("Watching {name}"), Instant::now() + Duration::from_secs(3)));
                    }
                    CompanionEvent::TerminalFocused { anchor, name } => {
                        sim.set_ide_event(IdeState::Terminal, Some(anchor), 0.0);
                        speech_text = Some((format!("Curious: {name}"), Instant::now() + Duration::from_secs(3)));
                    }
                    CompanionEvent::DesktopFocused => {
                        sim.set_ide_event(IdeState::None, None, 0.0);
                    }
                    CompanionEvent::ExecutionStarted(msg) => {
                        sim.set_ide_event(IdeState::Running, None, 0.0);
                        speech_text = Some((msg, Instant::now() + Duration::from_secs(10)));
                    }
                    CompanionEvent::ExecutionSucceeded(msg) => {
                        sim.set_ide_event(IdeState::Success, None, 2.2);
                        speech_text = Some((msg, Instant::now() + Duration::from_secs(6)));
                    }
                    CompanionEvent::ExecutionFailed(msg) => {
                        sim.set_ide_event(IdeState::Error, None, 2.8);
                        speech_text = Some((msg, Instant::now() + Duration::from_secs(6)));
                    }
                    CompanionEvent::Status(msg) => {
                        if msg.starts_with("Searching") {
                            sim.set_ide_event(IdeState::Searching, None, 0.0);
                        }
                        speech_text = Some((msg, Instant::now() + Duration::from_secs(4)));
                    }
                }
            }

            // Receive finished AI/TTS speech text.
            if let Some(reply) = ai.try_recv() {
                if !reply.is_empty() {
                    speech_text = Some((reply, Instant::now() + Duration::from_secs(6)));
                }
            }
            if let Some((_, expires)) = &speech_text {
                if Instant::now() >= *expires {
                    speech_text = None;
                }
            }

            let now = Instant::now();
            let frame_dt = (now - last).as_secs_f32().clamp(0.0, 0.05);
            last = now;
            accumulator += frame_dt;

            sim.bounds = virtual_screen();
            let cur = cursor_pos();
            let mut substeps = 0;
            while accumulator >= FIXED_DT && substeps < 3 {
                if let Some((tx, ty)) = sim.update(FIXED_DT, cur) {
                    SetCursorPos(tx, ty);
                }
                accumulator -= FIXED_DT;
                substeps += 1;
            }
            if substeps == 0 {
                // Keep ultra-responsive motion when frame completes slightly ahead of 16.6ms.
                if let Some((tx, ty)) = sim.update(frame_dt, cur) {
                    SetCursorPos(tx, ty);
                }
                accumulator = 0.0;
            }

            if sim.shatter_triggered && !muted {
                last_step = Instant::now();
                PlaySoundW(
                    shatter_wav_bytes.as_ptr() as *const u16,
                    null_mut(),
                    SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
                );
            } else if sim.step_triggered && !muted && last_step.elapsed() >= Duration::from_millis(85) {
                last_step = Instant::now();
                PlaySoundW(
                    step_wav_bytes.as_ptr() as *const u16,
                    null_mut(),
                    SND_ASYNC | SND_MEMORY | SND_NODEFAULT,
                );
            }

            let (mut min_x, mut min_y, mut max_x, max_y) = sim.visual_bounds();
            if speech_text.is_some() {
                // Ensure the overlay DIB is wide & tall enough so the speech bubble never clips.
                let cx = sim.pos.x as i32;
                min_x = min_x.min(cx - 230);
                max_x = max_x.max(cx + 230);
                min_y = min_y.min(sim.pos.y as i32 - (175.0 * sim.scale) as i32);
            }
            let w = (max_x - min_x).clamp(64, 1600) as usize;
            let h = (max_y - min_y).clamp(64, 1600) as usize;

            surface.resize_if_needed(w, h);
            let dw = surface.width;
            let dh = surface.height;
            renderer.render_into(
                surface.bits_mut(),
                dw,
                dh,
                min_x,
                min_y,
                &sim.instances,
                &sim.shadows,
                &sim.ghosts,
                &sim.stains,
                &sim.shards,
                &sim.gashes,
                sim.silk,
                sim.chaos,
                sim.theme,
            );
            sim.speaking = speech_text.is_some();
            if let Some((ref line, _)) = speech_text {
                let sx = (sim.pos.x as i32) - min_x;
                let sy = (sim.pos.y as i32 - (92.0 * sim.scale) as i32) - min_y;
                surface.draw_speech_bubble(line, sx, sy, sim.chaos);
            }
            if last_topmost.elapsed() >= Duration::from_millis(450) {
                last_topmost = Instant::now();
                // Keep spider above browsers, editors, and terminals without stealing focus.
                SetWindowPos(
                    hwnd,
                    HWND_TOPMOST,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
                );
            }

            surface.present(hwnd, min_x, min_y);

            let elapsed = now.elapsed();
            if elapsed < frame_budget {
                thread::sleep(frame_budget - elapsed);
            }
        }

        Shell_NotifyIconW(NIM_DELETE, &nid);
        DestroyWindow(hwnd);
    }
}
