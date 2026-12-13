# QuotaClock · hướng dẫn bắt đầu

## Dùng app Windows

1. Cài bộ QuotaClock x64 và mở mục **Overview**. Chế độ demo cho phép xem giao diện bằng dữ liệu mẫu.
2. *(Chỉ cần 1 lần đầu cho đồng hồ mới)* Kết nối Wi-Fi nhà cho đồng hồ qua mạng cài đặt **Smart Weather Clock** (`http://192.168.4.1/`).
3. Trên Wi-Fi nhà, mở mục **Device** trong app — đồng hồ chạy firmware `1.3.2-qc.2+` sẽ tự hiện trong danh sách. Bấm **Connect**, nhập **mã PIN 6 số** đang hiện trên màn hình đồng hồ rồi bấm **Pair clock** (app tự chuyển sang mặt **Developer**). Nếu router chặn UDP broadcast, nhập IP đồng hồ rồi bấm **Find clock**.
4. Dùng **Display** để xem trước, chọn mặt, múi giờ và ánh sáng. **Apply to clock** sẽ lưu cả cấu hình và xác nhận revision mới.
5. Trong **Sources**, bật Codex nếu muốn dùng quota từ tài khoản đang đăng nhập bằng Codex CLI chính thức. Mặt **Developer** hiển thị phần trăm còn lại. Khi PC ngừng cập nhật, đồng hồ đánh dấu dữ liệu cũ rồi tự về mặt giờ đơn giản.
6. Với ảnh, chọn mặt **Photo**, dùng **Prepare photo** để tạo JPEG 240 × 240 và lưu file. Tải file lên qua mục **Photos** trên Wi-Fi cài đặt riêng của đồng hồ.
7. Mục **Settings** cho phép giữ app trong tray và bật khởi động cùng Windows. Để thu hồi mã ghép nối, dùng **Unpair** khi đồng hồ đang online.

Firmware SmartClock-OSS 1.3.2 trên đồng hồ hiện tại có thể được phát hiện theo IP. Ghép nối và đồng bộ cần firmware QuotaClock. Xem [kiểm chứng và khôi phục](recovery.md) trước khi thử firmware mới.

## Claude Code tùy chọn

Claude Code cần người dùng chủ động cấu hình statusline. Xem [hướng dẫn helper](providers/claude.md).

