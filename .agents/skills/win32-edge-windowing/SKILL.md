---
name: win32-edge-windowing
description: "Use when implementing or modifying Windows 10/11 window docking, slide animations, multi-monitor DPI math, DWM bounds/cloaking/acrylic, or z-order/focus management with windows-rs in src-tauri/src/os/ or src-tauri/src/core/."
---

# Win32 Edge Windowing Checklist

## 1. An toàn cửa sổ & Tọa độ chuẩn pixel
- [ ] Khai báo `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` khi khởi động để không lệch tọa độ trên hệ thống Mixed-DPI (100%–200%).
- [ ] Luôn đo khung nhìn thực bằng `DwmGetWindowAttribute(..., DWMWA_EXTENDED_FRAME_BOUNDS)` để bù trừ viền bóng ẩn 7–8px trên app Electron/UWP (không chỉ dùng `GetWindowRect`).
- [ ] Tôn trọng kích thước tối thiểu từ `WM_GETMINMAXINFO`: chiều rộng drawer thực tế là `max(configured_width, min_track_width)`.
- [ ] Luôn kiểm tra Safe Bounds qua `MONITORINFO` (kể cả khi nhận `WM_DISPLAYCHANGE`) để cửa sổ khôi phục không bao giờ nằm ngoài màn hình.

## 2. Z-Order, Focus & Overlay không cướp tiêu điểm
- [ ] Thanh **Edge Handle** và lớp phủ nền mờ dùng kết hợp `WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE` (và `WS_EX_LAYERED | WS_EX_TRANSPARENT` cho vùng click-through) để không hiện trên Alt+Tab và không cướp focus.
- [ ] Khi bắt đầu `ANIMATING_OPEN`, lưu `GetForegroundWindow()` làm `previous_focus_hwnd`. Khi kết thúc `ANIMATING_CLOSE`, khôi phục focus về đúng `HWND` này nếu còn hợp lệ (`IsWindow`).
- [ ] Áp dụng **Edge Guard Zone 60px** ở đỉnh và đáy cạnh Trái/Phải khi tính vùng cảm biến chuột.

## 3. Hoạt ảnh 60fps+ & Cloaking không ngắt video
- [ ] Dùng `BeginDeferWindowPos` / `DeferWindowPos` / `EndDeferWindowPos` (hoặc `SetWindowPos` kèm `SWP_NOACTIVATE | SWP_ASYNCWINDOWPOS` phù hợp) với đường cong Ease-Out Cubic (mở 140ms, đóng 120ms).
- [ ] Không dùng `ShowWindow(SW_HIDE)` khi thu gọn cửa sổ đang dock để tránh ngắt phát video/âm thanh trên trình duyệt; dùng tọa độ ẩn kết hợp `DWMWA_CLOAK`.
- [ ] Gắn/gỡ `HWND_TOPMOST` / `HWND_NOTOPMOST` nhất quán khi mở và đóng ngăn kéo.

## 4. Cô lập `unsafe` & Khả năng kiểm thử
- [ ] Mọi lời gọi Win32 nằm trong `src-tauri/src/os/`, bọc sau trait trong `src-tauri/src/core/ports.rs`.
- [ ] Mọi block `unsafe` có comment `// SAFETY:` và giải phóng đầy đủ handle/GDI/hook bằng RAII (`Drop`).
- [ ] Viết unit test thuần trong `src-tauri/src/core/` cho tính toán rect, Guard Zone, Mixed-DPI, Safe Bounds và chuyển trạng thái `DrawerStateMachine`.
