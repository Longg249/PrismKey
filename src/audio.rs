use rustfft::{num_complex::Complex, FftPlanner};
use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Media::Audio::{
    eCapture, eConsole, eRender, IAudioCaptureClient, IAudioClient, IMMDeviceEnumerator,
    MMDeviceEnumerator, AUDCLNT_SHAREMODE_SHARED, AUDCLNT_STREAMFLAGS_LOOPBACK,
    DEVICE_STATE_ACTIVE, WAVEFORMATEX,
};
use windows::Win32::System::Com::{
    CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
    COINIT_MULTITHREADED, STGM_READ,
};
use windows::Win32::UI::Shell::PropertiesSystem::PROPERTYKEY;

const PKEY_DEVICE_FRIENDLY_NAME: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

#[derive(Clone, Debug)]
pub struct AudioDeviceItem {
    pub id: String,
    pub name: String,
}

pub fn enumerate_audio_devices(use_mic: bool) -> Vec<AudioDeviceItem> {
    let mut out = Vec::new();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        if let Ok(enumerator) =
            CoCreateInstance::<_, IMMDeviceEnumerator>(&MMDeviceEnumerator, None, CLSCTX_ALL)
        {
            let flow = if use_mic { eCapture } else { eRender };
            if let Ok(col) = enumerator.EnumAudioEndpoints(flow, DEVICE_STATE_ACTIVE) {
                let count = col.GetCount().unwrap_or(0);
                for i in 0..count {
                    if let Ok(dev) = col.Item(i) {
                        let id = dev
                            .GetId()
                            .ok()
                            .and_then(|p| {
                                let s = p.to_string().ok();
                                CoTaskMemFree(Some(p.0 as *const _));
                                s
                            })
                            .unwrap_or_default();
                        let name = read_device_friendly_name(&dev)
                            .unwrap_or_else(|| format!("Audio Device {}", i + 1));
                        if !id.is_empty() {
                            out.push(AudioDeviceItem { id, name });
                        }
                    }
                }
            }
        }
    }
    out
}

unsafe fn read_device_friendly_name(
    dev: &windows::Win32::Media::Audio::IMMDevice,
) -> Option<String> {
    let store = dev.OpenPropertyStore(STGM_READ).ok()?;
    let val = store.GetValue(&PKEY_DEVICE_FRIENDLY_NAME).ok()?;
    let s = val.to_string();
    let trimmed = s.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(trimmed.to_string())
    }
}

const FFT_SIZE: usize = 2048;

pub struct AudioFrame {
    pub bands: Vec<f32>,
    pub peaks: Vec<f32>,
    pub bass: f32,
    pub mid: f32,
    pub treble: f32,
    pub is_beat: bool,
    pub silence_sec: f32,
}

struct SharedAudio {
    ring: Vec<f32>,
    sample_rate: u32,
    device_name: String,
    last_sound: Instant,
}

pub struct AudioAnalyzer {
    num_bands: usize,
    use_mic: bool,
    device_id: String,
    shared: Arc<Mutex<SharedAudio>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,

    window: Vec<f32>,
    band_bins: Vec<(usize, usize)>,
    last_rate: u32,
    agc_peak: f32,
    smooth_bands: Vec<f32>,
    peaks: Vec<f32>,
    bass_hist: VecDeque<f32>,
    last_beat: Instant,
    fft_planner: FftPlanner<f32>,
}

impl AudioAnalyzer {
    pub fn new(num_bands: usize, use_mic: bool, device_id: String) -> Self {
        let nb = num_bands.max(4);
        let window: Vec<f32> = (0..FFT_SIZE)
            .map(|i| {
                let x = std::f32::consts::TAU * i as f32 / (FFT_SIZE - 1) as f32;
                0.5 * (1.0 - x.cos())
            })
            .collect();
        let mut a = Self {
            num_bands: nb,
            use_mic,
            device_id,
            shared: Arc::new(Mutex::new(SharedAudio {
                ring: vec![0.0; FFT_SIZE],
                sample_rate: 48000,
                device_name: "WASAPI Loopback".into(),
                last_sound: Instant::now(),
            })),
            running: Arc::new(AtomicBool::new(false)),
            thread: None,
            window,
            band_bins: Vec::new(),
            last_rate: 0,
            agc_peak: 0.05,
            smooth_bands: vec![0.0; nb],
            peaks: vec![0.0; nb],
            bass_hist: VecDeque::with_capacity(25),
            last_beat: Instant::now() - Duration::from_secs(1),
            fft_planner: FftPlanner::new(),
        };
        a.compute_bins(48000);
        a
    }

    pub fn start(&mut self) {
        self.stop();
        self.running.store(true, Ordering::SeqCst);
        let shared = Arc::clone(&self.shared);
        let running = Arc::clone(&self.running);
        let use_mic = self.use_mic;
        let device_id = self.device_id.clone();
        self.thread = Some(thread::spawn(move || {
            wasapi_capture_loop(shared, running, use_mic, device_id);
        }));
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
    }

    pub fn device_name(&self) -> String {
        self.shared
            .lock()
            .map(|s| s.device_name.clone())
            .unwrap_or_default()
    }

    fn compute_bins(&mut self, sr: u32) {
        self.last_rate = sr;
        let f_min = 35.0f32;
        let f_max = (sr as f32 * 0.45).min(12000.0);
        let ratio = (f_max / f_min).powf(1.0 / self.num_bands as f32);
        let bin_hz = sr as f32 / FFT_SIZE as f32;
        let max_bin = FFT_SIZE / 2;
        self.band_bins.clear();
        for i in 0..self.num_bands {
            let f0 = f_min * ratio.powi(i as i32);
            let f1 = f_min * ratio.powi((i + 1) as i32);
            let lo = ((f0 / bin_hz).floor() as usize).min(max_bin - 1);
            let hi = ((f1 / bin_hz).ceil() as usize).max(lo + 1).min(max_bin);
            self.band_bins.push((lo, hi));
        }
    }

    pub fn sample(
        &mut self,
        sensitivity: f32,
        smoothing: f32,
        bass_gain: f32,
        mid_gain: f32,
        treble_gain: f32,
    ) -> AudioFrame {
        let (buf, sr, silence_sec) = {
            let s = self.shared.lock().unwrap();
            (s.ring.clone(), s.sample_rate, s.last_sound.elapsed().as_secs_f32())
        };
        if sr != self.last_rate && sr >= 8000 {
            self.compute_bins(sr);
        }

        let rms = (buf.iter().map(|&x| x * x).sum::<f32>() / buf.len() as f32).sqrt();
        let fall = smoothing.clamp(0.35, 0.92);
        if rms < 1e-4 {
            for b in &mut self.smooth_bands {
                *b *= fall;
                if *b < 0.01 {
                    *b = 0.0;
                }
            }
            for p in &mut self.peaks {
                *p *= 0.85;
                if *p < 0.01 {
                    *p = 0.0;
                }
            }
            return AudioFrame {
                bands: self.smooth_bands.clone(),
                peaks: self.peaks.clone(),
                bass: 0.0,
                mid: 0.0,
                treble: 0.0,
                is_beat: false,
                silence_sec,
            };
        }

        let mut complex: Vec<Complex<f32>> = buf
            .iter()
            .zip(self.window.iter())
            .map(|(&s, &w)| Complex::new(s * w, 0.0))
            .collect();
        let fft = self.fft_planner.plan_fft_forward(FFT_SIZE);
        fft.process(&mut complex);

        let inv = 1.0 / (FFT_SIZE as f32 * 0.5);
        let mut raw = vec![0.0f32; self.num_bands];
        let mut frame_max = 0.0f32;
        for (i, &(lo, hi)) in self.band_bins.iter().enumerate() {
            let mut sum = 0.0f32;
            for bin in lo..hi {
                sum += complex[bin].norm() * inv;
            }
            let weight = 1.0 + (i as f32 / self.num_bands as f32) * 1.4;
            let v = (sum / (hi - lo) as f32) * weight;
            raw[i] = v;
            if v > frame_max {
                frame_max = v;
            }
        }

        if frame_max > self.agc_peak {
            self.agc_peak = self.agc_peak * 0.65 + frame_max * 0.35;
        } else {
            self.agc_peak = (self.agc_peak * 0.985).max(0.008);
        }

        let b_end = (self.num_bands / 4).max(1);
        let m_end = ((self.num_bands * 5) / 8).max(b_end + 1);

        for i in 0..self.num_bands {
            let eq = if i < b_end {
                bass_gain
            } else if i < m_end {
                mid_gain
            } else {
                treble_gain
            };
            let norm = ((raw[i] / (self.agc_peak + 1e-6)) * sensitivity * eq)
                .clamp(0.0, 1.0)
                .powf(0.82);
            if norm > self.smooth_bands[i] {
                self.smooth_bands[i] = self.smooth_bands[i] * 0.25 + norm * 0.75;
            } else {
                self.smooth_bands[i] = self.smooth_bands[i] * fall + norm * (1.0 - fall);
            }
            self.peaks[i] = self.smooth_bands[i].max(self.peaks[i] * 0.90);
        }

        let bass = self.smooth_bands[..b_end].iter().sum::<f32>() / b_end as f32;
        let mid = self.smooth_bands[b_end..m_end].iter().sum::<f32>() / (m_end - b_end) as f32;
        let treble = self.smooth_bands[m_end..].iter().sum::<f32>()
            / (self.num_bands - m_end).max(1) as f32;

        let avg_bass = if self.bass_hist.is_empty() {
            0.0
        } else {
            self.bass_hist.iter().sum::<f32>() / self.bass_hist.len() as f32
        };
        if self.bass_hist.len() >= 25 {
            self.bass_hist.pop_front();
        }
        self.bass_hist.push_back(bass);

        let is_beat = bass > 0.32
            && bass > avg_bass * 1.32
            && self.last_beat.elapsed() > Duration::from_millis(160);
        if is_beat {
            self.last_beat = Instant::now();
        }

        AudioFrame {
            bands: self.smooth_bands.clone(),
            peaks: self.peaks.clone(),
            bass,
            mid,
            treble,
            is_beat,
            silence_sec: 0.0,
        }
    }
}

impl Drop for AudioAnalyzer {
    fn drop(&mut self) {
        self.stop();
    }
}

fn wasapi_capture_loop(
    shared: Arc<Mutex<SharedAudio>>,
    running: Arc<AtomicBool>,
    use_mic: bool,
    target_device_id: String,
) {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }

    while running.load(Ordering::SeqCst) {
        if let Err(err) = run_wasapi_session(&shared, &running, use_mic, &target_device_id) {
            if let Ok(mut s) = shared.lock() {
                s.device_name = format!("Reconnecting audio ({err})...");
            }
            thread::sleep(Duration::from_millis(800));
        }
    }

    unsafe {
        CoUninitialize();
    }
}

fn run_wasapi_session(
    shared: &Arc<Mutex<SharedAudio>>,
    running: &Arc<AtomicBool>,
    use_mic: bool,
    target_device_id: &str,
) -> Result<(), String> {
    unsafe {
        let enumerator: IMMDeviceEnumerator =
            CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).map_err(|e| e.to_string())?;
        let flow = if use_mic { eCapture } else { eRender };
        let device = if !target_device_id.is_empty() {
            let wide: Vec<u16> = target_device_id
                .encode_utf16()
                .chain(std::iter::once(0))
                .collect();
            enumerator
                .GetDevice(PCWSTR(wide.as_ptr()))
                .or_else(|_| enumerator.GetDefaultAudioEndpoint(flow, eConsole))
                .map_err(|e| e.to_string())?
        } else {
            enumerator
                .GetDefaultAudioEndpoint(flow, eConsole)
                .map_err(|e| e.to_string())?
        };
        let friendly = read_device_friendly_name(&device);
        let dev_id = device
            .GetId()
            .ok()
            .and_then(|p| {
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const _));
                s
            })
            .unwrap_or_default();

        let client: IAudioClient = device
            .Activate(CLSCTX_ALL, None)
            .map_err(|e| e.to_string())?;
        let fmt_ptr = client.GetMixFormat().map_err(|e| e.to_string())?;
        let fmt: WAVEFORMATEX = *fmt_ptr;
        let channels = fmt.nChannels.max(1) as usize;
        let sr = fmt.nSamplesPerSec.max(8000);
        let bits = fmt.wBitsPerSample;

        let flags = if use_mic { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK };
        let init_res = client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            flags,
            1_000_000, // 100 ms buffer
            0,
            fmt_ptr,
            None,
        );
        CoTaskMemFree(Some(fmt_ptr as *const _));
        init_res.map_err(|e| e.to_string())?;

        let capture: IAudioCaptureClient = client.GetService().map_err(|e| e.to_string())?;
        client.Start().map_err(|e| e.to_string())?;

        if let Ok(mut s) = shared.lock() {
            s.sample_rate = sr;
            if let Some(name) = friendly {
                let short: String = name.chars().take(24).collect();
                s.device_name = format!("{short} ({sr} Hz)");
            } else {
                s.device_name = if use_mic {
                    format!("Mic ({sr} Hz)")
                } else {
                    format!("System Audio ({sr} Hz)")
                };
            }
        }

        let mut last_dev_check = Instant::now();
        let mut mono_buf: Vec<f32> = Vec::with_capacity(2048);

        while running.load(Ordering::SeqCst) {
            // Check every 2.5s if Windows default speaker changed (hot-switch when using Default)
            if target_device_id.is_empty() && last_dev_check.elapsed() > Duration::from_millis(2500) {
                last_dev_check = Instant::now();
                if let Ok(cur_dev) = enumerator.GetDefaultAudioEndpoint(flow, eConsole) {
                    if let Ok(cur_id_p) = cur_dev.GetId() {
                        let cur_id = cur_id_p.to_string().ok();
                        CoTaskMemFree(Some(cur_id_p.0 as *const _));
                        if let Some(cid) = cur_id {
                            if cid != dev_id {
                                let _ = client.Stop();
                                return Ok(());
                            }
                        }
                    }
                }
            }

            let mut pkt_len = capture.GetNextPacketSize().unwrap_or(0);
            if pkt_len == 0 {
                thread::sleep(Duration::from_millis(8));
                continue;
            }

            while pkt_len > 0 {
                let mut data_ptr = std::ptr::null_mut();
                let mut num_frames = 0u32;
                let mut buf_flags = 0u32;
                if capture
                    .GetBuffer(&mut data_ptr, &mut num_frames, &mut buf_flags, None, None)
                    .is_err()
                {
                    break;
                }

                mono_buf.clear();
                let nf = num_frames as usize;
                let is_silent = (buf_flags & 0x2) != 0; // AUDCLNT_BUFFERFLAGS_SILENT
                if is_silent || data_ptr.is_null() {
                    mono_buf.resize(nf, 0.0);
                } else if bits == 32 {
                    let slice = std::slice::from_raw_parts(data_ptr as *const f32, nf * channels);
                    for frame in slice.chunks_exact(channels) {
                        let sum: f32 = frame.iter().sum();
                        mono_buf.push(sum / channels as f32);
                    }
                } else if bits == 16 {
                    let slice = std::slice::from_raw_parts(data_ptr as *const i16, nf * channels);
                    for frame in slice.chunks_exact(channels) {
                        let sum: f32 = frame.iter().map(|&v| v as f32 / 32768.0).sum();
                        mono_buf.push(sum / channels as f32);
                    }
                }
                let _ = capture.ReleaseBuffer(num_frames);

                if !mono_buf.is_empty() {
                    let peak = mono_buf.iter().fold(0.0f32, |m, &x| m.max(x.abs()));
                    if let Ok(mut s) = shared.lock() {
                        let n = mono_buf.len();
                        if n >= FFT_SIZE {
                            s.ring.copy_from_slice(&mono_buf[n - FFT_SIZE..]);
                        } else {
                            s.ring.rotate_left(n);
                            s.ring[FFT_SIZE - n..].copy_from_slice(&mono_buf);
                        }
                        if peak > 1e-4 {
                            s.last_sound = Instant::now();
                        }
                    }
                }

                pkt_len = capture.GetNextPacketSize().unwrap_or(0);
            }
        }

        let _ = client.Stop();
        Ok(())
    }
}
