use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, POINT, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NOTIFYICONDATAW,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyMenu, DestroyWindow,
    FindWindowW, GetCursorPos, GetMessageW, LoadIconW, PostMessageW, PostThreadMessageW,
    RegisterClassW, SetForegroundWindow, ShowWindow, TrackPopupMenu, CW_USEDEFAULT, HMENU,
    IDI_APPLICATION, MF_SEPARATOR, MF_STRING, MSG, SW_RESTORE, SW_SHOW, TPM_BOTTOMALIGN,
    TPM_LEFTALIGN, WM_APP, WM_CLOSE, WM_COMMAND, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_QUIT,
    WM_RBUTTONUP, WNDCLASSW, WS_EX_NOACTIVATE, WS_OVERLAPPED,
};

const WM_TRAY: u32 = WM_APP + 1;
const ID_SHOW: usize = 1001;
const ID_PAUSE: usize = 1002;
const ID_NEXT: usize = 1003;
const ID_QUIT: usize = 1004;

const WINDOW_TITLE: &str = "PrismKey — Keyboard RGB Studio";

#[derive(Debug, Clone, Copy)]
pub enum TrayAction {
    TogglePause,
    NextMode,
}

static TRAY_ACTIONS: Mutex<Option<Arc<Mutex<Vec<TrayAction>>>>> = Mutex::new(None);
static FORCE_QUIT_FLAG: Mutex<Option<Arc<AtomicBool>>> = Mutex::new(None);

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

fn find_main_hwnd() -> Option<HWND> {
    let title = to_wide(WINDOW_TITLE);
    let h = unsafe { FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) }.ok()?;
    if h.0.is_null() {
        None
    } else {
        Some(h)
    }
}

pub fn show_main_window() {
    if let Some(hwnd) = find_main_hwnd() {
        unsafe {
            let _ = ShowWindow(hwnd, SW_SHOW);
            let _ = ShowWindow(hwnd, SW_RESTORE);
            let _ = SetForegroundWindow(hwnd);
        }
    }
}

unsafe extern "system" fn tray_wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    match msg {
        WM_TRAY => {
            let ev = lparam.0 as u32;
            if ev == WM_LBUTTONUP || ev == WM_LBUTTONDBLCLK {
                show_main_window();
            } else if ev == WM_RBUTTONUP {
                show_context_menu(hwnd);
            }
            LRESULT(0)
        }
        WM_COMMAND => {
            let cmd = wparam.0 & 0xFFFF;
            match cmd {
                ID_SHOW => show_main_window(),
                ID_PAUSE => {
                    if let Some(q) = TRAY_ACTIONS.lock().unwrap().as_ref() {
                        q.lock().unwrap().push(TrayAction::TogglePause);
                    }
                }
                ID_NEXT => {
                    if let Some(q) = TRAY_ACTIONS.lock().unwrap().as_ref() {
                        q.lock().unwrap().push(TrayAction::NextMode);
                    }
                }
                ID_QUIT => {
                    if let Some(flag) = FORCE_QUIT_FLAG.lock().unwrap().as_ref() {
                        flag.store(true, Ordering::SeqCst);
                    }
                    if let Some(main_hwnd) = find_main_hwnd() {
                        let _ = ShowWindow(main_hwnd, SW_SHOW);
                        let _ = PostMessageW(main_hwnd, WM_CLOSE, WPARAM(0), LPARAM(0));
                    }
                }
                _ => {}
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

unsafe fn show_context_menu(hwnd: HWND) {
    let Ok(menu): Result<HMENU, _> = CreatePopupMenu() else {
        return;
    };
    let s_open = to_wide("Open PrismKey");
    let s_pause = to_wide("Pause / Resume");
    let s_next = to_wide("Next Effect");
    let s_quit = to_wide("Quit PrismKey");

    let _ = AppendMenuW(menu, MF_STRING, ID_SHOW, PCWSTR(s_open.as_ptr()));
    let _ = AppendMenuW(menu, MF_STRING, ID_PAUSE, PCWSTR(s_pause.as_ptr()));
    let _ = AppendMenuW(menu, MF_STRING, ID_NEXT, PCWSTR(s_next.as_ptr()));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, ID_QUIT, PCWSTR(s_quit.as_ptr()));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(menu, TPM_LEFTALIGN | TPM_BOTTOMALIGN, pt.x, pt.y, 0, hwnd, None);
    let _ = DestroyMenu(menu);
}

pub struct TrayManager {
    pub actions: Arc<Mutex<Vec<TrayAction>>>,
    pub force_quit: Arc<AtomicBool>,
    tid: Arc<Mutex<u32>>,
    thread: Option<JoinHandle<()>>,
}

impl TrayManager {
    pub fn start() -> Self {
        let actions = Arc::new(Mutex::new(Vec::new()));
        let force_quit = Arc::new(AtomicBool::new(false));
        *TRAY_ACTIONS.lock().unwrap() = Some(Arc::clone(&actions));
        *FORCE_QUIT_FLAG.lock().unwrap() = Some(Arc::clone(&force_quit));

        let tid = Arc::new(Mutex::new(0u32));
        let tid_clone = Arc::clone(&tid);

        let thread = thread::spawn(move || unsafe {
            *tid_clone.lock().unwrap() = GetCurrentThreadId();
            let hinst = GetModuleHandleW(None).unwrap_or_default();
            let class_name = to_wide("PrismKeyTrayHiddenClass");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(tray_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: PCWSTR(class_name.as_ptr()),
                ..Default::default()
            };
            RegisterClassW(&wc);

            let Ok(hwnd) = CreateWindowExW(
                WS_EX_NOACTIVATE,
                PCWSTR(class_name.as_ptr()),
                PCWSTR(class_name.as_ptr()),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                0,
                0,
                None,
                None,
                hinst,
                None,
            ) else {
                return;
            };

            let mut nid = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: hwnd,
                uID: 1,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
                uCallbackMessage: WM_TRAY,
                hIcon: LoadIconW(None, IDI_APPLICATION).unwrap_or_default(),
                ..Default::default()
            };
            let tip = to_wide("PrismKey RGB Studio (Click to open)");
            let n = tip.len().min(nid.szTip.len());
            nid.szTip[..n].copy_from_slice(&tip[..n]);

            let _ = Shell_NotifyIconW(NIM_ADD, &nid);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, HWND::default(), 0, 0).as_bool() {
                let _ = windows::Win32::UI::WindowsAndMessaging::TranslateMessage(&msg);
                windows::Win32::UI::WindowsAndMessaging::DispatchMessageW(&msg);
            }

            let _ = Shell_NotifyIconW(NIM_DELETE, &nid);
            let _ = DestroyWindow(hwnd);
        });

        Self {
            actions,
            force_quit,
            tid,
            thread: Some(thread),
        }
    }

    pub fn drain_actions(&self) -> Vec<TrayAction> {
        let mut q = self.actions.lock().unwrap();
        std::mem::take(&mut *q)
    }
}

impl Drop for TrayManager {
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
