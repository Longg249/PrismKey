use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;
use windows::Win32::Devices::Display::{
    DestroyPhysicalMonitor, GetMonitorBrightness, GetMonitorContrast,
    GetNumberOfPhysicalMonitorsFromHMONITOR, GetPhysicalMonitorsFromHMONITOR, SetMonitorBrightness,
    SetMonitorContrast, SetVCPFeature, PHYSICAL_MONITOR,
};
use windows::Win32::Foundation::{BOOL, LPARAM, RECT};
use windows::Win32::Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR};

#[derive(Clone, Debug)]
pub struct MonitorItem {
    pub name: String,
    pub min: u32,
    pub cur: u32,
    pub max: u32,
    pub contrast_min: u32,
    pub contrast_cur: u32,
    pub contrast_max: u32,
    pub has_contrast: bool,
}

#[derive(Clone, Copy)]
enum MonitorAction {
    Brightness(usize, u32),
    Contrast(usize, u32),
    Input(usize, u32),
    AllBrightness(u32),
}

struct SharedMonitors {
    items: Vec<MonitorItem>,
    pending: Vec<MonitorAction>,
    need_rescan: bool,
}

pub struct MonitorController {
    shared: Arc<Mutex<SharedMonitors>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl MonitorController {
    pub fn start() -> Self {
        let shared = Arc::new(Mutex::new(SharedMonitors {
            items: Vec::new(),
            pending: Vec::new(),
            need_rescan: true,
        }));
        let running = Arc::new(AtomicBool::new(true));
        let s_clone = Arc::clone(&shared);
        let r_clone = Arc::clone(&running);

        let thread = thread::spawn(move || {
            let mut handles: Vec<PHYSICAL_MONITOR> = Vec::new();

            while r_clone.load(Ordering::SeqCst) {
                let (do_rescan, actions) = {
                    let mut s = s_clone.lock().unwrap();
                    let rs = std::mem::take(&mut s.need_rescan);
                    let acts = std::mem::take(&mut s.pending);
                    (rs, acts)
                };

                if do_rescan {
                    for pm in handles.drain(..) {
                        unsafe {
                            let _ = DestroyPhysicalMonitor(pm.hPhysicalMonitor);
                        }
                    }
                    let (new_handles, new_items) = enumerate_ddcci_monitors();
                    handles = new_handles;
                    s_clone.lock().unwrap().items = new_items;
                }

                for act in actions {
                    match act {
                        MonitorAction::Brightness(idx, val) => {
                            if let Some(pm) = handles.get(idx) {
                                unsafe {
                                    let _ = SetMonitorBrightness(pm.hPhysicalMonitor, val);
                                }
                            }
                        }
                        MonitorAction::Contrast(idx, val) => {
                            if let Some(pm) = handles.get(idx) {
                                unsafe {
                                    let _ = SetMonitorContrast(pm.hPhysicalMonitor, val);
                                }
                            }
                        }
                        MonitorAction::Input(idx, vcp_val) => {
                            if let Some(pm) = handles.get(idx) {
                                unsafe {
                                    let _ = SetVCPFeature(pm.hPhysicalMonitor, 0x60, vcp_val);
                                }
                            }
                        }
                        MonitorAction::AllBrightness(val) => {
                            for pm in &handles {
                                unsafe {
                                    let _ = SetMonitorBrightness(pm.hPhysicalMonitor, val);
                                }
                            }
                        }
                    }
                }

                thread::sleep(Duration::from_millis(40));
            }

            for pm in handles.drain(..) {
                unsafe {
                    let _ = DestroyPhysicalMonitor(pm.hPhysicalMonitor);
                }
            }
        });

        Self {
            shared,
            running,
            thread: Some(thread),
        }
    }

    pub fn monitors(&self) -> Vec<MonitorItem> {
        self.shared.lock().unwrap().items.clone()
    }

    pub fn set_brightness(&self, idx: usize, val: u32) {
        let mut s = self.shared.lock().unwrap();
        if let Some(item) = s.items.get_mut(idx) {
            let clamped = val.clamp(item.min, item.max);
            item.cur = clamped;
            s.pending.retain(|a| !matches!(a, MonitorAction::Brightness(i, _) if *i == idx));
            s.pending.push(MonitorAction::Brightness(idx, clamped));
        }
    }

    pub fn set_contrast(&self, idx: usize, val: u32) {
        let mut s = self.shared.lock().unwrap();
        if let Some(item) = s.items.get_mut(idx) {
            if item.has_contrast {
                let clamped = val.clamp(item.contrast_min, item.contrast_max);
                item.contrast_cur = clamped;
                s.pending.retain(|a| !matches!(a, MonitorAction::Contrast(i, _) if *i == idx));
                s.pending.push(MonitorAction::Contrast(idx, clamped));
            }
        }
    }

    pub fn set_input(&self, idx: usize, vcp_val: u32) {
        let mut s = self.shared.lock().unwrap();
        if idx < s.items.len() {
            s.pending.push(MonitorAction::Input(idx, vcp_val));
        }
    }

    pub fn set_all_brightness(&self, pct: u32) {
        let mut s = self.shared.lock().unwrap();
        for item in &mut s.items {
            item.cur = pct.clamp(item.min, item.max);
        }
        s.pending.retain(|a| !matches!(a, MonitorAction::AllBrightness(_)));
        s.pending.push(MonitorAction::AllBrightness(pct.min(100)));
    }

    pub fn all_brightness_setter(&self) -> Arc<dyn Fn(u32) + Send + Sync> {
        let shared = Arc::clone(&self.shared);
        Arc::new(move |pct: u32| {
            let mut s = shared.lock().unwrap();
            for item in &mut s.items {
                item.cur = pct.clamp(item.min, item.max);
            }
            s.pending.retain(|a| !matches!(a, MonitorAction::AllBrightness(_)));
            s.pending.push(MonitorAction::AllBrightness(pct.min(100)));
        })
    }

    pub fn rescan(&self) {
        self.shared.lock().unwrap().need_rescan = true;
    }

    pub fn adjuster(&self) -> Arc<dyn Fn(i32) + Send + Sync> {
        let shared = Arc::clone(&self.shared);
        Arc::new(move |delta: i32| {
            let mut s = shared.lock().unwrap();
            let count = s.items.len();
            for idx in 0..count {
                let item = &mut s.items[idx];
                let next = (item.cur as i32 + delta).clamp(item.min as i32, item.max as i32) as u32;
                if next != item.cur {
                    item.cur = next;
                    s.pending.retain(|a| !matches!(a, MonitorAction::Brightness(i, _) if *i == idx));
                    s.pending.push(MonitorAction::Brightness(idx, next));
                }
            }
        })
    }
}

impl Drop for MonitorController {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

unsafe extern "system" fn enum_proc(
    hmon: HMONITOR,
    _hdc: HDC,
    _rect: *mut RECT,
    lparam: LPARAM,
) -> BOOL {
    let list = &mut *(lparam.0 as *mut Vec<HMONITOR>);
    list.push(hmon);
    BOOL(1)
}

fn enumerate_ddcci_monitors() -> (Vec<PHYSICAL_MONITOR>, Vec<MonitorItem>) {
    let mut hmons: Vec<HMONITOR> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(
            HDC::default(),
            None,
            Some(enum_proc),
            LPARAM(&mut hmons as *mut Vec<HMONITOR> as isize),
        );
    }

    let mut handles = Vec::new();
    let mut items = Vec::new();
    for hmon in hmons {
        let mut count = 0u32;
        if unsafe { GetNumberOfPhysicalMonitorsFromHMONITOR(hmon, &mut count) }.is_err()
            || count == 0
        {
            continue;
        }
        let mut arr = vec![PHYSICAL_MONITOR::default(); count as usize];
        if unsafe { GetPhysicalMonitorsFromHMONITOR(hmon, &mut arr) }.is_err() {
            continue;
        }
        for pm in arr {
            let (mut mn, mut cur, mut mx) = (0u32, 0u32, 0u32);
            let ok = unsafe {
                GetMonitorBrightness(pm.hPhysicalMonitor, &mut mn, &mut cur, &mut mx) != 0
            };
            if ok && mx > mn {
                let desc = pm.szPhysicalMonitorDescription;
                let len = desc.iter().position(|&c| c == 0).unwrap_or(desc.len());
                let raw_name = String::from_utf16_lossy(&desc[..len])
                    .trim()
                    .to_string();
                let label = if raw_name.is_empty() || raw_name == "Generic PnP Monitor" {
                    format!("HDMI Monitor {}", items.len() + 1)
                } else {
                    raw_name
                };
                let (mut cmn, mut ccur, mut cmx) = (0u32, 0u32, 0u32);
                let has_contrast = unsafe {
                    GetMonitorContrast(pm.hPhysicalMonitor, &mut cmn, &mut ccur, &mut cmx) != 0
                        && cmx > cmn
                };
                handles.push(pm);
                items.push(MonitorItem {
                    name: label,
                    min: mn,
                    cur,
                    max: mx,
                    contrast_min: cmn,
                    contrast_cur: ccur,
                    contrast_max: cmx,
                    has_contrast,
                });
            } else {
                unsafe {
                    let _ = DestroyPhysicalMonitor(pm.hPhysicalMonitor);
                }
            }
        }
    }
    (handles, items)
}
