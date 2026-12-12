use serde::{Deserialize, Serialize};
use std::path::PathBuf;

pub const MUSIC_MODES: &[&str] = &[
    // Equalizer & Rhythm
    "bars",
    "mirror",
    "vu",
    "pulse",
    "ecg",
    "waterfall",
    "clash",
    // Dynamic & FX
    "ripple",
    "wave",
    "vortex",
    "radar",
    "knight",
    "confetti",
    "lightning",
    "bounce",
];

pub const MUSIC_CATEGORIES: &[(&str, &[&str])] = &[
    ("Equalizer", &["bars", "mirror", "vu", "pulse", "ecg", "waterfall", "clash"]),
    ("Dynamic FX", &["ripple", "wave", "vortex", "radar", "knight", "confetti", "lightning", "bounce"]),
];

pub const CUSTOM_MODES: &[&str] = &[
    // Smooth Flow
    "custom_rainbow",
    "custom_aurora",
    "custom_breathe",
    "custom_gradient",
    "custom_solid",
    // Living Scenes
    "custom_starlight",
    "custom_rain",
    "custom_fire",
    "custom_lava",
    "custom_tide",
    "custom_snake",
    // Screen & Interactive
    "ambilight",
    "heatmap",
    "custom_paint",
];

pub const CUSTOM_CATEGORIES: &[(&str, &[&str])] = &[
    ("Smooth Flow", &["custom_rainbow", "custom_aurora", "custom_breathe", "custom_gradient", "custom_solid"]),
    ("Living Scenes", &["custom_starlight", "custom_rain", "custom_fire", "custom_lava", "custom_tide", "custom_snake"]),
    ("Screen & Typing", &["ambilight", "heatmap", "custom_paint"]),
];

pub const THEMES: &[&str] = &[
    "rainbow",
    "cyberpunk",
    "fire",
    "ocean",
    "matrix",
    "sunset",
    "aurora",
    "ice",
    "custom",
];

pub const IDLE_MODES: &[&str] = &["use_custom", "off", "none"];
pub const DRIVERS: &[&str] = &["auto", "aula-wired", "aula-24g", "openrgb", "preview"];

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub driver: String,
    pub openrgb_host: String,
    pub openrgb_port: u16,
    pub multi_openrgb_sync: bool,

    pub effect_tab: String, // "music" or "custom"
    pub mode: String,       // active music effect
    pub custom_mode: String, // active custom / no-music effect
    pub theme: String,
    pub custom_color: [u8; 3],
    pub brightness: f32,
    pub sensitivity: f32,
    pub speed: f32,
    pub smoothing: f32,

    pub auto_cycle: bool,
    pub auto_cycle_sec: f32,

    pub idle_mode: String,
    pub idle_timeout_sec: f32,

    pub typing_ripple: bool,
    pub sys_monitor_frow: bool,
    pub window_fx_overlay: bool,
    pub pure_black_bg: bool,
    pub use_mic: bool,
    pub audio_device_id: String, // empty = Windows Default

    // 3-Band EQ Sensitivity Gains
    pub bass_gain: f32,
    pub mid_gain: f32,
    pub treble_gain: f32,

    // Smart Automation & Utility Overlays
    pub app_aware_profiles: bool,
    pub battery_indicator: bool,
    pub night_schedule: bool,
    pub night_start_hour: u8,
    pub night_kb_bright: f32,
    pub night_hdmi_bright: u32,

    // Per-Key Paint Canvas (16x6 = 96 entries)
    pub paint_colors: Vec<[u8; 3]>,

    // Aula Wired Side Light (bytes 18..24 of 0x84 config block)
    pub side_mode: u8,
    pub side_speed: u8,
    pub side_brightness: u8,
    pub side_color: [u8; 3],
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            driver: "auto".into(),
            openrgb_host: "127.0.0.1".into(),
            openrgb_port: 6742,
            multi_openrgb_sync: false,
            effect_tab: "music".into(),
            mode: "bars".into(),
            custom_mode: "custom_rainbow".into(),
            theme: "rainbow".into(),
            custom_color: [0, 220, 255],
            brightness: 0.85,
            sensitivity: 1.15,
            speed: 1.0,
            smoothing: 0.65,
            auto_cycle: false,
            auto_cycle_sec: 20.0,
            idle_mode: "use_custom".into(),
            idle_timeout_sec: 5.0,
            typing_ripple: false,
            sys_monitor_frow: false,
            window_fx_overlay: true,
            pure_black_bg: true,
            use_mic: false,
            audio_device_id: String::new(),
            bass_gain: 1.0,
            mid_gain: 1.0,
            treble_gain: 1.0,
            app_aware_profiles: false,
            battery_indicator: false,
            night_schedule: false,
            night_start_hour: 22,
            night_kb_bright: 0.45,
            night_hdmi_bright: 35,
            paint_colors: vec![[0, 0, 0]; 96],
            side_mode: 1,
            side_speed: 2,
            side_brightness: 2,
            side_color: [0, 255, 180],
        }
    }
}

pub fn config_path() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("config.json")))
        .unwrap_or_else(|| PathBuf::from("config.json"))
}

pub fn load_config() -> AppConfig {
    let path = config_path();
    std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_config(cfg: &AppConfig) {
    let path = config_path();
    if let Ok(json) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, json);
    }
}
