---
name: tauri-ipc-sqlite
description: "Use when creating or editing Tauri v2 commands, events, capabilities/permissions, DTO serialization, SQLite migrations, or repository logic in src-tauri/src/ipc/, src-tauri/src/storage/, or src/services/ipc.ts."
---

# Tauri v2 IPC & SQLite Checklist

## 1. Hợp đồng IPC & Quyền tối thiểu (Tauri v2)
- [ ] Khai báo permissions/capabilities tối thiểu trong `src-tauri/capabilities/` — không cấp quyền filesystem/shell rộng hơn mức cần thiết.
- [ ] Mọi struct DTO trao đổi qua IPC dùng `#[derive(Serialize, Deserialize)]` + `#[serde(rename_all = "camelCase")]` và khớp 1:1 với kiểu trong `src/types/ipc.ts`.
- [ ] Mọi Tauri command trả `Result<T, AppError>` có mã lỗi rõ ràng; **cấm** `.unwrap()` / `.expect()` trên dữ liệu từ UI hoặc OS trong command handler.
- [ ] Đặt tên event nhất quán theo namespace `ued://` (ví dụ `ued://drawer-state-changed`, `ued://uipi-warning`).
- [ ] Khi đóng cửa sổ Settings, giải phóng WebView để giữ RAM nền dưới 35 MB (NFR-02).

## 2. Quy ước SQLite (5 bảng theo SRS)
- [ ] Khi mở kết nối, luôn bật `PRAGMA journal_mode = WAL;`, `PRAGMA foreign_keys = ON;`, và `PRAGMA busy_timeout = 3000;`.
- [ ] Luôn dùng prepared statements / parameterized queries; cấm nối chuỗi SQL.
- [ ] Quản lý schema bằng migration có số phiên bản tuần tự; đảm bảo ràng buộc SRS:
  - `DOCKED_APPS.edge_side IN ('LEFT', 'RIGHT')`, `width_percent BETWEEN 30 AND 85`, tối đa 5 app/cạnh.
  - `TRIGGER_RULES.trigger_type IN ('HOTKEY', 'EDGE_HOVER')`, `hover_delay_ms BETWEEN 0 AND 1000`.
  - `WINDOW_SNAPSHOTS.docked_app_id` là `UNIQUE` (quan hệ 1:1).
  - Xóa `WORKSPACE_PROFILES` phải `ON DELETE CASCADE` sang `DOCKED_APPS` và `TRIGGER_RULES`.

## 3. Tách lớp & Kiểm thử Repository
- [ ] Tách Repository sau trait trong `core/ports.rs` để có thể test độc lập với SQLite in-memory (`:memory:`) hoặc file tạm.
- [ ] Ghi `WINDOW_SNAPSHOTS` phải đi kèm thao tác ghi atomic JSON snapshot (`write temp -> sync_all -> rename`) phục vụ Watchdog trước khi trả thành công cho thao tác Dock.
