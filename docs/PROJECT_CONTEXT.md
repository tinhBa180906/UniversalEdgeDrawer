# Project Context — Universal Edge Drawer (UED)

> **Tài liệu ngữ cảnh nhanh cho AI Agent.** Mọi quy tắc dưới đây rút gọn từ `docs/SRS.md` (v1.0). Khi có mâu thuẫn, `docs/SRS.md` là nguồn sự thật cao nhất.

## 1. Tổng quan, Bài toán & Non-Goals

- **Bài toán:** Chia đôi màn hình 50/50 trên laptop (13–15.6 inch) làm cả app chính (IDE, Word, Figma) lẫn app phụ (YouTube, Docs, Slack) đều quá nhỏ và vỡ bố cục.
- **Giải pháp cốt lõi:** App chính giữ **100% diện tích màn hình**. App phụ bất kỳ (Win32, Electron, Chromium, JetBrains, UWP) được gắn (dock) vào cạnh Trái hoặc Phải, trượt ra phủ **55–65% chiều rộng** (kéo giãn 30–85%) khi chạm mép chuột (*Edge Hover*) hoặc nhấn giữ phím tắt (*Peek Hold*), thả ra là cất gọn và trả focus ngay về app chính.
- **Nền tảng mục tiêu:** Windows 10 (21H2+) và Windows 11 (x64 / ARM64).
- **Non-Goals (KHÔNG làm ở MVP v1.0):**
  - Không hỗ trợ macOS / Linux.
  - Không làm đăng nhập tài khoản, đồng bộ Cloud hay gửi telemetry.
  - Không nhúng trình duyệt web riêng (chỉ điều phối cửa sổ OS gốc).
  - Không làm Tiling Window Manager chia lưới phức tạp (như i3/Komorebi).
  - Không hỗ trợ ngăn kéo cạnh Trên/Dưới (chỉ Trái/Phải).

## 2. Tech Stack & Ràng buộc cứng (NFR)

| Thành phần | Công nghệ bắt buộc |
| :--- | :--- |
| Core Engine & OS Layer | **Rust** + `windows-rs` |
| Desktop Shell & IPC | **Tauri v2** (WebView2) |
| Settings UI & Overlay | **React 19** + **TypeScript** + **Tailwind CSS** |
| Local Persistence | **SQLite** (`rusqlite` / `sqlx`, WAL mode) + JSON atomic snapshot |
| Packaging | **WiX (.msi)** / **NSIS (.exe)** |

**Ràng buộc cứng (vi phạm coi như lỗi nghiêm trọng):**
- **Độ trễ & mượt (NFR-01):** Trigger → frame đầu tiên **< 16 ms**; hoạt ảnh trượt **≥ 60 FPS** (hỗ trợ 120Hz/144Hz), Ease-Out Cubic (mở 140ms, đóng 120ms).
- **Tài nguyên nền (NFR-02):** Idle **< 35 MB RAM** (phải hủy/giải phóng WebView Settings khi đóng), **< 0.5% CPU**, bộ cài **< 15 MB**.
- **An toàn phục hồi (NFR-03):** Khôi phục **100%** cửa sổ đang dock trong **≤ 1.5 giây** khi app thoát hoặc bị `taskkill /F`.
- **Quyền riêng tư (NFR-05):** **100% Local-First**, 0 outbound network packets; low-level keyboard hook **tuyệt đối không đọc/ghi nội dung phím gõ**, chỉ so khớp Virtual-Key Code đã đăng ký rồi chuyển tiếp ngay.
- **Chất lượng code (NFR-07):** Unit test coverage **≥ 75%** cho Core State Machine; rolling log cục bộ tối đa 5 MB (`INFO/WARN/ERROR`).

## 3. Kiến trúc 5 lớp & Ranh giới phụ thuộc

```mermaid
flowchart TB
    L1["Layer 1: Presentation UI - React 19 / Edge Handle / Tray"] --> L2["Layer 2: IPC Bridge - Tauri v2 Commands & Events"]
    L2 --> L3["Layer 3: Core Orchestration Engine - Rust State Machine / Animator / Watchdog"]
    L3 --> L4["Layer 4: OS Integration Adapter - Win32 / DWM Traits"]
    L3 --> L5["Layer 5: Local Persistence - SQLite WAL & JSON Snapshot"]
```

**Luật phụ thuộc bắt buộc:**
- **Chỉ phụ thuộc một chiều từ trên xuống** (UI → IPC → Core → OS Adapter / Persistence).
- **CẤM:**
  - Layer 1 (React/TS) không bao giờ xử lý tọa độ Win32 trực tiếp hay truy cập SQLite trực tiếp.
  - Layer 3 (Core State Machine, tính toán tọa độ, nội suy animation) **không gọi thẳng hàm unsafe Win32** — phải đi qua Rust trait (ví dụ `WindowManagerPort`, `DisplayPort`, `SnapshotStore`) để chạy `cargo test` thuần mà không cần GUI/chuột thật.
  - Layer 4 (OS Hook callback) **không chạy logic nặng hoặc gọi I/O/SQLite** trong callback; chỉ đẩy sự kiện vào lock-free MPSC channel rồi trả `CallNextHookEx` ngay (< 0.1ms).

## 4. Lược đồ dữ liệu (SQLite) & Hợp đồng IPC

**5 bảng SQLite (WAL mode, bật `PRAGMA foreign_keys = ON`):**
1. `WORKSPACE_PROFILES (id PK, name UNIQUE, is_active, created_at)` — tại một thời điểm chỉ tối đa 1 profile có `is_active = 1`.
2. `DOCKED_APPS (id PK, profile_id FK CASCADE, exe_name, window_class, edge_side ['LEFT'|'RIGHT'], width_percent [30..85, default 60], sort_order)` — tối đa **5 app/cạnh** (FR-002).
3. `TRIGGER_RULES (id PK, profile_id FK CASCADE, trigger_type ['HOTKEY'|'EDGE_HOVER'], hotkey_combo, hover_delay_ms [0..1000, default 120], peek_mode)`.
4. `WINDOW_SNAPSHOTS (id PK, docked_app_id FK UNIQUE, hwnd_hex, exe_path, orig_x, orig_y, orig_w, orig_h, saved_at)` — bắt buộc ghi trước khi di chuyển cửa sổ lần đầu.
5. `APP_SETTINGS (key PK, value, updated_at)` — lưu `theme`, `acrylic_enabled`, `exclusions_json`, cấu hình khởi động.

**Quy ước Migration & Crash Snapshot:**
- Mọi thay đổi schema đi qua migration có số phiên bản tuần tự, idempotent.
- Song song với `WINDOW_SNAPSHOTS` trong SQLite, ghi atomic JSON snapshot (`write temp → fsync → rename`) ra file cục bộ để tiến trình Watchdog độc lập đọc được tức thì kể cả khi tiến trình chính bị kill đột ngột.

**Hợp đồng IPC (Rust ↔ TypeScript):**
- Toàn bộ payload command/event dùng `#[derive(Serialize, Deserialize)]` với `#[serde(rename_all = "camelCase")]` khớp 1:1 với TypeScript interface trong `src/types/ipc.ts`.
- Commands đặt tên động từ rõ ràng: `dock_active_window`, `undock_window`, `list_profiles`, `switch_profile`, `update_trigger_rule`, `get_app_settings`, `update_app_settings`.
- Events đặt tên theo tiền tố `ued://`: `ued://drawer-state-changed`, `ued://docked-apps-updated`, `ued://uipi-warning`.
- Mọi command trả về `Result<T, AppError>` với mã lỗi có cấu trúc (không trả string tự do, không `unwrap()` trong handler IPC).

## 5. Hành vi Windows nhạy cảm & Invariants (KHÔNG ĐƯỢC PHÁ VỠ)

1. **Save-Before-Move Invariant:** Tuyệt đối không di chuyển/ẩn bất kỳ `HWND` nào trước khi lưu xong tọa độ gốc `(orig_x, orig_y, orig_w, orig_h)` vào `WINDOW_SNAPSHOTS` + JSON snapshot.
2. **Focus Preservation:** Khi mở ở chế độ *Peek Hold* và thả phím, **bắt buộc** trả keyboard focus về đúng `HWND` của ứng dụng chính đã lưu trước khi trượt mở.
3. **Edge Guard Zone (FR-008):** Loại trừ **60px ở góc trên và góc dưới** của cạnh Trái/Phải khỏi cảm biến Edge Hover để không đụng nút đóng `X` và Taskbar/System Tray.
4. **Drop Shadow Compensation (RISK-04):** Luôn tính khung nhìn thực qua `DwmGetWindowAttribute(..., DWMWA_EXTENDED_FRAME_BOUNDS)` thay vì chỉ tin `GetWindowRect` (tránh hở khe 7–8px trên cửa sổ Electron/UWP).
5. **Không dùng `ShowWindow(SW_HIDE)` cho cửa sổ đang phát media:** Dùng dịch chuyển tọa độ kết hợp `DWMWA_CLOAK` để video/âm thanh YouTube không bị ngắt đột ngột.
6. **Min-Track Size Compliance:** Đọc giới hạn `WM_GETMINMAXINFO`; chiều rộng ngăn kéo thực tế luôn là `max(configured_width, min_track_width)` để không làm vỡ layout app khó tính.
7. **Per-Monitor DPI & Safe Bounds:** Tiến trình khai báo `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2`. Khi nhận `WM_DISPLAYCHANGE` (rút màn hình phụ) hoặc khi khôi phục, phải ép tọa độ nằm gọn trong vùng làm việc hợp lệ của màn hình còn tồn tại.
8. **Fullscreen / Game Auto-Pause (FR-012):** Kiểm tra `SHQueryUserNotificationState` và danh sách loại trừ trước khi kích hoạt bất kỳ trigger nào.
9. **State Machine 5 trạng thái chặt chẽ:** `IDLE → VALIDATING → ANIMATING_OPEN → OPEN (PEEK | TOGGLE | PINNED) → ANIMATING_CLOSE → IDLE`. Cấm chồng chéo 2 animation trên cùng một ngăn kéo.

## 6. Cấu trúc thư mục dự kiến & Quy ước Code

```text
src/                              # React 19 + TS + Tailwind (Layer 1)
├── components/                   # Settings UI & Edge Handle components
├── hooks/                        # Tauri event listeners
├── services/ipc.ts               # Wrapper gọi Tauri invoke có kiểu mạnh
└── types/ipc.ts                  # Contract khớp 1:1 với Rust DTO

src-tauri/
├── src/
│   ├── main.rs / lib.rs          # Bootstrap Tauri, tray, capabilities
│   ├── ipc/                      # Layer 2: Tauri commands & DTOs
│   ├── core/                     # Layer 3: PURE RUST (0 Win32 unsafe)
│   │   ├── state_machine.rs      # DrawerStateMachine + unit tests
│   │   ├── layout.rs             # Tính rect, Guard Zone, DPI, Safe Bounds
│   │   ├── animator.rs           # Nội suy Ease-Out Cubic
│   │   └── ports.rs              # Traits trừu tượng hóa OS & DB
│   ├── os/                       # Layer 4: Win32/DWM adapters (windows-rs)
│   │   ├── window_manager.rs     # DeferWindowPos, DWM cloak/bounds/acrylic
│   │   ├── hooks.rs              # Lock-free mouse/keyboard/focus hooks
│   │   └── display.rs            # Multi-monitor & DPI metrics
│   └── storage/                  # Layer 5: SQLite WAL + JSON snapshot
└── watchdog/                     # Binary/tiến trình phụ siêu nhẹ tự khôi phục
```

- **Quy ước test:** Toàn bộ logic trong `src-tauri/src/core/` phải chạy được bằng `cargo test` trên mọi máy mà không cần cửa sổ thật; các hàm `unsafe` Win32 gom cô lập trong `src-tauri/src/os/` với comment `// SAFETY: ...` giải thích bất biến bộ nhớ và vòng đời handle.

## 7. Rủi ro kỹ thuật & Edge Case cần cảnh giác

- **UIPI (`ERROR_ACCESS_DENIED`):** Cửa sổ chạy quyền Admin không thể bị di chuyển bởi app quyền User → bắt lỗi tường minh, không crash, phát event `ued://uipi-warning`.
- **Anti-Virus / Anti-Cheat False Positive:** Ưu tiên `RegisterHotKey` / Raw Input (`WM_INPUT`) cho Toggle; chỉ dùng `WH_KEYBOARD_LL` nhẹ cho Peek Hold và tuyệt đối không ghi log phím.
- **Mouse Lag (`LowLevelHooksTimeout` ~300ms):** Hook callback phải trả về dưới 0.1ms; cấm mọi mutex blocking hoặc lời gọi Win32 chậm bên trong callback.
- **Orphan Window / App đóng bất ngờ:** Lắng nghe `EVENT_OBJECT_DESTROY` để tự dọn slot khi user tự tắt app đang dock; Watchdog tự khôi phục toàn bộ `HWND` khi tiến trình chính mất kết nối.
- **SQLite Busy Lock:** Luôn bật WAL mode và đặt `busy_timeout` (ví dụ 3000ms), gom thao tác ghi vào transaction ngắn.

## 8. Từ điển thuật ngữ (Glossary)

| Thuật ngữ | Định nghĩa thống nhất trong Code / DB / UI |
| :--- | :--- |
| **Dock / Undock** | Gắn cửa sổ ứng dụng phụ vào cạnh màn hình / trả về tọa độ gốc ban đầu. |
| **Drawer** | Ngăn kéo trượt chứa tối đa 5 ứng dụng gắn ở cạnh Trái (`LEFT`) hoặc Phải (`RIGHT`). |
| **Edge Handle** | Thanh chỉ báo mảnh (3–8px) hiển thị dọc cạnh màn hình khi ngăn kéo đang đóng. |
| **Edge Guard Zone** | Vùng đệm 60px ở góc trên và góc dưới cạnh màn hình nhằm chặn kích hoạt nhầm. |
| **Peek (Peek Hold)** | Chế độ nhấn giữ phím tắt để liếc nhanh ngăn kéo, thả phím là tự đóng và trả focus. |
| **Toggle / Hover** | Chế độ mở ngăn kéo để thao tác dài; đóng khi mất focus, click ra ngoài hoặc nhấn `Esc`. |
| **Pinned** | Trạng thái ghim cố định ngăn kéo, không tự thu vào khi mất focus. |
| **Window Snapshot** | Bản ghi tọa độ, kích thước và `HWND` gốc trước khi dock dùng để Undock hoặc Crash Recovery. |
| **Cloaking (`DWMWA_CLOAK`)** | Ẩn hiển thị cửa sổ ở tầng DWM mà không làm dừng tiến trình/video nền như `SW_HIDE`. |
| **Watchdog** | Tiến trình giám sát độc lập phát hiện crash của tiến trình chính để khôi phục toàn bộ cửa sổ. |
