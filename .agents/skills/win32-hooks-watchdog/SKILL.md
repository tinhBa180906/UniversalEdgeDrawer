---
name: win32-hooks-watchdog
description: "Use when implementing or debugging global keyboard/mouse hooks, Peek Hold vs Toggle triggers, fullscreen/game auto-pause, UIPI privilege errors, or the independent Crash Recovery Watchdog."
---

# Global Hooks, Fullscreen Guard & Crash Watchdog Checklist

## 1. Global Input Hooks không gây lag & không vi phạm riêng tư
- [ ] Ưu tiên `RegisterHotKey` / Raw Input (`WM_INPUT`) cho chế độ Toggle; chỉ đăng ký `WH_KEYBOARD_LL` khi cần bắt sự kiện giữ/nhả phím cho *Peek Hold*.
- [ ] Callback của `WH_KEYBOARD_LL` / `WH_MOUSE_LL` chỉ kiểm tra nhanh mã phím/tọa độ, đẩy event vào lock-free MPSC channel rồi gọi `CallNextHookEx` ngay trong **< 0.1 ms** (tránh Windows cắt hook do vượt `LowLevelHooksTimeout`).
- [ ] **Quyền riêng tư tuyệt đối (NFR-05):** Không lưu, không in log, không gửi qua IPC bất kỳ ký tự gõ nào không thuộc phím tắt đã cấu hình.

## 2. Fullscreen Auto-Pause & Xử lý UIPI
- [ ] Trước khi chuyển từ `VALIDATING` sang `ANIMATING_OPEN`, kiểm tra `SHQueryUserNotificationState` (`QUNS_RUNNING_D3D_FULL_SCREEN`, `QUNS_BUSY`) và danh sách loại trừ (Blacklist) để bỏ qua sự kiện khi đang chơi game hoặc trình chiếu.
- [ ] Khi thao tác cửa sổ trả `ERROR_ACCESS_DENIED` (cửa sổ chạy quyền Administrator / UIPI), không panic và không thử lặp vô hạn — trả lỗi có cấu trúc và phát `ued://uipi-warning`.
- [ ] Lắng nghe `EVENT_OBJECT_DESTROY` để tự dọn slot dock và ẩn Edge Handle ngay khi người dùng tự đóng app phụ.

## 3. Crash Watchdog & Khôi phục 100% cửa sổ (NFR-03)
- [ ] Trước khi di chuyển cửa sổ lần đầu, bắt buộc hoàn tất Save-Before-Move vào SQLite và file JSON snapshot.
- [ ] Tiến trình Watchdog giữ handle chờ tiến trình chính (`WaitForSingleObject` trên PID/pipe). Khi tiến trình chính kết thúc bất thường, Watchdog đọc JSON snapshot, kiểm tra từng `HWND` còn sống và khớp `exe_path`, bỏ `DWMWA_CLOAK`, gỡ `WS_EX_TOPMOST` và đưa về tọa độ gốc trong Safe Bounds dưới **1.5 giây**.
- [ ] Luôn có kịch bản kiểm thử cưỡng bức dừng (`taskkill /F`) xác nhận khôi phục 100% cửa sổ.
