---
name: drawer-ui-verify
description: "Use when building or verifying React 19 + TypeScript + Tailwind CSS components for the Settings Dashboard, Edge Handle Overlay, Profile Editor, or Hotkey Recorder, including browser inspection via chrome_devtools."
---

# Drawer UI & Verification Checklist

## 1. Quy ước React 19 + TypeScript + Tailwind CSS
- [ ] Chỉ tạo hiệu ứng chuyển động trên GPU-composited properties (`transform`, `opacity`) — tránh animate `width`, `left`, `top` gây layout thrashing.
- [ ] Tự động đồng bộ giao diện Light/Dark theo chủ đề Windows (`prefers-color-scheme` + cấu hình `theme` trong `APP_SETTINGS`).
- [ ] Hỗ trợ điều khiển đầy đủ bằng bàn phím (Tab order hợp lý, `Esc` đóng modal/hủy ghi phím tắt, focus ring rõ ràng theo NFR-06).
- [ ] Edge Handle Overlay thiết kế tối giản (3–8px), có độ tương phản tốt nhưng không che nút thanh cuộn của app chính.
- [ ] Không dùng `any`, không bỏ qua lỗi kiểu TypeScript; tách toàn bộ lời gọi `invoke` vào `src/services/ipc.ts`.

## 2. Quy trình xác minh UI với MCP `chrome_devtools`
- [ ] Khởi chạy dev server và mở trang Settings / Overlay qua `chrome_devtools`.
- [ ] Kiểm tra Console & Network: **0 console errors**, **0 unhandled rejections**, **0 outbound external network requests** (tuân thủ NFR-05 Local-First).
- [ ] Kiểm tra DOM/CSS ở cả 2 chế độ Light và Dark, thử các độ rộng cửa sổ nhỏ (laptop 1280×720 / DPI 150%) để đảm bảo không vỡ layout hoặc tràn chữ.
- [ ] Chụp ảnh màn hình (screenshot) xác nhận trạng thái hiển thị thực tế trước khi đánh dấu hoàn thành task UI.
