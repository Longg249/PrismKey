use crate::audio::AudioAnalyzer;
use crate::config::{save_config, AppConfig, CUSTOM_MODES, MUSIC_MODES, THEMES};
use crate::drivers::aula_wired::AulaWiredDriver;
use crate::drivers::openrgb::OpenRgbDriver;
use crate::drivers::{create_driver, DeviceInfo, Grid, KeyboardDriver};
use crate::features::{
    current_local_hour, BatteryOverlay, ForegroundAppWatcher, GlobalHotkeyManager, HotkeyAction,
    PomodoroTimer, ScreenAmbilight, SystemMonitorOverlay, TypingRippleOverlay, WindowFxOverlay,
};
use crate::visualizer::Visualizer;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

pub struct SharedState {
    pub cfg: AppConfig,
    pub grid: Grid,
    pub bass: f32,
    pub is_beat: bool,
    pub is_idle: bool,
    pub paused: bool,
    pub driver_info: DeviceInfo,
    pub driver_status: String,
    pub driver_tooltip: String,
    pub audio_status: String,
    pub multi_active: bool,
    pub pomodoro: PomodoroTimer,
    pub active_app_name: String,
    pub reload_driver: bool,
    pub reload_audio: bool,
    pub reload_multi: bool,
    pub apply_side_light: bool,
}

pub struct MusicRgbEngine {
    pub state: Arc<Mutex<SharedState>>,
    running: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    _hotkeys: Option<GlobalHotkeyManager>,
}

impl MusicRgbEngine {
    pub fn start(cfg: AppConfig, on_night_hdmi: Arc<dyn Fn(u32) + Send + Sync>) -> Self {
        let state = Arc::new(Mutex::new(SharedState {
            cfg,
            grid: Grid::new(16, 6),
            bass: 0.0,
            is_beat: false,
            is_idle: false,
            paused: false,
            driver_info: DeviceInfo::default(),
            driver_status: "Connecting...".into(),
            driver_tooltip: "Scanning connected keyboards...".into(),
            audio_status: "Initializing...".into(),
            multi_active: false,
            pomodoro: PomodoroTimer::new(),
            active_app_name: String::new(),
            reload_driver: false,
            reload_audio: false,
            reload_multi: false,
            apply_side_light: false,
        }));

        let hk_state = Arc::clone(&state);
        let hotkeys = GlobalHotkeyManager::start(move |act| {
            let mut s = hk_state.lock().unwrap();
            match act {
                HotkeyAction::NextMode => {
                    if s.cfg.effect_tab == "custom" {
                        let i = CUSTOM_MODES.iter().position(|&m| m == s.cfg.custom_mode).unwrap_or(0);
                        s.cfg.custom_mode = CUSTOM_MODES[(i + 1) % CUSTOM_MODES.len()].into();
                    } else {
                        let i = MUSIC_MODES.iter().position(|&m| m == s.cfg.mode).unwrap_or(0);
                        s.cfg.mode = MUSIC_MODES[(i + 1) % MUSIC_MODES.len()].into();
                    }
                    s.cfg.auto_cycle = false;
                }
                HotkeyAction::PrevMode => {
                    if s.cfg.effect_tab == "custom" {
                        let i = CUSTOM_MODES.iter().position(|&m| m == s.cfg.custom_mode).unwrap_or(0);
                        s.cfg.custom_mode = CUSTOM_MODES[(i + CUSTOM_MODES.len() - 1) % CUSTOM_MODES.len()].into();
                    } else {
                        let i = MUSIC_MODES.iter().position(|&m| m == s.cfg.mode).unwrap_or(0);
                        s.cfg.mode = MUSIC_MODES[(i + MUSIC_MODES.len() - 1) % MUSIC_MODES.len()].into();
                    }
                    s.cfg.auto_cycle = false;
                }
                HotkeyAction::NextTheme => {
                    let i = THEMES.iter().position(|&t| t == s.cfg.theme).unwrap_or(0);
                    s.cfg.theme = THEMES[(i + 1) % THEMES.len()].into();
                }
                HotkeyAction::TogglePause => {
                    s.paused = !s.paused;
                }
                HotkeyAction::BrightUp => {
                    s.cfg.brightness = (s.cfg.brightness + 0.1).min(1.0);
                }
                HotkeyAction::BrightDown => {
                    s.cfg.brightness = (s.cfg.brightness - 0.1).max(0.1);
                }
            }
            save_config(&s.cfg);
        });

        let running = Arc::new(AtomicBool::new(true));
        let t_state = Arc::clone(&state);
        let t_run = Arc::clone(&running);
        let thread = thread::spawn(move || engine_loop(t_state, t_run, on_night_hdmi));

        Self {
            state,
            running,
            thread: Some(thread),
            _hotkeys: Some(hotkeys),
        }
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(h) = self.thread.take() {
            let _ = h.join();
        }
        self._hotkeys = None;
    }
}

impl Drop for MusicRgbEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

fn update_driver_status(s: &mut SharedState, driver: &dyn KeyboardDriver) {
    let info = driver.device_info();
    s.driver_status = info.short_label.clone();
    s.driver_tooltip = info.tooltip.clone();
    s.driver_info = info;
}

fn engine_loop(
    state: Arc<Mutex<SharedState>>,
    running: Arc<AtomicBool>,
    on_night_hdmi: Arc<dyn Fn(u32) + Send + Sync>,
) {
    let init_cfg = state.lock().unwrap().cfg.clone();
    let mut driver: Box<dyn KeyboardDriver> =
        create_driver(&init_cfg.driver, &init_cfg.openrgb_host, init_cfg.openrgb_port);
    let mut secondary: Option<OpenRgbDriver> = if init_cfg.multi_openrgb_sync && driver.id() != "openrgb" {
        OpenRgbDriver::open(&init_cfg.openrgb_host, init_cfg.openrgb_port).ok()
    } else {
        None
    };

    let mut vis = Visualizer::new(driver.cols(), driver.rows());
    let mut ambilight = ScreenAmbilight::new(driver.cols(), driver.rows());
    let mut sys_mon = SystemMonitorOverlay::new();
    let mut typing_ov = TypingRippleOverlay::new();
    let mut window_fx_ov = WindowFxOverlay::new();
    let mut battery_ov = BatteryOverlay::new();
    let mut app_watcher = ForegroundAppWatcher::new();
    let mut audio = AudioAnalyzer::new(driver.cols(), init_cfg.use_mic, init_cfg.audio_device_id.clone());
    audio.start();

    {
        let mut s = state.lock().unwrap();
        update_driver_status(&mut s, driver.as_ref());
        s.multi_active = secondary.is_some();
        s.grid = Grid::new(driver.cols(), driver.rows());
    }

    let mut last_t = Instant::now();
    let mut last_auto = Instant::now();
    let mut last_hotplug = Instant::now();
    let mut last_night_check = Instant::now() - Duration::from_secs(60);
    let mut night_applied = false;
    let mut fail_streak = 0u32;

    while running.load(Ordering::SeqCst) {
        let (cfg, paused, r_drv, r_aud, r_mul, a_side) = {
            let mut s = state.lock().unwrap();
            let rd = std::mem::take(&mut s.reload_driver);
            let ra = std::mem::take(&mut s.reload_audio);
            let rm = std::mem::take(&mut s.reload_multi);
            let aside = std::mem::take(&mut s.apply_side_light);
            (s.cfg.clone(), s.paused, rd, ra, rm, aside)
        };

        if a_side {
            let _ = driver.set_side_light(
                cfg.side_mode,
                cfg.side_speed,
                cfg.side_brightness,
                cfg.side_color,
            );
        }

        if r_drv {
            driver.close();
            driver = create_driver(&cfg.driver, &cfg.openrgb_host, cfg.openrgb_port);
            vis.resize(driver.cols(), driver.rows());
            ambilight.resize(driver.cols(), driver.rows());
            let mut s = state.lock().unwrap();
            update_driver_status(&mut s, driver.as_ref());
        }

        if r_mul || r_drv {
            secondary = if cfg.multi_openrgb_sync && driver.id() != "openrgb" {
                OpenRgbDriver::open(&cfg.openrgb_host, cfg.openrgb_port).ok()
            } else {
                None
            };
            state.lock().unwrap().multi_active = secondary.is_some();
        }

        if r_aud {
            audio.stop();
            audio = AudioAnalyzer::new(driver.cols(), cfg.use_mic, cfg.audio_device_id.clone());
            audio.start();
        }

        // Hot-plug upgrade: if auto mode is on 2.4GHz/preview and USB-C is plugged in
        if cfg.driver == "auto"
            && (driver.id() == "aula-24g" || driver.id() == "preview")
            && last_hotplug.elapsed() > Duration::from_secs(3)
        {
            last_hotplug = Instant::now();
            if AulaWiredDriver::probe().is_some() {
                driver.close();
                driver = create_driver("auto", &cfg.openrgb_host, cfg.openrgb_port);
                vis.resize(driver.cols(), driver.rows());
                ambilight.resize(driver.cols(), driver.rows());
                let mut s = state.lock().unwrap();
                update_driver_status(&mut s, driver.as_ref());
            }
        }

        let need_ambilight = (cfg.effect_tab == "custom" && cfg.custom_mode == "ambilight")
            || (cfg.effect_tab == "music" && cfg.idle_mode == "use_custom" && cfg.custom_mode == "ambilight");
        if need_ambilight {
            ambilight.start();
        } else {
            ambilight.stop();
        }

        let dt = last_t.elapsed().as_secs_f32().clamp(0.001, 0.1);
        last_t = Instant::now();

        if paused {
            thread::sleep(Duration::from_millis(40));
            continue;
        }

        let mut active_music = cfg.mode.clone();
        let mut active_custom = cfg.custom_mode.clone();
        if cfg.auto_cycle && last_auto.elapsed().as_secs_f32() >= cfg.auto_cycle_sec {
            last_auto = Instant::now();
            if cfg.effect_tab == "custom" {
                let i = CUSTOM_MODES.iter().position(|&m| m == active_custom).unwrap_or(0);
                let mut next = (i + 1) % CUSTOM_MODES.len();
                if CUSTOM_MODES[next] == "ambilight" || CUSTOM_MODES[next] == "heatmap" {
                    next = 0;
                }
                active_custom = CUSTOM_MODES[next].into();
                state.lock().unwrap().cfg.custom_mode = active_custom.clone();
            } else {
                let i = MUSIC_MODES.iter().position(|&m| m == active_music).unwrap_or(0);
                active_music = MUSIC_MODES[(i + 1) % MUSIC_MODES.len()].into();
                state.lock().unwrap().cfg.mode = active_music.clone();
            }
        }

        // App-Aware Profile Auto-Switching
        if let Some(exe) = app_watcher.poll() {
            let mut s = state.lock().unwrap();
            s.active_app_name = exe.clone();
            if s.cfg.app_aware_profiles && exe != "prismkey.exe" {
                if matches!(
                    exe.as_str(),
                    "code.exe"
                        | "cursor.exe"
                        | "devenv.exe"
                        | "idea64.exe"
                        | "winword.exe"
                        | "excel.exe"
                        | "powerpnt.exe"
                        | "obsidian.exe"
                        | "notion.exe"
                        | "windowsterminal.exe"
                ) {
                    s.cfg.effect_tab = "custom".into();
                    s.cfg.custom_mode = "custom_breathe".into();
                    s.cfg.theme = "ice".into();
                } else if matches!(
                    exe.as_str(),
                    "spotify.exe"
                        | "vlc.exe"
                        | "foobar2000.exe"
                        | "musicbee.exe"
                        | "itunes.exe"
                        | "applemusic.exe"
                ) {
                    s.cfg.effect_tab = "music".into();
                } else if matches!(
                    exe.as_str(),
                    "valorant-win64-shipping.exe"
                        | "cs2.exe"
                        | "dota2.exe"
                        | "league of legends.exe"
                        | "genshinimpact.exe"
                        | "cyberpunk2077.exe"
                        | "eldenring.exe"
                ) {
                    s.cfg.effect_tab = "music".into();
                    s.cfg.theme = "fire".into();
                }
            }
        }

        // Night Schedule Auto-Dim (KB + HDMI)
        if cfg.night_schedule && last_night_check.elapsed() >= Duration::from_secs(20) {
            last_night_check = Instant::now();
            let hour = current_local_hour();
            let is_night = hour >= cfg.night_start_hour || hour < 6;
            if is_night && !night_applied {
                night_applied = true;
                state.lock().unwrap().cfg.brightness = cfg.night_kb_bright;
                on_night_hdmi(cfg.night_hdmi_bright);
            } else if !is_night && night_applied {
                night_applied = false;
            }
        } else if !cfg.night_schedule {
            night_applied = false;
        }

        let af = audio.sample(
            cfg.sensitivity,
            cfg.smoothing,
            cfg.bass_gain,
            cfg.mid_gain,
            cfg.treble_gain,
        );
        let is_custom_tab = cfg.effect_tab == "custom";
        let use_idle = !is_custom_tab
            && cfg.idle_mode != "none"
            && af.silence_sec >= cfg.idle_timeout_sec;

        let amb_buf = if need_ambilight {
            Some(ambilight.get_grid(vis.cols, vis.rows))
        } else {
            None
        };

        let mut grid = if is_custom_tab {
            vis.render_custom(
                &active_custom,
                &cfg.theme,
                cfg.custom_color,
                cfg.brightness,
                cfg.speed,
                dt,
                amb_buf.as_deref(),
                &cfg.paint_colors,
            )
        } else if use_idle {
            let idle_target = if cfg.idle_mode == "off" {
                "off"
            } else {
                active_custom.as_str()
            };
            vis.render_custom(
                idle_target,
                &cfg.theme,
                cfg.custom_color,
                cfg.brightness,
                cfg.speed,
                dt,
                amb_buf.as_deref(),
                &cfg.paint_colors,
            )
        } else {
            vis.render(
                &active_music,
                &cfg.theme,
                cfg.custom_color,
                cfg.brightness,
                cfg.speed,
                cfg.pure_black_bg,
                &af,
                dt,
                amb_buf.as_deref(),
            )
        };

        if cfg.typing_ripple {
            typing_ov.update_and_apply(&mut grid, cfg.brightness, dt);
        }
        if cfg.window_fx_overlay {
            window_fx_ov.update_and_apply(&mut grid, cfg.brightness, dt);
        }
        if cfg.sys_monitor_frow {
            sys_mon.apply(&mut grid, cfg.brightness);
        }
        if cfg.battery_indicator {
            battery_ov.apply(&mut grid, cfg.brightness, dt);
        }
        {
            let mut s = state.lock().unwrap();
            s.pomodoro.tick(dt);
            s.pomodoro.apply(&mut grid, cfg.brightness);
        }

        // Sync preview grid at the exact same moment we transmit to the keyboard
        {
            let mut s = state.lock().unwrap();
            s.grid = grid.clone();
            s.bass = af.bass;
            s.is_beat = af.is_beat;
            s.is_idle = use_idle;
            s.audio_status = audio.device_name();
        }

        let ok = driver.send_grid(&grid, false);
        if !ok && (driver.id() == "aula-wired" || driver.id() == "aula-24g") {
            fail_streak += 1;
            if fail_streak >= 15 && cfg.driver == "auto" {
                fail_streak = 0;
                driver.close();
                driver = create_driver("auto", &cfg.openrgb_host, cfg.openrgb_port);
                vis.resize(driver.cols(), driver.rows());
                ambilight.resize(driver.cols(), driver.rows());
                let mut s = state.lock().unwrap();
                update_driver_status(&mut s, driver.as_ref());
            }
        } else {
            fail_streak = 0;
        }

        if let Some(sec) = &mut secondary {
            let _ = sec.send_grid(&grid, false);
        }

        // Only yield when driver did not already pace the frame (e.g. Preview / idle skip)
        if driver.id() == "preview" {
            thread::sleep(Duration::from_millis(33));
        } else {
            thread::sleep(Duration::from_millis(5));
        }
    }

    ambilight.stop();
    audio.stop();
    driver.close();
}
