# QuotaClock

**QuotaClock** là hệ thống hiển thị hạn mức sử dụng (quota) AI trực tiếp trên đồng hồ để bàn **SD Pro** (`ESP8266` + màn hình `ST7789 240×240 IPS`), gồm:

- **Ứng dụng Windows (`QuotaClock Desktop v1.0.0`):** Gọn nhẹ (~16 MB RAM khi chạy nền trong khay hệ thống), tự đọc quota **Codex** (read-only RPC, 0 token) và **Claude** (tự làm mới định kỳ + `statusLine`), tự tìm đồng hồ trên mạng LAN và đẩy dữ liệu liên tục.
- **Firmware độc lập (`QuotaClock Standalone v2.0.5-qc`):** Viết riêng cho SD Pro, không phụ thuộc SmartClock-OSS, có Captive Portal cài Wi-Fi bằng điện thoại (`http://192.168.143.98`), ghép nối **PIN 6 số**, cập nhật firmware **OTA ngay trên Wi-Fi nhà**, và tự chuyển về mặt đồng hồ số cỡ lớn khi PC tắt/ngủ.

---

## Tính năng nổi bật

- **Hiển thị trực quan trên màn hình 240×240:**
  - Khi kết nối PC và có nguồn quota: hiển thị giờ, ngày, trạng thái `LIVE` / `STALE`, thẻ **CODEX** & **CLAUDE** với phần trăm còn lại, thanh tiến độ đổi màu cảnh báo (`≤ 20%` vàng, `≤ 10%` đỏ) và thời gian reset (`5d 10h`, `3h 40m`).
  - Tự co giãn bố cục lớn khi chỉ bật 1 nguồn, và **tự chuyển về đồng hồ số cỡ lớn** (Font 8, dấu hai chấm nhấp nháy, ngày tháng bên dưới) sau **45 giây** khi PC tắt, ngủ hoặc thoát app.
- **Thiết lập & cập nhật không cần trình duyệt phức tạp:**
  - Cài Wi-Fi cho đồng hồ mới trực tiếp từ **điện thoại** qua Wi-Fi tạm `QuotaClock-XXXXXX` (`http://192.168.143.98`, tự bật Captive Portal) hoặc từ app PC.
  - Ghép nối mạng LAN an toàn bằng **PIN 6 số** + chữ ký **HMAC-SHA256** chống giả mạo và chống phát lại (replay protection).
  - Cập nhật firmware mới ngay trong app PC qua Wi-Fi nhà (xác thực HMAC + SHA-256).
- **Tối ưu tài nguyên PC:**
  - Tự khởi chạy ẩn cùng Windows trong khay hệ thống (**System Tray**) — không bật cửa sổ và **giải phóng toàn bộ tiến trình WebView2 (~0 MB)** khi đóng cửa sổ (`X`), chỉ giữ lõi Rust (~16 MB RAM, ~0% CPU).
  - Cài đặt & đăng nhập 1 chạm cho **Codex CLI** và **Claude Code** ngay trong tab **Sources**.

---

## Hướng dẫn sử dụng chi tiết

### Bước 1: Kết nối Wi-Fi cho đồng hồ (lần đầu hoặc sau khi reset)

Khi đồng hồ chưa có Wi-Fi nhà, màn hình sẽ hiển thị **Wi-Fi Setup** kèm tên mạng `QuotaClock-XXXXXX` và địa chỉ `http://192.168.143.98`:

1. Trên **điện thoại** (khuyên dùng nếu PC dùng dây mạng Ethernet), kết nối vào mạng Wi-Fi **`QuotaClock-XXXXXX`** (không cần mật khẩu).
2. Trang thiết lập sẽ tự bật lên (nếu chưa tự mở, vào trình duyệt truy cập **`http://192.168.143.98`**).
3. Bấm **Scan nearby Wi-Fi** → chọn mạng Wi-Fi nhà **2.4 GHz** (ESP8266 không hỗ trợ 5 GHz), nhập mật khẩu và chọn múi giờ (mặc định `Hà Nội · UTC+7`).
4. Bấm **Save & Connect**. Đồng hồ sẽ khởi động lại, nối vào Wi-Fi nhà, đồng bộ giờ NTP và hiện mặt đồng hồ cỡ lớn.

> *(Nếu PC có Wi-Fi, bạn cũng có thể nối Wi-Fi PC vào `QuotaClock-XXXXXX`, mở app **QuotaClock** → tab **Device** → mục **Setup new clock (Wi-Fi)** để gửi Wi-Fi nhà trực tiếp.)*

---

### Bước 2: Cài đặt ứng dụng QuotaClock trên Windows

1. Chạy file cài đặt: [`artifacts/QuotaClock_1.0.0_x64-setup.exe`](artifacts/QuotaClock_1.0.0_x64-setup.exe).
2. Mở ứng dụng **QuotaClock** từ Start Menu (mặc định app đã bật sẵn **Start with Windows** và **Keep running in the tray**).

---

### Bước 3: Ghép nối đồng hồ trên mạng LAN

1. Đảm bảo PC và đồng hồ nằm trên cùng mạng nội bộ (Wi-Fi nhà / cùng router LAN).
2. Trong ứng dụng **QuotaClock**, mở tab **Device**:
   - Đồng hồ sẽ tự hiện trong danh sách (hoặc bấm **Scan Wi-Fi** / nhập IP thủ công).
   - Bấm **Connect** cạnh tên đồng hồ `SD Pro · XXXXXX`.
3. Màn hình đồng hồ sẽ hiện **mã PIN 6 số** (có hiệu lực 90 giây).
4. Nhập 6 chữ số đó vào ô **6-digit PIN** trên app PC → bấm **Pair clock**.
5. Trạng thái góc trên bên phải chuyển sang **Connected** — hoàn tất ghép nối.

---

### Bước 4: Bật nguồn đọc Quota (Codex & Claude)

Mở tab **Sources**:

- **Codex:**
  - Nếu máy chưa có Codex CLI → bấm **Install Codex CLI** ngay trong app.
  - Nếu chưa đăng nhập → bấm **Sign in** (mở trang đăng nhập OAuth chính thức của OpenAI).
  - Bật công tắc **Read Codex quota**. App đọc qua RPC chỉ đọc (`0 token`) mỗi 5 phút.
- **Claude:**
  - Nếu máy chưa có Claude Code → bấm **Install Claude Code** ngay trong app.
  - Nếu chưa đăng nhập → bấm **Sign in** (mở trang đăng nhập OAuth chính thức của Anthropic).
  - Bật công tắc **Read Claude quota**. App tự làm mới mỗi 10 phút với cấu hình tối giản token (`--tools "" --no-session-persistence --system-prompt "."`) kết hợp `statusLine`.
- Có thể bấm **Refresh sources** để làm mới thủ công ngay lập tức (giới hạn 1 lần/phút) hoặc **Log out** để đăng xuất.

---

### Bước 5: Tùy chỉnh hiển thị & Cập nhật Firmware

- **Tab Display:**
  - Chọn **Timezone**, định dạng **24h / 12h**, độ sáng ban ngày (**Brightness**) và lịch giảm sáng ban đêm (**Night brightness schedule**).
  - Xem trước trực tiếp bố cục 240×240 ở khung **Preview**, sau đó bấm **Apply to clock**.
- **Cập nhật firmware qua Wi-Fi nhà (LAN OTA):**
  - Vào tab **Device** → bấm **Update firmware** → chọn file `.bin` mới (ví dụ [`artifacts/SDPro_QuotaClock_2.0.5-qc_STANDALONE.bin`](artifacts/SDPro_QuotaClock_2.0.5-qc_STANDALONE.bin)).
  - Giữ nguyên nguồn điện ~10 giây, đồng hồ tự khởi động lại và tự kết nối lại với PC.

---

### Khôi phục khi đổi Wi-Fi nhà hoặc quên mạng (Recovery)

- **Cắm và rút nguồn đồng hồ 3 lần liên tiếp** (mỗi lần cách nhau vài giây), hoặc mang đồng hồ ra khỏi vùng Wi-Fi cũ quá 20 giây:
  - Đồng hồ tự bật lại Wi-Fi thiết lập **`QuotaClock-XXXXXX`** (`http://192.168.143.98`) để bạn cài lại Wi-Fi mới hoặc nạp firmware cứu máy (mục *Firmware recovery update (.bin)* cuối trang web).

---

## Kiến trúc & Build từ mã nguồn

### Yêu cầu môi trường
- **Rust** (stable, target Windows MSVC) + **Node.js** (cho Tauri v2 + React/Vite)
- **Python + `uv` / PlatformIO** (để biên dịch firmware ESP8266)

### Kiểm thử lõi Rust

```powershell
cargo test --locked --all-targets
cargo clippy --locked --all-targets -- -D warnings
cargo fmt --all -- --check
```

### Build bộ cài Windows (`v1.0.0`)

```powershell
cd desktop
npm install
npm run tauri build -- --bundles nsis
```

File cài đặt được xuất tại `desktop/src-tauri/target/release/bundle/nsis/QuotaClock_1.0.0_x64-setup.exe`.

### Build firmware độc lập (`firmware/standalone`)

```powershell
uv run --with platformio python -m platformio run -d firmware/standalone -e esp12e
```

File `.bin` được xuất tại `firmware/standalone/.pio/build/esp12e/firmware.bin` (tương thích phân vùng OTA `eagle.flash.4m3m.ld`, giới hạn `≤ 504 KiB`).

---

## Tài liệu kỹ thuật liên quan

- [Hướng dẫn bắt đầu nhanh (VI)](docs/QUICKSTART.vi.md)
- [Kiến trúc firmware độc lập](docs/adr/0002-standalone-firmware.md)
- [Giao thức thiết bị v1 (`/qc/v1`)](docs/protocols/device-v1.md)
- [Phần cứng SD Pro](docs/hardware/sdpro.md)
- [Tài liệu thiết kế UI](docs/DESIGN.md)
