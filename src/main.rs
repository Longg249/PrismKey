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

const BG_DARK: Color32 = Color32::from_rgb(9, 9, 13);
const CARD_BG: Color32 = Color32::from_rgb(17, 18, 25);
const CARD_BORDER: Color32 = Color32::from_rgb(40, 43, 58);
const ACCENT: Color32 = Color32::from_rgb(108, 99, 255);
const ACCENT_PINK: Color32 = Color32::from_rgb(244, 63, 130);
const ACCENT_CYAN: Color32 = Color32::from_rgb(56, 189, 248);
const TEXT_MUTED: Color32 = Color32::from_rgb(142, 150, 170);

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
        _ => "Effect",
    }
}

fn idle_label(im: &str) -> &'static str {
    match im {
        "use_custom" => "Run Custom",
        "off" => "Turn Off",
        "none" => "Stay Music",
        _ => "Run Custom",
    }
}

fn theme_swatch(t: &str, custom: [u8; 3]) -> Color32 {
    match t {
        "rainbow" => Color32::from_rgb(255, 95, 162),
        "cyberpunk" => Color32::from_rgb(176, 66, 255),
        "fire" => Color32::from_rgb(255, 110, 30),
        "ocean" => Color32::from_rgb(0, 185, 255),
        "matrix" => Color32::from_rgb(40, 235, 110),
        "sunset" => Color32::from_rgb(255, 140, 95),
        "aurora" => Color32::from_rgb(50, 230, 190),
        "ice" => Color32::from_rgb(155, 225, 255),
        "custom" => Color32::from_rgb(custom[0], custom[1], custom[2]),
        _ => ACCENT,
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
            let in_rounded = dx < 0.44 && dy < 0.44 && (dx + dy) < 0.76;
            let off = (y * size + x) * 4;
            if in_rounded {
                // Prism gradient background (Cyan -> Indigo -> Rose)
                let r = (56.0 + fx * 188.0) as u8;
                let g = (189.0 - fx * 126.0 + fy * 25.0).clamp(0.0, 255.0) as u8;
                let b = (248.0 - fx * 90.0) as u8;
                // Minimal 3x2 dark keycap dots inside icon
                let gx = (x as i32 - 6) % 7;
                let gy = (y as i32 - 9) % 8;
                let is_key = x >= 6 && x < 26 && y >= 9 && y < 23 && gx < 5 && gy < 5;
                if is_key {
                    rgba[off] = 16;
                    rgba[off + 1] = 18;
                    rgba[off + 2] = 26;
                    rgba[off + 3] = 255;
                } else {
                    rgba[off] = r;
                    rgba[off + 1] = g;
                    rgba[off + 2] = b;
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
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_DARK;
    visuals.window_fill = BG_DARK;
    visuals.extreme_bg_color = Color32::from_rgb(35, 39, 54); // visible slider rail!
    visuals.slider_trailing_fill = true;

    visuals.widgets.noninteractive.bg_fill = CARD_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, CARD_BORDER);

    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 31, 42);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(28, 31, 42);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(48, 52, 68));
    visuals.widgets.inactive.rounding = Rounding::same(6.0);

    visuals.widgets.hovered.bg_fill = Color32::from_rgb(40, 44, 60);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT_CYAN);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);

    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.bg_stroke = Stroke::new(1.2_f32, Color32::WHITE);
    visuals.widgets.active.rounding = Rounding::same(6.0);

    visuals.selection.bg_fill = ACCENT;
    visuals.selection.stroke = Stroke::new(1.2_f32, Color32::WHITE);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(6.0, 5.0);
    style.spacing.button_padding = Vec2::new(8.0, 3.5);
    ctx.set_style(style);
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 20)))
        .rounding(Rounding::same(11.0))
        .inner_margin(Margin::symmetric(11.0, 9.0))
}

fn status_pill(ui: &mut egui::Ui, text: &str, dot: Color32, tooltip: Option<&str>) {
    let resp = egui::Frame::none()
        .fill(Color32::from_rgba_unmultiplied(255, 255, 255, 10))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 22)))
        .rounding(Rounding::same(11.0))
        .inner_margin(Margin::symmetric(8.0, 2.5))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(6.5), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.2, dot);
                ui.label(RichText::new(text).size(11.0).color(Color32::from_rgb(225, 228, 238)));
            });
        })
        .response;
    if let Some(tip) = tooltip {
        resp.on_hover_text(tip);
    }
}

struct KeyCapDef {
    col: usize,
    row: usize,
    x: f32,
    w: f32,
    is_knob: bool,
}

const PHYSICAL_75_KEYS: &[KeyCapDef] = &[
    // Row 0: Esc, F1-F12, Rotary Knob (16.0u)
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
    // Row 1 (16.0u)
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
    // Row 2 (16.0u)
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
    // Row 3 (16.0u)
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
    // Row 4 (16.0u)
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
    // Row 5 (16.0u)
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
        painter.circle_filled(c, rad + 1.5, Color32::from_rgb(8, 10, 15));
        painter.circle(
            c,
            rad,
            Color32::from_rgb(32, 38, 52),
            Stroke::new(1.4_f32, Color32::from_rgb(76, 88, 114)),
        );
        painter.circle_filled(c, rad * 0.62, Color32::from_rgb(20, 24, 34));
        painter.circle_filled(
            egui::pos2(c.x + rad * 0.34, c.y - rad * 0.34),
            1.6,
            ACCENT_CYAN,
        );
        return;
    }

    if is_lit {
        let a_outer = ((lum as f32 / 255.0) * 34.0).clamp(8.0, 34.0) as u8;
        let a_inner = ((lum as f32 / 255.0) * 72.0).clamp(18.0, 72.0) as u8;
        painter.rect_filled(
            kr.expand(3.2),
            7.0,
            Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a_outer),
        );
        painter.rect_filled(
            kr.expand(1.3),
            5.5,
            Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], a_inner),
        );
    }

    let base_col = if is_lit {
        Color32::from_rgb(
            (18 + (rgb[0] as u16 * 185 / 255)) as u8,
            (21 + (rgb[1] as u16 * 182 / 255)) as u8,
            (28 + (rgb[2] as u16 * 178 / 255)) as u8,
        )
    } else {
        Color32::from_rgb(21, 25, 35)
    };
    let rim_col = if is_lit {
        Color32::from_rgba_unmultiplied(
            rgb[0].saturating_add(55),
            rgb[1].saturating_add(55),
            rgb[2].saturating_add(55),
            180,
        )
    } else {
        Color32::from_rgb(38, 45, 62)
    };
    painter.rect(kr, 4.8, base_col, Stroke::new(1.0_f32, rim_col));

    let top_rect = egui::Rect::from_min_max(
        egui::pos2(kr.min.x + 2.0, kr.min.y + 1.5),
        egui::pos2(kr.max.x - 2.0, kr.max.y - 3.0),
    );
    if top_rect.width() > 3.0 && top_rect.height() > 3.0 {
        let top_col = if is_lit {
            Color32::from_rgb(
                (26 + (rgb[0] as u16 * 228 / 255)) as u8,
                (30 + (rgb[1] as u16 * 224 / 255)) as u8,
                (38 + (rgb[2] as u16 * 217 / 255)) as u8,
            )
        } else {
            Color32::from_rgb(28, 33, 46)
        };
        painter.rect_filled(top_rect, 3.2, top_col);
    }
}

struct PrismKeyApp {
    engine: MusicRgbEngine,
    tray: TrayManager,
    monitors: MonitorController,
    volume: VolumeController,
    autostart: bool,
    start_minimized_pending: bool,
}

impl PrismKeyApp {
    fn new(start_minimized: bool) -> Self {
        let cfg = load_config();
        let engine = MusicRgbEngine::start(cfg);
        let monitors = MonitorController::start();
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
        }
    }
}

impl eframe::App for PrismKeyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(33));

        // If launched at Windows startup with --minimized, hide straight to tray
        if self.start_minimized_pending {
            self.start_minimized_pending = false;
            ctx.send_viewport_cmd(egui::ViewportCommand::Visible(false));
        }

        // Minimize to System Tray when user clicks Close (X)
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

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DARK).inner_margin(Margin::same(11.0)))
            .show(ctx, |ui| {
                // =============================================================
                // 1. Header Bar
                // =============================================================
                ui.horizontal(|ui| {
                    ui.label(RichText::new("PrismKey").size(20.0).strong().color(Color32::WHITE));
                    ui.label(RichText::new("RGB STUDIO").size(10.0).strong().color(ACCENT_CYAN));
                    ui.add_space(6.0);

                    let drv_col = if s.driver_status.starts_with("Preview") {
                        Color32::from_rgb(255, 185, 60)
                    } else {
                        Color32::from_rgb(65, 225, 130)
                    };
                    status_pill(ui, &s.driver_status, drv_col, Some(&s.driver_tooltip));
                    status_pill(ui, &s.audio_status, ACCENT_CYAN, Some("Active Windows WASAPI audio source"));
                    if s.multi_active {
                        status_pill(ui, "+ OpenRGB", ACCENT_PINK, Some("Mirroring RGB to OpenRGB devices"));
                    }
                    if s.is_idle {
                        status_pill(ui, "IDLE", Color32::from_rgb(255, 190, 70), Some("No audio detected — running idle effect"));
                    }

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pause_bg = if s.paused { ACCENT_PINK } else { ACCENT };
                        let pause_txt = if s.paused { "Resume" } else { "Pause" };
                        let btn = egui::Button::new(
                            RichText::new(pause_txt).size(12.0).strong().color(Color32::WHITE),
                        )
                        .fill(pause_bg)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(7.0))
                        .min_size(Vec2::new(72.0, 26.0));
                        if ui.add(btn).clicked() {
                            s.paused = !s.paused;
                        }

                        let rescan = egui::Button::new(RichText::new("Rescan").size(12.0))
                            .rounding(Rounding::same(7.0))
                            .min_size(Vec2::new(64.0, 26.0));
                        if ui.add(rescan).clicked() {
                            s.reload_driver = true;
                        }
                    });
                });

                ui.add_space(7.0);

                // =============================================================
                // 2. Hero Sculpted Keyboard Preview Card
                // =============================================================
                card_frame().show(ui, |ui| {
                    let preview_h = 138.0;
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), preview_h),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();

                    painter.rect(
                        rect,
                        13.0,
                        Color32::from_rgb(17, 18, 24),
                        Stroke::new(1.3_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
                    );
                    let plate = rect.shrink(6.0);
                    painter.rect(
                        plate,
                        8.0,
                        Color32::from_rgb(7, 8, 11),
                        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 12)),
                    );

                    if s.cfg.side_mode > 0 {
                        let sc = s.cfg.side_color;
                        let strip_col = Color32::from_rgba_unmultiplied(sc[0], sc[1], sc[2], 195);
                        let glow_col = Color32::from_rgba_unmultiplied(sc[0], sc[1], sc[2], 45);
                        let sy0 = rect.min.y + 24.0;
                        let sy1 = rect.max.y - 24.0;
                        let left_strip = egui::Rect::from_min_max(egui::pos2(rect.min.x + 1.5, sy0), egui::pos2(rect.min.x + 4.0, sy1));
                        let right_strip = egui::Rect::from_min_max(egui::pos2(rect.max.x - 4.0, sy0), egui::pos2(rect.max.x - 1.5, sy1));
                        painter.rect_filled(left_strip.expand(2.5), 3.0, glow_col);
                        painter.rect_filled(right_strip.expand(2.5), 3.0, glow_col);
                        painter.rect_filled(left_strip, 1.5, strip_col);
                        painter.rect_filled(right_strip, 1.5, strip_col);
                    }

                    let cols = s.grid.cols;
                    let rows = s.grid.rows;
                    let pad = 11.0;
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
                            let rgb = s.grid.get(k.col, k.row);
                            draw_keycap(painter, kr, rgb, k.is_knob);
                        }
                    } else {
                        let cw = ((rect.width() - pad * 2.0 - gap * (cols - 1) as f32) / cols as f32).max(6.0);
                        let ch = ((rect.height() - pad * 2.0 - gap * (rows - 1) as f32) / rows as f32).max(6.0);
                        for c in 0..cols {
                            for r in 0..rows {
                                let rgb = s.grid.get(c, r);
                                let x = rect.min.x + pad + c as f32 * (cw + gap);
                                let y = rect.min.y + pad + r as f32 * (ch + gap);
                                let kr = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(cw, ch));
                                draw_keycap(painter, kr, rgb, false);
                            }
                        }
                    }

                    ui.add_space(5.0);

                    ui.horizontal(|ui| {
                        ui.label(RichText::new("BASS").size(10.5).strong().color(TEXT_MUTED));
                        let bar_w = (ui.available_width() - 52.0).max(60.0);
                        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 7.0), egui::Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(bar_rect, 3.5, Color32::from_rgb(30, 34, 48));
                        let fill_w = bar_rect.width() * s.bass.clamp(0.0, 1.0);
                        if fill_w > 2.0 {
                            let fill_rect = egui::Rect::from_min_size(bar_rect.min, Vec2::new(fill_w, bar_rect.height()));
                            p.rect_filled(fill_rect, 3.5, if s.is_beat { ACCENT_PINK } else { ACCENT_CYAN });
                        }

                        ui.add_space(4.0);
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(40.0, 13.0), egui::Sense::hover());
                        let p2 = ui.painter();
                        let center = egui::pos2(dot_rect.min.x + 6.0, dot_rect.center().y);
                        if s.is_beat {
                            p2.circle_filled(center, 6.0, Color32::from_rgba_unmultiplied(244, 63, 130, 75));
                            p2.circle_filled(center, 3.6, ACCENT_PINK);
                        } else {
                            p2.circle_filled(center, 3.6, Color32::from_rgb(52, 58, 76));
                        }
                        p2.text(
                            egui::pos2(dot_rect.min.x + 14.0, dot_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "BEAT",
                            egui::FontId::proportional(10.0),
                            if s.is_beat { ACCENT_PINK } else { TEXT_MUTED },
                        );
                    });
                });

                ui.add_space(7.0);

                // =============================================================
                // 3. Quick Control Bar: Audio/Bluetooth Volume & HDMI Brightness
                // =============================================================
                card_frame().show(ui, |ui| {
                    ui.columns(2, |qcols| {
                        qcols[0].horizontal(|ui| {
                            let (cur_vol, is_muted) = self.volume.get();
                            let mut vol_pct = (cur_vol * 100.0).round() as u32;
                            let mute_btn = egui::Button::new(
                                RichText::new(if is_muted { "Muted" } else { "Audio" })
                                    .size(11.5)
                                    .strong()
                                    .color(if is_muted { Color32::WHITE } else { ACCENT_CYAN }),
                            )
                            .fill(if is_muted { ACCENT_PINK } else { Color32::from_rgb(24, 30, 44) })
                            .stroke(Stroke::new(1.0_f32, if is_muted { ACCENT_PINK } else { CARD_BORDER }))
                            .rounding(Rounding::same(6.0))
                            .min_size(Vec2::new(54.0, 22.0));
                            if ui.add(mute_btn).on_hover_text("Click to Mute / Unmute").clicked() {
                                self.volume.toggle_mute();
                            }

                            ui.label(
                                RichText::new(format!("{:3}%", if is_muted { 0 } else { vol_pct }))
                                    .size(12.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.spacing_mut().slider_width = (ui.available_width() - 14.0).max(100.0);
                            if ui.add(egui::Slider::new(&mut vol_pct, 0..=100).show_value(false)).changed() {
                                self.volume.set_volume(vol_pct as f32 / 100.0);
                            }
                        });

                        qcols[1].horizontal(|ui| {
                            let mon_list = self.monitors.monitors();
                            ui.label(RichText::new("HDMI").size(11.5).strong().color(Color32::from_rgb(255, 200, 80)));
                            if let Some(mon) = mon_list.first() {
                                let mut val = mon.cur;
                                ui.label(RichText::new(format!("{:3}%", val)).size(12.0).strong().color(Color32::WHITE));
                                ui.spacing_mut().slider_width = (ui.available_width() - 56.0).max(90.0);
                                if ui.add(egui::Slider::new(&mut val, mon.min..=mon.max).show_value(false)).changed() {
                                    self.monitors.set_brightness(0, val);
                                }
                            } else {
                                ui.label(RichText::new("No DDC/CI monitor").size(11.5).color(TEXT_MUTED));
                            }
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                if ui.small_button("Scan").on_hover_text("Rescan external HDMI/DP monitors").clicked() {
                                    self.monitors.rescan();
                                }
                            });
                        });
                    });
                });

                ui.add_space(7.0);

                // =============================================================
                // 4. Effects & Themes Card
                // =============================================================
                card_frame().show(ui, |ui| {
                    let is_music = s.cfg.effect_tab != "custom";
                    ui.horizontal(|ui| {
                        let tab_music = egui::Button::new(
                            RichText::new("Music Reactive (15)")
                                .size(12.0)
                                .strong()
                                .color(if is_music { Color32::WHITE } else { TEXT_MUTED }),
                        )
                        .fill(if is_music { ACCENT } else { Color32::from_rgb(24, 27, 37) })
                        .stroke(Stroke::new(1.0_f32, if is_music { ACCENT_CYAN } else { CARD_BORDER }))
                        .rounding(Rounding::same(6.5))
                        .min_size(Vec2::new(142.0, 24.0));
                        if ui.add(tab_music).clicked() {
                            s.cfg.effect_tab = "music".into();
                            changed = true;
                        }

                        let tab_custom = egui::Button::new(
                            RichText::new("Custom / No-Music (13)")
                                .size(12.0)
                                .strong()
                                .color(if !is_music { Color32::WHITE } else { TEXT_MUTED }),
                        )
                        .fill(if !is_music { Color32::from_rgb(138, 86, 255) } else { Color32::from_rgb(24, 27, 37) })
                        .stroke(Stroke::new(1.0_f32, if !is_music { ACCENT_PINK } else { CARD_BORDER }))
                        .rounding(Rounding::same(6.5))
                        .min_size(Vec2::new(158.0, 24.0));
                        if ui.add(tab_custom).clicked() {
                            s.cfg.effect_tab = "custom".into();
                            changed = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let hint = if is_music {
                                match s.cfg.idle_mode.as_str() {
                                    "off" => "Idle -> Turn Off".to_string(),
                                    "none" => "Idle -> Disabled".to_string(),
                                    _ => format!("Idle -> {}", mode_label(&s.cfg.custom_mode)),
                                }
                            } else {
                                "Standalone (no audio needed)".to_string()
                            };
                            ui.label(RichText::new(hint).size(11.0).color(TEXT_MUTED));
                        });
                    });

                    ui.add_space(6.0);

                    let cats = if is_music { MUSIC_CATEGORIES } else { CUSTOM_CATEGORIES };
                    egui::Grid::new("effect_categories_grid")
                        .num_columns(2)
                        .spacing([8.0, 4.0])
                        .show(ui, |ui| {
                            for &(cat_name, cat_modes) in cats {
                                ui.label(
                                    RichText::new(cat_name)
                                        .size(11.0)
                                        .strong()
                                        .color(if is_music { ACCENT_CYAN } else { Color32::from_rgb(185, 140, 255) }),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(4.5, 4.0);
                                    for &m in cat_modes {
                                        let active = if is_music { s.cfg.mode == m } else { s.cfg.custom_mode == m };
                                        let active_bg = if is_music { ACCENT } else { Color32::from_rgb(138, 86, 255) };
                                        let btn = egui::Button::new(
                                            RichText::new(mode_label(m)).size(11.5).color(if active {
                                                Color32::WHITE
                                            } else {
                                                Color32::from_rgb(200, 208, 224)
                                            }),
                                        )
                                        .fill(if active { active_bg } else { Color32::from_rgb(26, 29, 40) })
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if active {
                                                if is_music { ACCENT_CYAN } else { ACCENT_PINK }
                                            } else {
                                                Color32::from_rgb(42, 46, 62)
                                            },
                                        ))
                                        .rounding(Rounding::same(6.0));
                                        if ui.add(btn).clicked() {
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

                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("THEMES").size(10.5).strong().color(TEXT_MUTED));
                        ui.add_space(2.0);
                        for &t in THEMES {
                            let active = s.cfg.theme == t;
                            let sw = theme_swatch(t, s.cfg.custom_color);
                            let btn = egui::Button::new(
                                RichText::new(format!("● {t}")).size(11.5).color(if active {
                                    Color32::WHITE
                                } else {
                                    Color32::from_rgb(190, 198, 216)
                                }),
                            )
                            .fill(if active { Color32::from_rgb(36, 40, 56) } else { Color32::from_rgb(23, 26, 36) })
                            .stroke(Stroke::new(
                                if active { 1.5_f32 } else { 1.0_f32 },
                                if active { sw } else { Color32::from_rgb(42, 46, 62) },
                            ))
                            .rounding(Rounding::same(12.0));
                            if ui.add(btn).clicked() {
                                s.cfg.theme = t.to_string();
                                changed = true;
                            }
                        }
                        if ui.color_edit_button_srgb(&mut s.cfg.custom_color).changed() {
                            s.cfg.theme = "custom".into();
                            changed = true;
                        }
                    });
                });

                ui.add_space(7.0);

                // =============================================================
                // 5. Equal-Height 3-Column Bottom Cards (Zero Dead Space!)
                // =============================================================
                let col_min_h = 188.0;
                ui.columns(3, |cols_ui| {
                    // Column 1: Tuning & Audio
                    card_frame().show(&mut cols_ui[0], |ui| {
                        ui.set_min_height(col_min_h);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new("TUNING & AUDIO").size(10.5).strong().color(TEXT_MUTED));
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                let reset_all = egui::Button::new(RichText::new("Reset").size(10.5).color(TEXT_MUTED))
                                    .fill(Color32::from_rgb(26, 29, 40))
                                    .stroke(Stroke::new(1.0_f32, CARD_BORDER))
                                    .rounding(Rounding::same(5.0));
                                if ui.add(reset_all).on_hover_text("Reset all tuning sliders to default").clicked() {
                                    s.cfg.brightness = 0.85;
                                    s.cfg.sensitivity = 1.15;
                                    s.cfg.speed = 1.0;
                                    s.cfg.smoothing = 0.65;
                                    changed = true;
                                }
                            });
                        });
                        ui.add_space(5.0);

                        egui::Grid::new("tuning_grid")
                            .num_columns(2)
                            .spacing([6.0, 6.0])
                            .show(ui, |ui| {
                                ui.label(RichText::new(format!("Bright {}%", (s.cfg.brightness * 100.0) as i32)).size(11.5));
                                if ui.add(egui::Slider::new(&mut s.cfg.brightness, 0.1..=1.0).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label(RichText::new(format!("Sens {:.2}x", s.cfg.sensitivity)).size(11.5));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.add(egui::Slider::new(&mut s.cfg.sensitivity, 0.2..=3.5).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    if ui.small_button("Def").on_hover_text("Default: 1.15x").clicked() {
                                        s.cfg.sensitivity = 1.15;
                                        changed = true;
                                    }
                                });
                                ui.end_row();

                                ui.label(RichText::new(format!("Speed {:.2}x", s.cfg.speed)).size(11.5));
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 4.0;
                                    if ui.add(egui::Slider::new(&mut s.cfg.speed, 0.25..=2.5).show_value(false)).changed() {
                                        changed = true;
                                    }
                                    if ui.small_button("Def").on_hover_text("Default: 1.00x").clicked() {
                                        s.cfg.speed = 1.0;
                                        changed = true;
                                    }
                                });
                                ui.end_row();

                                ui.label(RichText::new(format!("Smooth {}%", (s.cfg.smoothing * 100.0) as i32)).size(11.5));
                                if ui.add(egui::Slider::new(&mut s.cfg.smoothing, 0.35..=0.92).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label(RichText::new("No Music:").size(11.5));
                                egui::ComboBox::from_id_salt("idle_cb")
                                    .width(108.0)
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

                        ui.add_space(4.0);
                        if ui.checkbox(&mut s.cfg.use_mic, RichText::new("Use Microphone").size(11.5)).changed() {
                            s.reload_audio = true;
                            changed = true;
                        }
                    });

                    // Column 2: Hardware, Overlays & Startup
                    card_frame().show(&mut cols_ui[1], |ui| {
                        ui.set_min_height(col_min_h);
                        ui.label(RichText::new("HARDWARE & SYSTEM").size(10.5).strong().color(TEXT_MUTED));
                        ui.add_space(5.0);

                        ui.horizontal(|ui| {
                            ui.label(RichText::new("Driver:").size(11.5));
                            egui::ComboBox::from_id_salt("drv_cb")
                                .width(115.0)
                                .selected_text(&s.cfg.driver)
                                .show_ui(ui, |ui| {
                                    for &d in DRIVERS {
                                        if ui.selectable_value(&mut s.cfg.driver, d.to_string(), d).changed() {
                                            s.reload_driver = true;
                                            changed = true;
                                        }
                                    }
                                });
                        });

                        ui.add_space(5.0);
                        if ui.checkbox(&mut s.cfg.auto_cycle, RichText::new("Auto-Cycle Effects (20s)").size(11.5)).changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.typing_ripple, RichText::new("Typing Ripple Overlay").size(11.5)).changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.sys_monitor_frow, RichText::new("F-Row CPU (F1-6) / RAM (F7-12)").size(11.5)).changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.pure_black_bg, RichText::new("Pure Black BG (No Backlight)").size(11.5)).changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.multi_openrgb_sync, RichText::new("Multi-Device OpenRGB Sync").size(11.5)).changed() {
                            s.reload_multi = true;
                            changed = true;
                        }
                        if ui
                            .checkbox(&mut self.autostart, RichText::new("Start with Windows (Tray)").size(11.5).color(ACCENT_CYAN))
                            .on_hover_text("Automatically launch PrismKey minimized to System Tray at Windows login")
                            .changed()
                        {
                            let ok = startup::set_autostart(self.autostart);
                            if !ok {
                                self.autostart = startup::is_autostart_enabled();
                            }
                        }
                    });

                    // Column 3: Connected Device Info + Side Lights (USB-C)
                    card_frame().show(&mut cols_ui[2], |ui| {
                        ui.set_min_height(col_min_h);
                        ui.label(RichText::new("CONNECTED DEVICE").size(10.5).strong().color(TEXT_MUTED));
                        ui.add_space(4.0);

                        let di = &s.driver_info;
                        egui::Grid::new("dev_info_grid")
                            .num_columns(2)
                            .spacing([8.0, 2.5])
                            .show(ui, |ui| {
                                ui.label(RichText::new("Model").size(11.0).color(TEXT_MUTED));
                                ui.label(RichText::new(format!("{} · {}", di.vendor, di.product)).size(11.0).strong().color(Color32::WHITE));
                                ui.end_row();

                                ui.label(RichText::new("Link").size(11.0).color(TEXT_MUTED));
                                ui.label(RichText::new(&di.connection).size(11.0).color(Color32::from_rgb(90, 230, 150)));
                                ui.end_row();

                                ui.label(RichText::new("ID / FW").size(11.0).color(TEXT_MUTED));
                                ui.label(RichText::new(format!("{}  |  FW {}", di.vid_pid, di.firmware)).size(11.0).color(Color32::from_rgb(205, 212, 228)));
                                ui.end_row();

                                ui.label(RichText::new("Matrix").size(11.0).color(TEXT_MUTED));
                                ui.label(RichText::new(format!("{}  |  SN: {}", di.matrix, di.serial)).size(11.0).color(Color32::from_rgb(185, 195, 215)));
                                ui.end_row();
                            });

                        ui.add_space(5.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(RichText::new("SIDE LIGHTS (USB-C)").size(10.5).strong().color(TEXT_MUTED));
                        ui.add_space(3.0);

                        let side_labels = ["Off", "Flow", "Breathe", "Static", "Neon"];
                        let cur_side = side_labels.get(s.cfg.side_mode as usize).copied().unwrap_or("Flow");
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("side_mode_cb")
                                .width(78.0)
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
                            let apply_btn = egui::Button::new(RichText::new("Apply").size(11.5).strong().color(Color32::WHITE))
                                .fill(ACCENT)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(6.0));
                            if ui.add(apply_btn).clicked() {
                                s.apply_side_light = true;
                                changed = true;
                            }
                        });

                        ui.add_space(3.0);
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Spd {}", s.cfg.side_speed)).size(11.0).color(TEXT_MUTED));
                            ui.spacing_mut().slider_width = 72.0;
                            if ui.add(egui::Slider::new(&mut s.cfg.side_speed, 0..=4).show_value(false)).changed() {
                                changed = true;
                            }
                            ui.label(RichText::new(format!("Brt {}", s.cfg.side_brightness)).size(11.0).color(TEXT_MUTED));
                            if ui.add(egui::Slider::new(&mut s.cfg.side_brightness, 0..=4).show_value(false)).changed() {
                                changed = true;
                            }
                        });
                    });
                });

                ui.add_space(6.0);

                // =============================================================
                // 6. Footer Hotkeys Bar
                // =============================================================
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(
                            "Hotkeys:  Ctrl+Alt+Left/Right Effect  |  Ctrl+Alt+T Theme  |  Ctrl+Alt+Up/Down KB Bright  |  Fn+F1/F2 HDMI Bright  |  Ctrl+Alt+P Pause",
                        )
                        .size(11.0)
                        .color(TEXT_MUTED),
                    );
                });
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
            .with_inner_size([940.0, 650.0])
            .with_min_inner_size([880.0, 620.0])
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
