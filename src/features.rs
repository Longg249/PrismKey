use crate::drivers::Grid;
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use sysinfo::System;
use windows::core::PWSTR;
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{
    BitBlt, CreateCompatibleBitmap, CreateCompatibleDC, DeleteDC, DeleteObject, GetDC, GetDIBits,
    ReleaseDC, SelectObject, SetStretchBltMode, StretchBlt, BITMAPINFO, BITMAPINFOHEADER,
    BI_RGB, DIB_RGB_COLORS, HALFTONE, SRCCOPY,
};
use windows::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
use windows::Win32::System::SystemInformation::GetLocalTime;
use windows::Win32::System::Threading::{
    GetCurrentThreadId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_FORMAT,
    PROCESS_QUERY_LIMITED_INFORMATION,
};
use windows::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, HOT_KEY_MODIFIERS, MOD_ALT, MOD_CONTROL,
    MOD_NOREPEAT,
};
use windows::Win32::UI::WindowsAndMessaging::{
    GetForegroundWindow, GetMessageW, GetSystemMetrics, GetWindowThreadProcessId, IsZoomed,
    PostThreadMessageW, EVENT_OBJECT_LOCATIONCHANGE, EVENT_SYSTEM_MINIMIZEEND,
    EVENT_SYSTEM_MINIMIZESTART, MSG, OBJID_WINDOW, SM_CXSCREEN, SM_CYSCREEN, WINEVENT_OUTOFCONTEXT,
    WINEVENT_SKIPOWNPROCESS, WM_HOTKEY, WM_QUIT,
};

// =============================================================================
// 1. Native Win32 GDI Screen Ambilight (blazingly fast StretchBlt -> cols x rows)
// =============================================================================

pub struct ScreenAmbilight {
    grid: Arc<Mutex<Vec<[f32; 3]>>>,
    dims: Arc<Mutex<(usize, usize)>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl ScreenAmbilight {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            grid: Arc::new(Mutex::new(vec![[0.0; 3]; cols * rows])),
            dims: Arc::new(Mutex::new((cols, rows))),
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
        }
    }

    pub fn resize(&self, cols: usize, rows: usize) {
        if let Ok(mut d) = self.dims.lock() {
            *d = (cols.max(1), rows.max(1));
        }
        if let Ok(mut g) = self.grid.lock() {
            g.resize(cols.max(1) * rows.max(1), [0.0; 3]);
        }
    }

    pub fn start(&mut self) {
        if self.running.load(Ordering::SeqCst) {
            return;
        }
        self.running.store(true, Ordering::SeqCst);
        let grid = Arc::clone(&self.grid);
        let dims = Arc::clone(&self.dims);
        let running = Arc::clone(&self.running);
        self.thread = Some(thread::spawn(move || {
            while running.load(Ordering::SeqCst) {
                let t0 = Instant::now();
                let (c, r) = *dims.lock().unwrap();
                if let Some(sampled) = capture_screen_grid(c, r) {
                    if let Ok(mut g) = grid.lock() {
                        if g.len() == sampled.len() {
                            for (dst, src) in g.iter_mut().zip(sampled.iter()) {
                                dst[0] = dst[0] * 0.35 + src[0] * 0.65;
                                dst[1] = dst[1] * 0.35 + src[1] * 0.65;
                                dst[2] = dst[2] * 0.35 + src[2] * 0.65;
                            }
                        } else {
                            *g = sampled;
                        }
                    }
                }
                let el = t0.elapsed();
                if el < Duration::from_millis(60) {
                    thread::sleep(Duration::from_millis(60) - el);
                }
            }
        }));
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }

    pub fn get_grid(&self, cols: usize, rows: usize) -> Vec<[f32; 3]> {
        let g = self.grid.lock().unwrap();
        if g.len() == cols * rows {
            g.clone()
        } else {
            vec![[0.0; 3]; cols * rows]
        }
    }
}

impl Drop for ScreenAmbilight {
    fn drop(&mut self) {
        self.stop();
    }
}

fn capture_screen_grid(cols: usize, rows: usize) -> Option<Vec<[f32; 3]>> {
    unsafe {
        let sw = GetSystemMetrics(SM_CXSCREEN);
        let sh = GetSystemMetrics(SM_CYSCREEN);
        if sw <= 0 || sh <= 0 {
            return None;
        }
        let hdc_screen = GetDC(HWND::default());
        if hdc_screen.is_invalid() {
            return None;
        }
        let hdc_mem = CreateCompatibleDC(hdc_screen);
        let hbm = CreateCompatibleBitmap(hdc_screen, cols as i32, rows as i32);
        let old = SelectObject(hdc_mem, hbm);

        let _ = SetStretchBltMode(hdc_mem, HALFTONE);
        let ok = StretchBlt(
            hdc_mem,
            0,
            0,
            cols as i32,
            rows as i32,
            hdc_screen,
            0,
            0,
            sw,
            sh,
            SRCCOPY,
        )
        .as_bool();
        if !ok {
            let _ = BitBlt(hdc_mem, 0, 0, cols as i32, rows as i32, hdc_screen, 0, 0, SRCCOPY);
        }

        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: cols as i32,
                biHeight: -(rows as i32), // top-down
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let mut pixels = vec![0u8; cols * rows * 4];
        GetDIBits(
            hdc_mem,
            hbm,
            0,
            rows as u32,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc_mem, old);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc_mem);
        ReleaseDC(HWND::default(), hdc_screen);

        // Convert BGRA (row-major) -> RGB (col-major) with saturation boost
        let mut out = vec![[0.0f32; 3]; cols * rows];
        for r in 0..rows {
            for c in 0..cols {
                let off = (r * cols + c) * 4;
                let b = pixels[off] as f32 / 255.0;
                let g = pixels[off + 1] as f32 / 255.0;
                let rr = pixels[off + 2] as f32 / 255.0;
                let mean = (rr + g + b) / 3.0;
                out[c * rows + r] = [
                    (mean + (rr - mean) * 1.45).clamp(0.0, 1.0),
                    (mean + (g - mean) * 1.45).clamp(0.0, 1.0),
                    (mean + (b - mean) * 1.45).clamp(0.0, 1.0),
                ];
            }
        }
        Some(out)
    }
}

// =============================================================================
// 2. System Monitor Overlay (CPU F1-F6, RAM F7-F12 — clean 3-zone, unlit = OFF)
// =============================================================================

pub struct SystemMonitorOverlay {
    sys: System,
    pub cpu_pct: f32,
    pub ram_pct: f32,
    last_poll: Instant,
}

impl SystemMonitorOverlay {
    pub fn new() -> Self {
        let mut sys = System::new();
        sys.refresh_cpu_usage();
        sys.refresh_memory();
        Self {
            sys,
            cpu_pct: 0.0,
            ram_pct: 0.0,
            last_poll: Instant::now() - Duration::from_secs(2),
        }
    }

    pub fn apply(&mut self, grid: &mut Grid, brightness: f32) {
        if self.last_poll.elapsed() >= Duration::from_millis(750) {
            self.last_poll = Instant::now();
            self.sys.refresh_cpu_usage();
            self.sys.refresh_memory();
            self.cpu_pct = (self.sys.global_cpu_usage() / 100.0).clamp(0.0, 1.0);
            let total = self.sys.total_memory().max(1) as f32;
            self.ram_pct = (self.sys.used_memory() as f32 / total).clamp(0.0, 1.0);
        }

        if grid.cols < 14 {
            return;
        }
        for c in 2..14 {
            grid.set(c, 0, [0, 0, 0]);
        }

        let cpu_colors: [[f32; 3]; 6] = [
            [0.0, 1.0, 0.2],
            [0.0, 1.0, 0.2],
            [1.0, 0.75, 0.0],
            [1.0, 0.75, 0.0],
            [1.0, 0.1, 0.0],
            [1.0, 0.1, 0.0],
        ];
        let cpu_lit = self.cpu_pct * 6.0;
        for i in 0..6 {
            let fill = (cpu_lit - i as f32).clamp(0.0, 1.0);
            if fill >= 0.05 {
                let v = (0.25 + 0.75 * fill) * brightness;
                let col = cpu_colors[i];
                grid.set(
                    2 + i,
                    0,
                    [(col[0] * v * 255.0) as u8, (col[1] * v * 255.0) as u8, (col[2] * v * 255.0) as u8],
                );
            }
        }

        let ram_colors: [[f32; 3]; 6] = [
            [0.0, 0.9, 1.0],
            [0.0, 0.9, 1.0],
            [0.2, 0.45, 1.0],
            [0.2, 0.45, 1.0],
            [0.9, 0.15, 1.0],
            [0.9, 0.15, 1.0],
        ];
        let ram_lit = self.ram_pct * 6.0;
        for i in 0..6 {
            let fill = (ram_lit - i as f32).clamp(0.0, 1.0);
            if fill >= 0.05 {
                let v = (0.25 + 0.75 * fill) * brightness;
                let col = ram_colors[i];
                grid.set(
                    8 + i,
                    0,
                    [(col[0] * v * 255.0) as u8, (col[1] * v * 255.0) as u8, (col[2] * v * 255.0) as u8],
                );
            }
        }
    }
}

// =============================================================================
// 3. Typing Ripple Overlay (GetAsyncKeyState -> expanding key-press ripples)
// =============================================================================

pub const VK_POS: &[(i32, usize, usize)] = &[
    (0x1B, 0, 0),
    (0x70, 2, 0), (0x71, 3, 0), (0x72, 4, 0), (0x73, 5, 0),
    (0x74, 6, 0), (0x75, 7, 0), (0x76, 8, 0), (0x77, 9, 0),
    (0x78, 10, 0), (0x79, 11, 0), (0x7A, 12, 0), (0x7B, 13, 0),
    (0xC0, 0, 1), (0x31, 1, 1), (0x32, 2, 1), (0x33, 3, 1), (0x34, 4, 1),
    (0x35, 5, 1), (0x36, 6, 1), (0x37, 7, 1), (0x38, 8, 1), (0x39, 9, 1),
    (0x30, 10, 1), (0xBD, 11, 1), (0xBB, 12, 1), (0x08, 13, 1), (0x2E, 15, 1),
    (0x09, 0, 2), (b'Q' as i32, 1, 2), (b'W' as i32, 2, 2), (b'E' as i32, 3, 2),
    (b'R' as i32, 4, 2), (b'T' as i32, 5, 2), (b'Y' as i32, 6, 2), (b'U' as i32, 7, 2),
    (b'I' as i32, 8, 2), (b'O' as i32, 9, 2), (b'P' as i32, 10, 2),
    (0xDB, 11, 2), (0xDD, 12, 2), (0xDC, 13, 2),
    (0x14, 0, 3), (b'A' as i32, 1, 3), (b'S' as i32, 2, 3), (b'D' as i32, 3, 3),
    (b'F' as i32, 4, 3), (b'G' as i32, 5, 3), (b'H' as i32, 6, 3), (b'J' as i32, 7, 3),
    (b'K' as i32, 8, 3), (b'L' as i32, 9, 3), (0xBA, 10, 3), (0xDE, 11, 3), (0x0D, 13, 3),
    (0xA0, 0, 4), (b'Z' as i32, 1, 4), (b'X' as i32, 2, 4), (b'C' as i32, 3, 4),
    (b'V' as i32, 4, 4), (b'B' as i32, 5, 4), (b'N' as i32, 6, 4), (b'M' as i32, 7, 4),
    (0xBC, 8, 4), (0xBE, 9, 4), (0xBF, 10, 4), (0xA1, 13, 4), (0x26, 14, 4),
    (0xA2, 0, 5), (0x5B, 1, 5), (0xA4, 2, 5), (0x20, 5, 5),
    (0xA5, 8, 5), (0xA3, 10, 5), (0x25, 13, 5), (0x28, 14, 5), (0x27, 15, 5),
];

struct KeyRipple {
    cx: f32,
    cy: f32,
    r: f32,
    strength: f32,
}

pub struct TypingRippleOverlay {
    prev_down: HashMap<i32, bool>,
    ripples: Vec<KeyRipple>,
}

impl TypingRippleOverlay {
    pub fn new() -> Self {
        Self {
            prev_down: HashMap::new(),
            ripples: Vec::new(),
        }
    }

    pub fn update_and_apply(&mut self, grid: &mut Grid, brightness: f32, dt: f32) {
        for &(vk, cx, cy) in VK_POS {
            let down = unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
            let was = self.prev_down.insert(vk, down).unwrap_or(false);
            if down && !was {
                self.ripples.push(KeyRipple {
                    cx: cx as f32,
                    cy: cy as f32,
                    r: 0.0,
                    strength: 1.0,
                });
            }
        }
        if self.ripples.is_empty() {
            return;
        }
        for rp in &mut self.ripples {
            rp.r += dt * 11.0;
            rp.strength *= 0.84;
        }
        self.ripples.retain(|rp| rp.strength > 0.06 && rp.r < 5.0);

        for rp in &self.ripples {
            let c0 = (rp.cx - 4.0).max(0.0) as usize;
            let c1 = ((rp.cx + 5.0) as usize).min(grid.cols);
            let r0 = (rp.cy - 3.0).max(0.0) as usize;
            let r1 = ((rp.cy + 4.0) as usize).min(grid.rows);
            for c in c0..c1 {
                for r in r0..r1 {
                    let dist = ((c as f32 - rp.cx).powi(2) + ((r as f32 - rp.cy) * 1.2).powi(2)).sqrt();
                    let ring = (-((dist - rp.r).powi(2)) / 0.9).exp() * rp.strength;
                    if ring > 0.05 {
                        let add = (ring * brightness * 255.0) as u16;
                        let cur = grid.get(c, r);
                        grid.set(
                            c,
                            r,
                            [
                                (cur[0] as u16 + add).min(255) as u8,
                                (cur[1] as u16 + add).min(255) as u8,
                                (cur[2] as u16 + add).min(255) as u8,
                            ],
                        );
                    }
                }
            }
        }
    }
}

// =============================================================================
// 4. Global Hotkeys (Ctrl+Alt+Arrows / T / P)
// =============================================================================

#[derive(Debug, Clone, Copy)]
pub enum HotkeyAction {
    NextMode,
    PrevMode,
    NextTheme,
    TogglePause,
    BrightUp,
    BrightDown,
}

pub struct GlobalHotkeyManager {
    tid: Arc<Mutex<u32>>,
    thread: Option<JoinHandle<()>>,
}

impl GlobalHotkeyManager {
    pub fn start<F>(on_action: F) -> Self
    where
        F: Fn(HotkeyAction) + Send + 'static,
    {
        let tid = Arc::new(Mutex::new(0u32));
        let tid_clone = Arc::clone(&tid);
        let thread = thread::spawn(move || unsafe {
            *tid_clone.lock().unwrap() = GetCurrentThreadId();
            let mods: HOT_KEY_MODIFIERS = MOD_CONTROL | MOD_ALT | MOD_NOREPEAT;
            let specs = [
                (1, 0x27u32, HotkeyAction::NextMode),
                (2, 0x25u32, HotkeyAction::PrevMode),
                (3, b'T' as u32, HotkeyAction::NextTheme),
                (4, b'P' as u32, HotkeyAction::TogglePause),
                (5, 0x26u32, HotkeyAction::BrightUp),
                (6, 0x28u32, HotkeyAction::BrightDown),
            ];
            let mut reg = Vec::new();
            for &(id, vk, _) in &specs {
                if RegisterHotKey(HWND::default(), id, mods, vk).is_ok() {
                    reg.push(id);
                }
            }
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                if msg.message == WM_HOTKEY {
                    let id = msg.wParam.0 as i32;
                    if let Some(&(_, _, act)) = specs.iter().find(|s| s.0 == id) {
                        on_action(act);
                    }
                }
            }
            for id in reg {
                let _ = UnregisterHotKey(HWND::default(), id);
            }
        });
        Self {
            tid,
            thread: Some(thread),
        }
    }
}

impl Drop for GlobalHotkeyManager {
    fn drop(&mut self) {
        let t = *self.tid.lock().unwrap();
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

// =============================================================================
// 5. Laptop Battery Indicator Overlay (Esc key: red pulse <20%, green charging)
// =============================================================================

pub struct BatteryOverlay {
    last_poll: Instant,
    on_battery: bool,
    charging: bool,
    pct: u8,
    phase: f32,
}

impl BatteryOverlay {
    pub fn new() -> Self {
        Self {
            last_poll: Instant::now() - Duration::from_secs(10),
            on_battery: false,
            charging: false,
            pct: 100,
            phase: 0.0,
        }
    }

    pub fn apply(&mut self, grid: &mut Grid, brightness: f32, dt: f32) {
        if self.last_poll.elapsed() >= Duration::from_secs(5) {
            self.last_poll = Instant::now();
            let mut st = SYSTEM_POWER_STATUS::default();
            if unsafe { GetSystemPowerStatus(&mut st) }.is_ok() {
                self.on_battery = st.ACLineStatus == 0;
                self.charging = (st.BatteryFlag & 8) != 0;
                self.pct = st.BatteryLifePercent;
            }
        }
        self.phase += dt * 4.5;
        if self.on_battery && self.pct <= 20 && self.pct != 255 {
            let pulse = 0.25 + 0.75 * (0.5 + 0.5 * self.phase.sin());
            let r = (255.0 * pulse * brightness) as u8;
            grid.set(0, 0, [r, 0, 0]);
        } else if self.charging {
            let pulse = 0.35 + 0.35 * (0.5 + 0.5 * (self.phase * 0.5).sin());
            let g = (220.0 * pulse * brightness) as u8;
            grid.set(0, 0, [0, g, (40.0 * pulse * brightness) as u8]);
        }
    }
}

// =============================================================================
// 6. Pomodoro Focus Timer Overlay (Number row 1..0 progress bar)
// =============================================================================

#[derive(Clone)]
pub struct PomodoroTimer {
    pub running: bool,
    pub is_break: bool,
    pub remaining_sec: f32,
    pub flash_timer: f32,
}

impl PomodoroTimer {
    pub const FOCUS_SECS: f32 = 25.0 * 60.0;
    pub const BREAK_SECS: f32 = 5.0 * 60.0;

    pub fn new() -> Self {
        Self {
            running: false,
            is_break: false,
            remaining_sec: Self::FOCUS_SECS,
            flash_timer: 0.0,
        }
    }

    pub fn toggle(&mut self) {
        self.running = !self.running;
    }

    pub fn reset(&mut self) {
        self.running = false;
        self.remaining_sec = if self.is_break {
            Self::BREAK_SECS
        } else {
            Self::FOCUS_SECS
        };
        self.flash_timer = 0.0;
    }

    pub fn switch_phase(&mut self) {
        self.is_break = !self.is_break;
        self.remaining_sec = if self.is_break {
            Self::BREAK_SECS
        } else {
            Self::FOCUS_SECS
        };
        self.flash_timer = 0.0;
    }

    pub fn tick(&mut self, dt: f32) {
        if self.flash_timer > 0.0 {
            self.flash_timer = (self.flash_timer - dt).max(0.0);
        }
        if !self.running {
            return;
        }
        self.remaining_sec -= dt;
        if self.remaining_sec <= 0.0 {
            self.is_break = !self.is_break;
            self.remaining_sec = if self.is_break {
                Self::BREAK_SECS
            } else {
                Self::FOCUS_SECS
            };
            self.flash_timer = 3.0;
        }
    }

    pub fn apply(&self, grid: &mut Grid, brightness: f32) {
        if !self.running && self.flash_timer <= 0.0 {
            return;
        }
        if grid.cols < 11 || grid.rows < 2 {
            return;
        }
        let total = if self.is_break {
            Self::BREAK_SECS
        } else {
            Self::FOCUS_SECS
        };
        let frac = (self.remaining_sec / total).clamp(0.0, 1.0);
        let lit = frac * 10.0;

        if self.flash_timer > 0.0 {
            let blink = ((self.flash_timer * 6.0) as i32) % 2 == 0;
            let col = if blink {
                [(255.0 * brightness) as u8, (255.0 * brightness) as u8, (255.0 * brightness) as u8]
            } else {
                [0, (220.0 * brightness) as u8, (120.0 * brightness) as u8]
            };
            for c in 1..=10 {
                grid.set(c, 1, col);
            }
            return;
        }

        let base_col = if self.is_break {
            [0.15f32, 0.95, 0.45] // emerald break
        } else {
            [0.15f32, 0.72, 1.0] // focus cyan-blue
        };
        for i in 0..10 {
            let fill = (lit - i as f32).clamp(0.0, 1.0);
            if fill >= 0.05 {
                let v = (0.25 + 0.75 * fill) * brightness;
                grid.set(
                    1 + i,
                    1,
                    [
                        (base_col[0] * v * 255.0) as u8,
                        (base_col[1] * v * 255.0) as u8,
                        (base_col[2] * v * 255.0) as u8,
                    ],
                );
            } else {
                grid.set(1 + i, 1, [0, 0, 0]);
            }
        }
    }
}

// =============================================================================
// 7. Foreground App Watcher (App-Aware Profile Auto-Switching) + Local Hour
// =============================================================================

pub struct ForegroundAppWatcher {
    last_poll: Instant,
    last_exe: String,
}

impl ForegroundAppWatcher {
    pub fn new() -> Self {
        Self {
            last_poll: Instant::now() - Duration::from_secs(5),
            last_exe: String::new(),
        }
    }

    pub fn poll(&mut self) -> Option<String> {
        if self.last_poll.elapsed() < Duration::from_millis(1500) {
            return None;
        }
        self.last_poll = Instant::now();
        let exe = get_foreground_exe_name()?;
        if exe != self.last_exe {
            self.last_exe = exe.clone();
            Some(exe)
        } else {
            None
        }
    }
}

fn get_foreground_exe_name() -> Option<String> {
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == 0 {
            return None;
        }
        let hproc = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = vec![0u16; 512];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            hproc,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        )
        .is_ok();
        let _ = CloseHandle(hproc);
        if !ok || len == 0 {
            return None;
        }
        let full = String::from_utf16_lossy(&buf[..len as usize]);
        let name = full.rsplit(['\\', '/']).next()?.to_ascii_lowercase();
        Some(name)
    }
}

pub fn current_local_hour() -> u8 {
    unsafe { GetLocalTime().wHour as u8 }
}

// =============================================================================
// 8. Window Maximize / Minimize Lighting Wave Overlay (Pure Event-Driven WinEventHook)
// =============================================================================

#[derive(Clone, Copy)]
enum WinAnimKind {
    Expand,   // Maximize or restore from minimized -> center-out cyan-white burst
    Collapse, // Minimize or un-maximize -> edges-inward amber wave collapsing toward bottom row
}

struct WinAnim {
    kind: WinAnimKind,
    t: f32, // 0.0 -> 1.0
}

static WIN_FX_QUEUE: Mutex<Option<Arc<Mutex<Vec<WinAnimKind>>>>> = Mutex::new(None);
static WIN_ZOOM_MAP: Mutex<Option<HashMap<isize, bool>>> = Mutex::new(None);

unsafe extern "system" fn win_event_proc(
    _hook: HWINEVENTHOOK,
    event: u32,
    hwnd: HWND,
    id_object: i32,
    id_child: i32,
    _event_thread: u32,
    _event_time: u32,
) {
    if hwnd.0.is_null() {
        return;
    }
    let kind = match event {
        EVENT_SYSTEM_MINIMIZESTART => Some(WinAnimKind::Collapse),
        EVENT_SYSTEM_MINIMIZEEND => Some(WinAnimKind::Expand),
        EVENT_OBJECT_LOCATIONCHANGE if id_object == OBJID_WINDOW.0 && id_child == 0 => {
            let now_zoomed = IsZoomed(hwnd).as_bool();
            let mut guard = WIN_ZOOM_MAP.lock().unwrap();
            let map = guard.get_or_insert_with(HashMap::new);
            let id = hwnd.0 as isize;
            let res = match map.get(&id).copied() {
                Some(was_zoomed) if now_zoomed && !was_zoomed => Some(WinAnimKind::Expand),
                Some(was_zoomed) if !now_zoomed && was_zoomed => Some(WinAnimKind::Collapse),
                None if now_zoomed => Some(WinAnimKind::Expand),
                _ => None,
            };
            if map.len() > 128 {
                map.clear();
            }
            map.insert(id, now_zoomed);
            res
        }
        _ => None,
    };

    if let Some(k) = kind {
        if let Some(q) = WIN_FX_QUEUE.lock().unwrap().as_ref() {
            q.lock().unwrap().push(k);
        }
    }
}

pub struct WindowFxOverlay {
    queue: Arc<Mutex<Vec<WinAnimKind>>>,
    tid: Arc<Mutex<u32>>,
    thread: Option<JoinHandle<()>>,
    last_trigger: Instant,
    anims: Vec<WinAnim>,
}

impl WindowFxOverlay {
    pub fn new() -> Self {
        let queue = Arc::new(Mutex::new(Vec::new()));
        *WIN_FX_QUEUE.lock().unwrap() = Some(Arc::clone(&queue));
        *WIN_ZOOM_MAP.lock().unwrap() = Some(HashMap::new());

        let tid = Arc::new(Mutex::new(0u32));
        let tid_clone = Arc::clone(&tid);
        let thread = thread::spawn(move || unsafe {
            *tid_clone.lock().unwrap() = GetCurrentThreadId();
            let flags = WINEVENT_OUTOFCONTEXT | WINEVENT_SKIPOWNPROCESS;
            let h_min = SetWinEventHook(
                EVENT_SYSTEM_MINIMIZESTART,
                EVENT_SYSTEM_MINIMIZEEND,
                None,
                Some(win_event_proc),
                0,
                0,
                flags,
            );
            let h_loc = SetWinEventHook(
                EVENT_OBJECT_LOCATIONCHANGE,
                EVENT_OBJECT_LOCATIONCHANGE,
                None,
                Some(win_event_proc),
                0,
                0,
                flags,
            );
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {}
            if !h_min.is_invalid() {
                let _ = UnhookWinEvent(h_min);
            }
            if !h_loc.is_invalid() {
                let _ = UnhookWinEvent(h_loc);
            }
        });

        Self {
            queue,
            tid,
            thread: Some(thread),
            last_trigger: Instant::now() - Duration::from_secs(1),
            anims: Vec::new(),
        }
    }

    pub fn update_and_apply(&mut self, grid: &mut Grid, brightness: f32, dt: f32) {
        let pending = {
            let mut q = self.queue.lock().unwrap();
            std::mem::take(&mut *q)
        };
        if let Some(kind) = pending.into_iter().last() {
            if self.last_trigger.elapsed() >= Duration::from_millis(160) {
                self.last_trigger = Instant::now();
                self.anims.push(WinAnim { kind, t: 0.0 });
            }
        }

        if self.anims.is_empty() {
            return;
        }

        const DURATION: f32 = 0.55;
        for a in &mut self.anims {
            a.t += dt / DURATION;
        }
        self.anims.retain(|a| a.t < 1.0);

        let cx = (grid.cols as f32 - 1.0) * 0.5;
        let max_r = (cx * cx + (grid.rows as f32).powi(2)).sqrt() + 1.0;

        for a in &self.anims {
            let ease = 1.0 - (1.0 - a.t).powi(3);
            let fade = (1.0 - a.t).powf(0.75);
            let (cy, target_r, base_rgb) = match a.kind {
                WinAnimKind::Expand => (
                    (grid.rows as f32 - 1.0) * 0.5,
                    ease * max_r,
                    [130.0f32, 240.0, 255.0],
                ),
                WinAnimKind::Collapse => (
                    grid.rows as f32 - 0.5,
                    (1.0 - ease) * max_r,
                    [255.0f32, 165.0, 55.0],
                ),
            };

            for c in 0..grid.cols {
                for r in 0..grid.rows {
                    let dx = c as f32 - cx;
                    let dy = (r as f32 - cy) * 1.3;
                    let dist = (dx * dx + dy * dy).sqrt();
                    let ring = (-((dist - target_r).powi(2)) / 3.2).exp() * fade;
                    if ring > 0.04 {
                        let cur = grid.get(c, r);
                        let ar = (base_rgb[0] * ring * brightness) as u16;
                        let ag = (base_rgb[1] * ring * brightness) as u16;
                        let ab = (base_rgb[2] * ring * brightness) as u16;
                        grid.set(
                            c,
                            r,
                            [
                                (cur[0] as u16 + ar).min(255) as u8,
                                (cur[1] as u16 + ag).min(255) as u8,
                                (cur[2] as u16 + ab).min(255) as u8,
                            ],
                        );
                    }
                }
            }
        }
    }
}

impl Drop for WindowFxOverlay {
    fn drop(&mut self) {
        let t = *self.tid.lock().unwrap();
        if t != 0 {
            unsafe {
                let _ = PostThreadMessageW(t, WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}
