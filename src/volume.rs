use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;
use windows::Win32::Media::Audio::{eConsole, eRender, IMMDeviceEnumerator, MMDeviceEnumerator};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_MULTITHREADED,
};

struct SharedVolume {
    volume: f32, // 0.0..=1.0
    muted: bool,
    pending_vol: Option<f32>,
    pending_mute: Option<bool>,
}

pub struct VolumeController {
    shared: Arc<Mutex<SharedVolume>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
}

impl VolumeController {
    pub fn start() -> Self {
        let shared = Arc::new(Mutex::new(SharedVolume {
            volume: 0.5,
            muted: false,
            pending_vol: None,
            pending_mute: None,
        }));
        let running = Arc::new(AtomicBool::new(true));
        let s_clone = Arc::clone(&shared);
        let r_clone = Arc::clone(&running);

        let thread = thread::spawn(move || {
            unsafe {
                let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            }
            let mut last_poll = Instant::now() - Duration::from_secs(1);

            while r_clone.load(Ordering::SeqCst) {
                let (pv, pm) = {
                    let mut s = s_clone.lock().unwrap();
                    (s.pending_vol.take(), s.pending_mute.take())
                };

                if pv.is_some() || pm.is_some() || last_poll.elapsed() >= Duration::from_millis(250)
                {
                    if let Some(ep) = get_default_endpoint_volume() {
                        unsafe {
                            if let Some(v) = pv {
                                let _ = ep.SetMasterVolumeLevelScalar(v.clamp(0.0, 1.0), std::ptr::null());
                                if v > 0.0 {
                                    let _ = ep.SetMute(false, std::ptr::null());
                                }
                            }
                            if let Some(m) = pm {
                                let _ = ep.SetMute(m, std::ptr::null());
                            }
                            if last_poll.elapsed() >= Duration::from_millis(250) && pv.is_none() && pm.is_none() {
                                last_poll = Instant::now();
                                if let (Ok(v), Ok(m)) = (ep.GetMasterVolumeLevelScalar(), ep.GetMute()) {
                                    let mut s = s_clone.lock().unwrap();
                                    if s.pending_vol.is_none() {
                                        s.volume = v.clamp(0.0, 1.0);
                                    }
                                    if s.pending_mute.is_none() {
                                        s.muted = m.as_bool();
                                    }
                                }
                            }
                        }
                    } else {
                        last_poll = Instant::now();
                    }
                }

                thread::sleep(Duration::from_millis(30));
            }

            unsafe {
                CoUninitialize();
            }
        });

        Self {
            shared,
            running,
            thread: Some(thread),
        }
    }

    pub fn get(&self) -> (f32, bool) {
        let s = self.shared.lock().unwrap();
        (s.volume, s.muted)
    }

    pub fn set_volume(&self, v: f32) {
        let mut s = self.shared.lock().unwrap();
        let clamped = v.clamp(0.0, 1.0);
        s.volume = clamped;
        if clamped > 0.0 {
            s.muted = false;
        }
        s.pending_vol = Some(clamped);
    }

    pub fn toggle_mute(&self) {
        let mut s = self.shared.lock().unwrap();
        let next = !s.muted;
        s.muted = next;
        s.pending_mute = Some(next);
    }
}

impl Drop for VolumeController {
    fn drop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }
}

fn get_default_endpoint_volume() -> Option<IAudioEndpointVolume> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
        let device = enumerator.GetDefaultAudioEndpoint(eRender, eConsole).ok()?;
        device.Activate(CLSCTX_ALL, None).ok()
    }
}
