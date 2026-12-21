# Kế hoạch triển khai — Universal Edge Drawer

Nguồn sự thật duy nhất: `docs/SRS.md` (`SRS-UED-2026-001`, v1.0).
Ngữ cảnh kiến trúc nhanh: `docs/PROJECT_CONTEXT.md`.

## Quy ước trạng thái

- `[ ]` Chưa làm
- `[~]` Đang làm (chỉ một task tại một thời điểm)
- `[x]` Đã pass `scripts/verify.ps1`, đã đối chiếu `docs/SRS.md` và đã commit + push

## Rủi ro & Ghi chú kiến trúc (từ `ask_gemini_architect`)

Các điểm mù/rủi ro đã được phản biện và đưa thẳng vào thiết kế triển khai:
1. **Tách Disk I/O khỏi đường tới hạn <16ms (NFR-01 vs Save-Before-Move):** Thao tác Save-Before-Move (`sync_all` Atomic JSON + SQLite) thực thi lúc **Dock** (ngân sách `<200ms` theo FR-001). Lúc **Peek/Hover Trigger** (`<16ms` theo NFR-01) chỉ đọc trạng thái in-memory đã cache, không có disk I/O đồng bộ trên critical path.
2. **Tránh flicker & nghẽn Message Loop của foreign HWND:** Không thay đổi kích thước (`width`/`height`) liên tục trong 140ms animation. Đặt kích thước đích trước/một lần, trong các frame Ease-Out Cubic chỉ nội suy tọa độ vị trí `(x, y)` (position-only slide) kết hợp VSync pacing (`DwmFlush`) ở Layer 4 để Layer 3 giữ 100% Pure Rust không phụ thuộc timer OS.
3. **Ẩn cửa sổ an toàn media khi `DWMWA_CLOAK` bị từ chối trên foreign HWND:** Gọi `DwmSetWindowAttribute(DWMWA_CLOAK)` theo kiểu best-effort kết hợp dịch chuyển tọa độ an toàn ngoài viewport (`SWP_NOACTIVATE | SWP_NOSIZE`), không dùng `ShowWindow(SW_HIDE)`, đảm bảo video/âm thanh không bị dừng ngay cả khi DWM từ chối cloak cửa sổ tiến trình khác.
4. **Chống HWND Recycling trong Watchdog:** Lưu thêm `pid` và `process_creation_time` (từ `GetProcessTimes`) bên cạnh `hwnd_hex` và `exe_path` trong Atomic JSON Crash Snapshot; Watchdog phải khớp đầy đủ trước khi khôi phục.
5. **Quyền UIPI (`ERROR_ACCESS_DENIED`):** Mọi lời gọi Win32 vào foreign HWND đều bắt `ERROR_ACCESS_DENIED` trả về `AppError::UipiAccessDenied` tường minh (không panic, không vòng lặp vô hạn).

---

## Phase 1: Core Engine PoC (SRS Mục 10 — Tuần 1–2)

Mục tiêu: Lõi Rust điều khiển Win32 (`DeferWindowPos`, `DWMWA_EXTENDED_FRAME_BOUNDS`), Dock/Undock 1 cửa sổ, Peek Hold bằng phím tắt và Watchdog khôi phục cơ bản.

| Trạng thái | Mã Task | Mô tả ngắn | Phạm vi file dự kiến (1–3 file) | Tiêu chí Pass/Fail đo được |
| :---: | :--- | :--- | :--- | :--- |
| `[x]` | `P1-T1` | Khởi tạo Cargo crate & cấu trúc module lõi trong `src-tauri/` | `src-tauri/Cargo.toml`, `src-tauri/src/lib.rs`, `src-tauri/src/core/mod.rs` | `scripts/verify.ps1` chạy `cargo clippy --all-targets -- -D warnings` và `cargo test` đạt exit code `0`. |
| `[x]` | `P1-T2` | Định nghĩa Domain Types, `AppError` & Port Traits (Layer 3 thuần Rust) | `src-tauri/src/core/types.rs`, `src-tauri/src/core/error.rs`, `src-tauri/src/core/ports.rs` | Định nghĩa `Rect`, `EdgeSide`, `TriggerMode`, `DrawerState`, `WindowSnapshot` (có `pid`, `process_creation_time`), `AppError`, và 4 port traits; unit test validation & camelCase serde pass qua `verify.ps1`. |
| `[x]` | `P1-T3` | Thuật toán Layout, DPI, Drop Shadow, Guard Zone 60px, Min-Track & Safe Bounds | `src-tauri/src/core/layout.rs`, `src-tauri/src/core/mod.rs` | Unit test pass cho bù trừ bóng đổ 7–8px, `max(configured_width, min_track_width)`, Guard Zone 60px đỉnh/đáy, Mixed-DPI & tọa độ âm đa màn hình, Safe Bounds sau `WM_DISPLAYCHANGE`. |
| `[x]` | `P1-T4` | Bộ nội suy Ease-Out Cubic Animator (140ms mở / 120ms đóng, position-only) | `src-tauri/src/core/animator.rs`, `src-tauri/src/core/mod.rs` | Unit test pass cho `t=0`, `t=0.5`, `t=1.0`, vượt `duration`, không đổi `width`/`height` trong animation, nội suy đơn điệu. |
| `[x]` | `P1-T5` | Máy trạng thái 5 trạng thái `DrawerStateMachine` & Orchestrator Dock/Undock/Peek | `src-tauri/src/core/state_machine.rs`, `src-tauri/src/core/mod.rs` | Unit test với Mock Ports bao phủ đủ 5 trạng thái, Save-Before-Move, Focus Preservation, Fullscreen auto-pause, chống chồng chéo animation, UIPI, `EVENT_OBJECT_DESTROY` (coverage ≥ 75% logic state machine). |
| `[x]` | `P1-T6` | Lưu trữ Atomic JSON Crash Snapshot (Layer 5) | `src-tauri/src/storage/mod.rs`, `src-tauri/src/storage/snapshot.rs` | Implement `JsonSnapshotStore` (`write temp -> sync_all -> rename`); unit test CRUD, ghi đè nguyên tử, file chưa tồn tại pass qua `verify.ps1`. |
| `[x]` | `P1-T7` | Adapter Win32 Display Metrics, DPI v2 & Window Manager (Layer 4) | `src-tauri/src/os/mod.rs`, `src-tauri/src/os/display.rs`, `src-tauri/src/os/window_manager.rs` | Cô lập `unsafe` Win32 kèm `// SAFETY:`, DPI v2, `DWMWA_EXTENDED_FRAME_BOUNDS`, `WM_GETMINMAXINFO`, `DeferWindowPos` + `DwmFlush`, best-effort `DWMWA_CLOAK` + off-screen offset, UIPI handling, focus restore, `SHQueryUserNotificationState`. `clippy -D warnings` & `verify.ps1` pass. |
| `[ ]` | `P1-T8` | Global Lock-Free Peek Hold Hook & Event Channel (Layer 4) | `src-tauri/src/os/hooks.rs`, `src-tauri/src/os/mod.rs` | `WH_KEYBOARD_LL` nhẹ chỉ so khớp VK đã đăng ký, đẩy sự kiện non-blocking `try_send` (<0.1ms), không log phím (NFR-05), RAII `Drop` gọi `UnhookWindowsHookEx`; unit test cho hotkey matcher pass qua `verify.ps1`. |
| `[ ]` | `P1-T9` | Tiến trình Watchdog độc lập (`ued-watchdog`) & PoC Runner (`ued-poc`) | `src-tauri/src/bin/ued-watchdog.rs`, `src-tauri/src/bin/ued-poc.rs`, `src-tauri/Cargo.toml` | Watchdog chờ `WaitForSingleObject` theo parent PID, xác thực `HWND + PID + creation_time + exe_path`, khôi phục mọi cửa sổ về Safe Bounds ≤ 1.5s; PoC runner ghép đủ Core + Win32 + Watchdog + Peek Hold; `verify.ps1` pass sạch. |

**Điểm dừng cuối Phase 1:**
- Dừng báo cáo để mở phiên chat Reviewer độc lập (`Prompt 2` trong `docs/PROMPTS.md`).
- Người dùng kiểm thử thủ công trên Windows (Dock/Undock, Peek Hold, focus, animation, DPI/đa màn hình, `taskkill /F` test Watchdog).

---

## Phase 2: MVP v1.0 (SRS Mục 10 — Tuần 3–5)

| Trạng thái | Mã Task | Mô tả ngắn | Phạm vi file dự kiến (1–3 file) | Tiêu chí Pass/Fail đo được |
| :---: | :--- | :--- | :--- | :--- |
| `[ ]` | `P2-T1` | Tích hợp SQLite WAL 5 bảng + Migrations tuần tự (Layer 5) | `src-tauri/src/storage/db.rs`, `src-tauri/src/storage/migrations.rs`, `src-tauri/src/storage/mod.rs` | Unit test `:memory:` xác nhận đủ 5 bảng, `PRAGMA foreign_keys = ON`, `ON DELETE CASCADE`, ràng buộc CHECK SRS. |
| `[ ]` | `P2-T2` | Edge Hover Sensor (WH_MOUSE_LL lock-free) + Guard Zone 60px + Toggle/Esc | `src-tauri/src/os/mouse_hook.rs`, `src-tauri/src/core/state_machine.rs` | Unit test hover delay 0–1000ms, Guard Zone 60px, đóng khi blur/Esc. |
| `[ ]` | `P2-T3` | Khởi tạo Tauri v2 Shell, System Tray, Capabilities & IPC Commands/Events | `src-tauri/src/main.rs`, `src-tauri/src/ipc/mod.rs`, `src-tauri/capabilities/default.json` | Đủ commands (`dock_active_window`, `undock_window`, `list_profiles`, ...) trả `Result<T, AppError>`, events `ued://`, giải phóng WebView khi đóng Settings (NFR-02). |
| `[ ]` | `P2-T4` | Khởi tạo Frontend React 19 + TypeScript + Tailwind CSS & IPC Contract | `package.json`, `src/types/ipc.ts`, `src/services/ipc.ts` | `tsc --noEmit`, `lint`, `test`, `build` pass qua `verify.ps1`. |
| `[ ]` | `P2-T5` | Giao diện Edge Handle Overlay & Settings Dashboard (Light/Dark + Keyboard) | `src/components/EdgeHandle.tsx`, `src/components/SettingsDashboard.tsx`, `src/App.tsx` | Kiểm chứng `chrome_devtools`: 0 console errors, 0 outbound network requests, chụp ảnh Light/Dark pass. |
| `[ ]` | `P2-T6` | Đóng gói WiX (.msi) / NSIS (.exe) & Rolling Log 5MB | `src-tauri/tauri.conf.json`, `src-tauri/src/logging.rs` | Cấu hình đóng gói sạch, rolling log tối đa 5MB (`INFO/WARN/ERROR`), bộ cài < 15MB. |

---

## Phase 3: Release v1.1 — Power User (SRS Mục 10 — Tuần 6–8)

| Trạng thái | Mã Task | Mô tả ngắn | Phạm vi file dự kiến (1–3 file) | Tiêu chí Pass/Fail đo được |
| :---: | :--- | :--- | :--- | :--- |
| `[ ]` | `P3-T1` | Xếp chồng đa ứng dụng trong ngăn kéo (tối đa 5 app/cạnh, FR-002) | `src-tauri/src/core/drawer_stack.rs`, `src-tauri/src/core/state_machine.rs` | Unit test giới hạn 5 app/cạnh, xoay vòng app đang hiển thị. |
| `[ ]` | `P3-T2` | Workspace Profiles tự nhận diện app đang mở (FR-011) | `src-tauri/src/core/profiles.rs`, `src-tauri/src/ipc/profiles.rs` | Unit test chuyển Profile khớp `exe_name` + `window_class`. |
| `[ ]` | `P3-T3` | Chế độ Pin & kéo giãn chiều rộng 30%–85% lưu tức thời (FR-007) | `src-tauri/src/core/layout.rs`, `src/components/DrawerResizeHandle.tsx` | Unit test clamp 30–85% & lưu SQLite tức thời. |
| `[ ]` | `P3-T4` | Lớp nền mờ Acrylic/Mica tùy biến (FR-010) | `src-tauri/src/os/backdrop.rs`, `src/components/AppearanceSettings.tsx` | Không cướp focus (`WS_EX_NOACTIVATE`), tắt/bật theo `APP_SETTINGS`. |

---

## Nhật ký tắc nghẽn / Blocker & Dependency bổ sung

- **Phase 1 Dependencies chuẩn trong `src-tauri/Cargo.toml`:** `serde`, `serde_json`, `thiserror`, `windows` (chính chủ Microsoft theo SRS Mục 9.2). Không thêm dependency nặng ngoài stack.
