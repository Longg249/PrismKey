<div align="center">

<img src="assets/banner.svg" alt="PrismKey — Universal Keyboard RGB Studio" width="100%" />

<br/>

[![Release](https://img.shields.io/github/v/release/Longg249/PrismKey?style=for-the-badge&color=6C63FF&label=RELEASE)](https://github.com/Longg249/PrismKey/releases/latest)
[![Rust](https://img.shields.io/badge/Rust-Native%20~4.4MB-F43F82?style=for-the-badge&logo=rust&logoColor=white)](Cargo.toml)
[![Windows](https://img.shields.io/badge/Windows-10%20%2F%2011-38BDF8?style=for-the-badge&logo=windows&logoColor=white)](https://github.com/Longg249/PrismKey/releases/latest)
[![License](https://img.shields.io/badge/License-MIT-22C55E?style=for-the-badge)](#license)

<h3>
  <a href="#-tiếng-việt">🇻🇳 Tiếng Việt</a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="#-english">🇬🇧 English</a>
  &nbsp;&nbsp;•&nbsp;&nbsp;
  <a href="https://github.com/Longg249/PrismKey/releases/latest">⬇️ Download PrismKey.exe</a>
</h3>

</div>

---

```text
  [ WASAPI Device / 3-Band EQ ] ──▶ [ 2048-pt FFT + AGC + Beat ] ──▶ [ 29 Effects + Per-Key Paint ]
                                                                                    │
          ┌───────────────────────────┬───────────────────────────┬─────────────────┴─────────────────┐
          ▼                           ▼                           ▼                                   ▼
   Aula USB-C (20.8 FPS)     Aula 2.4GHz (HSV 8ch)       OpenRGB SDK (200+ KB)        DDC/CI Pro & Overlays
```

---

<a id="-tiếng-việt"></a>

# 🇻🇳 Tiếng Việt

**PrismKey** là phần mềm điều khiển đèn RGB bàn phím theo nhạc viết thuần bằng **Rust** — chỉ **1 file `.exe` ~4,4 MB**, chạy ngầm siêu nhẹ dưới khay hệ thống, không cần cài Python hay driver nặng nề của hãng.

### ⚡ Điểm khác biệt của PrismKey

| Hạng mục | PrismKey đem lại |
| --- | --- |
| **Siêu nhẹ, 0 độ trễ** | Biên dịch native Rust (~4,4 MB), ăn rất ít RAM/CPU, nhịp USB chuẩn từng mili-giây |
| **Giao diện Monochrome Pro Studio** | Thiết kế tối giản kiểu Wootility / Teenage Engineering với thanh điều hướng bên trái, để màu RGB bàn phím làm điểm nhấn duy nhất |
| **Per-Key Paint (Tô màu từng phím)** | Click hoặc kéo chuột trực tiếp lên bản đồ bàn phím 75% trong app để tô màu từng phím riêng lẻ (chuột phải để xóa, hỗ trợ Fill All / Clear) |
| **App-Aware & Quick Presets** | Tự động đổi profile khi mở VS Code / Word / Spotify / Game + 4 nút chuyển nhanh `Music`, `Work`, `Gaming`, `Night` |
| **HDMI DDC/CI Pro (Đa màn hình)** | Hỗ trợ đồng thời nhiều màn hình ngoài: chỉnh **Độ sáng**, **Độ tương phản (Contrast)**, chuyển cổng **HDMI 1 / HDMI 2 / DP** + **Lịch tự giảm sáng ban đêm** |
| **Audio Pro (Chọn thiết bị & EQ 3 dải)** | Chọn thủ công loa/tai nghe/mic WASAPI bất kỳ + chỉnh độ nhạy riêng 3 dải **Bass / Mid / Treble** |
| **Pomodoro & Báo pin Laptop** | Đồng hồ **Pomodoro 25p/5p** chạy thanh tiến độ trên hàng phím số `1–0` + phím `Esc` nháy đỏ khi pin `< 20%` / xanh nhẹ khi đang sạc |
| **Phím sáng bàn phím → HDMI** | Bấm thẳng **`Fn + F1 / F2`** để tăng/giảm độ sáng tất cả màn hình ngoài (±5%) kể cả khi đã thu nhỏ app |
| **System Tray & Khởi động cùng Windows** | Bấm `X` ẩn xuống khay hệ thống; hỗ trợ **Start with Windows (`--minimized`)** tự chạy ngầm khi mở máy |
| **Thông số phần cứng trực tiếp** | Hiển thị Model, Hãng, Kết nối/FPS, `VID:PID`, Firmware Rev, Matrix/LED và Serial ngay trong tab Hardware |

### 🌈 29 Hiệu Ứng Chia 2 Tab Riêng Biệt

<details open>
<summary><b>🎵 Tab Music Reactive — 15 hiệu ứng nhảy theo nhạc (WASAPI Loopback, không cần Stereo Mix)</b></summary>

- **Equalizer (7)**: `Bars`, `Mirror`, `VU Meter`, `Pulse`, `Heartbeat (ECG)`, `Waterfall`, `Bass Clash`
- **Dynamic FX (8)**: `Ripple`, `Wave`, `Vortex`, `Radar`, `Knight`, `Confetti`, `Lightning`, `Bounce`
- Hỗ trợ **Pure Black BG** (tắt đen tuyệt đối nền khi không có nhịp), **Auto-Gain** (nhạc nhỏ hay EDM đều nhảy đẹp), tự động chuyển nguồn khi bạn đổi loa Windows.

</details>

<details>
<summary><b>✨ Tab Standalone / No-Music — 14 hiệu ứng độc lập không cần nhạc (kiêm Idle Fallback)</b></summary>

- **Smooth Flow (5)**: `Rainbow Wave`, `Aurora`, `Breathing`, `Gradient`, `Solid Color`
- **Living Scenes (6)**: `Starlight`, `Ambient Rain`, `Fireplace`, `Lava Lamp`, `Ocean Tide`, `RGB Snake`
- **Screen & Typing (3)**: `Ambilight` *(đồng bộ màu màn hình Win32 GDI)*, `Heatmap` *(bản đồ nhiệt gõ phím)*, `Per-Key Paint` *(tự tô màu từng phím)*

</details>

<details>
<summary><b>⚙️ Lớp phủ & Điều khiển phần cứng nâng cao</b></summary>

- **9 bảng màu + Custom Color Picker**: `rainbow`, `cyberpunk`, `fire`, `ocean`, `matrix`, `sunset`, `aurora`, `ice`, `custom`
- **Hàng phím F báo CPU / RAM**: `F1–F6` báo % CPU (Xanh → Vàng → Đỏ), `F7–F12` báo % RAM (Cyan → Xanh dương → Tím)
- **Typing Ripple Overlay**: Gõ phím nào lóe sáng tỏa sóng ngay trên nền nhạc
- **Side Lights (USB-C)**: Chỉnh chế độ (`Off / Flow / Breathe / Static / Neon`), màu, tốc độ, độ sáng dải đèn cạnh bên Aula
- **Hardware Tooltip**: Rê chuột vào tên bàn phím để xem `VID:PID`, `Firmware Rev`, `Serial Number`, `Matrix / số LED`
- **Nút đặt mặc định nhanh (`Def` / `Reset`)**, **Auto-Cycle (20s)**, **Multi-Device OpenRGB Sync**

</details>

### ⌨️ Bàn Phím Hỗ Trợ & Phím Tắt Toàn Cục

- **Trực tiếp không cần app trung gian**:
  - `aula-wired`: Các dòng **Aula / Sinowealth USB-C** (`VID:258A` / `320F`): AU75, F75, F87/Pro, F99/Pro, F65, F108, S75... (tự đọc ma trận phím `0x83`)
  - `aula-24g`: Đầu thu **2.4 GHz Compx** (`VID:3554`, nén màu HSV chống chớp)
- **Qua OpenRGB SDK (`127.0.0.1:6742`)**: **200+ mẫu bàn phím** của Razer, Logitech G, Corsair, ASUS ROG, SteelSeries, HyperX, Keychron, Glorious, Redragon, Ducky, Wooting...

| Phím tắt toàn cục | Chức năng |
| --- | --- |
| `Ctrl + Alt + ← / →` | Chuyển hiệu ứng trước / tiếp (trong tab đang chọn) |
| `Ctrl + Alt + T` | Đổi bảng màu |
| `Ctrl + Alt + ↑ / ↓` | Tăng / giảm độ sáng đèn bàn phím |
| `Ctrl + Alt + P` | Tạm dừng / tiếp tục |
| `Fn + F1 / F2` | Giảm / tăng độ sáng màn hình ngoài HDMI (±5%) |

### 🚀 Cài Đặt & An Toàn Phần Cứng

1. Tải **[PrismKey.exe](https://github.com/Longg249/PrismKey/releases/latest)** → Tắt phần mềm driver hãng (nếu đang mở) → Nhấp đúp chạy ngay!
2. Chỉ stream RAM (`0x08` / `0x88`), **không ghi Flash trong vòng lặp**, khóa sàn `>= 48 ms` (~20,8 FPS) để không bao giờ mất phím hay double-click khi gõ.

---

<a id="-english"></a>

# 🇬🇧 English

**PrismKey** is an ultra-lightweight, native **Rust** desktop RGB studio (**~4.4 MB** single `.exe`, zero runtime dependencies) delivering **real-time music-reactive lighting**, **standalone ambient scenes**, **screen Ambilight**, **external HDMI brightness control (DDC/CI)**, and **system audio volume control** for **Aula / Sinowealth keyboards** and **200+ keyboards via OpenRGB SDK**.

### ⚡ Why PrismKey?

| Feature | What You Get |
| --- | --- |
| **Native Rust (~4.4 MB)** | Single portable executable, tiny RAM/CPU footprint, rock-solid USB HID timing |
| **Monochrome Pro Studio UI** | Wootility / Teenage Engineering-inspired studio rail layout — neutral dark surfaces so the keyboard RGB is the sole accent |
| **Per-Key Paint** | Click or drag directly on the 75% keyboard preview to paint individual keys (right-click to erase, Fill All / Clear) |
| **App-Aware & Quick Presets** | Auto-switches lighting profiles for active apps (VS Code, Spotify, Games) + 1-click `Music`, `Work`, `Gaming`, `Night` presets |
| **Multi-Monitor DDC/CI Pro** | Controls all detected external displays: **Brightness**, **Contrast**, **Input Source (`HDMI 1 / HDMI 2 / DP`)**, plus **Night Auto-Dim Schedule** |
| **Audio Pro (Device & 3-Band EQ)** | Manual WASAPI output/input device picker + independent **Bass / Mid / Treble** sensitivity gains |
| **Pomodoro & Battery Overlays** | **25m/5m Pomodoro timer** progress bar on number row `1–0` + **Laptop Battery alert** on `Esc` (`<20%` red pulse, green when charging) |
| **Direct HDMI Brightness Keys** | Press **`Fn + F1 / F2`** to adjust external HDMI monitor brightness (±5%) even while minimized to tray |
| **Native System Tray & Autostart** | Closing (`X`) minimizes to System Tray; **Start with Windows (`--minimized`)** launches silently at login |
| **Live Hardware Diagnostics** | Displays Model, Vendor, Link/FPS, `VID:PID`, Firmware Rev, Matrix/LEDs, and Serial directly in the Hardware tab |

### 🌈 29 Categorized Effects (2 Dedicated Tabs)

<details>
<summary><b>🎵 Music Reactive (15 effects — Windows WASAPI Loopback, no Stereo Mix)</b></summary>

- **Equalizer (7)**: `Bars`, `Mirror`, `VU Meter`, `Pulse`, `Heartbeat (ECG)`, `Waterfall`, `Bass Clash`
- **Dynamic FX (8)**: `Ripple`, `Wave`, `Vortex`, `Radar`, `Knight`, `Confetti`, `Lightning`, `Bounce`
- Includes **Pure Black BG**, **Auto-Gain Control (AGC)**, **Beat Detection**, and automatic WASAPI speaker hot-switching.

</details>

<details>
<summary><b>✨ Standalone / No-Music (14 standalone effects & Idle Fallback)</b></summary>

- **Smooth Flow (5)**: `Rainbow Wave`, `Aurora`, `Breathing`, `Gradient`, `Solid Color`
- **Living Scenes (6)**: `Starlight`, `Ambient Rain`, `Fireplace`, `Lava Lamp`, `Ocean Tide`, `RGB Snake`
- **Screen & Typing (3)**: `Ambilight` *(native Win32 GDI screen sync)*, `Heatmap` *(live typing heat map)*, `Per-Key Paint` *(interactive per-key painter)*

</details>

<details>
<summary><b>⚙️ Overlays, Drivers & Hardware Controls</b></summary>

- **9 Themes + Custom Color Picker**: `rainbow`, `cyberpunk`, `fire`, `ocean`, `matrix`, `sunset`, `aurora`, `ice`, `custom`
- **F-Row System Monitor**: `F1–F6` live CPU bar (Green → Yellow → Red) & `F7–F12` live RAM bar (Cyan → Blue → Magenta)
- **Typing Ripple Overlay**, **Aula USB-C Side Lights panel**, **Hardware Info Tooltip** (`VID:PID`, Firmware Rev, Serial, LED count), **One-click `Def`/`Reset`**, **Auto-Cycle**, and **Multi-Device OpenRGB Sync**
- **Drivers**: `aula-wired` (Sinowealth USB-C 520-byte HID), `aula-24g` (Compx 2.4 GHz receiver), `openrgb` (200+ Razer/Logitech/Corsair/ASUS/SteelSeries/HyperX/Keychron/Glorious/Wooting boards), `preview`

</details>

### 🛠️ Build from Source

```powershell
cargo build --release
# Output: target\release\prismkey.exe (~4.4 MB)
```

<details>
<summary><b>📁 Source Architecture</b></summary>

```text
src/
├── main.rs            # egui Obsidian UI, sculpted 75% preview, Quick Control Bar
├── engine.rs          # Multi-threaded RGB engine, hot-plug, multi-device sync
├── visualizer.rs      # 15 Music Reactive + 13 Custom / No-Music effects
├── audio.rs           # Native WASAPI Loopback/Mic + 2048-pt rustfft
├── features.rs        # Win32 GDI Ambilight, CPU/RAM F-row, Typing Ripple, Hotkeys
├── monitor.rs         # Native Windows DDC/CI external HDMI/DP brightness
├── volume.rs          # Native Windows Core Audio (IAudioEndpointVolume)
├── tray.rs            # Native Windows System Tray & Raw Input Fn+F1/F2 keys
├── config.rs          # Persistent config.json & effect/theme registries
└── drivers/           # Pure Win32 HID (Aula Wired / 2.4GHz) & OpenRGB SDK TCP
```

</details>

---

<a id="license"></a>

<div align="center">

**Hardware Safety:** Volatile RAM streaming only (`0x08` / `0x88`) · Zero Flash wear · Safe `>= 48 ms` wired key-scan pacing · `5A A5` validated config writes

MIT License — Built with ❤️ in Rust by [Longg249](https://github.com/Longg249)

</div>
