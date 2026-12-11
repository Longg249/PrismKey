use crate::audio::AudioFrame;
use crate::drivers::Grid;
use crate::features::VK_POS;
use rand::Rng;
use std::collections::{HashMap, VecDeque};
use std::f32::consts::TAU;
use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;

fn hsv_to_rgb(h: f32, s: f32, v: f32) -> [f32; 3] {
    let h6 = h.rem_euclid(1.0) * 6.0;
    let i = h6.floor() as i32;
    let f = h6 - i as f32;
    let p = v * (1.0 - s);
    let q = v * (1.0 - f * s);
    let t = v * (1.0 - (1.0 - f) * s);
    match i.rem_euclid(6) {
        0 => [v, t, p],
        1 => [q, v, p],
        2 => [p, v, t],
        3 => [p, q, v],
        4 => [t, p, v],
        _ => [v, p, q],
    }
}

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

pub fn theme_color(theme: &str, t: f32, hue_shift: f32, custom_rgb: [u8; 3]) -> [f32; 3] {
    let t = t.clamp(0.0, 1.0);
    match theme {
        "rainbow" => hsv_to_rgb((t * 0.85 + hue_shift).rem_euclid(1.0), 1.0, 1.0),
        "cyberpunk" => hsv_to_rgb((0.52 + t * 0.38 + hue_shift * 0.15).rem_euclid(1.0), 0.95, 1.0),
        "fire" => {
            if t < 0.5 {
                [1.0, t * 1.1, 0.0]
            } else {
                [1.0, 0.55 + (t - 0.5) * 0.9, (t - 0.5) * 0.45]
            }
        }
        "ocean" => hsv_to_rgb((0.64 - t * 0.18 + (hue_shift * TAU).sin() * 0.03).rem_euclid(1.0), 0.92, 1.0),
        "matrix" => [t * 0.25, 0.45 + t * 0.55, t * 0.18],
        "sunset" => hsv_to_rgb((0.82 + t * 0.30).rem_euclid(1.0), 0.92, 1.0),
        "aurora" => hsv_to_rgb((0.36 + t * 0.42 + (hue_shift * TAU).sin() * 0.04).rem_euclid(1.0), 0.90, 1.0),
        "ice" => hsv_to_rgb(0.54 + t * 0.10, 0.25 + t * 0.75, 1.0),
        "custom" => {
            let (h, s, v) = rgb_to_hsv(
                custom_rgb[0] as f32 / 255.0,
                custom_rgb[1] as f32 / 255.0,
                custom_rgb[2] as f32 / 255.0,
            );
            hsv_to_rgb((h + (t - 0.5) * 0.08).rem_euclid(1.0), s, v.max(0.2))
        }
        _ => hsv_to_rgb(t, 1.0, 1.0),
    }
}

struct Ripple {
    radius: f32,
    hue: f32,
    strength: f32,
}

struct RainDrop {
    col: usize,
    y: f32,
    speed: f32,
    hue: f32,
}

struct Burst {
    cx: f32,
    cy: f32,
    radius: f32,
    hue: f32,
    strength: f32,
}

pub struct Visualizer {
    pub cols: usize,
    pub rows: usize,
    ripples: Vec<Ripple>,
    phase: f32,
    hue_shift: f32,
    beat_flash: f32,
    rain_drops: Vec<RainDrop>,
    fire_heat: Vec<f32>,
    radar_angle: f32,
    sparkle: Vec<[f32; 3]>,
    vu_level: f32,
    vu_peak: f32,
    knight_pos: f32,
    knight_dir: f32,
    bursts: Vec<Burst>,

    // State for 10 new effects
    ecg_buf: Vec<f32>,
    ecg_accum: f32,
    waterfall_buf: Vec<f32>,
    waterfall_accum: f32,
    clash_x: f32,
    lightning_grid: Vec<f32>,
    ball_y: Vec<f32>,
    ball_vy: Vec<f32>,
    snake_body: VecDeque<(usize, usize)>,
    snake_food: (usize, usize),
    snake_accum: f32,
    heatmap: Vec<f32>,
    heatmap_prev: HashMap<i32, bool>,
}

impl Visualizer {
    pub fn new(cols: usize, rows: usize) -> Self {
        let c = cols.max(1);
        let r = rows.max(1);
        let mut snake = VecDeque::new();
        snake.push_back((2.min(c - 1), 2.min(r - 1)));
        snake.push_back((1.min(c - 1), 2.min(r - 1)));
        snake.push_back((0, 2.min(r - 1)));
        Self {
            cols: c,
            rows: r,
            ripples: Vec::new(),
            phase: 0.0,
            hue_shift: 0.0,
            beat_flash: 0.0,
            rain_drops: Vec::new(),
            fire_heat: vec![0.0; c * r],
            radar_angle: 0.0,
            sparkle: vec![[0.0; 3]; c * r],
            vu_level: 0.0,
            vu_peak: 0.0,
            knight_pos: 0.0,
            knight_dir: 1.0,
            bursts: Vec::new(),
            ecg_buf: vec![0.0; c],
            ecg_accum: 0.0,
            waterfall_buf: vec![0.0; c * r],
            waterfall_accum: 0.0,
            clash_x: c as f32 * 0.5,
            lightning_grid: vec![0.0; c * r],
            ball_y: vec![(r - 1) as f32; c],
            ball_vy: vec![0.0; c],
            snake_body: snake,
            snake_food: ((c / 2).min(c - 1), (r / 2).min(r - 1)),
            snake_accum: 0.0,
            heatmap: vec![0.0; c * r],
            heatmap_prev: HashMap::new(),
        }
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        let c = cols.max(1);
        let r = rows.max(1);
        if c == self.cols && r == self.rows {
            return;
        }
        self.cols = c;
        self.rows = r;
        self.fire_heat = vec![0.0; c * r];
        self.sparkle = vec![[0.0; 3]; c * r];
        self.ecg_buf = vec![0.0; c];
        self.waterfall_buf = vec![0.0; c * r];
        self.clash_x = c as f32 * 0.5;
        self.lightning_grid = vec![0.0; c * r];
        self.ball_y = vec![(r - 1) as f32; c];
        self.ball_vy = vec![0.0; c];
        self.heatmap = vec![0.0; c * r];
        self.snake_food = ((c / 2).min(c - 1), (r / 2).min(r - 1));
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render_custom(
        &mut self,
        custom_mode: &str,
        theme: &str,
        custom_rgb: [u8; 3],
        brightness: f32,
        speed: f32,
        dt: f32,
        ambilight: Option<&[[f32; 3]]>,
        paint_colors: &[[u8; 3]],
    ) -> Grid {
        let mut grid = Grid::new(self.cols, self.rows);
        if custom_mode == "off" {
            return grid;
        }
        if custom_mode == "custom_paint" {
            for c in 0..self.cols {
                for r in 0..self.rows {
                    let idx = c * 6 + r;
                    if let Some(&rgb) = paint_colors.get(idx) {
                        grid.set(
                            c,
                            r,
                            [
                                (rgb[0] as f32 * brightness).clamp(0.0, 255.0) as u8,
                                (rgb[1] as f32 * brightness).clamp(0.0, 255.0) as u8,
                                (rgb[2] as f32 * brightness).clamp(0.0, 255.0) as u8,
                            ],
                        );
                    }
                }
            }
            return grid;
        }
        let cols = self.cols;
        let rows = self.rows;
        let c_div = (cols - 1).max(1) as f32;
        let sdt = dt * speed.clamp(0.2, 3.0);

        // Reuse the rich living/interactive effects with gentle synthetic ambient energy
        let mapped = match custom_mode {
            "custom_rain" => Some("rain"),
            "custom_fire" => Some("fire"),
            "custom_lava" => Some("lava"),
            "custom_tide" => Some("tide"),
            "custom_snake" => Some("snake"),
            "ambilight" => Some("ambilight"),
            "heatmap" => Some("heatmap"),
            _ => None,
        };
        if let Some(m) = mapped {
            let synthetic = AudioFrame {
                bands: vec![0.35; cols],
                peaks: vec![0.35; cols],
                bass: 0.25 + 0.12 * (self.phase * 0.7).sin().abs(),
                mid: 0.28,
                treble: 0.28,
                is_beat: false,
                silence_sec: 0.0,
            };
            return self.render(m, theme, custom_rgb, brightness, speed, false, &synthetic, dt, ambilight);
        }

        self.phase += sdt * 1.4;
        self.hue_shift = (self.hue_shift + sdt * 0.08).rem_euclid(1.0);
        let set_key = |g: &mut Grid, c: usize, r: usize, rr: f32, gg: f32, bb: f32| {
            g.set(
                c,
                r,
                [
                    ((rr * brightness).clamp(0.0, 1.0) * 255.0) as u8,
                    ((gg * brightness).clamp(0.0, 1.0) * 255.0) as u8,
                    ((bb * brightness).clamp(0.0, 1.0) * 255.0) as u8,
                ],
            );
        };

        match custom_mode {
            "custom_rainbow" => {
                // Silky diagonal rainbow / theme wave
                for c in 0..cols {
                    for r in 0..rows {
                        let t = (c as f32 / cols as f32 * 0.85 + r as f32 / rows as f32 * 0.25 - self.hue_shift).rem_euclid(1.0);
                        let rgb = theme_color(theme, t, self.hue_shift, custom_rgb);
                        set_key(&mut grid, c, r, rgb[0], rgb[1], rgb[2]);
                    }
                }
            }
            "custom_aurora" => {
                // Multi-layered soft northern lights
                for c in 0..cols {
                    for r in 0..rows {
                        let w1 = 0.5 + 0.5 * (c as f32 * 0.32 + r as f32 * 0.45 - self.phase * 0.8).sin();
                        let w2 = 0.5 + 0.5 * (c as f32 * 0.22 - r as f32 * 0.6 + self.phase * 0.55).cos();
                        let w = w1 * 0.65 + w2 * 0.35;
                        let rgb = theme_color(theme, (c as f32 / c_div * 0.55 + w * 0.45).rem_euclid(1.0), self.hue_shift, custom_rgb);
                        let lvl = 0.20 + 0.80 * w;
                        set_key(&mut grid, c, r, rgb[0] * lvl, rgb[1] * lvl, rgb[2] * lvl);
                    }
                }
            }
            "custom_breathe" => {
                // Smooth breathing glow
                let lvl = 0.12 + 0.88 * (0.5 + 0.5 * (self.phase * 0.9).sin()).powf(1.5);
                for c in 0..cols {
                    let rgb = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        set_key(&mut grid, c, r, rgb[0] * lvl, rgb[1] * lvl, rgb[2] * lvl);
                    }
                }
            }
            "custom_gradient" => {
                // Slow horizontal two-tone shifting gradient
                for c in 0..cols {
                    let t = (c as f32 / c_div * 0.6 + 0.5 + 0.5 * (self.phase * 0.4).sin() * 0.4).rem_euclid(1.0);
                    let rgb = theme_color(theme, t, self.hue_shift * 0.5, custom_rgb);
                    for r in 0..rows {
                        let shade = 0.75 + 0.25 * (1.0 - r as f32 / rows as f32);
                        set_key(&mut grid, c, r, rgb[0] * shade, rgb[1] * shade, rgb[2] * shade);
                    }
                }
            }
            "custom_solid" => {
                // Clean static solid color (uses custom_color when theme=="custom", or theme midpoint)
                let rgb = if theme == "custom" {
                    [custom_rgb[0] as f32 / 255.0, custom_rgb[1] as f32 / 255.0, custom_rgb[2] as f32 / 255.0]
                } else {
                    theme_color(theme, 0.5, 0.0, custom_rgb)
                };
                for c in 0..cols {
                    for r in 0..rows {
                        set_key(&mut grid, c, r, rgb[0], rgb[1], rgb[2]);
                    }
                }
            }
            "custom_starlight" => {
                // Calm twinkling night sky stars
                let mut rng = rand::thread_rng();
                for px in &mut self.sparkle {
                    px[0] *= 0.93;
                    px[1] *= 0.93;
                    px[2] *= 0.93;
                }
                if rng.gen::<f32>() < 0.35 * speed.clamp(0.3, 2.5) {
                    let c = rng.gen_range(0..cols);
                    let r = rng.gen_range(0..rows);
                    let cr = theme_color(theme, rng.gen::<f32>(), self.hue_shift, custom_rgb);
                    let slot = &mut self.sparkle[c * rows + r];
                    slot[0] = cr[0];
                    slot[1] = cr[1];
                    slot[2] = cr[2];
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let s = self.sparkle[c * rows + r];
                        set_key(&mut grid, c, r, s[0].max(0.02), s[1].max(0.03), s[2].max(0.06));
                    }
                }
            }
            _ => {
                for c in 0..cols {
                    let rgb = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        set_key(&mut grid, c, r, rgb[0] * 0.5, rgb[1] * 0.5, rgb[2] * 0.5);
                    }
                }
            }
        }
        grid
    }

    #[allow(clippy::too_many_arguments)]
    pub fn render(
        &mut self,
        mode: &str,
        theme: &str,
        custom_rgb: [u8; 3],
        brightness: f32,
        speed: f32,
        pure_black_bg: bool,
        audio: &AudioFrame,
        dt: f32,
        ambilight: Option<&[[f32; 3]]>,
    ) -> Grid {
        let mut grid = Grid::new(self.cols, self.rows);
        let cols = self.cols;
        let rows = self.rows;

        if mode == "ambilight" {
            if let Some(amb) = ambilight {
                if amb.len() == cols * rows {
                    for c in 0..cols {
                        for r in 0..rows {
                            let px = amb[c * rows + r];
                            grid.set(
                                c,
                                r,
                                [
                                    (px[0] * brightness * 255.0).clamp(0.0, 255.0) as u8,
                                    (px[1] * brightness * 255.0).clamp(0.0, 255.0) as u8,
                                    (px[2] * brightness * 255.0).clamp(0.0, 255.0) as u8,
                                ],
                            );
                        }
                    }
                    return grid;
                }
            }
        }

        let c_div = (cols - 1).max(1) as f32;
        let cx = (cols as f32 - 1.0) / 2.0;
        let cy = (rows as f32 - 1.0) / 2.0;
        let sdt = dt * speed.clamp(0.2, 3.0);

        self.phase += sdt * (1.2 + audio.bass * 4.5);
        self.hue_shift = (self.hue_shift + sdt * (0.06 + audio.bass * 0.18)).rem_euclid(1.0);

        if audio.is_beat {
            self.beat_flash = 1.0;
            self.ripples.push(Ripple {
                radius: 0.0,
                hue: self.hue_shift,
                strength: (0.65 + audio.bass * 0.5).min(1.0),
            });
        } else {
            self.beat_flash *= 0.80;
        }
        for rp in &mut self.ripples {
            rp.radius += sdt * 16.0;
            rp.strength *= 0.92;
        }
        let max_r = cols.max(rows) as f32;
        self.ripples.retain(|rp| rp.radius < max_r && rp.strength > 0.05);

        let bg_mul = if pure_black_bg { 0.0_f32 } else { 1.0_f32 };
        let set_key = |g: &mut Grid, c: usize, r: usize, rr: f32, gg: f32, bb: f32| {
            let rv = (rr * brightness).clamp(0.0, 1.0);
            let gv = (gg * brightness).clamp(0.0, 1.0);
            let bv = (bb * brightness).clamp(0.0, 1.0);
            if pure_black_bg && rv < 0.04 && gv < 0.04 && bv < 0.04 {
                g.set(c, r, [0, 0, 0]);
                return;
            }
            g.set(c, r, [(rv * 255.0) as u8, (gv * 255.0) as u8, (bv * 255.0) as u8]);
        };

        let band_at = |c: usize| -> f32 {
            if audio.bands.is_empty() {
                return 0.0;
            }
            let idx = (c * audio.bands.len() / cols).min(audio.bands.len() - 1);
            audio.bands[idx]
        };
        let peak_at = |c: usize| -> f32 {
            if audio.peaks.is_empty() {
                return 0.0;
            }
            let idx = (c * audio.peaks.len() / cols).min(audio.peaks.len() - 1);
            audio.peaks[idx]
        };

        let mut rng = rand::thread_rng();

        match mode {
            "bars" => {
                for c in 0..cols {
                    let level = band_at(c) * rows as f32;
                    let pk = peak_at(c);
                    let peak_row = rows - 1 - ((pk * rows as f32) as usize).min(rows - 1);
                    let col_rgb = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        let from_bot = (rows - 1 - r) as f32;
                        let fill = (level - from_bot).clamp(0.0, 1.0);
                        if fill > 0.02 {
                            let i = 0.20 + 0.80 * fill;
                            set_key(&mut grid, c, r, col_rgb[0] * i, col_rgb[1] * i, col_rgb[2] * i);
                        } else if r == peak_row && pk > 0.12 {
                            set_key(&mut grid, c, r, 0.85, 0.85, 0.95);
                        } else {
                            set_key(&mut grid, c, r, col_rgb[0] * 0.03 * bg_mul, col_rgb[1] * 0.03 * bg_mul, col_rgb[2] * 0.03 * bg_mul);
                        }
                    }
                }
            }
            "ripple" => {
                for c in 0..cols {
                    for r in 0..rows {
                        let dist = (((c as f32 - cx) * 0.85).powi(2) + ((r as f32 - cy) * 1.45).powi(2)).sqrt();
                        let core = (1.0 - dist / 6.0).max(0.0) * (audio.bass * 0.7 + audio.mid * 0.3);
                        let base = theme_color(theme, dist / 10.0, self.hue_shift, custom_rgb);
                        let (mut ra, mut ga, mut ba) = (base[0] * core * 0.5, base[1] * core * 0.5, base[2] * core * 0.5);
                        for rp in &self.ripples {
                            let ring = (-((dist - rp.radius).powi(2)) / 1.4).exp() * rp.strength;
                            if ring > 0.02 {
                                let rc = theme_color(theme, dist / 12.0, rp.hue, custom_rgb);
                                ra += rc[0] * ring;
                                ga += rc[1] * ring;
                                ba += rc[2] * ring;
                            }
                        }
                        set_key(&mut grid, c, r, ra, ga, ba);
                    }
                }
            }
            "mirror" => {
                let half = (cols / 2).max(1);
                for i in 0..half {
                    let b1 = band_at((i * 2).min(cols - 1));
                    let b2 = band_at((i * 2 + 1).min(cols - 1));
                    let bv = b1 * 0.6 + b2 * 0.4;
                    let col_rgb = theme_color(theme, i as f32 / (half - 1).max(1) as f32, self.hue_shift, custom_rgb);
                    for c in [half - 1 - i, (half + i).min(cols - 1)] {
                        for r in 0..rows {
                            let dm = (r as f32 - cy).abs() * 2.0;
                            let fill = (bv * (rows as f32 - 0.2) - dm + 1.0).clamp(0.0, 1.0);
                            let v = 0.04 * bg_mul + (1.0 - 0.04 * bg_mul) * fill;
                            set_key(&mut grid, c, r, col_rgb[0] * v, col_rgb[1] * v, col_rgb[2] * v);
                        }
                    }
                }
            }
            "wave" => {
                let energy = (0.18 * bg_mul + audio.bass * 0.85 + audio.mid * 0.35 + self.beat_flash * 0.25).min(1.0);
                for c in 0..cols {
                    let cb = band_at(c);
                    for r in 0..rows {
                        let w = 0.5 + 0.5 * (c as f32 * 0.42 + r as f32 * 0.55 - self.phase).sin();
                        let t = (w * 0.7 + c as f32 / cols as f32 * 0.3).rem_euclid(1.0);
                        let col_rgb = theme_color(theme, t, self.hue_shift, custom_rgb);
                        let v = (energy * (0.35 + 0.65 * w) + cb * 0.35).min(1.0);
                        set_key(&mut grid, c, r, col_rgb[0] * v, col_rgb[1] * v, col_rgb[2] * v);
                    }
                }
            }
            "pulse" => {
                for c in 0..cols {
                    let t = c as f32 / c_div;
                    for r in 0..rows {
                        if theme == "rainbow" {
                            set_key(
                                &mut grid,
                                c,
                                r,
                                (audio.bass * 1.15 + self.beat_flash * 0.35).min(1.0),
                                (audio.mid * 1.15).min(1.0),
                                (audio.treble * 1.25).min(1.0),
                            );
                        } else {
                            let col_rgb = theme_color(theme, t, self.hue_shift, custom_rgb);
                            let lvl = (0.06 * bg_mul + audio.bass * 0.75 + audio.mid * 0.35 + self.beat_flash * 0.3).min(1.0);
                            set_key(&mut grid, c, r, col_rgb[0] * lvl, col_rgb[1] * lvl, col_rgb[2] * lvl);
                        }
                    }
                }
            }
            "rain" => {
                let spawn_p = (0.12 + audio.treble * 1.2 + audio.mid * 0.5).min(0.95);
                if rng.gen::<f32>() < spawn_p {
                    let cp = rng.gen_range(0..cols);
                    self.rain_drops.push(RainDrop {
                        col: cp,
                        y: -0.5,
                        speed: 5.5 + audio.treble * 8.0 + rng.gen_range(0.0..3.0),
                        hue: (cp as f32 / cols as f32 + self.hue_shift).rem_euclid(1.0),
                    });
                }
                if audio.is_beat {
                    for _ in 0..3 {
                        self.rain_drops.push(RainDrop {
                            col: rng.gen_range(0..cols),
                            y: -0.2,
                            speed: 10.0 + audio.bass * 6.0,
                            hue: self.hue_shift,
                        });
                    }
                }
                for d in &mut self.rain_drops {
                    d.y += d.speed * sdt;
                }
                self.rain_drops.retain(|d| d.y < rows as f32 + 3.0);

                for c in 0..cols {
                    for r in 0..rows {
                        let (mut ra, mut ga, mut ba) = (0.0f32, 0.0f32, 0.0f32);
                        if self.beat_flash > 0.45 && r == 0 {
                            let fl = (self.beat_flash - 0.45) * 0.9;
                            ra += fl * 0.6;
                            ga += fl * 0.7;
                            ba += fl;
                        }
                        for d in &self.rain_drops {
                            if d.col != c {
                                continue;
                            }
                            let dy = d.y - r as f32;
                            if (0.0..=3.2).contains(&dy) {
                                let tail = (1.0 - dy / 3.2).max(0.0);
                                let cr = theme_color(theme, c as f32 / c_div, d.hue, custom_rgb);
                                if dy < 0.7 {
                                    ra += cr[0] * 0.6 + 0.4;
                                    ga += cr[1] * 0.6 + 0.4;
                                    ba += cr[2] * 0.6 + 0.4;
                                } else {
                                    ra += cr[0] * tail * 0.85;
                                    ga += cr[1] * tail * 0.85;
                                    ba += cr[2] * tail * 0.85;
                                }
                            }
                        }
                        set_key(&mut grid, c, r, ra, ga, ba);
                    }
                }
            }
            "fire" => {
                for h in &mut self.fire_heat {
                    *h *= 0.86;
                }
                for c in 0..cols {
                    for r in 0..rows - 1 {
                        let below = self.fire_heat[c * rows + (r + 1)];
                        let left = self.fire_heat[c.saturating_sub(1) * rows + (r + 1)];
                        let right = self.fire_heat[(c + 1).min(cols - 1) * rows + (r + 1)];
                        let cool = rng.gen_range(0.06..0.22) * (1.15 - audio.bass * 0.6);
                        self.fire_heat[c * rows + r] =
                            (below * 0.65 + left * 0.175 + right * 0.175 - cool).max(0.0);
                    }
                    let ign = (0.12 + audio.bass * 0.65 + band_at(c) * 0.55 + rng.gen_range(-0.1..0.18))
                        .clamp(0.0, 1.0);
                    self.fire_heat[c * rows + (rows - 1)] = ign;
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let h = self.fire_heat[c * rows + r];
                        if theme == "rainbow" || theme == "fire" {
                            let (rr, gg, bb) = if h < 0.33 {
                                (h * 3.0, 0.0, 0.0)
                            } else if h < 0.66 {
                                (1.0, (h - 0.33) * 3.0, 0.0)
                            } else {
                                (1.0, 1.0, (h - 0.66) * 2.4)
                            };
                            set_key(&mut grid, c, r, rr, gg, bb);
                        } else {
                            let cr = theme_color(theme, h, self.hue_shift, custom_rgb);
                            set_key(&mut grid, c, r, cr[0] * h, cr[1] * h, cr[2] * h);
                        }
                    }
                }
            }
            "radar" => {
                self.radar_angle = (self.radar_angle + sdt * (2.6 + audio.bass * 5.0 + audio.mid * 2.5)).rem_euclid(TAU);
                for c in 0..cols {
                    let bb = band_at(c) * 0.45;
                    for r in 0..rows {
                        let ang = ((r as f32 - cy) * 1.6).atan2((c as f32 - cx) * 0.85);
                        let diff = (self.radar_angle - ang).rem_euclid(TAU);
                        let trail = (1.0 - diff / 2.2).max(0.0).powf(2.2);
                        let dist = (((c as f32 - cx) * 0.85).powi(2) + ((r as f32 - cy) * 1.5).powi(2)).sqrt();
                        let cr = theme_color(theme, (ang / TAU).rem_euclid(1.0), self.hue_shift, custom_rgb);
                        let mut v = (trail * (0.45 * bg_mul + audio.bass * 0.75 + bb)).min(1.0);
                        if self.beat_flash > 0.35 && dist < 2.2 {
                            v = (v + self.beat_flash * 0.8).min(1.0);
                        }
                        set_key(&mut grid, c, r, cr[0] * v, cr[1] * v, cr[2] * v);
                    }
                }
            }
            "sparkle" => {
                for px in &mut self.sparkle {
                    px[0] *= 0.82;
                    px[1] *= 0.82;
                    px[2] *= 0.82;
                }
                let mut n_spawns = (audio.treble * 7.0 + audio.mid * 3.0) as usize
                    + usize::from(rng.gen::<f32>() < (0.15 + audio.treble));
                if audio.is_beat {
                    n_spawns += 8;
                }
                for _ in 0..n_spawns.min(18) {
                    let c = rng.gen_range(0..cols);
                    let r = rng.gen_range(0..rows);
                    let mut cr = theme_color(theme, rng.gen::<f32>(), self.hue_shift, custom_rgb);
                    if audio.is_beat && rng.gen::<f32>() < 0.25 {
                        cr = [1.0, 1.0, 1.0];
                    }
                    let slot = &mut self.sparkle[c * rows + r];
                    slot[0] = slot[0].max(cr[0]);
                    slot[1] = slot[1].max(cr[1]);
                    slot[2] = slot[2].max(cr[2]);
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let s = self.sparkle[c * rows + r];
                        set_key(&mut grid, c, r, s[0], s[1], s[2]);
                    }
                }
            }
            "vu" => {
                let target = (audio.bass * 0.65 + audio.mid * 0.45 + audio.treble * 0.2).min(1.0);
                if target > self.vu_level {
                    self.vu_level = self.vu_level * 0.2 + target * 0.8;
                } else {
                    self.vu_level = self.vu_level * 0.78 + target * 0.22;
                }
                self.vu_peak = self.vu_level.max(self.vu_peak * 0.94);
                let lit = self.vu_level * cols as f32;
                let pk_col = ((self.vu_peak * cols as f32) as usize).min(cols - 1);
                for c in 0..cols {
                    let t = c as f32 / c_div;
                    let cr = if theme == "rainbow" {
                        if t < 0.6 {
                            [0.0, 1.0, 0.15]
                        } else if t < 0.82 {
                            [1.0, 0.85, 0.0]
                        } else {
                            [1.0, 0.08, 0.0]
                        }
                    } else {
                        theme_color(theme, t, self.hue_shift, custom_rgb)
                    };
                    let fill = (lit - c as f32).clamp(0.0, 1.0);
                    for r in 0..rows {
                        let rm = 0.85 + 0.15 * band_at((c + r) % cols);
                        if fill > 0.02 {
                            set_key(&mut grid, c, r, cr[0] * fill * rm, cr[1] * fill * rm, cr[2] * fill * rm);
                        } else if c == pk_col && self.vu_peak > 0.08 {
                            set_key(&mut grid, c, r, 1.0, 1.0, 1.0);
                        } else {
                            set_key(&mut grid, c, r, cr[0] * 0.03 * bg_mul, cr[1] * 0.03 * bg_mul, cr[2] * 0.03 * bg_mul);
                        }
                    }
                }
            }
            "knight" => {
                let sp = 12.0 + audio.bass * 22.0 + audio.mid * 10.0;
                self.knight_pos += self.knight_dir * sp * sdt;
                if self.knight_pos >= (cols - 1) as f32 {
                    self.knight_pos = (cols - 1) as f32;
                    self.knight_dir = -1.0;
                } else if self.knight_pos <= 0.0 {
                    self.knight_pos = 0.0;
                    self.knight_dir = 1.0;
                }
                let mpos = (cols - 1) as f32 - self.knight_pos;
                let width = 1.6 + audio.bass * 2.4 + self.beat_flash * 1.2;
                for c in 0..cols {
                    let b1 = (-((c as f32 - self.knight_pos).powi(2)) / (width * 1.4)).exp();
                    let b2 = (-((c as f32 - mpos).powi(2)) / (width * 1.4)).exp();
                    let inten = (b1.max(b2 * 0.85) * (0.4 * bg_mul + audio.bass * 0.75 + audio.mid * 0.35)).min(1.0);
                    let cr = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        let rw = 1.0 - (r as f32 - cy).abs() * if self.beat_flash < 0.3 { 0.12 } else { 0.03 };
                        let v = inten * rw;
                        set_key(&mut grid, c, r, cr[0] * v, cr[1] * v, cr[2] * v);
                    }
                }
            }
            "confetti" => {
                if audio.is_beat || (audio.mid > 0.55 && rng.gen::<f32>() < 0.25) {
                    self.bursts.push(Burst {
                        cx: rng.gen_range(1.0..(cols as f32 - 1.5).max(1.5)),
                        cy: rng.gen_range(0.5..(rows as f32 - 1.0).max(1.0)),
                        radius: 0.0,
                        hue: rng.gen::<f32>(),
                        strength: 1.0,
                    });
                }
                for b in &mut self.bursts {
                    b.radius += sdt * 11.0;
                    b.strength *= 0.88;
                }
                self.bursts.retain(|b| b.strength > 0.05 && b.radius < 9.0);
                for c in 0..cols {
                    let bg = band_at(c) * 0.14 * bg_mul;
                    let br = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        let (mut ra, mut ga, mut ba) = (br[0] * bg, br[1] * bg, br[2] * bg);
                        for b in &self.bursts {
                            let dist = (((c as f32 - b.cx) * 0.9).powi(2) + ((r as f32 - b.cy) * 1.4).powi(2)).sqrt();
                            let ring = (-((dist - b.radius).powi(2)) / 1.1).exp() * b.strength;
                            if ring > 0.02 {
                                let cr = theme_color(theme, b.hue, self.hue_shift, custom_rgb);
                                ra += cr[0] * ring;
                                ga += cr[1] * ring;
                                ba += cr[2] * ring;
                            }
                        }
                        set_key(&mut grid, c, r, ra, ga, ba);
                    }
                }
            }
            "ecg" => {
                // Scrolling Heartbeat / ECG waveform across the keyboard
                self.ecg_accum += sdt * 18.0;
                while self.ecg_accum >= 1.0 {
                    self.ecg_accum -= 1.0;
                    self.ecg_buf.rotate_left(1);
                    let spike = if self.beat_flash > 0.55 {
                        1.0
                    } else if self.beat_flash > 0.28 {
                        -0.45
                    } else {
                        (audio.bass * 0.65 + audio.mid * 0.25) * (self.phase * 2.0).sin() * 0.45
                    };
                    if let Some(last) = self.ecg_buf.last_mut() {
                        *last = spike.clamp(-0.6, 1.0);
                    }
                }
                let baseline = (rows as f32 - 1.0) * 0.62;
                for c in 0..cols {
                    let val = self.ecg_buf[c];
                    let target_y = (baseline - val * (rows as f32 * 0.58)).clamp(0.0, (rows - 1) as f32);
                    let col_rgb = if theme == "rainbow" {
                        [1.0, 0.15 + val.abs() * 0.4, 0.35]
                    } else {
                        theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb)
                    };
                    let head_boost = if c >= cols - 2 { 1.3 } else { 0.35 + 0.65 * (c as f32 / c_div) };
                    for r in 0..rows {
                        let d = (r as f32 - target_y).abs();
                        let glow = (-d * d / 0.55).exp() * head_boost;
                        set_key(&mut grid, c, r, col_rgb[0] * glow, col_rgb[1] * glow, col_rgb[2] * glow);
                    }
                }
            }
            "waterfall" => {
                // Scrolling 2D spectrogram waterfall (row 0 -> bottom)
                self.waterfall_accum += sdt * 10.0;
                if self.waterfall_accum >= 1.0 {
                    self.waterfall_accum -= 1.0;
                    for c in 0..cols {
                        for r in (1..rows).rev() {
                            self.waterfall_buf[c * rows + r] = self.waterfall_buf[c * rows + (r - 1)] * 0.90;
                        }
                        self.waterfall_buf[c * rows] = band_at(c);
                    }
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let v = self.waterfall_buf[c * rows + r];
                        let cr = theme_color(theme, (c as f32 / c_div * 0.7 + v * 0.3).rem_euclid(1.0), self.hue_shift, custom_rgb);
                        let inten = if v > 0.05 { 0.15 + 0.85 * v } else { 0.02 * bg_mul };
                        set_key(&mut grid, c, r, cr[0] * inten, cr[1] * inten, cr[2] * inten);
                    }
                }
            }
            "clash" => {
                // Dual-color Bass (left) vs Treble/Mid (right) clash with white spark at center
                let target_x = (cols as f32 * 0.5) + (audio.bass - (audio.treble * 0.7 + audio.mid * 0.3)) * (cols as f32 * 0.42);
                self.clash_x = self.clash_x * 0.75 + target_x.clamp(1.5, cols as f32 - 2.5) * 0.25;
                let left_col = if theme == "rainbow" {
                    [1.0, 0.12, 0.45]
                } else {
                    theme_color(theme, 0.15, self.hue_shift, custom_rgb)
                };
                let right_col = if theme == "rainbow" {
                    [0.0, 0.82, 1.0]
                } else {
                    theme_color(theme, 0.85, self.hue_shift, custom_rgb)
                };
                let energy = (0.35 * bg_mul + audio.bass * 0.55 + audio.mid * 0.35 + self.beat_flash * 0.3).min(1.0);
                for c in 0..cols {
                    let dist = (c as f32 - self.clash_x).abs();
                    let spark = (-dist * dist / (1.0 + self.beat_flash * 1.2)).exp();
                    for r in 0..rows {
                        let base = if (c as f32) < self.clash_x { left_col } else { right_col };
                        let side_e = energy * (0.5 + 0.5 * band_at(c));
                        let rr = (base[0] * side_e + spark * 0.95).min(1.0);
                        let gg = (base[1] * side_e + spark * 0.95).min(1.0);
                        let bb = (base[2] * side_e + spark * 1.0).min(1.0);
                        set_key(&mut grid, c, r, rr, gg, bb);
                    }
                }
            }
            "vortex" => {
                // Spinning galaxy spiral from center
                let spin = self.phase * 1.4;
                let energy = (0.28 * bg_mul + audio.bass * 0.75 + audio.mid * 0.35 + self.beat_flash * 0.25).min(1.0);
                for c in 0..cols {
                    for r in 0..rows {
                        let dx = (c as f32 - cx) * 0.75;
                        let dy = (r as f32 - cy) * 1.45;
                        let dist = (dx * dx + dy * dy).sqrt();
                        let angle = dy.atan2(dx);
                        let arm = 0.5 + 0.5 * (angle * 2.0 - dist * 0.85 + spin).sin();
                        let t = ((angle / TAU) + dist * 0.08 + self.hue_shift).rem_euclid(1.0);
                        let cr = theme_color(theme, t, self.hue_shift, custom_rgb);
                        let v = (arm.powf(1.4) * energy + band_at(c) * 0.2).min(1.0);
                        set_key(&mut grid, c, r, cr[0] * v, cr[1] * v, cr[2] * v);
                    }
                }
            }
            "lightning" => {
                // Storm clouds + jagged lightning bolts striking on bass beats
                for px in &mut self.lightning_grid {
                    *px *= 0.76;
                }
                if audio.is_beat || (audio.bass > 0.72 && rng.gen::<f32>() < 0.22) {
                    let mut col = rng.gen_range(1..cols.saturating_sub(1).max(2));
                    for r in 0..rows {
                        self.lightning_grid[col * rows + r] = 1.0;
                        if col > 0 {
                            self.lightning_grid[(col - 1) * rows + r] = self.lightning_grid[(col - 1) * rows + r].max(0.45);
                        }
                        if col + 1 < cols {
                            self.lightning_grid[(col + 1) * rows + r] = self.lightning_grid[(col + 1) * rows + r].max(0.45);
                        }
                        let step: i32 = rng.gen_range(-1..=1);
                        col = (col as i32 + step).clamp(0, (cols - 1) as i32) as usize;
                    }
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let bolt = self.lightning_grid[c * rows + r];
                        let cloud = (0.08 + 0.12 * (0.5 + 0.5 * (c as f32 * 0.4 + self.phase * 0.4).sin())) * bg_mul;
                        let cr = if theme == "rainbow" {
                            [0.45, 0.75, 1.0]
                        } else {
                            theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb)
                        };
                        let rr = (cr[0] * cloud + bolt * 0.95).min(1.0);
                        let gg = (cr[1] * cloud + bolt * 0.95).min(1.0);
                        let bb = (cr[2] * (cloud + 0.08 * bg_mul) + bolt).min(1.0);
                        set_key(&mut grid, c, r, rr, gg, bb);
                    }
                }
            }
            "bounce" => {
                // Gravity physics bouncing light balls per column kicked by audio
                let floor = (rows - 1) as f32;
                for c in 0..cols {
                    let b = band_at(c);
                    if self.ball_y[c] >= floor - 0.15 && (b > 0.18 || audio.is_beat) {
                        self.ball_vy[c] = -(4.0 + b * 11.5 + if audio.is_beat { 3.0 } else { 0.0 });
                    }
                    self.ball_vy[c] += 26.0 * sdt;
                    self.ball_y[c] += self.ball_vy[c] * sdt;
                    if self.ball_y[c] > floor {
                        self.ball_y[c] = floor;
                        self.ball_vy[c] = -self.ball_vy[c] * 0.35;
                    } else if self.ball_y[c] < 0.0 {
                        self.ball_y[c] = 0.0;
                        self.ball_vy[c] = self.ball_vy[c].abs() * 0.4;
                    }
                    let cr = theme_color(theme, c as f32 / c_div, self.hue_shift, custom_rgb);
                    for r in 0..rows {
                        let d = (r as f32 - self.ball_y[c]).abs();
                        let glow = (-d * d / 0.55).exp();
                        let floor_dim = if r == rows - 1 { 0.06 * bg_mul } else { 0.0 };
                        let v = (glow + floor_dim).min(1.0);
                        set_key(&mut grid, c, r, cr[0] * v, cr[1] * v, cr[2] * v);
                    }
                }
            }
            "lava" => {
                // Floating Metaballs lava lamp pulsing softly with bass
                let t = self.phase * 0.45;
                let blobs = [
                    (cx + (t * 0.9).sin() * (cols as f32 * 0.38), cy + (t * 1.1).cos() * (rows as f32 * 0.38), 2.2 + audio.bass * 1.2),
                    (cx + (t * 0.7 + 2.1).cos() * (cols as f32 * 0.40), cy + (t * 0.8 + 1.3).sin() * (rows as f32 * 0.35), 2.0 + audio.mid * 1.0),
                    (cx + (t * 1.2 + 4.2).sin() * (cols as f32 * 0.32), cy + (t * 0.6 + 3.0).cos() * (rows as f32 * 0.40), 1.9 + audio.bass * 1.1),
                    (cx + (t * 0.5 + 5.1).cos() * (cols as f32 * 0.42), cy + (t * 1.3 + 0.5).sin() * (rows as f32 * 0.32), 1.7 + audio.treble * 0.9),
                ];
                for c in 0..cols {
                    for r in 0..rows {
                        let mut field = 0.0f32;
                        for &(bx, by, br) in &blobs {
                            let d2 = ((c as f32 - bx) * 0.85).powi(2) + ((r as f32 - by) * 1.35).powi(2) + 0.35;
                            field += (br * br) / d2;
                        }
                        let norm = (field * 0.28).clamp(0.0, 1.0);
                        let cr = theme_color(theme, (norm * 0.75 + self.hue_shift).rem_euclid(1.0), self.hue_shift, custom_rgb);
                        let v = if norm > 0.35 { norm } else { norm * 0.35 };
                        set_key(&mut grid, c, r, cr[0] * v, cr[1] * v, cr[2] * v);
                    }
                }
            }
            "tide" => {
                // Ocean waves rolling up from bottom with white foam crest
                let crest = (rows as f32 - 0.5) - ((0.5 + 0.5 * (self.phase * 0.85).sin()) * (rows as f32 * (0.45 + audio.bass * 0.55)));
                for c in 0..cols {
                    let local_crest = crest + (c as f32 * 0.45 + self.phase * 1.2).sin() * 0.75;
                    for r in 0..rows {
                        let rf = r as f32;
                        if rf >= local_crest {
                            let dist_foam = rf - local_crest;
                            let foam = (-dist_foam * dist_foam / 0.45).exp();
                            let cr = if theme == "rainbow" {
                                [0.0, 0.55, 1.0]
                            } else {
                                theme_color(theme, (rf / rows as f32).clamp(0.0, 1.0), self.hue_shift, custom_rgb)
                            };
                            let rr = (cr[0] * 0.7 + foam * 0.85).min(1.0);
                            let gg = (cr[1] * 0.8 + foam * 0.85).min(1.0);
                            let bb = (cr[2] * 0.95 + foam * 0.85).min(1.0);
                            set_key(&mut grid, c, r, rr, gg, bb);
                        } else {
                            set_key(&mut grid, c, r, 0.01, 0.03, 0.07);
                        }
                    }
                }
            }
            "snake" => {
                // Autonomous RGB Snake hunting glowing food, speed reacts to music
                self.snake_accum += sdt * (7.0 + audio.bass * 12.0 + audio.mid * 5.0);
                if self.snake_accum >= 1.0 {
                    self.snake_accum -= 1.0;
                    if let Some(&(hx, hy)) = self.snake_body.front() {
                        let (fx, fy) = self.snake_food;
                        let mut candidates = Vec::new();
                        if hx < fx { candidates.push((hx + 1, hy)); }
                        if hx > fx { candidates.push((hx - 1, hy)); }
                        if hy < fy { candidates.push((hx, hy + 1)); }
                        if hy > fy { candidates.push((hx, hy - 1)); }
                        // Fallback all 4 neighbors
                        if hx + 1 < cols { candidates.push((hx + 1, hy)); }
                        if hx > 0 { candidates.push((hx - 1, hy)); }
                        if hy + 1 < rows { candidates.push((hx, hy + 1)); }
                        if hy > 0 { candidates.push((hx, hy - 1)); }

                        let next = candidates
                            .into_iter()
                            .find(|p| !self.snake_body.contains(p))
                            .unwrap_or((rng.gen_range(0..cols), rng.gen_range(0..rows)));
                        self.snake_body.push_front(next);
                        if next == self.snake_food {
                            self.snake_food = (rng.gen_range(0..cols), rng.gen_range(0..rows));
                            if self.snake_body.len() > 14 {
                                self.snake_body.pop_back();
                            }
                        } else if self.snake_body.len() > 8 {
                            self.snake_body.pop_back();
                        }
                    }
                }
                // Draw food pulsing
                let (fx, fy) = self.snake_food;
                let fp = 0.65 + 0.35 * (self.phase * 4.0).sin();
                set_key(&mut grid, fx.min(cols - 1), fy.min(rows - 1), 1.0 * fp, 0.25 * fp, 0.25 * fp);
                // Draw snake body with smooth rainbow tail
                let slen = self.snake_body.len().max(1) as f32;
                for (i, &(sx, sy)) in self.snake_body.iter().enumerate() {
                    if sx < cols && sy < rows {
                        let fade = 1.0 - (i as f32 / slen) * 0.72;
                        if i == 0 {
                            set_key(&mut grid, sx, sy, 1.0, 1.0, 1.0);
                        } else {
                            let cr = theme_color(theme, i as f32 / slen, self.hue_shift, custom_rgb);
                            set_key(&mut grid, sx, sy, cr[0] * fade, cr[1] * fade, cr[2] * fade);
                        }
                    }
                }
            }
            "heatmap" => {
                // Interactive Typing Heatmap: frequently pressed keys glow hotter (Blue -> Green -> Yellow -> Red)
                for h in &mut self.heatmap {
                    *h = (*h - dt * 0.08).max(0.0);
                }
                for &(vk, kx, ky) in VK_POS {
                    let down = unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 };
                    let was = self.heatmap_prev.insert(vk, down).unwrap_or(false);
                    if down && !was && kx < cols && ky < rows {
                        self.heatmap[kx * rows + ky] = (self.heatmap[kx * rows + ky] + 0.42).min(1.0);
                        // Gentle warmth to immediate neighbors
                        for (dx, dy) in [(-1i32, 0), (1, 0), (0, -1), (0, 1)] {
                            let nx = kx as i32 + dx;
                            let ny = ky as i32 + dy;
                            if nx >= 0 && nx < cols as i32 && ny >= 0 && ny < rows as i32 {
                                let idx = nx as usize * rows + ny as usize;
                                self.heatmap[idx] = (self.heatmap[idx] + 0.12).min(1.0);
                            }
                        }
                    }
                }
                for c in 0..cols {
                    for r in 0..rows {
                        let h = self.heatmap[c * rows + r];
                        if h > 0.02 {
                            // Blue (0.65) -> Cyan -> Green -> Yellow -> Red (0.0)
                            let rgb = hsv_to_rgb(0.65 * (1.0 - h), 1.0, 0.35 + 0.65 * h);
                            set_key(&mut grid, c, r, rgb[0], rgb[1], rgb[2]);
                        } else {
                            set_key(&mut grid, c, r, 0.02, 0.03, 0.06);
                        }
                    }
                }
            }
            _ => {}
        }

        grid
    }
}
