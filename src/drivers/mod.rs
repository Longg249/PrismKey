pub mod aula_wired;
pub mod aula_wireless;
pub mod openrgb;
pub mod win_hid;

use aula_wired::AulaWiredDriver;
use aula_wireless::AulaWirelessDriver;
use openrgb::OpenRgbDriver;

#[derive(Clone)]
pub struct Grid {
    pub cols: usize,
    pub rows: usize,
    pub data: Vec<[u8; 3]>,
}

impl Grid {
    pub fn new(cols: usize, rows: usize) -> Self {
        Self {
            cols: cols.max(1),
            rows: rows.max(1),
            data: vec![[0, 0, 0]; cols.max(1) * rows.max(1)],
        }
    }

    #[inline]
    pub fn get(&self, c: usize, r: usize) -> [u8; 3] {
        self.data[c * self.rows + r]
    }

    #[inline]
    pub fn set(&mut self, c: usize, r: usize, rgb: [u8; 3]) {
        self.data[c * self.rows + r] = rgb;
    }
}

#[derive(Clone, Debug)]
pub struct DeviceInfo {
    pub short_label: String,
    pub vendor: String,
    pub product: String,
    pub connection: String,
    pub vid_pid: String,
    pub firmware: String,
    pub serial: String,
    pub matrix: String,
    pub tooltip: String,
}

impl Default for DeviceInfo {
    fn default() -> Self {
        Self {
            short_label: "Connecting...".into(),
            vendor: "-".into(),
            product: "Scanning...".into(),
            connection: "-".into(),
            vid_pid: "-".into(),
            firmware: "-".into(),
            serial: "N/A".into(),
            matrix: "16x6".into(),
            tooltip: "Scanning connected keyboards...".into(),
        }
    }
}

pub trait KeyboardDriver: Send {
    fn id(&self) -> &'static str;
    fn device_info(&self) -> DeviceInfo;
    fn cols(&self) -> usize;
    fn rows(&self) -> usize;
    fn send_grid(&mut self, grid: &Grid, force: bool) -> bool;
    fn set_side_light(&mut self, _mode: u8, _speed: u8, _brightness: u8, _rgb: [u8; 3]) -> bool {
        false
    }
    fn close(&mut self);
}

pub struct PreviewDriver;

impl KeyboardDriver for PreviewDriver {
    fn id(&self) -> &'static str {
        "preview"
    }
    fn device_info(&self) -> DeviceInfo {
        DeviceInfo {
            short_label: "Preview Mode".into(),
            vendor: "Virtual".into(),
            product: "On-Screen Preview".into(),
            connection: "Demo (No Hardware)".into(),
            vid_pid: "N/A".into(),
            firmware: "-".into(),
            serial: "N/A".into(),
            matrix: "16x6 (Virtual)".into(),
            tooltip: "No physical keyboard connected.\nRunning live on-screen RGB preview (16x6).".into(),
        }
    }
    fn cols(&self) -> usize {
        16
    }
    fn rows(&self) -> usize {
        6
    }
    fn send_grid(&mut self, _grid: &Grid, _force: bool) -> bool {
        true
    }
    fn close(&mut self) {}
}

pub fn create_driver(name: &str, openrgb_host: &str, openrgb_port: u16) -> Box<dyn KeyboardDriver> {
    match name {
        "aula-wired" => AulaWiredDriver::open()
            .map(|d| Box::new(d) as Box<dyn KeyboardDriver>)
            .unwrap_or_else(|_| Box::new(PreviewDriver)),
        "aula-24g" => AulaWirelessDriver::open()
            .map(|d| Box::new(d) as Box<dyn KeyboardDriver>)
            .unwrap_or_else(|_| Box::new(PreviewDriver)),
        "openrgb" => OpenRgbDriver::open(openrgb_host, openrgb_port)
            .map(|d| Box::new(d) as Box<dyn KeyboardDriver>)
            .unwrap_or_else(|_| Box::new(PreviewDriver)),
        "preview" => Box::new(PreviewDriver),
        _ => {
            // Auto priority: Wired -> OpenRGB -> 2.4GHz Wireless -> Preview
            if let Ok(d) = AulaWiredDriver::open() {
                return Box::new(d);
            }
            if let Ok(d) = OpenRgbDriver::open(openrgb_host, openrgb_port) {
                return Box::new(d);
            }
            if let Ok(d) = AulaWirelessDriver::open() {
                return Box::new(d);
            }
            Box::new(PreviewDriver)
        }
    }
}
