#![windows_subsystem = "windows"]

mod audio;
mod config;
mod drivers;
mod engine;
mod features;
mod visualizer;

use config::{
    load_config, save_config, CUSTOM_CATEGORIES, DRIVERS, IDLE_MODES, MUSIC_CATEGORIES, THEMES,
};
use eframe::egui::{self, Color32, Margin, RichText, Rounding, Stroke, Vec2};
use engine::MusicRgbEngine;
use std::time::Duration;

const BG_DARK: Color32 = Color32::from_rgb(11, 14, 20);
const CARD_BG: Color32 = Color32::from_rgb(19, 24, 35);
const CARD_BORDER: Color32 = Color32::from_rgb(34, 42, 58);
const ACCENT: Color32 = Color32::from_rgb(79, 140, 255);
const ACCENT_PINK: Color32 = Color32::from_rgb(255, 56, 152);
const ACCENT_CYAN: Color32 = Color32::from_rgb(0, 218, 255);
const TEXT_MUTED: Color32 = Color32::from_rgb(138, 152, 178);

fn mode_label(m: &str) -> &'static str {
    match m {
        // Music Effects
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
        // Custom / No-Music Effects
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
        "use_custom" => "Run Custom Effect",
        "off" => "Turn Off LEDs",
        "none" => "Stay on Music",
        _ => "Run Custom Effect",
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

fn configure_style(ctx: &egui::Context) {
    let mut visuals = egui::Visuals::dark();
    visuals.panel_fill = BG_DARK;
    visuals.window_fill = BG_DARK;
    visuals.extreme_bg_color = Color32::from_rgb(14, 18, 27);
    visuals.widgets.noninteractive.bg_fill = CARD_BG;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, CARD_BORDER);
    visuals.widgets.inactive.bg_fill = Color32::from_rgb(28, 35, 50);
    visuals.widgets.inactive.weak_bg_fill = Color32::from_rgb(28, 35, 50);
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(44, 54, 74));
    visuals.widgets.inactive.rounding = Rounding::same(6.0);
    visuals.widgets.hovered.bg_fill = Color32::from_rgb(38, 48, 68);
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    visuals.widgets.hovered.rounding = Rounding::same(6.0);
    visuals.widgets.active.bg_fill = ACCENT;
    visuals.widgets.active.rounding = Rounding::same(6.0);
    visuals.selection.bg_fill = Color32::from_rgba_unmultiplied(79, 140, 255, 70);
    visuals.selection.stroke = Stroke::new(1.2_f32, ACCENT);
    ctx.set_visuals(visuals);

    let mut style = (*ctx.style()).clone();
    style.spacing.item_spacing = Vec2::new(8.0, 8.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    ctx.set_style(style);
}

fn card_frame() -> egui::Frame {
    egui::Frame::none()
        .fill(CARD_BG)
        .stroke(Stroke::new(1.0_f32, CARD_BORDER))
        .rounding(Rounding::same(11.0))
        .inner_margin(Margin::same(12.0))
}

fn status_pill(ui: &mut egui::Ui, text: &str, dot: Color32) {
    egui::Frame::none()
        .fill(Color32::from_rgb(23, 29, 42))
        .stroke(Stroke::new(1.0_f32, Color32::from_rgb(40, 49, 68)))
        .rounding(Rounding::same(12.0))
        .inner_margin(Margin::symmetric(9.0, 3.0))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 5.0;
                let (r, _) = ui.allocate_exact_size(Vec2::splat(7.0), egui::Sense::hover());
                ui.painter().circle_filled(r.center(), 3.5, dot);
                ui.label(RichText::new(text).size(11.5).color(Color32::from_rgb(210, 220, 238)));
            });
        });
}

struct PrismKeyApp {
    engine: MusicRgbEngine,
}

impl PrismKeyApp {
    fn new() -> Self {
        let cfg = load_config();
        let engine = MusicRgbEngine::start(cfg);
        Self { engine }
    }
}

impl eframe::App for PrismKeyApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(33));

        let mut changed = false;
        let mut s = self.engine.state.lock().unwrap();

        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(BG_DARK).inner_margin(Margin::same(16.0)))
            .show(ctx, |ui| {
                // =============================================================
                // 1. Top Header Bar
                // =============================================================
                ui.horizontal(|ui| {
                    ui.vertical(|ui| {
                        ui.horizontal(|ui| {
                            ui.label(
                                RichText::new("PrismKey")
                                    .size(22.0)
                                    .strong()
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new("RGB STUDIO")
                                    .size(11.0)
                                    .strong()
                                    .color(ACCENT_CYAN),
                            );
                        });
                        ui.add_space(2.0);
                        ui.horizontal_wrapped(|ui| {
                            let drv_col = if s.driver_status.starts_with("preview") {
                                Color32::from_rgb(255, 185, 60)
                            } else {
                                Color32::from_rgb(65, 225, 130)
                            };
                            status_pill(ui, &s.driver_status, drv_col);
                            status_pill(ui, &s.audio_status, ACCENT_CYAN);
                            if s.multi_active {
                                status_pill(ui, "+ OpenRGB", ACCENT_PINK);
                            }
                            if s.is_idle {
                                status_pill(ui, "IDLE", Color32::from_rgb(255, 190, 70));
                            }
                        });
                    });

                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let pause_bg = if s.paused {
                            Color32::from_rgb(235, 85, 110)
                        } else {
                            ACCENT
                        };
                        let pause_txt = if s.paused { "Resume" } else { "Pause" };
                        let btn = egui::Button::new(
                            RichText::new(pause_txt).strong().color(Color32::WHITE),
                        )
                        .fill(pause_bg)
                        .stroke(Stroke::NONE)
                        .rounding(Rounding::same(8.0))
                        .min_size(Vec2::new(82.0, 32.0));
                        if ui.add(btn).clicked() {
                            s.paused = !s.paused;
                        }

                        let rescan = egui::Button::new("Rescan")
                            .rounding(Rounding::same(8.0))
                            .min_size(Vec2::new(72.0, 32.0));
                        if ui.add(rescan).clicked() {
                            s.reload_driver = true;
                        }
                    });
                });

                ui.add_space(12.0);

                // =============================================================
                // 2. Hero Live Keyboard Preview Card
                // =============================================================
                card_frame().show(ui, |ui| {
                    let preview_h = 178.0;
                    let (rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), preview_h),
                        egui::Sense::hover(),
                    );
                    let painter = ui.painter();

                    // Sleek aluminum-style keyboard chassis
                    painter.rect(
                        rect,
                        10.0,
                        Color32::from_rgb(12, 15, 22),
                        Stroke::new(1.2_f32, Color32::from_rgb(38, 46, 64)),
                    );

                    let cols = s.grid.cols;
                    let rows = s.grid.rows;
                    let pad = 13.0;
                    let gap = 5.0;
                    let cw = ((rect.width() - pad * 2.0 - gap * (cols - 1) as f32) / cols as f32).max(6.0);
                    let ch = ((rect.height() - pad * 2.0 - gap * (rows - 1) as f32) / rows as f32).max(6.0);

                    for c in 0..cols {
                        for r in 0..rows {
                            let rgb = s.grid.get(c, r);
                            let x = rect.min.x + pad + c as f32 * (cw + gap);
                            let y = rect.min.y + pad + r as f32 * (ch + gap);
                            let kr = egui::Rect::from_min_size(egui::pos2(x, y), Vec2::new(cw, ch));

                            let lum = (rgb[0] as u16 + rgb[1] as u16 + rgb[2] as u16) / 3;
                            if lum > 24 {
                                // Subtle neon underglow halo
                                let halo = kr.expand(2.2);
                                painter.rect_filled(
                                    halo,
                                    6.5,
                                    Color32::from_rgba_unmultiplied(rgb[0], rgb[1], rgb[2], 42),
                                );
                            }

                            let fill = Color32::from_rgb(
                                rgb[0].max(22),
                                rgb[1].max(26),
                                rgb[2].max(36),
                            );
                            let border = Color32::from_rgba_unmultiplied(
                                rgb[0].saturating_add(45),
                                rgb[1].saturating_add(45),
                                rgb[2].saturating_add(45),
                                175,
                            );
                            painter.rect(kr, 5.0, fill, Stroke::new(1.0_f32, border));
                        }
                    }

                    ui.add_space(8.0);

                    // Custom Sleek Bass & Beat Meter
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("BASS").size(11.0).strong().color(TEXT_MUTED));
                        let bar_w = (ui.available_width() - 54.0).max(60.0);
                        let (bar_rect, _) = ui.allocate_exact_size(Vec2::new(bar_w, 8.0), egui::Sense::hover());
                        let p = ui.painter();
                        p.rect_filled(bar_rect, 4.0, Color32::from_rgb(26, 32, 46));
                        let fill_w = bar_rect.width() * s.bass.clamp(0.0, 1.0);
                        if fill_w > 2.0 {
                            let fill_rect = egui::Rect::from_min_size(
                                bar_rect.min,
                                Vec2::new(fill_w, bar_rect.height()),
                            );
                            let bar_col = if s.is_beat { ACCENT_PINK } else { ACCENT_CYAN };
                            p.rect_filled(fill_rect, 4.0, bar_col);
                        }

                        ui.add_space(4.0);
                        let (dot_rect, _) = ui.allocate_exact_size(Vec2::new(42.0, 14.0), egui::Sense::hover());
                        let p2 = ui.painter();
                        let center = egui::pos2(dot_rect.min.x + 6.0, dot_rect.center().y);
                        if s.is_beat {
                            p2.circle_filled(center, 6.5, Color32::from_rgba_unmultiplied(255, 56, 152, 70));
                            p2.circle_filled(center, 4.0, ACCENT_PINK);
                        } else {
                            p2.circle_filled(center, 4.0, Color32::from_rgb(48, 56, 74));
                        }
                        p2.text(
                            egui::pos2(dot_rect.min.x + 15.0, dot_rect.center().y),
                            egui::Align2::LEFT_CENTER,
                            "BEAT",
                            egui::FontId::proportional(10.5),
                            if s.is_beat { ACCENT_PINK } else { TEXT_MUTED },
                        );
                    });
                });

                ui.add_space(10.0);

                // =============================================================
                // 3. Separated Music Effects vs Custom (No-Music) Effects Card
                // =============================================================
                card_frame().show(ui, |ui| {
                    let is_music = s.cfg.effect_tab != "custom";
                    ui.horizontal(|ui| {
                        let tab_music = egui::Button::new(
                            RichText::new("Music Reactive (15)")
                                .size(12.5)
                                .strong()
                                .color(if is_music { Color32::WHITE } else { TEXT_MUTED }),
                        )
                        .fill(if is_music { ACCENT } else { Color32::from_rgb(24, 30, 44) })
                        .stroke(Stroke::new(1.0_f32, if is_music { ACCENT_CYAN } else { CARD_BORDER }))
                        .rounding(Rounding::same(7.0))
                        .min_size(Vec2::new(150.0, 28.0));
                        if ui.add(tab_music).clicked() {
                            s.cfg.effect_tab = "music".into();
                            changed = true;
                        }

                        let tab_custom = egui::Button::new(
                            RichText::new("Custom / No-Music (13)")
                                .size(12.5)
                                .strong()
                                .color(if !is_music { Color32::WHITE } else { TEXT_MUTED }),
                        )
                        .fill(if !is_music {
                            Color32::from_rgb(138, 86, 255)
                        } else {
                            Color32::from_rgb(24, 30, 44)
                        })
                        .stroke(Stroke::new(
                            1.0_f32,
                            if !is_music { ACCENT_PINK } else { CARD_BORDER },
                        ))
                        .rounding(Rounding::same(7.0))
                        .min_size(Vec2::new(165.0, 28.0));
                        if ui.add(tab_custom).clicked() {
                            s.cfg.effect_tab = "custom".into();
                            changed = true;
                        }

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let hint = if is_music {
                                format!("Idle -> {}", mode_label(&s.cfg.custom_mode))
                            } else {
                                "Standalone mode (no audio needed)".to_string()
                            };
                            ui.label(RichText::new(hint).size(11.0).color(TEXT_MUTED));
                        });
                    });

                    ui.add_space(8.0);

                    let cats = if is_music { MUSIC_CATEGORIES } else { CUSTOM_CATEGORIES };
                    egui::Grid::new("effect_categories_grid")
                        .num_columns(2)
                        .spacing([10.0, 6.0])
                        .show(ui, |ui| {
                            for &(cat_name, cat_modes) in cats {
                                ui.label(
                                    RichText::new(cat_name)
                                        .size(11.5)
                                        .strong()
                                        .color(if is_music {
                                            Color32::from_rgb(110, 165, 245)
                                        } else {
                                            Color32::from_rgb(185, 140, 255)
                                        }),
                                );
                                ui.horizontal_wrapped(|ui| {
                                    ui.spacing_mut().item_spacing = Vec2::new(5.0, 5.0);
                                    for &m in cat_modes {
                                        let active = if is_music {
                                            s.cfg.mode == m
                                        } else {
                                            s.cfg.custom_mode == m
                                        };
                                        let active_bg = if is_music {
                                            ACCENT
                                        } else {
                                            Color32::from_rgb(138, 86, 255)
                                        };
                                        let fill = if active {
                                            active_bg
                                        } else {
                                            Color32::from_rgb(26, 33, 48)
                                        };
                                        let text_col = if active {
                                            Color32::WHITE
                                        } else {
                                            Color32::from_rgb(198, 208, 226)
                                        };
                                        let btn = egui::Button::new(
                                            RichText::new(mode_label(m)).size(12.0).color(text_col),
                                        )
                                        .fill(fill)
                                        .stroke(Stroke::new(
                                            1.0_f32,
                                            if active {
                                                if is_music { ACCENT_CYAN } else { ACCENT_PINK }
                                            } else {
                                                Color32::from_rgb(40, 49, 68)
                                            },
                                        ))
                                        .rounding(Rounding::same(6.5));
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

                    ui.add_space(10.0);
                    ui.horizontal_wrapped(|ui| {
                        ui.label(RichText::new("THEMES").size(11.0).strong().color(TEXT_MUTED));
                        ui.add_space(4.0);
                        for &t in THEMES {
                            let active = s.cfg.theme == t;
                            let sw = theme_swatch(t, s.cfg.custom_color);
                            let btn = egui::Button::new(
                                RichText::new(t)
                                    .size(12.0)
                                    .color(if active { Color32::WHITE } else { Color32::from_rgb(185, 196, 215) }),
                            )
                            .fill(if active {
                                Color32::from_rgb(38, 48, 70)
                            } else {
                                Color32::from_rgb(24, 30, 44)
                            })
                            .stroke(Stroke::new(
                                if active { 1.5_f32 } else { 1.0_f32 },
                                if active { sw } else { Color32::from_rgb(40, 49, 68) },
                            ))
                            .rounding(Rounding::same(14.0));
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

                ui.add_space(10.0);

                // =============================================================
                // 4. Two-Column Controls (Tuning Left | Hardware & Overlays Right)
                // =============================================================
                ui.columns(2, |cols_ui| {
                    // Left Card: Tuning & Audio
                    card_frame().show(&mut cols_ui[0], |ui| {
                        ui.label(RichText::new("TUNING & AUDIO").size(11.0).strong().color(TEXT_MUTED));
                        ui.add_space(6.0);

                        egui::Grid::new("tuning_grid")
                            .num_columns(2)
                            .spacing([12.0, 8.0])
                            .show(ui, |ui| {
                                ui.label(format!("Brightness ({}%)", (s.cfg.brightness * 100.0) as i32));
                                if ui.add(egui::Slider::new(&mut s.cfg.brightness, 0.1..=1.0).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label(format!("Sensitivity ({:.2}x)", s.cfg.sensitivity));
                                if ui.add(egui::Slider::new(&mut s.cfg.sensitivity, 0.2..=3.5).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label(format!("Speed ({:.2}x)", s.cfg.speed));
                                if ui.add(egui::Slider::new(&mut s.cfg.speed, 0.25..=2.5).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label(format!("Smoothing ({}%)", (s.cfg.smoothing * 100.0) as i32));
                                if ui.add(egui::Slider::new(&mut s.cfg.smoothing, 0.35..=0.92).show_value(false)).changed() {
                                    changed = true;
                                }
                                ui.end_row();

                                ui.label("When No Music:");
                                egui::ComboBox::from_id_salt("idle_cb")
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
                        if ui.checkbox(&mut s.cfg.use_mic, "Use Microphone (off = System Audio)").changed() {
                            s.reload_audio = true;
                            changed = true;
                        }
                    });

                    // Right Card: Hardware & Overlays
                    card_frame().show(&mut cols_ui[1], |ui| {
                        ui.label(RichText::new("HARDWARE & SMART OVERLAYS").size(11.0).strong().color(TEXT_MUTED));
                        ui.add_space(6.0);

                        ui.horizontal(|ui| {
                            ui.label("Driver:");
                            egui::ComboBox::from_id_salt("drv_cb")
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

                        ui.add_space(6.0);
                        if ui.checkbox(&mut s.cfg.auto_cycle, "Auto-Cycle Effects (every 20s)").changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.typing_ripple, "Typing Ripple Overlay").changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.sys_monitor_frow, "F-Row CPU (F1-F6) & RAM (F7-F12)").changed() {
                            changed = true;
                        }
                        if ui.checkbox(&mut s.cfg.multi_openrgb_sync, "Multi-Device OpenRGB Sync").changed() {
                            s.reload_multi = true;
                            changed = true;
                        }

                        ui.add_space(6.0);
                        ui.separator();
                        ui.add_space(4.0);
                        ui.label(RichText::new("SIDE LIGHTS (USB-C)").size(10.5).strong().color(TEXT_MUTED));
                        ui.add_space(4.0);

                        let side_labels = ["Off", "Flow", "Breathe", "Static", "Neon"];
                        let cur_side = side_labels.get(s.cfg.side_mode as usize).copied().unwrap_or("Flow");
                        ui.horizontal(|ui| {
                            egui::ComboBox::from_id_salt("side_mode_cb")
                                .width(84.0)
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
                            let apply_btn = egui::Button::new(RichText::new("Apply").size(11.5).color(Color32::WHITE))
                                .fill(ACCENT)
                                .stroke(Stroke::NONE)
                                .rounding(Rounding::same(6.0));
                            if ui.add(apply_btn).clicked() {
                                s.apply_side_light = true;
                                changed = true;
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(format!("Spd {}", s.cfg.side_speed)).size(11.5).color(TEXT_MUTED));
                            if ui.add(egui::Slider::new(&mut s.cfg.side_speed, 0..=4).show_value(false)).changed() {
                                changed = true;
                            }
                            ui.label(RichText::new(format!("Brt {}", s.cfg.side_brightness)).size(11.5).color(TEXT_MUTED));
                            if ui.add(egui::Slider::new(&mut s.cfg.side_brightness, 0..=4).show_value(false)).changed() {
                                changed = true;
                            }
                        });
                    });
                });

                ui.add_space(10.0);

                // =============================================================
                // 5. Footer Hotkeys Bar
                // =============================================================
                ui.horizontal_centered(|ui| {
                    ui.label(
                        RichText::new(
                            "Hotkeys:  Ctrl+Alt+Left/Right Effect  |  Ctrl+Alt+T Theme  |  Ctrl+Alt+Up/Down Brightness  |  Ctrl+Alt+P Pause",
                        )
                        .size(11.5)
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
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([840.0, 745.0])
            .with_min_inner_size([760.0, 680.0]),
        ..Default::default()
    };
    eframe::run_native(
        "PrismKey — Keyboard RGB Studio",
        options,
        Box::new(|cc| {
            configure_style(&cc.egui_ctx);
            Ok(Box::new(PrismKeyApp::new()))
        }),
    )
}
