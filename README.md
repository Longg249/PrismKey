# PrismKey — Phần Mềm Điều Khiển Đèn RGB Bàn Phím Theo Nhạc

**PrismKey** là ứng dụng desktop viết thuần bằng **Rust** siêu nhẹ (**~4,4 MB**, 1 file `.exe` độc lập, không cần cài Python hay thư viện ngoài), giúp đồng bộ **đèn LED bàn phím nhảy theo nhạc thời gian thực**, chạy **hiệu ứng nền không cần nhạc**, **Ambilight theo màn hình**, **chỉnh độ sáng màn hình ngoài HDMI (DDC/CI)** và **âm lượng hệ thống** — hỗ trợ trực tiếp các dòng bàn phím **Aula / Sinowealth (USB-C & 2.4 GHz)** và **hơn 200+ mẫu bàn phím qua OpenRGB SDK**.

---

## ✨ Tính Năng Nổi Bật

### 🎨 Giao Diện Obsidian Tối Giản & Hiển Thị Chuẩn 1:1
- **Giao diện nền đen Carbon (`Obsidian`)**: Bố cục 3 cột gọn gàng (`920 × 625`), hiển thị đầy đủ 100% tính năng ngay khi mở mà không cần kéo giãn hay cuộn cửa sổ.
- **Minh họa bàn phím 75% tối giản**: Keycap PBT trống nổi khối 3D, hắt sáng RGB 2 lớp từ khe switch, núm xoay kim loại và 2 dải đèn cạnh bên (tự thích ứng lưới TKL / Full-size khi dùng OpenRGB).
- **Hiệu chỉnh Gamma PWM (`x²`) & Đồng bộ khung hình 1:1**: Độ đậm màu, hiệu ứng mờ dần và nhịp nhảy trên bàn phím thật khớp chính xác với màn hình xem trước.
- **Thông số phần cứng chi tiết (Tooltip)**: Hiển thị tên bàn phím trên thanh tiêu đề; rê chuột vào để xem **Tên thiết bị, Hãng, Kết nối, VID:PID, Firmware Rev, Serial Number và số LED / ma trận**.
- **Thu nhỏ xuống khay hệ thống (System Tray)**: Bấm nút đóng (`X`) sẽ ẩn gọn xuống khay hệ thống gần đồng hồ để đèn và phím tắt vẫn chạy ngầm. Click trái để mở lại; click phải để mở menu nhanh (`Open`, `Pause/Resume`, `Next Effect`, `Quit`).

### 🎛️ Thanh Điều Khiển Nhanh (Quick Control Bar)
- **Âm lượng hệ thống / Bluetooth (`0–100%`) + Nút Mute**: Dùng Windows Core Audio (`IAudioEndpointVolume`) đồng bộ 2 chiều với Windows và núm xoay âm lượng trên bàn phím.
- **Độ sáng màn hình ngoài qua HDMI / DisplayPort (`0–100%`)**: Điều khiển trực tiếp độ sáng phần cứng màn hình qua chuẩn **DDC/CI** (`dxva2.dll`) trên luồng nền mượt mà.
- **Bắt trực tiếp phím tăng/giảm sáng trên bàn phím (`Fn + F1 / F2`)**: Đọc tín hiệu HID Consumer (`0x0070` / `0x006F`) qua Windows Raw Input (`RIDEV_INPUTSINK`) để tăng/giảm độ sáng màn hình HDMI mỗi bước ±5% — **hoạt động ngay cả khi đã thu nhỏ xuống System Tray hoặc đang chơi game toàn màn hình**.

### 🌈 28 Hiệu Ứng Chia 2 Tab Riêng Biệt
- **Tab Music Reactive (15 hiệu ứng có nhạc)** — bắt âm thanh hệ thống trực tiếp qua **Windows WASAPI Loopback** (không cần Stereo Mix, tự chuyển khi bạn đổi loa Windows) + FFT 2048 điểm (`rustfft`) + Tự cân bằng âm lượng (AGC) + Nhận diện nhịp Beat:
  - **Equalizer**: `Bars`, `Mirror`, `VU Meter`, `Pulse`, `Heartbeat (ECG)`, `Waterfall`, `Bass Clash`
  - **Dynamic FX**: `Ripple`, `Wave`, `Vortex`, `Radar`, `Knight`, `Confetti`, `Lightning`, `Bounce`
- **Tab Custom / No-Music (13 hiệu ứng chạy độc lập không cần nhạc)** — chạy 24/7 không cần âm thanh, hoặc tự động bật khi nhạc tạm dừng (**Idle Fallback**):
  - **Smooth Flow**: `Rainbow Wave`, `Aurora`, `Breathing`, `Gradient`, `Solid Color`
  - **Living Scenes**: `Starlight`, `Ambient Rain`, `Fireplace`, `Lava Lamp`, `Ocean Tide`, `RGB Snake`
  - **Screen & Typing**: `Ambilight` (đồng bộ màu màn hình bằng Win32 GDI), `Heatmap` (bản đồ nhiệt phím hay gõ)
- **9 bảng màu + Chọn màu tuỳ ý (Custom RGB Picker)**: `rainbow`, `cyberpunk`, `fire`, `ocean`, `matrix`, `sunset`, `aurora`, `ice`, `custom`.

### ⚙️ Lớp Phủ Thông Minh & Điều Khiển Phần Cứng
- **Pure Black BG (No Backlight)**: Tắt đen tuyệt đối (`0, 0, 0`) các phím chưa có tín hiệu nhạc để hiệu ứng nổi gắt và sắc nét.
- **Nút đặt mặc định nhanh (`Def` / `Reset`)**: Đặt nhanh Độ nhạy (`1.15x`), Tốc độ (`1.00x`) hoặc toàn bộ 4 thanh tinh chỉnh về mặc định.
- **Typing Ripple Overlay**: Gõ phím nào lóe sáng và tỏa vòng sóng đè lên nền nhạc đang chạy.
- **Hàng phím F báo CPU / RAM**: `F1–F6` hiển thị % CPU (Xanh → Vàng → Đỏ), `F7–F12` hiển thị % RAM (Cyan → Xanh dương → Tím).
- **Điều khiển đèn cạnh bên (Side Lights USB-C)**: Chọn chế độ (`Off`, `Flow`, `Breathe`, `Static`, `Neon`), màu sắc, tốc độ (`0–4`), độ sáng (`0–4`) và bấm **Apply** an toàn.
- **Tự động đổi hiệu ứng (Auto-Cycle 20s)** & **Đồng bộ đa thiết bị (Multi-Device OpenRGB Sync)** cho chuột/dải LED hỗ trợ OpenRGB.

---

## ⌨️ Các Dòng Bàn Phím Hỗ Trợ

| Driver | Kết nối | Các dòng hỗ trợ |
| --- | --- | --- |
| `aula-wired` | Cắm dây USB-C | Các dòng **Aula / Sinowealth** giao thức HID 520-byte (`VID:258A` / `320F`): AU75, F75, F87/Pro, F99/Pro, F65, F108, S75... (tự đọc ma trận phím `0x83`) |
| `aula-24g` | Đầu thu 2.4 GHz | Các dòng **Aula / Compx** không dây 2.4 GHz (`VID:3554`) dùng gói đèn `0x13 0x88` có nén màu HSV và giới hạn băng thông 8-chunk chống chớp |
| `openrgb` | OpenRGB SDK (`127.0.0.1:6742`) | **200+ mẫu bàn phím** từ Razer, Logitech G, Corsair, ASUS ROG, SteelSeries, HyperX, Keychron, Glorious, Redragon, Ducky, Wooting, MSI... |
| `preview` | Không cần phím | Chế độ mô phỏng RGB trực tiếp trên màn hình |

*(Ở chế độ `auto`, PrismKey tự động chuyển mượt giữa USB-C Wired và 2.4 GHz khi bạn cắm hoặc rút dây cáp).*

---

## 🎹 Phím Tắt Toàn Cục (Global Hotkeys)

| Tổ hợp phím | Chức năng |
| --- | --- |
| `Ctrl + Alt + ← / →` | Đổi hiệu ứng trước / tiếp theo (trong tab hiện tại) |
| `Ctrl + Alt + T` | Đổi bảng màu (Theme) |
| `Ctrl + Alt + ↑ / ↓` | Tăng / giảm độ sáng đèn bàn phím |
| `Ctrl + Alt + P` | Tạm dừng / tiếp tục hiệu ứng đèn |
| `Fn + F1 / F2` *(Phím sáng)* | Giảm / tăng độ sáng màn hình ngoài HDMI (±5%) |

---

## 🚀 Hướng Dẫn Sử Dụng Nhanh (Windows)

1. Kết nối bàn phím qua **USB-C** (khuyên dùng để đạt 20,8 FPS siêu mượt), đầu thu **2.4 GHz**, hoặc bật **OpenRGB → SDK Server**.
2. Tắt phần mềm driver hãng (như Aula Driver) nếu đang mở để tránh xung đột cổng HID.
3. Mở trực tiếp file **`PrismKey.exe`**.

Mọi thiết lập sẽ tự động lưu vào file `config.json` nằm cùng thư mục với `PrismKey.exe`.

---

## 🛠️ Tự Biên Dịch Từ Mã Nguồn

Yêu cầu cài Rust (`stable-x86_64-pc-windows-gnullvm` kèm LLVM-MinGW, hoặc `stable-x86_64-pc-windows-msvc` kèm MSVC Build Tools):

```powershell
cargo build --release
```

File chạy độc lập (~4,4 MB, không cần DLL ngoài) sẽ được tạo tại:

```text
target\release\prismkey.exe
```

### Cấu Trúc Mã Nguồn

```text
src/
├── main.rs            # Giao diện egui Obsidian, bàn phím 3D tối giản, Quick Control Bar
├── engine.rs          # Engine đa luồng, hot-plug USB/2.4GHz, đồng bộ đa thiết bị
├── visualizer.rs      # 15 hiệu ứng theo nhạc + 13 hiệu ứng Custom không cần nhạc
├── audio.rs           # Bắt âm thanh WASAPI Loopback/Mic + FFT 2048 điểm (rustfft)
├── features.rs        # Ambilight Win32 GDI, CPU/RAM hàng F, Typing Ripple, Hotkeys
├── monitor.rs         # Chỉnh độ sáng màn hình ngoài HDMI/DP qua chuẩn DDC/CI
├── volume.rs          # Điều khiển âm lượng Windows/Bluetooth (IAudioEndpointVolume)
├── tray.rs            # System Tray native Windows & Raw Input phím sáng Fn+F1/F2
├── config.rs          # Lưu/nạp config.json & danh mục hiệu ứng/bảng màu
└── drivers/
    ├── mod.rs         # Trait KeyboardDriver & tự động nhận diện bàn phím
    ├── win_hid.rs     # Giao tiếp trực tiếp Win32 SetupAPI + hid.dll
    ├── aula_wired.rs  # Driver USB-C Sinowealth 520-byte + hiệu chỉnh LED Gamma
    ├── aula_wireless.rs # Driver không dây 2.4 GHz Compx (nén màu HSV chống chớp)
    └── openrgb.rs     # Client TCP OpenRGB SDK Protocol v3 thuần Rust
```

---

## ⚠️ Lưu Ý An Toàn Phần Cứng

- Hiệu ứng động chỉ dùng lệnh stream RAM trực tiếp (`0x08` Wired / `0x88` 2.4 GHz), **tuyệt đối không ghi Flash/EEPROM** trong vòng lặp nên không gây chai chip nhớ.
- Nhịp gửi USB-C được khóa sàn an toàn `>= 48 ms` (~20,8 FPS) để chip 8051 luôn đủ thời gian quét phím (không bị mất phím hay double-click khi gõ).
- Ghi cấu hình đèn cạnh bên (`0x04`) luôn đọc kiểm tra chữ ký `5A A5` trước khi ghi và chỉ chạy đúng 1 lần khi bạn bấm **Apply**.
- Driver `2.4 GHz` không bao giờ ghi đè cấu hình qua sóng radio; hãy chuyển bàn phím sang chế độ Custom/Per-Key bằng USB hoặc app hãng trước để màu không dây hiển thị sạch đẹp.

---

## 📄 Giấy Phép

MIT License
