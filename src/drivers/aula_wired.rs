use super::win_hid::{enumerate_hid, HidHandle};
use super::{DeviceInfo, Grid, KeyboardDriver};
use std::time::{Duration, Instant};

const SINOWEALTH_VIDS: &[u16] = &[0x258A, 0x320F];
const REPORT_ID: u8 = 0x06;
const HEADER_LEN: usize = 8;
const PAYLOAD_LEN: usize = 512;
const PACKET_LEN: usize = HEADER_LEN + PAYLOAD_LEN;

const CMD_WRITE_CONFIG: u8 = 0x04;
const CMD_READ_CONFIG: u8 = 0x84;
const CMD_STREAM: u8 = 0x08;
const CMD_READ_MATRIX: u8 = 0x83;

const ADDR_DEFAULT: [u8; 4] = [0x00, 0x00, 0x01, 0x00];
const ADDR_MATRIX: [u8; 4] = [0x00, 0x00, 0x00, 0x00];

const CONFIG_LEN: usize = 128;
const CONFIG_MAGIC: [u8; 2] = [0x5A, 0xA5];
const STREAM_SLOTS: usize = 126;
const STREAM_LEN: usize = STREAM_SLOTS * 3;

const MIN_FRAME_GAP: Duration = Duration::from_millis(48);
const CONFIG_SETTLE: Duration = Duration::from_millis(450);

const MODE_OFFSETS: [usize; 3] = [9, 10, 59];
const MODE_PER_KEY: [u8; 3] = [0x01, 0x15, 0x47];

pub const DEFAULT_75_LEDS: &[usize] = &[
    0, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21, 22, 24, 25, 26,
    27, 28, 30, 31, 32, 33, 34, 35, 36, 37, 38, 39, 40, 42, 43, 44, 45, 46, 48, 49, 50, 51, 52,
    53, 54, 55, 56, 57, 58, 59, 60, 61, 62, 63, 64, 65, 66, 67, 68, 69, 72, 73, 74, 78, 79, 80,
    81, 82, 83, 88, 89, 90, 91, 92, 93, 94, 95,
];

fn build_packet(cmd: u8, addr: [u8; 4], len: u16, payload: &[u8]) -> [u8; PACKET_LEN] {
    let mut pkt = [0u8; PACKET_LEN];
    pkt[0] = REPORT_ID;
    pkt[1] = cmd;
    pkt[2..6].copy_from_slice(&addr);
    pkt[6] = (len & 0xFF) as u8;
    pkt[7] = (len >> 8) as u8;
    let n = payload.len().min(PAYLOAD_LEN);
    pkt[HEADER_LEN..HEADER_LEN + n].copy_from_slice(&payload[..n]);
    pkt
}

pub struct AulaWiredDriver {
    handle: HidHandle,
    vendor: String,
    product: String,
    serial: String,
    vid: u16,
    pid: u16,
    rev: u16,
    original_config: [u8; CONFIG_LEN],
    config_modified: bool,
    active_leds: Vec<usize>,
    cols: usize,
    rows: usize,
    last_frame: Vec<u8>,
    last_send: Instant,
}

impl AulaWiredDriver {
    pub fn probe() -> Option<String> {
        for d in enumerate_hid(SINOWEALTH_VIDS) {
            if d.feature_report_len as usize == PACKET_LEN {
                return Some(format!(
                    "{} {} ({:04X}:{:04X})",
                    if d.manufacturer.is_empty() { "Aula" } else { &d.manufacturer },
                    if d.product.is_empty() { "Wired" } else { &d.product },
                    d.vendor_id,
                    d.product_id
                ));
            }
        }
        None
    }

    pub fn open() -> Result<Self, String> {
        for d in enumerate_hid(SINOWEALTH_VIDS) {
            if d.feature_report_len as usize != PACKET_LEN {
                continue;
            }
            let Some(h) = HidHandle::open_rw(&d.path) else {
                continue;
            };
            if let Some(cfg) = Self::read_config(&h) {
                let mut drv = Self {
                    handle: h,
                    vendor: if d.manufacturer.is_empty() { "Sinowealth".into() } else { d.manufacturer.clone() },
                    product: if d.product.is_empty() { "USB Keyboard".into() } else { d.product.clone() },
                    serial: d.serial.clone(),
                    vid: d.vendor_id,
                    pid: d.product_id,
                    rev: d.version_number,
                    original_config: cfg,
                    config_modified: false,
                    active_leds: DEFAULT_75_LEDS.to_vec(),
                    cols: 16,
                    rows: 6,
                    last_frame: Vec::new(),
                    last_send: Instant::now() - MIN_FRAME_GAP,
                };
                drv.load_matrix();
                drv.ensure_per_key_mode()?;
                return Ok(drv);
            }
        }
        Err("No wired Aula/Sinowealth USB-C keyboard found.".into())
    }

    fn read_config(h: &HidHandle) -> Option<[u8; CONFIG_LEN]> {
        let pkt = build_packet(CMD_READ_CONFIG, ADDR_DEFAULT, CONFIG_LEN as u16, &[]);
        for _ in 0..3 {
            if !h.set_feature(&pkt) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            let mut resp = [0u8; PACKET_LEN];
            resp[0] = REPORT_ID;
            if !h.get_feature(&mut resp) {
                std::thread::sleep(Duration::from_millis(20));
                continue;
            }
            let slice = &resp[HEADER_LEN..HEADER_LEN + CONFIG_LEN];
            if slice[CONFIG_LEN - 2..CONFIG_LEN] == CONFIG_MAGIC {
                let mut cfg = [0u8; CONFIG_LEN];
                cfg.copy_from_slice(slice);
                return Some(cfg);
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        None
    }

    fn load_matrix(&mut self) {
        let pkt = build_packet(CMD_READ_MATRIX, ADDR_MATRIX, PAYLOAD_LEN as u16, &[]);
        if !self.handle.set_feature(&pkt) {
            return;
        }
        let mut resp = [0u8; PACKET_LEN];
        resp[0] = REPORT_ID;
        if !self.handle.get_feature(&mut resp) {
            return;
        }
        let raw = &resp[HEADER_LEN..HEADER_LEN + PAYLOAD_LEN];
        let mut leds = Vec::new();
        for i in 0..STREAM_SLOTS {
            if raw[i * 4..i * 4 + 4].iter().any(|&b| b != 0) {
                leds.push(i);
            }
        }
        if leds.len() >= 50 {
            let max_idx = *leds.iter().max().unwrap_or(&95);
            self.active_leds = leds;
            self.rows = 6;
            self.cols = ((max_idx / self.rows) + 1).clamp(14, 21);
        }
    }

    fn ensure_per_key_mode(&mut self) -> Result<(), String> {
        let cur = [
            self.original_config[MODE_OFFSETS[0]],
            self.original_config[MODE_OFFSETS[1]],
            self.original_config[MODE_OFFSETS[2]],
        ];
        if cur == MODE_PER_KEY {
            return Ok(());
        }
        let mut new_cfg = self.original_config;
        for (i, &off) in MODE_OFFSETS.iter().enumerate() {
            new_cfg[off] = MODE_PER_KEY[i];
        }
        if new_cfg[CONFIG_LEN - 2..CONFIG_LEN] != CONFIG_MAGIC {
            return Err("Invalid config magic signature.".into());
        }
        let pkt = build_packet(CMD_WRITE_CONFIG, ADDR_DEFAULT, CONFIG_LEN as u16, &new_cfg);
        if !self.handle.set_feature(&pkt) {
            return Err("Failed to switch keyboard to Per-Key RGB mode.".into());
        }
        self.config_modified = true;
        std::thread::sleep(CONFIG_SETTLE);
        Ok(())
    }
}

impl KeyboardDriver for AulaWiredDriver {
    fn id(&self) -> &'static str {
        "aula-wired"
    }
    fn device_info(&self) -> DeviceInfo {
        let short = if self.product.len() > 20 {
            format!("{}... ({} LEDs)", &self.product[..18], self.active_leds.len())
        } else {
            format!("{} ({} LEDs)", self.product, self.active_leds.len())
        };
        let serial_txt = if self.serial.is_empty() {
            "N/A"
        } else {
            &self.serial
        };
        let vid_pid = format!("{:04X}:{:04X}", self.vid, self.pid);
        let fw = format!("0x{:04X}", self.rev);
        let matrix = format!("{}x{} ({} LEDs)", self.cols, self.rows, self.active_leds.len());
        DeviceInfo {
            short_label: short,
            vendor: self.vendor.clone(),
            product: self.product.clone(),
            connection: "USB-C Wired (~20.8 FPS)".into(),
            vid_pid: vid_pid.clone(),
            firmware: fw.clone(),
            serial: serial_txt.into(),
            matrix: matrix.clone(),
            tooltip: format!(
                "Device: {}\nVendor: {}\nConnection: USB-C Wired\nVID:PID: {}\nFirmware Rev: {}\nSerial: {}\nMatrix: {}",
                self.product, self.vendor, vid_pid, fw, serial_txt, matrix
            ),
        }
    }
    fn cols(&self) -> usize {
        self.cols
    }
    fn rows(&self) -> usize {
        self.rows
    }

    fn send_grid(&mut self, grid: &Grid, force: bool) -> bool {
        // Apply LED PWM gamma (~2.0) so physical keyboard brightness & fades match sRGB preview 1:1
        #[inline]
        fn led_gamma(v: u8) -> u8 {
            if v == 0 {
                return 0;
            }
            let x = v as f32 / 255.0;
            ((x * x) * 255.0).round().clamp(1.0, 255.0) as u8
        }

        let mut payload = vec![0u8; STREAM_LEN];
        for &idx in &self.active_leds {
            if idx >= STREAM_SLOTS {
                continue;
            }
            let c = idx / self.rows;
            let r = idx % self.rows;
            if c < grid.cols && r < grid.rows {
                let rgb = grid.get(c, r);
                payload[idx * 3] = led_gamma(rgb[0]);
                payload[idx * 3 + 1] = led_gamma(rgb[1]);
                payload[idx * 3 + 2] = led_gamma(rgb[2]);
            }
        }
        if !force && payload == self.last_frame {
            return true;
        }
        let elapsed = self.last_send.elapsed();
        if elapsed < MIN_FRAME_GAP {
            std::thread::sleep(MIN_FRAME_GAP - elapsed);
        }
        let pkt = build_packet(CMD_STREAM, ADDR_DEFAULT, STREAM_LEN as u16, &payload);
        let ok = self.handle.set_feature(&pkt);
        self.last_send = Instant::now();
        if ok {
            self.last_frame = payload;
        }
        ok
    }

    fn set_side_light(&mut self, mode: u8, speed: u8, brightness: u8, rgb: [u8; 3]) -> bool {
        // Safe read-modify-write of 0x84 config block (validated against 5A A5 magic)
        let Some(mut cfg) = Self::read_config(&self.handle) else {
            return false;
        };
        if cfg[CONFIG_LEN - 2..CONFIG_LEN] != CONFIG_MAGIC {
            return false;
        }
        // Keep per-key mode active on main keys while updating side light bytes 18..24
        for (i, &off) in MODE_OFFSETS.iter().enumerate() {
            cfg[off] = MODE_PER_KEY[i];
        }
        cfg[18] = mode.min(4);
        cfg[19] = speed.min(4);
        cfg[20] = brightness.min(4);
        cfg[22] = rgb[0];
        cfg[23] = rgb[1];
        cfg[24] = rgb[2];

        let pkt = build_packet(CMD_WRITE_CONFIG, ADDR_DEFAULT, CONFIG_LEN as u16, &cfg);
        let ok = self.handle.set_feature(&pkt);
        if ok {
            std::thread::sleep(CONFIG_SETTLE);
            self.last_frame.clear(); // force immediate key repaint after firmware settle
        }
        ok
    }

    fn close(&mut self) {
        if self.config_modified && self.original_config[CONFIG_LEN - 2..CONFIG_LEN] == CONFIG_MAGIC
        {
            let pkt = build_packet(
                CMD_WRITE_CONFIG,
                ADDR_DEFAULT,
                CONFIG_LEN as u16,
                &self.original_config,
            );
            let _ = self.handle.set_feature(&pkt);
            self.config_modified = false;
        }
    }
}

impl Drop for AulaWiredDriver {
    fn drop(&mut self) {
        self.close();
    }
}
