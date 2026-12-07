# PrismKey — Universal Keyboard RGB Studio

**PrismKey** is a fast, ultra-lightweight native **Rust** desktop application (**~4.4 MB** standalone `.exe`) for **real-time music-reactive RGB**, **standalone ambient effects**, **screen Ambilight**, **hardware overlays**, **HDMI monitor brightness (DDC/CI)**, and **audio volume control** — built for **Aula / Sinowealth keyboards** (Wired USB-C & 2.4 GHz) and **200+ keyboards via OpenRGB SDK**.

---

## ✨ Highlights

### 🎨 Modern Obsidian UI & 1:1 Lighting Accuracy
- **Obsidian Carbon Interface**: Clean, compact 3-column layout (`920 × 625`) where every control is immediately accessible without resizing or scrolling.
- **Minimalist Sculpted Keyboard Preview**: Blank PBT-style 75% keycaps with dual-layer RGB underglow bleed, brushed rotary volume knob, and live side-light accent strips (automatically adapts to TKL/Full-size grids on OpenRGB).
- **LED PWM Gamma Correction (`x²`) & Exact Frame Sync**: Matches physical keyboard LED fades, saturation, and timing 1:1 with the on-screen preview.
- **Live Hardware Info Tooltip**: Displays the connected keyboard's name in the header bar; hover to inspect **Device, Vendor, Connection, VID:PID, Firmware Rev, Serial Number, and Matrix/LED count**.
- **Native Windows System Tray**: Clicking Close (`X`) minimizes PrismKey to the System Tray so effects and hotkeys keep running silently in the background. Left-click to restore; right-click for quick actions (`Open`, `Pause/Resume`, `Next Effect`, `Quit`).

### 🎛️ Quick Control Bar (Audio & HDMI DDC/CI)
- **System / Bluetooth Audio Volume (`0–100%`) + Mute**: Native Windows Core Audio (`IAudioEndpointVolume`) with 2-way sync (updates live with Windows & keyboard volume knobs; supports Bluetooth Absolute Volume where exposed by the device).
- **External HDMI / DisplayPort Monitor Brightness (`0–100%`)**: Native **DDC/CI** (`dxva2.dll`) hardware brightness control running on a non-blocking background thread.
- **Direct Keyboard Brightness Keys (`Fn + F1 / F2`)**: Captures HID Consumer Control brightness keys (`0x0070` / `0x006F`) via Windows Raw Input (`RIDEV_INPUTSINK`) to adjust external HDMI monitor brightness in ±5% steps — **works even while minimized to System Tray or in full-screen games**.

### 🌈 28 Categorized Effects (2 Dedicated Tabs)
- **Music Reactive (15 effects)** — powered by native Windows **WASAPI Loopback** (no Stereo Mix needed, auto-switches when you change Windows output speakers) + 2048-point `rustfft` + Auto-Gain Control + Beat Detection:
  - **Equalizer**: `Bars`, `Mirror`, `VU Meter`, `Pulse`, `Heartbeat (ECG)`, `Waterfall`, `Bass Clash`
  - **Dynamic FX**: `Ripple`, `Wave`, `Vortex`, `Radar`, `Knight`, `Confetti`, `Lightning`, `Bounce`
- **Custom / No-Music (13 standalone effects)** — runs continuously without audio, or automatically as your **Idle Fallback** when music pauses:
  - **Smooth Flow**: `Rainbow Wave`, `Aurora`, `Breathing`, `Gradient`, `Solid Color`
  - **Living Scenes**: `Starlight`, `Ambient Rain`, `Fireplace`, `Lava Lamp`, `Ocean Tide`, `RGB Snake`
  - **Screen & Typing**: `Ambilight` (native Win32 GDI screen color sync), `Heatmap` (live typing heat map)
- **9 Color Themes + Custom RGB Picker**: `rainbow`, `cyberpunk`, `fire`, `ocean`, `matrix`, `sunset`, `aurora`, `ice`, `custom`.

### ⚙️ Smart Overlays & Hardware Controls
- **Pure Black BG (No Backlight)**: Turns unlit keys completely off (`0, 0, 0`) during music effects for maximum contrast.
- **Quick Reset Buttons**: One-click `Def` buttons for Sensitivity (`1.15x`) & Speed (`1.00x`), plus `Reset` for all tuning sliders.
- **Typing Ripple Overlay**: Additive key-press shockwaves layered on top of any active effect.
- **F-Row System Monitor**: `F1–F6` displays live CPU load (Green → Yellow → Red) and `F7–F12` displays RAM usage (Cyan → Blue → Magenta).
- **Aula USB-C Side Lights Panel**: Safe one-shot config update for side strip Mode (`Off`, `Flow`, `Breathe`, `Static`, `Neon`), Color, Speed (`0–4`), and Brightness (`0–4`).
- **Auto-Cycle (20s)** & **Multi-Device OpenRGB Sync** (mirrors RGB frames to secondary OpenRGB mice/strips simultaneously).

---

## ⌨️ Supported Keyboards

| Driver | Connection | Supported Keyboards |
| --- | --- | --- |
| `aula-wired` | USB-C Wired | **Aula / Sinowealth** 520-byte HID boards (`VID:258A` / `320F`): AU75, F75, F87/Pro, F99/Pro, F65, F108, S75... (auto-reads hardware `0x83` key matrix) |
| `aula-24g` | 2.4 GHz Receiver | **Aula / Compx** 2.4 GHz dongles (`VID:3554`) using volatile `0x13 0x88` lighting protocol with HSV quantization & 8-chunk radio budgeting |
| `openrgb` | OpenRGB SDK (`127.0.0.1:6742`) | **200+ keyboards** via OpenRGB (Razer, Logitech G, Corsair, ASUS ROG, SteelSeries, HyperX, Keychron, Glorious, Redragon, Ducky, Wooting, MSI...) |
| `preview` | None | Live on-screen RGB preview without physical hardware |

*(In `auto` mode, PrismKey hot-switches seamlessly between USB-C Wired and 2.4 GHz when you plug/unplug the cable.)*

---

## 🎹 Global Hotkeys

| Shortcut | Action |
| --- | --- |
| `Ctrl + Alt + Left / Right` | Previous / Next effect (within active tab) |
| `Ctrl + Alt + T` | Cycle color theme |
| `Ctrl + Alt + Up / Down` | Increase / Decrease keyboard LED brightness |
| `Ctrl + Alt + P` | Pause / Resume lighting |
| `Fn + F1 / F2` *(Brightness Keys)* | Decrease / Increase external HDMI monitor brightness (±5%) |

---

## 🚀 Quick Start (Windows)

1. Connect your keyboard via **USB-C Wired** (recommended for full 20.8 FPS), **2.4 GHz dongle**, or enable **OpenRGB → SDK Server**.
2. Close the official vendor RGB app (e.g., Aula Driver) if running to prevent HID conflicts.
3. Run **`PrismKey.exe`**.

Settings are automatically saved to `config.json` next to the executable.

---

## 🛠️ Building from Source

Requires Rust (`stable-x86_64-pc-windows-gnullvm` with LLVM-MinGW, or `stable-x86_64-pc-windows-msvc` with MSVC Build Tools):

```powershell
cargo build --release
```

The standalone executable (~4.4 MB, zero external DLLs) is built at:

```text
target\release\prismkey.exe
```

### Project Structure

```text
src/
├── main.rs            # egui Obsidian UI, sculpted preview, Quick Control Bar
├── engine.rs          # Multi-threaded RGB engine, hot-plug, multi-device sync
├── visualizer.rs      # 15 Music Reactive + 13 Custom / No-Music effects
├── audio.rs           # Native Windows WASAPI Loopback/Mic + 2048-pt rustfft
├── features.rs        # Win32 GDI Ambilight, CPU/RAM F-row, Typing Ripple, Hotkeys
├── monitor.rs         # Native Windows DDC/CI external HDMI/DP brightness
├── volume.rs          # Native Windows Core Audio (IAudioEndpointVolume)
├── tray.rs            # Native Windows System Tray & Raw Input brightness keys
├── config.rs          # Persistent JSON config & effect/theme registries
└── drivers/
    ├── mod.rs         # KeyboardDriver trait & auto-detection
    ├── win_hid.rs     # Pure Win32 SetupAPI + hid.dll wrapper
    ├── aula_wired.rs  # Sinowealth USB-C 520-byte HID driver + LED gamma
    ├── aula_wireless.rs # Compx 2.4 GHz receiver driver (HSV quantized)
    └── openrgb.rs     # Pure-Rust OpenRGB SDK Protocol v3 TCP client
```

---

## ⚠️ Hardware Safety Notes

- Live animation strictly uses volatile RAM streaming (`0x08` wired / `0x88` wireless) — **never writes Flash/EEPROM** in the animation loop.
- Wired frame pacing enforces `>= 48 ms` (~20.8 FPS max) to prevent 8051 key-scan starvation (no dropped or doubled keypresses while typing).
- Side Lights config writes (`0x04`) validate the `5A A5` signature via read-modify-write and only fire on explicit **Apply** clicks.
- Wireless `2.4 GHz` driver never sends config writes (`0x04`) over radio; switch your keyboard to Custom/Per-Key mode via USB or the vendor app first for clean wireless colors.

---

## 📄 License

MIT License
