#![windows_subsystem = "windows"]

mod audio;
mod config;
mod drivers;
mod engine;
mod features;
mod monitor;
mod startup;
mod tray;
mod visualizer;
mod volume;

use config::{
    load_config, save_config, CUSTOM_CATEGORIES, CUSTOM_MODES, DRIVERS, IDLE_MODES,
    MUSIC_CATEGORIES, MUSIC_MODES, THEMES,
};
use eframe::egui::{self, Color32, IconData, Margin, RichText, Rounding, Stroke, Vec2};
use engine::MusicRgbEngine;
use monitor::MonitorController;
use std::sync::atomic::Ordering;
use std::time::Duration;
use tray::{TrayAction, TrayManager};
use volume::VolumeController;

// Restrained Monochrome Studio Palette (Wootility / Teenage Engineering inspired)
// Let the keyboard's own RGB be the only neon color on screen.
const BG_SIDEBAR: Color32 = Color32::from_rgb(17, 17, 19);
const BG_MAIN: Color32 = Color32::from_rgb(23, 23, 26);
const SURFACE: Color32 = Color32::from_rgb(31, 31, 35);
const SURFACE_HOVER: Color32 = Color32::from_rgb(41, 41, 47);
const BORDER_SUBTLE: Color32 = Color32::from_rgb(43, 43, 49);
const TEXT_PRIMARY: Color32 = Color32::from_rgb(242, 242, 244);
const TEXT_SECONDARY: Color32 = Color32::from_rgb(161, 161, 170);
const TEXT_DIM: Color32 = Color32::from_rgb(113, 113, 122);
const ACTIVE_FILL: Color32 = Color32::from_rgb(244, 244, 246);
const ACTIVE_TEXT: Color32 = Color32::from_rgb(16, 16, 18);
const SIGNAL_GREEN: Color32 = Color32::from_rgb(52, 211, 153);
const SIGNAL_AMBER: Color32 = Color32::from_rgb(245, 158, 11);
const SIGNAL_RED: Color32 = Color32::from_rgb(239, 68, 68);

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Lighting,
    PaintProfiles,
    Hardware,
    AudioDisplay,
}

fn mode_label(m: &str) -> &'static str {
    match m {
        "bars" => "Bars",
        "mirror" => "Mirror",
        "vu" => "VU Meter",
        "pulse" => "Pulse",
        "ecg" => "Heartbeat",
        "waterfall" => "Waterfall",
        "clash" => "Bass Clash",
        "ripple" => "Ripple",
        "wave" => "Wave",
        "vortex" => "Vortex",
        "radar" => "Radar",
        "knight" => "Knight",
        "confetti" => "Confetti",
        "lightning" => "Lightning",
        "bounce" => "Bounce",
        "custom_rainbow" => "Rainbow Wave",
        "custom_aurora" => "Aurora",
        "custom_breathe" => "Breathing",
        "custom_gradient" => "Gradient",
        "custom_solid" => "Solid Color",
        "custom_starlight" => "Starlight",
        "custom_rain" => "Ambient Rain",
        "custom_fire" => "Fireplace",
        "custom_lava" => "Lava Lamp",
        "custom_tide" => "Ocean Tide",
        "custom_snake" => "RGB Snake",
        "ambilight" => "Ambilight",
        "heatmap" => "Heatmap",
        "custom_paint" => "Per-Key Paint",
        _ => "Effect",
    }
}

fn idle_label(im: &str) -> &'static str {
    match im {
        "use_custom" => "Switch to Standalone",
        "off" => "Turn off LEDs",
        "none" => "Keep music effect",
        _ => "Switch to Standalone",
    }
}

fn create_window_icon() -> IconData {
    let size = 32usize;
    let mut rgba = vec![0u8; size * size * 4];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / (size - 1) as f32;
            let fy = y as f32 / (size - 1) as f32;
            let dx = (fx - 0.5).abs();
            let dy = (fy - 0.5).abs();
            let in_box = dx < 0.44 && dy < 0.44 && (dx + dy) < 0.78;
            let off = (y * size + x) * 4;
            if in_box {
                let is_dot = x >= 20 && x <= 24 && y >= 7 && y <= 11;
                let is_keys = x >= 7 && x <= 24 && y >= 16 && y <= 23 && ((x - 7) % 5 < 3) && ((y - 16) % 4 < 3);
                if is_dot {
                    rgba[off] = 245;
                    rgba[off + 1] = 158;
                    rgba[off + 2] = 11;
                    rgba[off + 3] = 255;
                } else if is_keys {
                    rgba[off] = 242;
                    rgba[off + 1] = 242;
                    rgba[off + 2] = 244;
                    rgba[off + 3] = 255;
                } else {
                    rgba[off] = 24;
                    rgba[off + 1] = 24;
                    rgba[off + 2] = 27;
                    rgba[off + 3] = 255;
                }
            }
        }
    }
    IconData {
        rgba,
        width: size as u32,
        height: size as u32,
    }
}

fn configure_style(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.panel_fill = BG_MAIN;
    v.window_fill = BG_MAIN;
    v.extreme_bg_color = Color32::from_rgb(44, 44, 50);
    v.slider_trailing_fill = true;

    v.widgets.noninteractive.bg_fill = SURFACE;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT_SECONDARY);

    v.widgets.inactive.bg_fill = SURFACE;
    v.widgets.inactive.weak_bg_fill = SURFACE;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, BORDER_SUBTLE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT_PRIMARY);
    v.widgets.inactive.rounding = Rounding::same(5.0);

    v.widgets.hovered.bg_fill = SURFACE_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(82, 82, 91));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::WHITE);
    v.widgets.hovered.rounding = Rounding::same(5.0);

    v.widgets.active.bg_fill = ACTIVE_FILL;
    v.widgets.active.bg_stroke = Stroke::NONE;
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, ACTIVE_TEXT);
    v.widgets.active.rounding = Rounding::same(5.0);

    v.selection.bg_fill = Color32::from_rgb(212, 212, 216);
    v.selection.stroke = Stroke::new(1.0_f32, Color32::WHITE);
    ctx.set_visuals(v);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 7.0);
    style.spacing.button_padding = Vec2::new(9.0, 4.5);
    ctx.set_style(style);
}

struct KeyCapDef {
    col: usize,
    row: usize,
    x: f32,
    w: f32,
    is_knob: bool,
}

const PHYSICAL_75_KEYS: &[KeyCapDef] = &[
    KeyCapDef { col: 0, row: 0, x: 0.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 2, row: 0, x: 1.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 3, row: 0, x: 2.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 4, row: 0, x: 3.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 5, row: 0, x: 4.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 6, row: 0, x: 5.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 7, row: 0, x: 6.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 8, row: 0, x: 7.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 0, x: 8.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 0, x: 10.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 11, row: 0, x: 11.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 12, row: 0, x: 12.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 0, x: 13.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 15, row: 0, x: 15.0, w: 1.0, is_knob: true },
    KeyCapDef { col: 0, row: 1, x: 0.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 1, row: 1, x: 1.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 2, row: 1, x: 2.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 3, row: 1, x: 3.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 4, row: 1, x: 4.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 5, row: 1, x: 5.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 6, row: 1, x: 6.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 7, row: 1, x: 7.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 8, row: 1, x: 8.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 1, x: 9.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 1, x: 10.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 11, row: 1, x: 11.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 12, row: 1, x: 12.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 1, x: 13.0, w: 2.0, is_knob: false },
    KeyCapDef { col: 15, row: 1, x: 15.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 0, row: 2, x: 0.0, w: 1.5, is_knob: false },
    KeyCapDef { col: 1, row: 2, x: 1.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 2, row: 2, x: 2.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 3, row: 2, x: 3.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 4, row: 2, x: 4.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 5, row: 2, x: 5.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 6, row: 2, x: 6.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 7, row: 2, x: 7.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 8, row: 2, x: 8.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 2, x: 9.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 2, x: 10.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 11, row: 2, x: 11.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 12, row: 2, x: 12.5, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 2, x: 13.5, w: 1.5, is_knob: false },
    KeyCapDef { col: 15, row: 2, x: 15.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 0, row: 3, x: 0.0, w: 1.75, is_knob: false },
    KeyCapDef { col: 1, row: 3, x: 1.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 2, row: 3, x: 2.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 3, row: 3, x: 3.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 4, row: 3, x: 4.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 5, row: 3, x: 5.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 6, row: 3, x: 6.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 7, row: 3, x: 7.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 8, row: 3, x: 8.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 3, x: 9.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 3, x: 10.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 11, row: 3, x: 11.75, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 3, x: 12.75, w: 2.25, is_knob: false },
    KeyCapDef { col: 15, row: 3, x: 15.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 0, row: 4, x: 0.0, w: 2.25, is_knob: false },
    KeyCapDef { col: 1, row: 4, x: 2.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 2, row: 4, x: 3.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 3, row: 4, x: 4.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 4, row: 4, x: 5.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 5, row: 4, x: 6.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 6, row: 4, x: 7.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 7, row: 4, x: 8.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 8, row: 4, x: 9.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 4, x: 10.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 4, x: 11.25, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 4, x: 12.25, w: 1.75, is_knob: false },
    KeyCapDef { col: 14, row: 4, x: 14.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 15, row: 4, x: 15.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 0, row: 5, x: 0.0, w: 1.25, is_knob: false },
    KeyCapDef { col: 1, row: 5, x: 1.25, w: 1.25, is_knob: false },
    KeyCapDef { col: 2, row: 5, x: 2.5, w: 1.25, is_knob: false },
    KeyCapDef { col: 5, row: 5, x: 3.75, w: 6.25, is_knob: false },
    KeyCapDef { col: 8, row: 5, x: 10.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 9, row: 5, x: 11.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 10, row: 5, x: 12.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 13, row: 5, x: 13.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 14, row: 5, x: 14.0, w: 1.0, is_knob: false },
    KeyCapDef { col: 15, row: 5, x: 15.0, w: 1.0, is_knob: false },
];

fn draw_keycap(painter: &egui::Painter, kr: egui::Rect, rgb: [u8; 3], is_knob: bool) {
    let lum = (rgb[0] as u16 + rgb[1] as u16 + rgb[2] as u16) / 3;
    let is_lit = lum > 6;

    if is_knob {
        let c = kr.center();
        let rad = (kr.width().min(kr.height()) * 0.48).max(6.0);
        painter.circle_filled(c, rad + 1.5, Color32::from_rgb(10, 10, 12));
        painter.circle(
            c,
            rad,
            Color32::from_rgb(38, 38, 44),
            Stroke::new(1.2_f32, Color32::from_rgb(80, 80, 90)),
        );
        painter.circle_filled(c, rad * 0.58, Color32::from_rgb(24, 24, 28));
        painter.circle_filled(egui::pos2(c.x + rad * 0.34, c.y - rad * 0.34), 1.5, TEXT_PRIMARY);
        return;
    }

    if is_lit {
        let a_outer = ((lum as f32 / 255.0) * 32.0).clamp(8.0, 32.0) as u8;
        let a_inner = ((lum as f32 / 255.0) * 68.0).clamp(16.0, 68.0) as u8;
        painter.rect_filled(kr.expand(3.0), 6.5, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a_outer));
        painter.rect_filled(kr.expand(1.2), 5.0, Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a_inner));
    }

    let base_col = if is_lit {
        Color32::from_rgb(
            (22 + (rgb[0] as u16 * 185 / 255)) as u8,
            (22 + (rgb[1] as u16 * 185 / 255)) as u8,
            (25 + (rgb[2] as u16 * 182 / 255)) as u8,
        )
    } else {
        Color32::from_rgb(28, 28, 32)
    };
    let rim_col = if is_lit {
        Color32::from_rgba_unmultiplied(
            rgb[0].saturating_add(45),
            rgb[1].saturating_add(45),
            rgb[2].saturating_add(45),
            175,
        )
    } else {
        Color32::from_rgb(46, 46, 52)
    };
    painter.rect(kr, 4.5, base_col, Stroke::new(1.0_f32, rim_col));

    let top_rect = egui::Rect::from_min_max(
        egui::pos2(kr.min.x + 2.0, kr.min.y + 1.5),
        egui::pos2(kr.max.x - 2.0, kr.max.y - 3.0),
    );
    if top_rect.width() > 3.0 && top_rect.height() > 3.0 {
        let top_col = if is_lit {
            Color32::from_rgb(
                (28 + (rgb[0] as u16 * 224 / 255)) as u8,
                (28 + (rgb[1] as u16 * 224 / 255)) as u8,
                (31 + (rgb[2] as u16 * 220 / 255)) as u8,
            )
        } else {
            Color32::from_rgb(35, 35, 40)
        };
        painter.rect_filled(top_rect, 3.0, top_col);
    }
}

fn nav_button(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let fill = if selected { ACTIVE_FILL } else { Color32::TRANSPARENT };
    let text_col = if selected { ACTIVE_TEXT } else { TEXT_SECONDARY };
    let btn = egui::Button::new(RichText::new(label).size(13.0).strong().color(text_col))
        .fill(fill)
        .stroke(Stroke::NONE)
        .rounding(Rounding::same(6.0))
        .min_size(Vec2::new(ui.available_width(), 30.0));
    ui.add(btn).clicked()
}

fn chip_button(ui: &mut egui::Ui, label: &str, selected: bool) -> bool {
    let fill = if selected { ACTIVE_FILL } else { SURFACE };
    let text_col = if selected { ACTIVE_TEXT } else { TEXT_PRIMARY };
    let stroke = if selected { Stroke::NONE } else { Stroke::new(1.0_f32, BORDER_SUBTLE) };
    let btn = egui::Button::new(RichText::new(label).size(12.0).color(text_col))
        .fill(fill)
        .stroke(stroke)
        .rounding(Rounding::same(5.0));
    ui.add(btn).clicked()
}

struct PrismKeyApp {
    engine: MusicRgbEngine,
    tray: TrayManager,
    monitors: MonitorController,
    volume: VolumeController,
    autostart: bool,
    start_minimized_pending: bool,
    nav: NavSection,
    brush_color: [u8; 3],
    audio_devices: Vec<audio::AudioDeviceItem>,
}

impl PrismKeyApp {
    fn new(start_minimized: bool) -> Self {
        let cfg = load_config();
        let audio_devices = audio::enumerate_audio_devices(cfg.use_mic);
        let monitors = MonitorController::start();
        let engine = MusicRgbEngine::start(cfg, monitors.all_brightness_setter());
        let tray = TrayManager::start(monitors.adjuster());
        let volume = VolumeController::start();
        let autostart = startup::is_autostart_enabled();
        Self {
            engine,
            tray,
            monitors,
            volume,
            autostart,
            start_minimized_pending: start_minimized,
            nav: NavSection::Lighting,
            brush_color: [0, 220, 255],
            audio_devices,
        }
    }
}

impl eframe::App for PrismKeyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(33));

        if self.start_minimized_pending {
            self.start_minimized_pending = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        if ctx.input(|i| i.viewport().close_requested())
            && !self.tray.force_quit.load(Ordering::SeqCst)
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        let mut changed = false;
        let mut s = self.engine.state.lock().unwrap();

        for act in self.tray.drain_actions() {
            match act {
                TrayAction::TogglePause => s.paused = !s.paused,
                TrayAction::NextMode => {
                    if s.cfg.effect_tab == "custom" {
                        let i = CUSTOM_MODES.iter().position(|&m| m == s.cfg.custom_mode).unwrap_or(0);
                        s.cfg.custom_mode = CUSTOM_MODES[(i + 1) % CUSTOM_MODES.len()].into();
                    } else {
                        let i = MUSIC_MODES.iter().position(|&m| m == s.cfg.mode).unwrap_or(0);
                        s.cfg.mode = MUSIC_MODES[(i + 1) % MUSIC_MODES.len()].into();
                    }
                    s.cfg.auto_cycle = false;
                    changed = true;
                }
            }
        }

        // =====================================================================
        // Left Studio Navigation Rail
        // =====================================================================
        egui::SidePanel::left("nav_rail")
            .resizable(false)
            .exact_width(196.0)
            .show_separator_line(true)
            .frame(
                egui::Frame::none()
                    .fill(BG_SIDEBAR)
                    .inner_margin(Margin::symmetric(14.0, 16.0)),
            )
            .show(ctx, |ui| {
                // Brand
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PrismKey").size(18.0).strong().color(TEXT_PRIMARY));
                    ui.label(RichText::new("1.3").size(11.0).color(TEXT_DIM));
                });
                ui.add_space(16.0);

                // Navigation Tabs
                if nav_button(ui, "Lighting", self.nav == NavSection::Lighting) {
                    self.nav = NavSection::Lighting;
                }
                if nav_button(ui, "Paint & Profiles", self.nav == NavSection::PaintProfiles) {
                    self.nav = NavSection::PaintProfiles;
                }
                if nav_button(ui, "Hardware", self.nav == NavSection::Hardware) {
                    self.nav = NavSection::Hardware;
                }
                if nav_button(ui, "Audio & Display", self.nav == NavSection::AudioDisplay) {
                    self.nav = NavSection::AudioDisplay;
                }

                ui.add_space(16.0);
                ui.separator();
                ui.add_space(10.0);

                // Quick Live Audio / HDMI mini readouts right in sidebar
                let (cur_vol, is_muted) = self.volume.get();
                let vol_pct = if is_muted { 0 } else { (cur_vol * 100.0).round() as u32 };
                ui.horizontal(|ui| {
                    ui.label(RichText::new("Volume").size(11.5).color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        ui.label(
                            RichText::new(if is_muted { "Muted".into() } else { format!("{vol_pct}%") })
                                .size(11.5)
                                .color(if is_muted { SIGNAL_RED } else { TEXT_PRIMARY }),
                        );
                    });
                });
                let mon_list = self.monitors.monitors();
                ui.horizontal(|ui| {
                    ui.label(RichText::new("HDMI").size(11.5).color(TEXT_DIM));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let htxt = mon_list
                            .first()
                            .map(|m| format!("{}%", m.cur))
                            .unwrap_or_else(|| "N/A".into());
                        ui.label(RichText::new(htxt).size(11.5).color(TEXT_PRIMARY));
                    });
                });
                if s.pomodoro.running {
                    let secs = s.pomodoro.remaining_sec.max(0.0) as u32;
                    let lbl = if s.pomodoro.is_break { "Break" } else { "Focus" };
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(lbl).size(11.5).color(TEXT_DIM));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.label(
                                RichText::new(format!("{:02}:{:02}", secs / 60, secs % 60))
                                    .size(11.5)
                                    .color(if s.pomodoro.is_break { SIGNAL_GREEN } else { SIGNAL_AMBER }),
                            );
                        });
                    });
                }

                // Bottom Status & Controls
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.horizontal(|ui| {
                        let pause_lbl = if s.paused { "Resume" } else { "Pause" };
                        let pause_btn = egui::Button::new(
                            RichText::new(pause_lbl)
                                .size(12.0)
                                .strong()
                                .color(if s.paused { Color32::WHITE } else { ACTIVE_TEXT }),
                        )
                        .fill(if s.paused { SIGNAL_RED } else { ACTIVE_FILL })
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(5.0))
                        .min_size(Vec2::new(80.0, 28.0));
                        if ui.add(pause_btn).clicked() {
                            s.paused = !s.paused;
                        }

                        let rescan_btn = egui::Button::new(RichText::new("Rescan").size(12.0))
                            .rounding(Rounding::same(5.0))
                            .min_size(Vec2::new(76.0, 28.0));
                        if ui.add(rescan_btn).clicked() {
                            s.reload_driver = true;
                        }
                    });

                    ui.add_space(10.0);

                    // Hardware connection status (truncated so it never overflows sidebar width)
                    let connected = !s.driver_status.starts_with("Preview");
                    ui.add(egui::Label::new(RichText::new(&s.audio_status).size(11.0).color(TEXT_DIM)).truncate());
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                        let dot = if !connected {
                            SIGNAL_AMBER
                        } else if s.is_idle {
                            TEXT_DIM
                        } else {
                            SIGNAL_GREEN
                        };
                        ui.painter().circle_filled(r.center(), 3.2, dot);
                        ui.add(
                            egui::Label::new(RichText::new(&s.driver_status).size(11.5).color(TEXT_PRIMARY))
                                .truncate(),
                        )
                        .on_hover_text(&s.driver_tooltip);
                    });
                });
            });

        // =====================================================================
        // Right Main Stage
        // =====================================================================
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_MAIN).inner_margin(Margin::same(18.0)))
            .show(ctx, |ui| {
                // Hero Keyboard Preview (interactive in Paint mode!)
                let preview_h = 156.0;
                let (rect, preview_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), preview_h),
                    egui::Sense::click_and_drag(),
                );
                let paint_interactive = self.nav == NavSection::PaintProfiles
                    || (s.cfg.effect_tab == "custom" && s.cfg.custom_mode == "custom_paint");
                let primary_down = preview_resp.is_pointer_button_down_on()
                    && ctx.input(|i| i.pointer.primary_down());
                let secondary_down = preview_resp.hovered()
                    && ctx.input(|i| i.pointer.secondary_down());
                let paint_pos = if paint_interactive && (primary_down || secondary_down) {
                    ctx.input(|i| i.pointer.interact_pos())
                } else {
                    None
                };
                let painter = ui.painter();

                painter.rect(
                    rect,
                    12.0,
                    Color32::from_rgb(16, 16, 19),
                    Stroke::new(1.2_f32, Color32::from_rgb(52, 52, 60)),
                );
                let plate = rect.shrink(6.0);
                painter.rect(
                    plate,
                    7.0,
                    Color32::from_rgb(9, 9, 11),
                    Stroke::new(1.0_f32, Color32::from_rgb(28, 28, 33)),
                );

                if s.cfg.side_mode > 0 {
                    let sc = s.cfg.side_color;
                    let strip_col = Color32::from_rgba_unmultiplied(sc[0], sc[1], sc[2], 200);
                    let glow_col = Color32::from_rgba_unmultiplied(sc[0], sc[1], sc[2], 40);
                    let sy0 = rect.min.y + 26.0;
                    let sy1 = rect.max.y - 26.0;
                    let ls = egui::Rect::from_min_max(egui::pos2(rect.min.x + 1.5, sy0), egui::pos2(rect.min.x + 4.0, sy1));
                    let rs = egui::Rect::from_min_max(egui::pos2(rect.max.x - 4.0, sy0), egui::pos2(rect.max.x - 1.5, sy1));
                    painter.rect_filled(ls.expand(2.5), 3.0, glow_col);
                    painter.rect_filled(rs.expand(2.5), 3.0, glow_col);
                    painter.rect_filled(ls, 1.5, strip_col);
                    painter.rect_filled(rs, 1.5, strip_col);
                }

                let cols = s.grid.cols;
                let rows = s.grid.rows;
                let pad = 12.0;
                let gap = 4.0;
                if cols == 16 && rows == 6 {
                    let inner_w = (rect.width() - pad * 2.0).max(100.0);
                    let inner_h = (rect.height() - pad * 2.0).max(60.0);
                    let unit_w = inner_w / 16.0;
                    let row_h = (inner_h - gap * 5.0) / 6.0;
                    for k in PHYSICAL_75_KEYS {
                        let x = rect.min.x + pad + k.x * unit_w + gap * 0.5;
                        let y = rect.min.y + pad + k.row as f32 * (row_h + gap);
                        let w = (k.w * unit_w - gap).max(6.0);
                        let kr = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(w, row_h));
                        if let Some(pos) = paint_pos {
                            if !k.is_knob && kr.contains(pos) {
                                let idx = k.col * 6 + k.row;
                                if idx < s.cfg.paint_colors.len() {
                                    s.cfg.paint_colors[idx] = if secondary_down { [0, 0, 0] } else { self.brush_color };
                                    s.cfg.effect_tab = "custom".into();
                                    s.cfg.custom_mode = "custom_paint".into();
                                    changed = true;
                                }
                            }
                        }
                        draw_keycap(painter, kr, s.grid.get(k.col, k.row), k.is_knob);
                    }
                } else {
                    let cw = ((rect.width() - pad * 2.0 - gap * (cols - 1) as f32) / cols as f32).max(6.0);
                    let ch = ((rect.height() - pad * 2.0 - gap * (rows - 1) as f32) / rows as f32).max(6.0);
                    for c in 0..cols {
                        for r in 0..rows {
                            let x = rect.min.x + pad + c as f32 * (cw + gap);
                            let y = rect.min.y + pad + r as f32 * (ch + gap);
                            let kr = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(cw, ch));
                            draw_keycap(painter, kr, s.grid.get(c, r), false);
                        }
                    }
                }

                // Razor-thin 3px audio signal meter right below keyboard
                ui.add_space(6.0);
                let (m_rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 3.0), egui::Sense::hover());
                let mp = ui.painter();
                mp.rect_filled(m_rect, 1.5, Color32::from_rgb(36, 36, 42));
                let fw = m_rect.width() * s.bass.clamp(0.0, 1.0);
                if fw > 2.0 {
                    let col = if s.is_beat { SIGNAL_AMBER } else { TEXT_PRIMARY };
                    mp.rect_filled(egui::Rect::from_min_size(m_rect.min, Vec2::new(fw, 3.0)), 1.5, col);
                }

                ui.add_space(14.0);

                // =============================================================
                // Active Section Content
                // =============================================================
                match self.nav {
                    NavSection::Lighting => {
                        let is_music = s.cfg.effect_tab != "custom";
                        ui.horizontal(|ui| {
                            if chip_button(ui, "Music Reactive (15)", is_music) {
                                s.cfg.effect_tab = "music".into();
                                changed = true;
                            }
                            if chip_button(ui, "Standalone / No-Music (14)", !is_music) {
                                s.cfg.effect_tab = "custom".into();
                                changed = true;
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let hint = if is_music {
                                    match s.cfg.idle_mode.as_str() {
                                        "off" => "When silent: Turn off".to_string(),
                                        "none" => "When silent: Stay active".to_string(),
                                        _ => format!("When silent: {}", mode_label(&s.cfg.custom_mode)),
                                    }
                                } else {
                                    "Runs continuously without audio".to_string()
                                };
                                ui.label(RichText::new(hint).size(11.5).color(TEXT_DIM));
                            });
                        });

                        ui.add_space(10.0);

                        let cats = if is_music { MUSIC_CATEGORIES } else { CUSTOM_CATEGORIES };
                        egui::Grid::new("lighting_cats")
                            .num_columns(2)
                            .spacing([12.0, 6.0])
                            .show(ui, |ui| {
                                for &(cat_name, cat_modes) in cats {
                                    ui.label(RichText::new(cat_name).size(12.0).color(TEXT_DIM));
                                    ui.horizontal_wrapped(|ui| {
                                        ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                        for &m in cat_modes {
                                            let active = if is_music { s.cfg.mode == m } else { s.cfg.custom_mode == m };
                                            if chip_button(ui, mode_label(m), active) {
                                                if is_music {
                                                    s.cfg.mode = m.to_string();
                                                } else {
                                                    s.cfg.custom_mode = m.to_string();
                                                }
                                                s.cfg.auto_cycle = false;
                                                changed = true;
                                            }
                                        }
                                    });
                                    ui.end_row();
                                }
                            });

                        ui.add_space(10.0);
                        ui.horizontal_wrapped(|ui| {
                            ui.label(RichText::new("Palette").size(12.0).color(TEXT_DIM));
                            ui.add_space(6.0);
                            for &t in THEMES {
                                if chip_button(ui, t, s.cfg.theme == t) {
                                    s.cfg.theme = t.to_string();
                                    changed = true;
                                }
                            }
                            if ui.color_edit_button_srgb(&mut s.cfg.custom_color).changed() {
                                s.cfg.theme = "custom".into();
                                changed = true;
                            }
                        });

                        ui.add_space(12.0);
                        ui.separator();
                        ui.add_space(10.0);

                        // Clean 2-column Tuning Sliders
                        ui.columns(2, |c| {
                            egui::Grid::new("tune_left")
                                .num_columns(2)
                                .spacing([10.0, 8.0])
                                .show(&mut c[0], |ui| {
                                    ui.label(RichText::new(format!("Brightness  {}%", (s.cfg.brightness * 100.0) as i32)).size(12.0).color(TEXT_SECONDARY));
                                    if ui.add(egui::Slider::new(&mut s.cfg.brightness, 0.1..=1.0).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    ui.end_row();

                                    ui.label(RichText::new(format!("Sensitivity  {:.2}x", s.cfg.sensitivity)).size(12.0).color(TEXT_SECONDARY));
                                    ui.horizontal(|ui| {
                                        if ui.add(egui::Slider::new(&mut s.cfg.sensitivity, 0.2..=3.5).show_value(false)).changed() {
                                            changed = true;
                                        }
                                        if ui.small_button("1.15").on_hover_text("Reset sensitivity").clicked() {
                                            s.cfg.sensitivity = 1.15;
                                            changed = true;
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new("When silent").size(12.0).color(TEXT_SECONDARY));
                                    egui::ComboBox::from_id_salt("idle_cb")
                                        .width(148.0)
                                        .selected_text(idle_label(&s.cfg.idle_mode))
                                        .show_ui(ui, |ui| {
                                            for &im in IDLE_MODES {
                                                if ui.selectable_value(&mut s.cfg.idle_mode, im.to_string(), idle_label(im)).changed() {
                                                    changed = true;
                                                }
                                            }
                                        });
                                    ui.end_row();
                                });

                            egui::Grid::new("tune_right")
                                .num_columns(2)
                                .spacing([10.0, 8.0])
                                .show(&mut c[1], |ui| {
                                    ui.label(RichText::new(format!("Speed  {:.2}x", s.cfg.speed)).size(12.0).color(TEXT_SECONDARY));
                                    ui.horizontal(|ui| {
                                        if ui.add(egui::Slider::new(&mut s.cfg.speed, 0.25..=2.5).show_value(false)).changed() {
                                            changed = true;
                                        }
                                        if ui.small_button("1.00").on_hover_text("Reset speed").clicked() {
                                            s.cfg.speed = 1.0;
                                            changed = true;
                                        }
                                    });
                                    ui.end_row();

                                    ui.label(RichText::new(format!("Smoothing  {}%", (s.cfg.smoothing * 100.0) as i32)).size(12.0).color(TEXT_SECONDARY));
                                    if ui.add(egui::Slider::new(&mut s.cfg.smoothing, 0.35..=0.92).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    ui.end_row();

                                    ui.label(RichText::new("Background").size(12.0).color(TEXT_SECONDARY));
                                    ui.horizontal(|ui| {
                                        if ui.checkbox(&mut s.cfg.pure_black_bg, "Pure black").changed() {
                                            changed = true;
                                        }
                                        if ui.small_button("Reset all").clicked() {
                                            s.cfg.brightness = 0.85;
                                            s.cfg.sensitivity = 1.15;
                                            s.cfg.speed = 1.0;
                                            s.cfg.smoothing = 0.65;
                                            changed = true;
                                        }
                                    });
                                    ui.end_row();
                                });
                        });
                    }

                    NavSection::PaintProfiles => {
                        ui.columns(2, |c| {
                            // Left: Quick Presets + App-Aware + Per-Key Paint
                            c[0].label(RichText::new("Quick Presets").size(13.0).strong().color(TEXT_PRIMARY));
                            c[0].add_space(6.0);
                            c[0].horizontal(|ui| {
                                if chip_button(ui, "Music", false) {
                                    s.cfg.effect_tab = "music".into();
                                    s.cfg.mode = "bars".into();
                                    s.cfg.brightness = 0.85;
                                    changed = true;
                                }
                                if chip_button(ui, "Work", false) {
                                    s.cfg.effect_tab = "custom".into();
                                    s.cfg.custom_mode = "custom_breathe".into();
                                    s.cfg.theme = "ice".into();
                                    s.cfg.brightness = 0.65;
                                    changed = true;
                                }
                                if chip_button(ui, "Gaming", false) {
                                    s.cfg.effect_tab = "music".into();
                                    s.cfg.mode = "clash".into();
                                    s.cfg.theme = "fire".into();
                                    s.cfg.brightness = 1.0;
                                    changed = true;
                                }
                                if chip_button(ui, "Night", false) {
                                    s.cfg.effect_tab = "custom".into();
                                    s.cfg.custom_mode = "custom_starlight".into();
                                    s.cfg.theme = "ocean".into();
                                    s.cfg.brightness = s.cfg.night_kb_bright;
                                    self.monitors.set_all_brightness(s.cfg.night_hdmi_bright);
                                    changed = true;
                                }
                            });

                            c[0].add_space(8.0);
                            if c[0]
                                .checkbox(&mut s.cfg.app_aware_profiles, "App-Aware auto-switch (Code/Spotify/Games)")
                                .changed()
                            {
                                changed = true;
                            }
                            if !s.active_app_name.is_empty() {
                                c[0].label(
                                    RichText::new(format!("Active app: {}", s.active_app_name))
                                        .size(11.0)
                                        .color(TEXT_DIM),
                                );
                            }

                            c[0].add_space(10.0);
                            c[0].separator();
                            c[0].add_space(8.0);

                            c[0].label(RichText::new("Per-Key Paint").size(13.0).strong().color(TEXT_PRIMARY));
                            c[0].label(
                                RichText::new("Left-click/drag keys above to paint. Right-click to erase.")
                                    .size(11.5)
                                    .color(TEXT_DIM),
                            );
                            c[0].add_space(6.0);
                            c[0].horizontal(|ui| {
                                ui.label(RichText::new("Brush").size(12.0).color(TEXT_SECONDARY));
                                ui.color_edit_button_srgb(&mut self.brush_color);
                                if chip_button(ui, "Fill All", false) {
                                    for slot in &mut s.cfg.paint_colors {
                                        *slot = self.brush_color;
                                    }
                                    s.cfg.effect_tab = "custom".into();
                                    s.cfg.custom_mode = "custom_paint".into();
                                    changed = true;
                                }
                                if chip_button(ui, "Clear", false) {
                                    for slot in &mut s.cfg.paint_colors {
                                        *slot = [0, 0, 0];
                                    }
                                    s.cfg.effect_tab = "custom".into();
                                    s.cfg.custom_mode = "custom_paint".into();
                                    changed = true;
                                }
                            });

                            // Right: Pomodoro Focus Timer + Battery + Night Schedule
                            c[1].label(RichText::new("Pomodoro Focus Timer (Keys 1-0)").size(13.0).strong().color(TEXT_PRIMARY));
                            c[1].add_space(6.0);
                            let secs = s.pomodoro.remaining_sec.max(0.0) as u32;
                            let phase_txt = if s.pomodoro.is_break { "BREAK" } else { "FOCUS" };
                            c[1].horizontal(|ui| {
                                ui.label(
                                    RichText::new(format!("{:02}:{:02}", secs / 60, secs % 60))
                                        .size(20.0)
                                        .strong()
                                        .color(TEXT_PRIMARY),
                                );
                                ui.label(
                                    RichText::new(phase_txt)
                                        .size(11.5)
                                        .strong()
                                        .color(if s.pomodoro.is_break { SIGNAL_GREEN } else { SIGNAL_AMBER }),
                                );
                                ui.add_space(6.0);
                                if chip_button(ui, if s.pomodoro.running { "Pause" } else { "Start" }, s.pomodoro.running) {
                                    s.pomodoro.toggle();
                                }
                                if chip_button(ui, "Reset", false) {
                                    s.pomodoro.reset();
                                }
                                if chip_button(ui, "Switch", false) {
                                    s.pomodoro.switch_phase();
                                }
                            });

                            c[1].add_space(10.0);
                            c[1].separator();
                            c[1].add_space(8.0);

                            c[1].label(RichText::new("Battery & Night Schedule").size(13.0).strong().color(TEXT_PRIMARY));
                            c[1].add_space(4.0);
                            if c[1]
                                .checkbox(&mut s.cfg.battery_indicator, "Battery indicator on Esc (<20% red, charging green)")
                                .changed()
                            {
                                changed = true;
                            }
                            if c[1]
                                .checkbox(&mut s.cfg.night_schedule, "Auto-dim KB & HDMI at night")
                                .changed()
                            {
                                changed = true;
                            }
                            if s.cfg.night_schedule {
                                egui::Grid::new("night_sched_grid")
                                    .num_columns(2)
                                    .spacing([10.0, 5.0])
                                    .show(&mut c[1], |ui| {
                                        ui.label(RichText::new(format!("Start hour  {:02}:00", s.cfg.night_start_hour)).size(11.5).color(TEXT_SECONDARY));
                                        if ui.add(egui::Slider::new(&mut s.cfg.night_start_hour, 18..=23).show_value(false)).changed() {
                                            changed = true;
                                        }
                                        ui.end_row();

                                        ui.label(RichText::new(format!("Night KB  {}%", (s.cfg.night_kb_bright * 100.0) as i32)).size(11.5).color(TEXT_SECONDARY));
                                        if ui.add(egui::Slider::new(&mut s.cfg.night_kb_bright, 0.1..=0.8).show_value(false)).changed() {
                                            changed = true;
                                        }
                                        ui.end_row();

                                        ui.label(RichText::new(format!("Night HDMI  {}%", s.cfg.night_hdmi_bright)).size(11.5).color(TEXT_SECONDARY));
                                        if ui.add(egui::Slider::new(&mut s.cfg.night_hdmi_bright, 10..=80).show_value(false)).changed() {
                                            changed = true;
                                        }
                                        ui.end_row();
                                    });
                            }
                        });
                    }

                    NavSection::Hardware => {
                        ui.columns(2, |c| {
                            // Left: Connected Device Info + Driver
                            c[0].label(RichText::new("Connected Keyboard").size(13.0).strong().color(TEXT_PRIMARY));
                            c[0].add_space(6.0);
                            let di = s.driver_info.clone();
                            egui::Grid::new("hw_specs")
                                .num_columns(2)
                                .spacing([14.0, 5.0])
                                .show(&mut c[0], |ui| {
                                    ui.label(RichText::new("Model").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(format!("{} - {}", di.vendor, di.product)).size(12.0).color(TEXT_PRIMARY));
                                    ui.end_row();

                                    ui.label(RichText::new("Connection").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(&di.connection).size(12.0).color(SIGNAL_GREEN));
                                    ui.end_row();

                                    ui.label(RichText::new("VID : PID").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(&di.vid_pid).size(12.0).color(TEXT_PRIMARY));
                                    ui.end_row();

                                    ui.label(RichText::new("Firmware").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(&di.firmware).size(12.0).color(TEXT_PRIMARY));
                                    ui.end_row();

                                    ui.label(RichText::new("Matrix").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(&di.matrix).size(12.0).color(TEXT_PRIMARY));
                                    ui.end_row();

                                    ui.label(RichText::new("Serial").size(12.0).color(TEXT_DIM));
                                    ui.label(RichText::new(&di.serial).size(12.0).color(TEXT_SECONDARY));
                                    ui.end_row();

                                    ui.label(RichText::new("Driver").size(12.0).color(TEXT_DIM));
                                    egui::ComboBox::from_id_salt("drv_cb")
                                        .width(135.0)
                                        .selected_text(&s.cfg.driver)
                                        .show_ui(ui, |ui| {
                                            for &d in DRIVERS {
                                                if ui.selectable_value(&mut s.cfg.driver, d.to_string(), d).changed() {
                                                    s.reload_driver = true;
                                                    changed = true;
                                                }
                                            }
                                        });
                                    ui.end_row();
                                });

                            // Right: Overlays, System & Side Lights
                            c[1].label(RichText::new("Overlays & System").size(13.0).strong().color(TEXT_PRIMARY));
                            c[1].add_space(6.0);
                            if c[1].checkbox(&mut s.cfg.auto_cycle, "Auto-cycle effects every 20s").changed() {
                                changed = true;
                            }
                            if c[1].checkbox(&mut s.cfg.typing_ripple, "Typing ripple overlay").changed() {
                                changed = true;
                            }
                            if c[1].checkbox(&mut s.cfg.sys_monitor_frow, "F-row system monitor (F1-6 CPU, F7-12 RAM)").changed() {
                                changed = true;
                            }
                            if c[1].checkbox(&mut s.cfg.multi_openrgb_sync, "Mirror RGB to OpenRGB devices").changed() {
                                s.reload_multi = true;
                                changed = true;
                            }
                            if c[1]
                                .checkbox(&mut self.autostart, "Start with Windows (minimized to tray)")
                                .changed()
                            {
                                if !startup::set_autostart(self.autostart) {
                                    self.autostart = startup::is_autostart_enabled();
                                }
                            }

                            c[1].add_space(10.0);
                            c[1].separator();
                            c[1].add_space(8.0);
                            c[1].label(RichText::new("Side Lights (USB-C)").size(13.0).strong().color(TEXT_PRIMARY));
                            c[1].add_space(5.0);

                            let side_labels = ["Off", "Flow", "Breathe", "Static", "Neon"];
                            let cur_side = side_labels.get(s.cfg.side_mode as usize).copied().unwrap_or("Flow");
                            c[1].horizontal(|ui| {
                                egui::ComboBox::from_id_salt("side_mode_cb")
                                    .width(88.0)
                                    .selected_text(cur_side)
                                    .show_ui(ui, |ui| {
                                        for (idx, &lbl) in side_labels.iter().enumerate() {
                                            if ui.selectable_value(&mut s.cfg.side_mode, idx as u8, lbl).changed() {
                                                changed = true;
                                            }
                                        }
                                    });
                                if ui.color_edit_button_srgb(&mut s.cfg.side_color).changed() {
                                    changed = true;
                                }
                                let apply = egui::Button::new(RichText::new("Apply").size(12.0).strong().color(ACTIVE_TEXT))
                                    .fill(ACTIVE_FILL)
                                    .stroke(Stroke::NONE)
                                    .rounding(Rounding::same(5.0));
                                if ui.add(apply).clicked() {
                                    s.apply_side_light = true;
                                    changed = true;
                                }
                            });
                            c[1].horizontal(|ui| {
                                ui.label(RichText::new(format!("Speed {}", s.cfg.side_speed)).size(11.5).color(TEXT_SECONDARY));
                                ui.spacing_mut().slider_width = 80.0;
                                if ui.add(egui::Slider::new(&mut s.cfg.side_speed, 0..=4).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.label(RichText::new(format!("Bright {}", s.cfg.side_brightness)).size(11.5).color(TEXT_SECONDARY));
                                if ui.add(egui::Slider::new(&mut s.cfg.side_brightness, 0..=4).show_value(false)).changed() {
                                    changed = true;
                                }
                            });
                        });
                    }

                    NavSection::AudioDisplay => {
                        egui::ScrollArea::vertical()
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Audio & External Display").size(13.5).strong().color(TEXT_PRIMARY));
                                ui.add_space(8.0);

                                // Master Volume row
                                let (cur_vol, is_muted) = self.volume.get();
                                let mut vol_pct = (cur_vol * 100.0).round() as u32;
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Master Volume").size(12.0).color(TEXT_SECONDARY));
                                    ui.spacing_mut().slider_width = 260.0;
                                    if ui.add(egui::Slider::new(&mut vol_pct, 0..=100).show_value(false)).changed() {
                                        self.volume.set_volume(vol_pct as f32 / 100.0);
                                    }
                                    ui.label(
                                        RichText::new(format!("{:3}%", if is_muted { 0 } else { vol_pct }))
                                            .size(12.0)
                                            .strong()
                                            .color(TEXT_PRIMARY),
                                    );
                                    let m_btn = egui::Button::new(
                                        RichText::new(if is_muted { "Unmute" } else { "Mute" })
                                            .size(11.5)
                                            .color(if is_muted { Color32::WHITE } else { TEXT_PRIMARY }),
                                    )
                                    .fill(if is_muted { SIGNAL_RED } else { SURFACE })
                                    .rounding(Rounding::same(5.0))
                                    .min_size(Vec2::new(62.0, 22.0));
                                    if ui.add(m_btn).clicked() {
                                        self.volume.toggle_mute();
                                    }
                                });

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);

                                // Multi-Monitor DDC/CI Pro
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("External Displays (DDC/CI Pro)").size(12.5).strong().color(TEXT_PRIMARY));
                                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                        if ui.small_button("Rescan Monitors").clicked() {
                                            self.monitors.rescan();
                                        }
                                    });
                                });
                                ui.add_space(4.0);
                                let mon_list = self.monitors.monitors();
                                if mon_list.is_empty() {
                                    ui.label(RichText::new("No DDC/CI external monitor detected").size(12.0).color(TEXT_DIM));
                                } else {
                                    for (idx, mon) in mon_list.iter().enumerate() {
                                        ui.horizontal(|ui| {
                                            ui.label(RichText::new(&mon.name).size(12.0).strong().color(TEXT_PRIMARY));
                                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                                if ui.small_button("DP").on_hover_text("Switch input to DisplayPort (VCP 0x60 = 15)").clicked() {
                                                    self.monitors.set_input(idx, 15);
                                                }
                                                if ui.small_button("HDMI 2").on_hover_text("Switch input to HDMI 2 (VCP 0x60 = 18)").clicked() {
                                                    self.monitors.set_input(idx, 18);
                                                }
                                                if ui.small_button("HDMI 1").on_hover_text("Switch input to HDMI 1 (VCP 0x60 = 17)").clicked() {
                                                    self.monitors.set_input(idx, 17);
                                                }
                                                ui.label(RichText::new("Input:").size(11.0).color(TEXT_DIM));
                                            });
                                        });
                                        ui.horizontal(|ui| {
                                            let mut bval = mon.cur;
                                            ui.label(RichText::new("Bright").size(11.5).color(TEXT_SECONDARY));
                                            ui.spacing_mut().slider_width = 180.0;
                                            if ui.add(egui::Slider::new(&mut bval, mon.min..=mon.max).show_value(false)).changed() {
                                                self.monitors.set_brightness(idx, bval);
                                            }
                                            ui.label(RichText::new(format!("{:3}%", bval)).size(11.5).color(TEXT_PRIMARY));

                                            if mon.has_contrast {
                                                ui.add_space(12.0);
                                                let mut cval = mon.contrast_cur;
                                                ui.label(RichText::new("Contrast").size(11.5).color(TEXT_SECONDARY));
                                                if ui.add(egui::Slider::new(&mut cval, mon.contrast_min..=mon.contrast_max).show_value(false)).changed() {
                                                    self.monitors.set_contrast(idx, cval);
                                                }
                                                ui.label(RichText::new(format!("{:3}%", cval)).size(11.5).color(TEXT_PRIMARY));
                                            }
                                        });
                                        ui.add_space(4.0);
                                    }
                                }

                                ui.add_space(8.0);
                                ui.separator();
                                ui.add_space(8.0);

                                // Audio Capture Device + 3-Band EQ
                                ui.label(RichText::new("Audio Capture & 3-Band EQ").size(12.5).strong().color(TEXT_PRIMARY));
                                ui.add_space(5.0);
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("Device").size(12.0).color(TEXT_SECONDARY));
                                    let cur_dev_label = if s.cfg.audio_device_id.is_empty() {
                                        "Default (Auto-switch)".to_string()
                                    } else {
                                        self.audio_devices
                                            .iter()
                                            .find(|d| d.id == s.cfg.audio_device_id)
                                            .map(|d| d.name.clone())
                                            .unwrap_or_else(|| "Selected Device".to_string())
                                    };
                                    egui::ComboBox::from_id_salt("audio_dev_cb")
                                        .width(230.0)
                                        .selected_text(cur_dev_label)
                                        .show_ui(ui, |ui| {
                                            if ui
                                                .selectable_value(
                                                    &mut s.cfg.audio_device_id,
                                                    String::new(),
                                                    "Default (Auto-switch)",
                                                )
                                                .changed()
                                            {
                                                s.reload_audio = true;
                                                changed = true;
                                            }
                                            for dev in &self.audio_devices {
                                                if ui
                                                    .selectable_value(
                                                        &mut s.cfg.audio_device_id,
                                                        dev.id.clone(),
                                                        &dev.name,
                                                    )
                                                    .changed()
                                                {
                                                    s.reload_audio = true;
                                                    changed = true;
                                                }
                                            }
                                        });
                                    if ui.small_button("Refresh").clicked() {
                                        self.audio_devices = audio::enumerate_audio_devices(s.cfg.use_mic);
                                    }
                                    if ui.checkbox(&mut s.cfg.use_mic, "Mic mode").changed() {
                                        s.cfg.audio_device_id.clear();
                                        self.audio_devices = audio::enumerate_audio_devices(s.cfg.use_mic);
                                        s.reload_audio = true;
                                        changed = true;
                                    }
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().slider_width = 110.0;
                                    ui.label(RichText::new(format!("Bass {:.1}x", s.cfg.bass_gain)).size(11.5).color(TEXT_SECONDARY));
                                    if ui.add(egui::Slider::new(&mut s.cfg.bass_gain, 0.0..=2.5).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    ui.label(RichText::new(format!("Mid {:.1}x", s.cfg.mid_gain)).size(11.5).color(TEXT_SECONDARY));
                                    if ui.add(egui::Slider::new(&mut s.cfg.mid_gain, 0.0..=2.5).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    ui.label(RichText::new(format!("Treble {:.1}x", s.cfg.treble_gain)).size(11.5).color(TEXT_SECONDARY));
                                    if ui.add(egui::Slider::new(&mut s.cfg.treble_gain, 0.0..=2.5).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    if ui.small_button("1.0").on_hover_text("Reset 3-band EQ").clicked() {
                                        s.cfg.bass_gain = 1.0;
                                        s.cfg.mid_gain = 1.0;
                                        s.cfg.treble_gain = 1.0;
                                        changed = true;
                                    }
                                });

                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);

                                ui.label(RichText::new("Global Shortcuts").size(12.0).strong().color(TEXT_PRIMARY));
                                ui.add_space(4.0);
                                egui::Grid::new("hk_grid")
                                    .num_columns(4)
                                    .spacing([14.0, 4.0])
                                    .show(ui, |ui| {
                                        ui.label(RichText::new("Ctrl + Alt + Left / Right").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("Previous / Next effect").size(11.0).color(TEXT_DIM));
                                        ui.label(RichText::new("Ctrl + Alt + T").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("Next palette").size(11.0).color(TEXT_DIM));
                                        ui.end_row();

                                        ui.label(RichText::new("Ctrl + Alt + Up / Down").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("Keyboard brightness").size(11.0).color(TEXT_DIM));
                                        ui.label(RichText::new("Ctrl + Alt + P").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("Pause / Resume").size(11.0).color(TEXT_DIM));
                                        ui.end_row();

                                        ui.label(RichText::new("Fn + F1 / F2").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("HDMI brightness (-/+5%)").size(11.0).color(TEXT_DIM));
                                        ui.label(RichText::new("Close window (X)").size(11.0).color(TEXT_PRIMARY));
                                        ui.label(RichText::new("Minimize to tray").size(11.0).color(TEXT_DIM));
                                        ui.end_row();
                                    });
                            });
                    }
                }
            });

        if changed {
            save_config(&s.cfg);
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        let cfg = self.engine.state.lock().unwrap().cfg.clone();
        save_config(&cfg);
        self.engine.stop();
    }
}

fn main() -> eframe::Result<()> {
    let start_minimized = std::env::args().any(|a| a == "--minimized");
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([900.0, 550.0])
            .with_min_inner_size([840.0, 510.0])
            .with_icon(create_window_icon()),
        ..Default::default()
    };
    eframe::run_native(
        "PrismKey — Keyboard RGB Studio",
        options,
        Box::new(move |cc| {
            configure_style(&cc.egui_ctx);
            Ok(Box::new(PrismKeyApp::new(start_minimized)))
        }),
    )
}
