use super::aula_wired::DEFAULT_75_LEDS;
use super::win_hid::{enumerate_hid, HidHandle};
use super::{DeviceInfo, Grid, KeyboardDriver};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const COMPX_VIDS: &[u16] = &[0x3554];
const REPORT_ID: u8 = 0x13;
const CMD_LIGHTING: u8 = 0x88;
const FRAME_LEN: usize = 20;
const CHUNK_PAYLOAD: usize = 14;
const LEN_BIAS: u8 = 16;
const MAX_CHUNKS: usize = 8;
const MAX_PAYLOAD: usize = CHUNK_PAYLOAD * MAX_CHUNKS; // 112 bytes (clean 8 FPS radio budget)
const CHUNK_GAP: Duration = Duration::from_millis(13);
const MIN_FRAME_PERIOD: Duration = Duration::from_millis(115);

fn rgb_to_hsv(r: f32, g: f32, b: f32) -> (f32, f32, f32) {
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let d = max - min;
    let s = if max == 0.0 { 0.0 } else { d / max };
    let h = if d == 0.0 {
        0.0
    } else if max == r {
        ((g - b) / d).rem_euclid(6.0) / 6.0
    } else if max == g {
        (((b - r) / d) + 2.0) / 6.0
    } else {
        (((r - g) / d) + 4.0) / 6.0
    };
    (h, s, max)
}

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [u8; 3] {
    let h6 = (h.rem_euclid(1.0)) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    let (r, g, b) = match i.rem_euclid(6) {
        0 => (v, t, p),
        1 => (q, v, p),
        2 => (p, v, t),
        3 => (p, q, v),
        4 => (t, p, v),
        _ => (v, p, q),
    };
    [
        (r.clamp(0.0, 1.0) * 255.0) as u8,
        (g.clamp(0.0, 1.0) * 255.0) as u8,
        (b.clamp(0.0, 1.0) * 255.0) as u8,
    ]
}

fn quantize_rgb(rgb: [u8; 3]) -> [u8; 3] {
    if rgb[0] < 22 && rgb[1] < 22 && rgb[2] < 22 {
        return [0, 0, 0];
    }
    let (h, s, v) = rgb_to_hsv(rgb[0] as f32 / 255.0, rgb[1] as f32 / 255.0, rgb[2] as f32 / 255.0);
    let h_q = ((h * 8.0).round() as i32).rem_euclid(8) as f32 / 8.0;
    let s_q = if s < 0.25 { 0.0 } else { 1.0 };
    let v_q = ((v * 3.0).round() / 3.0).max(0.34);
    hsv_to_rgb(h_q, s_q, v_q)
}

fn build_frames(payload: &[u8]) -> Vec<[u8; FRAME_LEN]> {
    let chunks: Vec<&[u8]> = payload.chunks(CHUNK_PAYLOAD).collect();
    let total = chunks.len() as u8;
    let mut frames = Vec::with_capacity(chunks.len());
    for (idx, ch) in chunks.iter().enumerate() {
        let mut f = [0u8; FRAME_LEN];
        f[0] = REPORT_ID;
        f[1] = CMD_LIGHTING;
        f[2] = total;
        f[3] = idx as u8;
        f[4] = LEN_BIAS + ch.len() as u8;
        f[5..5 + ch.len()].copy_from_slice(ch);
        let csum: u32 = f[..19].iter().map(|&b| b as u32).sum();
        f[19] = (csum & 0xFF) as u8;
        frames.push(f);
    }
    frames
}

pub struct AulaWirelessDriver {
    handle: HidHandle,
    vendor: String,
    product: String,
    serial: String,
    vid: u16,
    pid: u16,
    rev: u16,
    last_payload: Vec<u8>,
    last_chunk: Instant,
    last_frame_start: Instant,
}

impl AulaWirelessDriver {
    pub fn open() -> Result<Self, String> {
        for d in enumerate_hid(COMPX_VIDS) {
            if d.usage_page == 0xFF02 && d.output_report_len as usize == FRAME_LEN {
                if let Some(h) = HidHandle::open_rw(&d.path) {
                    return Ok(Self {
                        handle: h,
                        vendor: if d.manufacturer.is_empty() { "Compx".into() } else { d.manufacturer.clone() },
                        product: if d.product.is_empty() { "2.4G Wireless".into() } else { d.product.clone() },
                        serial: d.serial.clone(),
                        vid: d.vendor_id,
                        pid: d.product_id,
                        rev: d.version_number,
                        last_payload: Vec::new(),
                        last_chunk: Instant::now() - CHUNK_GAP,
                        last_frame_start: Instant::now() - MIN_FRAME_PERIOD,
                    });
                }
            }
        }
        Err("No Aula/Compx 2.4 GHz wireless receiver found (VID:3554).".into())
    }
}

impl KeyboardDriver for AulaWirelessDriver {
    fn id(&self) -> &'static str {
        "aula-24g"
    }
    fn device_info(&self) -> DeviceInfo {
        let short = if self.product.len() > 22 {
            format!("{}...", &self.product[..20])
        } else {
            self.product.clone()
        };
        let serial_txt = if self.serial.is_empty() {
            "N/A"
        } else {
            &self.serial
        };
        let vid_pid = format!("{:04X}:{:04X}", self.vid, self.pid);
        let fw = format!("0x{:04X}", self.rev);
        let matrix = format!("16x6 ({} LEDs)", DEFAULT_75_LEDS.len());
        DeviceInfo {
            short_label: short,
            vendor: self.vendor.clone(),
            product: self.product.clone(),
            connection: "2.4 GHz Wireless (~8.5 FPS)".into(),
            vid_pid: vid_pid.clone(),
            firmware: fw.clone(),
            serial: serial_txt.into(),
            matrix: matrix.clone(),
            tooltip: format!(
                "Device: {}\nVendor: {}\nConnection: 2.4 GHz Wireless\nVID:PID: {}\nFirmware Rev: {}\nSerial: {}\nMatrix: {}",
                self.product, self.vendor, vid_pid, fw, serial_txt, matrix
            ),
        }
    }
    fn cols(&self) -> usize {
        16
    }
    fn rows(&self) -> usize {
        6
    }

    fn send_grid(&mut self, grid: &Grid, force: bool) -> bool {
        if !force && self.last_frame_start.elapsed() < MIN_FRAME_PERIOD {
            return true;
        }

        let mut groups: HashMap<[u8; 3], Vec<u8>> = HashMap::new();
        for &idx in DEFAULT_75_LEDS {
            let c = idx / 6;
            let r = idx % 6;
            if c < grid.cols && r < grid.rows {
                let q = quantize_rgb(grid.get(c, r));
                if q != [0, 0, 0] {
                    groups.entry(q).or_default().push(idx as u8);
                }
            }
        }

        let mut ordered: Vec<([u8; 3], Vec<u8>)> = groups.into_iter().collect();
        ordered.sort_by(|a, b| b.1.len().cmp(&a.1.len()));

        let mut payload = Vec::with_capacity(MAX_PAYLOAD);
        for (rgb, leds) in ordered {
            let rem = MAX_PAYLOAD.saturating_sub(payload.len());
            if rem < 5 {
                break;
            }
            let take = leds.len().min(rem - 4);
            payload.extend_from_slice(&[rgb[0], rgb[1], rgb[2], take as u8]);
            payload.extend_from_slice(&leds[..take]);
        }

        if payload.is_empty() || (!force && payload == self.last_payload) {
            return true;
        }

        self.last_frame_start = Instant::now();
        let frames = build_frames(&payload);
        let mut ok = true;
        for f in frames {
            let elapsed = self.last_chunk.elapsed();
            if elapsed < CHUNK_GAP {
                std::thread::sleep(CHUNK_GAP - elapsed);
            }
            if !self.handle.write_output(&f) {
                ok = false;
                break;
            }
            self.last_chunk = Instant::now();
        }
        if ok {
            self.last_payload = payload;
        }
        ok
    }

    fn close(&mut self) {}
}
