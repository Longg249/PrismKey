# PrismKey — Universal Keyboard Music RGB Studio

**PrismKey** is a lightweight, native **Rust** desktop application (~4.4 MB standalone `.exe`) for real-time **music-reactive RGB**, **standalone ambient effects**, **screen Ambilight**, and **hardware overlays** on **Aula (AU75, F75, F87/Pro, F99/Pro, F108...)** and **200+ keyboards via OpenRGB SDK**.

---

## ✨ Features

- **Ultra-Lightweight Native Rust Binary (`PrismKey.exe`)**
  - Single ~4.4 MB executable, zero Python/runtime dependencies, low RAM & CPU usage.
  - Pure Win32 HID + WASAPI + GDI implementation with precise USB timing.
- **Multi-Keyboard Driver Support**
  - **Aula / Sinowealth Wired USB-C (`aula-wired`)**: Auto-detects `VID:258A` / `320F` keyboards (520-byte Feature Report `0x06`), reads hardware key matrix `0x83` dynamically (65%, 75%, TKL, 96%, Full-size), streams volatile RAM frames via `0x08` at a safe ~20 FPS floor (`>= 48 ms`) with zero Flash wear and zero dropped keypresses.
  - **Aula / Compx 2.4 GHz Wireless (`aula-24g`)**: Supports `VID:3554` receivers (`0x13 0x88` lighting protocol) with HSV color quantization, 8-chunk radio budgeting, and 13 ms inter-chunk pacing.
  - **OpenRGB SDK (`openrgb`)**: Built-in pure-Rust TCP client (`127.0.0.1:6742`, Protocol v3) supporting 200+ keyboards from Razer, Logitech, Corsair, ASUS ROG, SteelSeries, HyperX, Keychron, Glorious, Redragon, Ducky, Wooting, and more.
  - **Hot-Plug & Multi-Device Sync**: Automatically switches between USB-C Wired and 2.4 GHz, hot-switches WASAPI audio when you change Windows output speakers, and can mirror lighting to secondary OpenRGB devices simultaneously.
- **28 Categorized Effects (Separated into 2 Tabs)**
  - **Music Reactive (15 effects)** — powered by native Windows **WASAPI Loopback** (no Stereo Mix needed) + 2048-point `rustfft` + Auto-Gain Control + Beat Detection:
    - *Equalizer*: `Bars`, `Mirror`, `VU Meter`, `Pulse`, `Heartbeat (ECG)`, `Waterfall`, `Bass Clash`
    - *Dynamic FX*: `Ripple`, `Wave`, `Vortex`, `Radar`, `Knight`, `Confetti`, `Lightning`, `Bounce`
  - **Custom / No-Music (13 standalone effects)** — runs smoothly without audio, or automatically as your **Idle Fallback** when music stops:
    - *Smooth Flow*: `Rainbow Wave`, `Aurora`, `Breathing`, `Gradient`, `Solid Color`
    - *Living Scenes*: `Starlight`, `Ambient Rain`, `Fireplace`, `Lava Lamp`, `Ocean Tide`, `RGB Snake`
    - *Screen & Typing*: `Ambilight` (native Win32 GDI screen color sync), `Heatmap` (live typing heat map)
- **9 Color Themes + Custom RGB Color Picker**: `rainbow`, `cyberpunk`, `fire`, `ocean`, `matrix`, `sunset`, `aurora`, `ice`, `custom`.
- **Smart Hardware Overlays & Controls**
  - **Typing Ripple Overlay**: Key-press shockwaves layered on top of any active effect.
  - **F-Row CPU / RAM Monitor**: `F1–F6` displays live CPU load (Green → Yellow → Red) and `F7–F12` displays RAM usage (Cyan → Blue → Magenta).
  - **Aula USB-C Side Lights Control**: Safe one-shot read-modify-write control for side LED mode (`Off`, `Flow`, `Breathe`, `Static`, `Neon`), color, speed, and brightness.
  - **Global Hotkeys**: Work even while gaming or minimized.

---

## ⌨️ Global Hotkeys

| Shortcut | Action |
| --- | --- |
| `Ctrl + Alt + Left / Right` | Previous / Next effect (within active tab) |
| `Ctrl + Alt + T` | Cycle color theme |
| `Ctrl + Alt + Up / Down` | Increase / Decrease brightness |
| `Ctrl + Alt + P` | Pause / Resume lighting |

---

## 🚀 Quick Start (Windows)

1. Connect your keyboard (USB-C Wired recommended for full 20 FPS, or 2.4 GHz dongle, or start **OpenRGB → SDK Server**).
2. Close the official Aula vendor driver if running (to avoid HID conflicts).
3. Double-click **`PrismKey.exe`**.

*(Settings are automatically saved to `config.json` next to the executable.)*

---

## 🛠️ Building from Source

Requires Rust (`stable-x86_64-pc-windows-gnullvm` with LLVM-MinGW, or `stable-x86_64-pc-windows-msvc` with MSVC Build Tools):

```powershell
cargo build --release
```

The standalone binary will be generated at `target\release\prismkey.exe`.

---

## ⚠️ Hardware Safety Notes

- Live animation strictly uses volatile RAM streaming (`0x08` wired / `0x88` wireless) — **never writes Flash/EEPROM** in the animation loop.
- Wired frame pacing is capped at `>= 48 ms` (~20.8 FPS) to prevent 8051 key-scan starvation (no dropped or doubled keypresses while typing).
- Wireless `2.4 GHz` driver never sends config writes (`0x04`) over radio; switch your keyboard to Custom/Per-Key mode via USB or the vendor app first for clean wireless colors.

---

## 📄 License

MIT License
