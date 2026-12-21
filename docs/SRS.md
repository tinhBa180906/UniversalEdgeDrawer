# TÀI LIỆU ĐẶC TẢ YÊU CẦU PHẦN MỀM (SRS)
## Dự án: Universal Edge Drawer (UED)

## 1. Kiểm soát tài liệu (Document Control)

| Thuộc tính | Chi tiết |
| :--- | :--- |
| **Mã tài liệu** | SRS-UED-2026-001 |
| **Tên dự án** | Universal Edge Drawer — Desktop Window Orchestrator |
| **Phiên bản** | 1.0 (Baseline — MVP Specification) |
| **Ngày ban hành** | 21/12/2026 |
| **Người lập** | Senior Business Analyst |
| **Nền tảng mục tiêu** | Windows 10 (21H2 trở lên) và Windows 11 (x64 / ARM64) |
| **Trạng thái** | Ready for Architecture & Engineering Review |

---

## 2. Tổng quan nghiệp vụ & Phạm vi dự án (Business Context & Scope)

### 2.1. Bài toán nghiệp vụ (Problem Statement)
Người dùng laptop (màn hình 13–15.6 inch) thường xuyên phải làm việc song song với hai ứng dụng (ví dụ: IDE + YouTube/Tài liệu API, Word + PDF, Figma + Slack). Phương pháp chia đôi màn hình truyền thống (50/50 Snap) tạo ra hai điểm nghẽn nghiêm trọng:
1. **Suy giảm không gian làm việc chính:** IDE hoặc trình soạn thảo bị thu hẹp một nửa, gây vỡ thanh công cụ, rớt dòng code và tăng thao tác cuộn ngang.
2. **Suy giảm khả năng đọc của ứng dụng phụ:** Khung video hướng dẫn hoặc tài liệu bị thu nhỏ quá mức, buộc người dùng phải liên tục `Alt + Tab` làm gián đoạn dòng tập trung (context switching).

### 2.2. Mục tiêu nghiệp vụ & Chỉ số đo lường thành công (Business Objectives & KPIs)
* **BO-01 (Tối đa hóa diện tích hiển thị):** Cho phép ứng dụng chính duy trì **100% diện tích màn hình** trong khi ứng dụng phụ vẫn truy cập tức thời dưới dạng ngăn kéo trượt cạnh màn hình (chiếm 55–65% chiều rộng khi mở).
* **BO-02 (Tính phổ quát tuyệt đối):** Hoạt động ở tầng quản lý cửa sổ hệ điều hành, tương thích với tối thiểu **95% ứng dụng desktop phổ biến** (Win32, Electron, Chromium, JetBrains, UWP) mà không yêu cầu cài plugin riêng cho từng app.
* **BO-03 (An toàn cửa sổ tuyệt đối):** Tỷ lệ khôi phục thành công vị trí và kích thước gốc của cửa sổ bị gắn (dock) khi người dùng tắt ứng dụng hoặc hệ thống gặp sự cố đạt **100%** (không xảy ra lỗi cửa sổ kẹt ngoài màn hình — off-screen orphan window).

### 2.3. Phân định phạm vi (Scope Definition)

| Trong phạm vi MVP (v1.0 — In-Scope) | Ngoài phạm vi MVP (Out-of-Scope — Phase 2+) |
| :--- | :--- |
| Gắn (Dock) và gỡ (Undock) bất kỳ cửa sổ hợp lệ nào vào cạnh trái hoặc cạnh phải màn hình | Hỗ trợ hệ điều hành macOS và Linux (Wayland/X11) |
| Kích hoạt trượt mở bằng hất chuột chạm cạnh (Edge Hover) hoặc nhấn giữ phím tắt (Peek Hold / Toggle) | Đồng bộ hóa cấu hình Workspace lên Cloud / Đăng nhập tài khoản |
| Hỗ trợ nhiều ứng dụng xếp chồng (Stack/Tab) trong cùng một ngăn kéo | Tích hợp trình duyệt web nhúng riêng (chỉ quản lý cửa sổ OS gốc) |
| Quản lý hồ sơ không gian làm việc (Workspace Profiles) và danh sách loại trừ (Game/Fullscreen) | Chia lưới phức tạp dạng Tiling Window Manager (như i3/Komorebi) |
| Cơ chế Watchdog tự động khôi phục cửa sổ khi ứng dụng đóng đột ngột | Hỗ trợ cạnh trên/dưới màn hình (Top/Bottom Drawer) |

### 2.4. Đối tượng người dùng mục tiêu (User Personas)
* **Lập trình viên / Sinh viên CNTT:** Mở toàn màn hình VS Code / IntelliJ IDEA, cất trình duyệt (YouTube, Docs, AI Chat) vào cạnh phải để liếc nhanh bằng phím giữ.
* **Nhân sự văn phòng / Phân tích dữ liệu:** Mở toàn màn hình Excel / PowerPoint, gắn cửa sổ PDF tham chiếu, Zalo hoặc Slack vào cạnh màn hình để đối chiếu nhanh.
* **Nhà thiết kế (UI/UX, Video Editor):** Mở toàn màn hình Figma / Premiere, gắn bảng brief khách hàng hoặc thư mục tài nguyên ở cạnh trái.

---

## 3. Sơ đồ ngữ cảnh hệ thống (System Context Diagram)

Sơ đồ xác định ranh giới giữa hệ thống lõi **Universal Edge Drawer** với 4 tác nhân và hệ thống bên ngoài theo chuẩn C4 Level 1.

| Thực thể bên ngoài | Loại | Luồng dữ liệu vào hệ thống (Input) | Luồng dữ liệu ra từ hệ thống (Output) |
| :--- | :--- | :--- | :--- |
| **End User** | Human Actor | Phím tắt toàn cục (Peek/Toggle), cử chỉ rê chuột chạm cạnh, cấu hình Profile & Settings | Giao diện trượt ngăn kéo, thanh chỉ báo cạnh (Edge Handle), khay hệ thống (System Tray) |
| **Windows OS (Win32 & DWM)** | External System | Sự kiện đổi tiêu điểm (`WinEvent`), tọa độ chuột/phím (`WH_MOUSE_LL`, `WH_KEYBOARD_LL`), thông số đa màn hình & DPI | Lệnh thay đổi tọa độ/kích thước `HWND`, gán cờ `WS_EX_TOPMOST`, hiệu ứng làm mờ nền Acrylic/Mica |
| **Target Applications** | External System | Trạng thái cửa sổ (`RECT`, Minimized/Maximized), thông tin tiến trình (`exe_name`, `window_class`) | Tọa độ vị trí mới, kích thước ngăn kéo, lệnh khôi phục trạng thái ban đầu |
| **Local Storage (SQLite & JSON)** | Persistence | Tải cấu hình hệ thống, danh sách Profile, quy tắc Trigger, bản sao lưu trạng thái (Crash Snapshot) | Lưu thay đổi Profile, ghi nguyên tử (atomic write) Snapshot trước khi can thiệp cửa sổ |

```mermaid
flowchart LR
    User([End User])
    OS[Windows OS - Win32 & DWM]
    Apps[Target Applications - IDE, Browser, Docs]
    DB[(Local Storage - SQLite & JSON)]
    UED[[Universal Edge Drawer System]]

    User -->|Hotkeys, Edge Hover, Settings| UED
    UED -->|Slide-Out Overlay UI, Visual Handle| User

    UED -->|HWND Manipulation, Hooks, Acrylic Blur| OS
    OS -->|Focus Events, Monitor Metrics, Input Events| UED

    UED -->|Resize, Reposition, Z-Order Topmost| Apps
    Apps -->|Window State, Process Info| UED

    UED -->|Save Profiles, Rules, Crash Snapshots| DB
    DB -->|Load Config & Workspaces| UED
```

---

## 4. Sơ đồ ca sử dụng & Đặc tả Use Case (Use Case Diagram & Specifications)

### 4.1. Danh mục Use Case

| Mã UC | Tên Use Case | Tác nhân chính | Quan hệ UML | Mức độ ưu tiên |
| :--- | :--- | :--- | :--- | :--- |
| **UC-01** | Dock & Undock Any App | End User | `<<include>>` Save Window Snapshot | Must Have |
| **UC-02** | Trigger Peek (Hold Hotkey) | End User | `<<extend>>` Apply Acrylic Backdrop | Must Have |
| **UC-03** | Slide-Out via Edge Hover | End User | `<<extend>>` Apply Acrylic Backdrop | Must Have |
| **UC-04** | Pin & Resize Drawer | End User | — | Should Have |
| **UC-05** | Manage Workspace Profiles | End User | — | Should Have |
| **UC-06** | Configure Hotkeys & Exclusions | End User | — | Must Have |
| **UC-07** | Capture Global Input & Focus | Windows OS | — | Must Have |
| **UC-08** | Apply Win32 Slide Animation | Windows OS | — | Must Have |
| **UC-09** | Auto-Restore Windows on Exit/Crash | Windows OS | — | Must Have |

```mermaid
flowchart LR
    User((End User))
    OS((Windows OS))

    subgraph UED[Universal Edge Drawer]
        UC1(Dock & Undock Any App)
        UC1a(Save Window Snapshot)
        UC2(Trigger Peek - Hold Hotkey)
        UC2a(Apply Acrylic Backdrop)
        UC3(Slide-Out via Edge Hover)
        UC4(Pin & Resize Drawer)
        UC5(Manage Workspace Profiles)
        UC6(Configure Hotkeys & Exclusions)
        UC7(Capture Global Input & Focus)
        UC8(Apply Win32 Slide Animation)
        UC9(Auto-Restore Windows on Exit)
    end

    User --- UC1
    User --- UC2
    User --- UC3
    User --- UC4
    User --- UC5
    User --- UC6

    UC1 -. include .-> UC1a
    UC2 -. extend .-> UC2a

    UC7 --- OS
    UC8 --- OS
    UC9 --- OS
```

### 4.2. Đặc tả chi tiết các Use Case trọng yếu

#### UC-01: Dock & Undock Any App (Gắn và gỡ ứng dụng bất kỳ)
* **Tác nhân:** End User (kích hoạt), Windows OS (thực thi).
* **Tiền điều kiện (Pre-conditions):** Universal Edge Drawer đang chạy nền; tồn tại ít nhất một cửa sổ ứng dụng tiêu chuẩn đang mở (không phải cửa sổ hệ thống như Taskbar/Desktop).
* **Luồng chính (Main Flow):**
  1. Người dùng nhấn phím tắt gắn nhanh (mặc định `Win + Alt + Right` hoặc `Left`) khi đang focus vào ứng dụng phụ, hoặc kéo cửa sổ ứng dụng phụ thả vào vùng cảm ứng cạnh màn hình.
  2. Hệ thống truy vấn mã định danh `HWND`, đường dẫn `exe_path`, lớp cửa sổ `window_class` và tọa độ gốc (`orig_x, orig_y, orig_w, orig_h`).
  3. Hệ thống thực thi **Save Window Snapshot** (`<<include>>`): ghi ngay tọa độ gốc vào bảng `WINDOW_SNAPSHOTS` trong SQLite và tệp sao lưu JSON dự phòng.
  4. Hệ thống chuẩn hóa kích thước cửa sổ theo tỷ lệ cấu hình (mặc định 60% chiều rộng, 92% chiều cao vùng làm việc), trượt ẩn cửa sổ ra sát ngoài mép màn hình và hiển thị thanh chỉ báo mỏng (Edge Handle, độ rộng 4–6px) tại cạnh tương ứng.
  5. Hệ thống trả tiêu điểm (focus) về ứng dụng chính đang mở toàn màn hình trước đó.
* **Luồng thay thế (Alternative Flow — Undock):** Người dùng nhấn lại phím tắt gỡ hoặc chọn *Undock* từ thanh Handle / System Tray → Hệ thống đọc `WINDOW_SNAPSHOTS`, di chuyển cửa sổ về đúng tọa độ gốc, gỡ cờ `WS_EX_TOPMOST` và xóa bản ghi snapshot.
* **Luồng ngoại lệ (Exception Flow):**
  * **E1 (Ứng dụng chạy quyền Administrator / UAC):** Nếu Universal Edge Drawer chạy ở quyền thường và không thể di chuyển cửa sổ nâng quyền do cơ chế UIPI của Windows, hệ thống hiển thị thông báo Toast hướng dẫn bật chế độ *Run as Administrator* hoặc bỏ qua cửa sổ đó.
  * **E2 (Ứng dụng bị người dùng đóng đột ngột khi đang Dock):** Sự kiện `EVENT_OBJECT_DESTROY` từ Windows được bắt → Hệ thống tự động dọn dẹp slot trong ngăn kéo và ẩn Edge Handle nếu ngăn kéo trống.
* **Hậu điều kiện (Post-conditions):** Cửa sổ nằm an toàn trong trạng thái Docked; bản sao lưu khôi phục đã được lưu bền vững.

#### UC-02: Trigger Peek — Hold Hotkey (Liếc nhanh bằng giữ phím tắt)
* **Tác nhân:** End User.
* **Tiền điều kiện:** Có ít nhất một ứng dụng đang được Dock vào ngăn kéo; ứng dụng đang chạy ở tiền cảnh không nằm trong danh sách loại trừ (Fullscreen Game / Exclusion List).
* **Luồng chính:**
  1. Người dùng nhấn và giữ phím tắt Peek (ví dụ: giữ `Alt + Space` hoặc `CapsLock` theo cấu hình).
  2. Hệ thống ghi nhận `HWND` của ứng dụng chính đang focus.
  3. Hệ thống gắn cờ `WS_EX_TOPMOST`, bật lớp nền làm mờ Acrylic phía sau khung ngăn kéo (nếu tùy chọn được bật) và chạy hoạt ảnh trượt cửa sổ ngăn kéo vào màn hình trong thời gian 140ms (đường cong Ease-Out Cubic).
  4. Người dùng quan sát tài liệu/video (và có thể cuộn chuột nếu cần).
  5. Ngay khi người dùng thả phím tắt Peek, hệ thống chạy hoạt ảnh trượt ẩn ngăn kéo về cạnh màn hình trong 120ms và khôi phục ngay tiêu điểm bàn phím về đúng ứng dụng chính ở bước 2.
* **Luồng thay thế (Chuyển sang ghim cố định):** Trong lúc đang giữ phím Peek, nếu người dùng nhấn thêm phím `P` (hoặc click biểu tượng Pin trên viền Drawer), ngăn kéo chuyển sang trạng thái **Pinned** và giữ mở ngay cả khi thả phím Peek.

#### UC-09: Auto-Restore Windows on Exit / Crash (Tự động khôi phục cửa sổ)
* **Tác nhân:** Windows OS / Watchdog Process.
* **Luồng chính:**
  1. Khi ứng dụng đóng bình thường (`WM_CLOSE` / Exit từ Tray) hoặc tiến trình chính bị dừng đột ngột (crash / End Task), tiến trình giám sát nhẹ (Watchdog) phát hiện tiến trình chính không còn phản hồi.
  2. Watchdog đọc tệp snapshot gần nhất, duyệt từng `HWND` còn tồn tại trên hệ điều hành.
  3. Gọi `SetWindowPos` đưa toàn bộ cửa sổ bị ẩn ngoài mép màn hình quay về tọa độ gốc hợp lệ trong vùng nhìn thấy của màn hình chính, gỡ cờ `Topmost`.
  4. Ghi log sự cố và tự kết thúc tiến trình Watchdog.

---

## 5. Yêu cầu chức năng chi tiết (Functional Requirements)

Mọi yêu cầu được phân loại theo chuẩn **MoSCoW** (*Must Have, Should Have, Could Have*) và kèm tiêu chí nghiệm thu (**Acceptance Criteria**).

### Module A: Quản lý gắn & điều phối cửa sổ (Core Window Docking)

| Mã FR | Tên yêu cầu | Mô tả chi tiết | Ưu tiên | Tiêu chí nghiệm thu (Acceptance Criteria) |
| :--- | :--- | :--- | :--- | :--- |
| **FR-001** | Gắn cửa sổ bằng phím tắt & kéo thả | Cho phép gắn bất kỳ cửa sổ ứng dụng tiêu chuẩn nào vào cạnh Trái hoặc Phải bằng tổ hợp phím hoặc kéo chuột chạm vùng cảm ứng cạnh. | Must Have | **Given** cửa sổ Chrome đang mở, **When** người dùng nhấn `Win + Alt + Right`, **Then** Chrome thu gọn vào cạnh phải trong dưới 200ms và xuất hiện Edge Handle. |
| **FR-002** | Xếp chồng đa ứng dụng trong ngăn kéo | Hỗ trợ gắn tối đa 5 ứng dụng vào cùng một cạnh; cho phép chuyển nhanh giữa các ứng dụng trong ngăn kéo qua dải icon thu nhỏ hoặc phím tắt xoay vòng. | Should Have | **Given** YouTube và Notion cùng gắn ở cạnh phải, **When** mở ngăn kéo và chọn icon Notion, **Then** Notion hiển thị ngay trên cùng của ngăn kéo mà không ảnh hưởng app chính. |
| **FR-003** | Khôi phục trạng thái cửa sổ (Undock) | Trả cửa sổ về đúng vị trí, kích thước và trạng thái (Normal/Maximized) như trước khi gắn. | Must Have | **Given** cửa sổ đang Docked, **When** người dùng chọn Undock, **Then** cửa sổ quay về đúng tọa độ `(orig_x, orig_y, orig_w, orig_h)` đã lưu sai số 0px. |
| **FR-004** | Chống kẹt cửa sổ ngoài màn hình (Safe Bounds) | Tự động kiểm tra độ phân giải màn hình hiện tại (ví dụ sau khi rút màn hình rời) để đảm bảo cửa sổ khi khôi phục luôn nằm trong vùng nhìn thấy. | Must Have | **Given** người dùng rút màn hình phụ khi app đang Docked ở màn hình phụ, **When** OS gửi `WM_DISPLAYCHANGE`, **Then** hệ thống tự chuyển app về cạnh màn hình chính. |

### Module B: Cơ chế kích hoạt & Liếc nhanh (Trigger & Peek Engine)

| Mã FR | Tên yêu cầu | Mô tả chi tiết | Ưu tiên | Tiêu chí nghiệm thu (Acceptance Criteria) |
| :--- | :--- | :--- | :--- | :--- |
| **FR-005** | Chế độ liếc nhanh (Peek Hold Mode) | Nhấn giữ phím tắt để trượt mở ngăn kéo; thả phím ra là ngăn kéo tự đóng ngay và trả focus bàn phím về ứng dụng chính. | Must Have | **Given** người dùng đang gõ code trong IDE, **When** giữ phím Peek 2 giây rồi thả, **Then** ngăn kéo mở rồi đóng mượt mà và con trỏ gõ chữ vẫn nằm nguyên trong IDE. |
| **FR-006** | Chế độ bật/tắt (Toggle & Edge Hover) | Hất con trỏ chuột chạm mép màn hình (giữ trong `hover_delay_ms`, mặc định 120ms) hoặc bấm nhanh phím Toggle để mở ngăn kéo cho phép tương tác lâu dài (click, gõ, cuộn). Tự đóng khi click ra ngoài vùng ngăn kéo hoặc nhấn `Esc`. | Must Have | **Given** Edge Hover bật với delay 120ms, **When** chuột chạm rìa phải 120ms, **Then** ngăn kéo trượt ra; **When** người dùng click vào vùng IDE bên trái, **Then** ngăn kéo tự trượt cất. |
| **FR-007** | Ghim cố định & kéo giãn chiều rộng | Cho phép người dùng ghim (Pin) ngăn kéo để không tự ẩn khi mất focus, đồng thời kéo mép trong của ngăn kéo để chỉnh tỷ lệ chiều rộng từ 30% đến 85%. | Should Have | **Given** ngăn kéo đang mở, **When** kéo cạnh trong từ 60% sang 70%, **Then** kích thước được lưu tức thời vào cấu hình ứng dụng đó trong SQLite. |
| **FR-008** | Vùng chống chạm nhầm (Edge Guard Zone) | Loại trừ vùng 60px ở góc trên và góc dưới cạnh màn hình khỏi cảm biến Edge Hover để không xung đột với nút đóng `X` của app hoặc thanh Taskbar/System Tray. | Must Have | **When** người dùng rê chuột lên góc trên-phải để nhấn nút đóng cửa sổ, **Then** ngăn kéo không bị kích hoạt mở nhầm. |

### Module C: Giao diện phủ & Tối ưu thị giác (Visual Overlay & UX)

| Mã FR | Tên yêu cầu | Mô tả chi tiết | Ưu tiên | Tiêu chí nghiệm thu (Acceptance Criteria) |
| :--- | :--- | :--- | :--- | :--- |
| **FR-009** | Thanh chỉ báo cạnh tinh giản (Edge Handle) | Hiển thị thanh mảnh bán trong suốt (chiều rộng tùy chỉnh 3–8px) ở cạnh màn hình có ứng dụng đang Dock, tự đổi màu theo chủ đề Light/Dark của Windows. | Must Have | **Given** có app ở cạnh phải, **When** ngăn kéo đóng, **Then** chỉ báo Edge Handle hiển thị rõ ràng, không cản trở click nút thanh cuộn (scrollbar) của app chính. |
| **FR-010** | Hiệu ứng trượt 60fps & Lớp nền mờ (Acrylic/Mica) | Hoạt ảnh trượt dùng hàm giảm tốc (Ease-Out Cubic); tùy chọn hiển thị lớp phủ làm mờ nhẹ (Dim/Acrylic) phía sau ngăn kéo để tạo chiều sâu thị giác tách biệt app phụ và app chính. | Should Have | **When** ngăn kéo mở trên màn hình 60Hz/144Hz, **Then** hoạt ảnh diễn ra mượt mà, không giật khung hình hoặc nhấp nháy viền cửa sổ (flicker). |

### Module D: Hồ sơ không gian làm việc & Ngoại lệ (Profiles & Smart Rules)

| Mã FR | Tên yêu cầu | Mô tả chi tiết | Ưu tiên | Tiêu chí nghiệm thu (Acceptance Criteria) |
| :--- | :--- | :--- | :--- | :--- |
| **FR-011** | Quản lý Workspace Profiles | Cho phép tạo, sửa, xóa và chuyển nhanh giữa nhiều bộ hồ sơ (ví dụ: *Coding Mode*, *Writing Mode*, *Study Mode*), mỗi hồ sơ lưu danh sách app tự động Dock và tỷ lệ chiều rộng riêng. | Should Have | **Given** người dùng chọn Profile *Coding Mode*, **Then** hệ thống tự nhận diện các app đang mở trùng khớp `exe_name` trong hồ sơ và đưa vào ngăn kéo tương ứng. |
| **FR-012** | Tự động tạm dừng khi chơi game / toàn màn hình | Phát hiện ứng dụng chạy chế độ Fullscreen Exclusive (DirectX/Vulkan game, trình chiếu PowerPoint) hoặc nằm trong danh sách loại trừ (Blacklist) để vô hiệu hóa mọi Edge Hover và Hotkey. | Must Have | **Given** người dùng mở game toàn màn hình hoặc PowerPoint Slide Show, **When** chuột chạm cạnh phải, **Then** hệ thống bỏ qua sự kiện và không làm gián đoạn ứng dụng toàn màn hình. |
| **FR-013** | Watchdog tự phục hồi (Crash Recovery) | Chạy tiến trình giám sát độc lập; tự động khôi phục toàn bộ cửa sổ bị Dock về màn hình chính nếu tiến trình chính bị crash, đóng đột ngột hoặc Windows khởi động lại phiên làm việc. | Must Have | **Given** tiến trình chính bị buộc dừng qua Task Manager (`End Process`), **When** sau tối đa 1.5 giây, **Then** Watchdog khôi phục toàn bộ cửa sổ đang Dock về tọa độ gốc. |

---

## 6. Luồng xử lý nghiệp vụ cốt lõi (Core Business Flowchart)

### 6.1. Đặc tả chuyển trạng thái (State Machine)
Hệ thống điều phối mỗi ngăn kéo theo 5 trạng thái chặt chẽ để tránh xung đột sự kiện chuột/phím (race condition):
1. **IDLE:** Cửa sổ phụ ẩn ở tọa độ ngoài mép màn hình (hoặc trạng thái cloak bằng `DWMWA_CLOAK` để giảm tiêu thụ GPU và không làm mất thanh phát video YouTube), Edge Handle ở trạng thái chờ.
2. **VALIDATING:** Nhận sự kiện từ Global Hook → Kiểm tra `SHQueryUserNotificationState` (phát hiện Fullscreen Game/Presentation) và danh sách loại trừ. Nếu vi phạm → Hủy sự kiện, quay về `IDLE`.
3. **ANIMATING_OPEN:** Lưu `HWND` cửa sổ chính đang focus → Tính toán tọa độ mục tiêu dựa trên `MONITORINFO` và hệ số DPI màn hình hiện tại → Bỏ cloak, đặt `WS_EX_TOPMOST` → Chạy nội suy tọa độ 60fps bằng `DeferWindowPos`.
4. **OPEN (PEEK / TOGGLE / PINNED):**
   * *Nhánh Peek Hold:* Đợi sự kiện nhả phím (`WM_KEYUP` / `WM_SYSKEYUP`) → Chuyển sang `ANIMATING_CLOSE`.
   * *Nhánh Toggle / Hover:* Đợi sự kiện mất focus (`EVENT_SYSTEM_FOREGROUND` chuyển sang cửa sổ khác không thuộc Drawer), bấm phím `Esc`, hoặc bấm lại phím Toggle → Chuyển sang `ANIMATING_CLOSE`.
   * *Nhánh Pinned:* Giữ nguyên trạng thái mở cho đến khi người dùng chủ động bỏ ghim hoặc nhấn phím đóng.
5. **ANIMATING_CLOSE & RESTORE:** Chạy nội suy trượt cửa sổ về sát mép ngoài → Gỡ `WS_EX_TOPMOST` → Khôi phục focus bàn phím về đúng `HWND` của ứng dụng chính đã lưu ở bước 3 → Quay về `IDLE`.

```mermaid
flowchart TD
    Start([Idle: App Docked at Edge]) --> Detect[Detect Edge Hover or Peek Hotkey]
    Detect --> CheckExcl{Fullscreen Game or Excluded App?}
    CheckExcl -- Yes --> Ignore[Ignore Event & Stay Idle]
    Ignore --> Start
    CheckExcl -- No --> SaveFocus[Save Main App Focus & Compute Target Rect]
    SaveFocus --> SlideOut[Slide-Out Animation 55-65% Width + Topmost + Acrylic Backdrop]
    SlideOut --> CheckMode{Mode: Peek Hold or Toggle?}
    CheckMode -- Peek Hold --> WaitRelease[Wait Key Release Event]
    CheckMode -- Toggle --> WaitBlur[Wait Focus Lost, Click Outside, or Escape]
    WaitRelease --> Retract[Slide-In Retract Animation & Hide to Edge]
    WaitBlur --> Retract
    Retract --> Restore([Restore Main App Focus])
```

### 6.2. Xử lý các tình huống biên (Edge Cases)
* **Ứng dụng không cho thu nhỏ quá mức tối thiểu (`WM_GETMINMAXINFO`):** Một số app (như Photoshop, IDE) quy định chiều rộng tối thiểu lớn hơn tỷ lệ ngăn kéo người dùng chọn. Hệ thống đọc giới hạn tối thiểu của cửa sổ và tự động điều chỉnh chiều rộng ngăn kéo bằng `max(configured_width, min_track_width)` để tránh vỡ layout.
* **Cửa sổ đang phát video (YouTube/VLC) khi đóng ngăn kéo:** Không dùng lệnh `ShowWindow(SW_HIDE)` vì nhiều trình duyệt sẽ tạm dừng giải mã hình ảnh hoặc mất âm thanh/trạng thái tab; thay vào đó sử dụng kỹ thuật dịch chuyển tọa độ kết hợp `DWMWA_CLOAK` (tùy chọn giữ âm thanh chạy nền).
* **Đa màn hình với tỷ lệ DPI khác nhau (Mixed-DPI, ví dụ laptop 150% + màn rời 100%):** Toàn bộ tiến trình khai báo `DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2` để tránh lệch tọa độ hoặc mờ chữ khi cửa sổ trượt qua lại.

---

## 7. Mô hình dữ liệu & Từ điển dữ liệu (ERD & Data Dictionary)

Toàn bộ dữ liệu được lưu trữ cục bộ bằng **SQLite** (chế độ WAL — Write-Ahead Logging) để đảm bảo tốc độ đọc/ghi dưới 1ms và an toàn dữ liệu khi mất điện đột ngột.

### 7.1. Quy tắc quan hệ nghiệp vụ (Cardinality & Integrity Rules)
* Một `WORKSPACE_PROFILES` chứa **nhiều** `DOCKED_APPS` (`1 : N`, xóa Profile sẽ `ON DELETE CASCADE` các app cấu hình bên trong).
* Một `WORKSPACE_PROFILES` áp dụng **nhiều** `TRIGGER_RULES` (`1 : N`, cho phép mỗi Profile có tổ hợp phím Peek/Hover riêng biệt).
* Một `DOCKED_APPS` khi đang hoạt động tương ứng **tối đa một** bản ghi trạng thái gốc trong `WINDOW_SNAPSHOTS` (`1 : 1`, `UNIQUE(docked_app_id)`).
* Bảng `APP_SETTINGS` lưu cấu hình toàn cục theo mô hình Key-Value (giao diện sáng/tối, khởi động cùng Windows, độ trễ animation, danh sách ứng dụng loại trừ).

```mermaid
erDiagram
    WORKSPACE_PROFILES ||--o{ DOCKED_APPS : contains
    WORKSPACE_PROFILES ||--o{ TRIGGER_RULES : defines
    DOCKED_APPS ||--o| WINDOW_SNAPSHOTS : backs_up

    WORKSPACE_PROFILES {
        int id PK
        string name
        bool is_active
        datetime created_at
    }

    DOCKED_APPS {
        int id PK
        int profile_id FK
        string exe_name
        string window_class
        string edge_side
        int width_percent
        int sort_order
    }

    TRIGGER_RULES {
        int id PK
        int profile_id FK
        string trigger_type
        string hotkey_combo
        int hover_delay_ms
        bool peek_mode
    }

    WINDOW_SNAPSHOTS {
        int id PK
        int docked_app_id FK
        string hwnd_hex
        string exe_path
        int orig_x
        int orig_y
        int orig_w
        int orig_h
        datetime saved_at
    }

    APP_SETTINGS {
        string key PK
        string value
        datetime updated_at
    }
```

### 7.2. Từ điển dữ liệu (Data Dictionary)

| Bảng (Table) | Cột (Column) | Kiểu dữ liệu | Ràng buộc | Mô tả nghiệp vụ |
| :--- | :--- | :--- | :--- | :--- |
| **WORKSPACE_PROFILES** | `id` | INTEGER | PK, AUTOINCREMENT | Định danh duy nhất của hồ sơ |
| | `name` | TEXT | NOT NULL, UNIQUE | Tên hồ sơ (VD: Coding, Writing) |
| | `is_active` | BOOLEAN | NOT NULL, DEFAULT 0 | Hồ sơ đang kích hoạt (chỉ 1 bản ghi = 1) |
| | `created_at` | DATETIME | NOT NULL | Thời điểm khởi tạo (ISO-8601 UTC) |
| **DOCKED_APPS** | `id` | INTEGER | PK, AUTOINCREMENT | Định danh cấu hình app được gắn |
| | `profile_id` | INTEGER | FK → `WORKSPACE_PROFILES.id` | Thuộc hồ sơ không gian làm việc nào |
| | `exe_name` | TEXT | NOT NULL | Tên tệp thực thi (VD: `chrome.exe`, `Notion.exe`) |
| | `window_class` | TEXT | NULLABLE | Lớp cửa sổ Win32 giúp nhận diện chính xác |
| | `edge_side` | TEXT | CHECK (`LEFT`, `RIGHT`) | Cạnh màn hình gắn ngăn kéo |
| | `width_percent` | INTEGER | CHECK (30 đến 85), DEFAULT 60 | Tỷ lệ chiều rộng ngăn kéo so với màn hình (%) |
| | `sort_order` | INTEGER | NOT NULL, DEFAULT 0 | Thứ tự hiển thị trong chồng ngăn kéo |
| **TRIGGER_RULES** | `id` | INTEGER | PK, AUTOINCREMENT | Định danh quy tắc kích hoạt |
| | `profile_id` | INTEGER | FK → `WORKSPACE_PROFILES.id` | Thuộc hồ sơ nào |
| | `trigger_type` | TEXT | CHECK (`HOTKEY`, `EDGE_HOVER`) | Loại kích hoạt |
| | `hotkey_combo` | TEXT | NULLABLE | Chuỗi phím tắt (VD: `Alt+Space`, `CapsLock`) |
| | `hover_delay_ms` | INTEGER | CHECK (0 đến 1000), DEFAULT 120 | Độ trễ giữ chuột tại mép màn hình (ms) |
| | `peek_mode` | BOOLEAN | NOT NULL, DEFAULT 1 | `1`: Nhấn giữ để xem; `0`: Nhấn bật/tắt |
| **WINDOW_SNAPSHOTS** | `id` | INTEGER | PK, AUTOINCREMENT | Định danh bản ghi sao lưu trạng thái |
| | `docked_app_id` | INTEGER | FK → `DOCKED_APPS.id`, UNIQUE | Liên kết 1:1 tới app đang bị gắn |
| | `hwnd_hex` | TEXT | NOT NULL | Mã handle cửa sổ hệ điều hành dạng Hex |
| | `exe_path` | TEXT | NOT NULL | Đường dẫn đầy đủ để xác thực đúng tiến trình |
| | `orig_x`, `orig_y` | INTEGER | NOT NULL | Tọa độ góc trên-trái gốc trước khi Dock |
| | `orig_w`, `orig_h` | INTEGER | NOT NULL | Chiều rộng và chiều cao gốc trước khi Dock |
| | `saved_at` | DATETIME | NOT NULL | Thời điểm chụp snapshot phục hồi |
| **APP_SETTINGS** | `key` | TEXT | PK | Khóa cấu hình (VD: `theme`, `acrylic_enabled`, `exclusions_json`) |
| | `value` | TEXT | NOT NULL | Giá trị cấu hình (chuỗi hoặc JSON serialized) |
| | `updated_at` | DATETIME | NOT NULL | Thời điểm cập nhật gần nhất |

---

## 8. Yêu cầu phi chức năng (Non-Functional Requirements — NFR)

| Mã NFR | Nhóm tiêu chí | Chỉ số SLA / Yêu cầu đo lường được | Phương pháp kiểm thử (Verification) |
| :--- | :--- | :--- | :--- |
| **NFR-01** | **Hiệu năng phản hồi (Latency)** | Độ trễ từ lúc nhấn phím Peek hoặc vượt ngưỡng Hover đến khung hình đầu tiên của hoạt ảnh phải **dưới 16 ms**. Hoạt ảnh trượt duy trì ổn định **tối thiểu 60 FPS** (hỗ trợ đồng bộ tần số quét 120Hz/144Hz). | Profiling bằng Windows Performance Analyzer (WPA) & Frame-time logger. |
| **NFR-02** | **Tiêu thụ tài nguyên (Footprint)** | Khi chạy nền ở trạng thái Idle: tiêu thụ **dưới 35 MB RAM** (khi cửa sổ Settings đóng, chỉ giữ lõi Rust và Overlay nhẹ) và **dưới 0.5% CPU** trung bình. Dung lượng bộ cài đặt **dưới 15 MB**. | Soak test chạy nền liên tục 24 giờ trên Windows 11 với Process Explorer. |
| **NFR-03** | **Độ tin cậy & An toàn (Reliability)** | Thời gian hoạt động không crash (MTBF) tối thiểu 720 giờ chạy liên tục. Tỷ lệ khôi phục cửa sổ khi bị crash/kill tiến trình đạt **100% trong vòng tối đa 1.5 giây**. | Chaos testing (chủ động `taskkill /F` khi có 3 app đang Docked ở 2 cạnh). |
| **NFR-04** | **Tính tương thích (Compatibility)** | Hoạt động chuẩn trên Windows 10 (21H2+) và Windows 11; hỗ trợ đa màn hình (tối đa 4 màn hình) với tỷ lệ scale DPI hỗn hợp (100%, 125%, 150%, 175%, 200%). Tương thích với tối thiểu 95% top 50 ứng dụng phổ biến (Chrome, Edge, VS Code, IntelliJ, Office, Figma, Notion, Slack, Discord, Spotify). | Compatibility Test Matrix trên máy ảo và thiết bị vật lý đa DPI. |
| **NFR-05** | **Bảo mật & Quyền riêng tư (Security & Privacy)** | **100% xử lý ngoại tuyến (Local-First):** Không thu thập dữ liệu người dùng, không gửi telemetry mặc định. Low-level keyboard hook **tuyệt đối không lưu log, không đọc nội dung ký tự gõ** — chỉ kiểm tra khớp mã phím ảo (Virtual-Key Code) của phím tắt đã đăng ký rồi chuyển tiếp ngay lập tức. Toàn bộ tệp cài đặt `.exe`/`.msi` được ký số (Code Signing). | Static Code Analysis (Clippy/Audit) + Kiểm tra luồng mạng bằng Wireshark (0 outbound packets). |
| **NFR-06** | **Khả năng sử dụng (Usability)** | Thời gian làm quen lần đầu (Onboarding) cho người dùng mới **dưới 60 giây** với hướng dẫn tương tác trực quan 3 bước. Hỗ trợ đầy đủ điều khiển bằng bàn phím cho người dùng chuyên nghiệp. | Usability Testing với nhóm mẫu 10 người dùng (5 Dev, 5 Non-Tech). |
| **NFR-07** | **Khả năng bảo trì (Maintainability)** | Kiến trúc phân tách rõ ràng giữa tầng giao diện và tầng lõi OS (hexagonal/layered). Ghi log chẩn đoán cục bộ xoay vòng (rolling log tối đa 5 MB) theo cấp độ `INFO/WARN/ERROR` để dễ điều tra lỗi từ người dùng. | Code review architecture compliance & Unit test coverage tối thiểu 75% cho Core State Machine. |

---

## 9. Kiến trúc hệ thống & Đề xuất Tech Stack

### 9.1. Kiến trúc 5 lớp (Layered Architecture)

```mermaid
flowchart TB
    L1[Layer 1: Presentation & UI - Settings Dashboard React 19 / Edge Handle WebView2 / System Tray]
    L2[Layer 2: IPC Bridge - Tauri v2 Commands & Event Bus JSON-RPC]
    L3[Layer 3: Core Orchestration Engine Rust - Drawer State Machine / 60fps Animator / Profile Manager / Watchdog]
    L4[Layer 4: OS Integration Layer Win32 & DWM - SetWinEventHook / Input Hooks / DeferWindowPos / Acrylic]
    L5[Layer 5: Local Persistence - SQLite WAL rusqlite / Atomic JSON Crash Snapshot]

    L1 --> L2 --> L3
    L3 --> L4
    L3 --> L5
```

1. **Layer 1 — Presentation & UI Layer:** Giao diện bảng điều khiển cài đặt (Settings Dashboard), thanh chỉ báo cạnh siêu nhẹ (Edge Handle Overlay), và menu khay hệ thống (System Tray). Giao diện Settings chỉ khởi tạo WebView khi người dùng mở, và giải phóng bộ nhớ khi đóng để giữ mức RAM nền tối thiểu.
2. **Layer 2 — IPC Bridge Layer:** Cầu nối giao tiếp bất đồng bộ hai chiều qua Tauri v2 Commands & Event Bus, tách biệt hoàn toàn UI với quyền truy cập Win32 API.
3. **Layer 3 — Core Orchestration Engine (Rust):** Chứa máy trạng thái (Drawer State Machine), bộ tính toán hoạt ảnh nội suy 60fps+, bộ quản lý Profile/Rule và tiến trình phụ Watchdog độc lập.
4. **Layer 4 — OS Integration Layer (Win32 / Windows API):** Trực tiếp gọi các API hệ điều hành tốc độ cao không qua lớp giả lập trung gian: `SetWinEventHook` (bắt sự kiện đổi focus/đóng cửa sổ), `SetWindowsHookEx` (bắt phím Peek & chạm mép chuột), `DeferWindowPos` (di chuyển cửa sổ mượt theo lô), và DWM API (hiệu ứng mờ Acrylic/Mica, Cloak cửa sổ).
5. **Layer 5 — Local Persistence Layer:** Cơ sở dữ liệu nhúng SQLite lưu hồ sơ và quy tắc, kết hợp tệp JSON snapshot ghi nguyên tử phục vụ cơ chế khôi phục nhanh của Watchdog.

### 9.2. Ma trận lựa chọn công nghệ (Tech Stack Decision Matrix)

| Thành phần | Công nghệ đề xuất | Lý do lựa chọn (Enterprise Rationale) | Phương án thay thế & Đánh đổi |
| :--- | :--- | :--- | :--- |
| **Core Engine & OS Layer** | **Rust** + crate `windows-rs` (chính chủ Microsoft) | An toàn bộ nhớ (không rò rỉ memory leak khi chạy nền 24/7), không có Garbage Collector gây khựng animation 60fps, biên dịch native nhỏ gọn và bind trực tiếp Win32 API đầy đủ nhất. | **C++** (khó bảo trì, rủi ro memory bug cao); **C# / .NET** (RAM nền cao hơn và tốn dung lượng runtime). |
| **Desktop Shell & IPC** | **Tauri v2** | Tận dụng sẵn Microsoft Edge WebView2 trên Windows 10/11 giúp bộ cài chỉ khoảng 8–12 MB, tích hợp sẵn System Tray, Auto-updater và cơ chế IPC an toàn với Rust. | **Electron** (bộ cài trên 100 MB, RAM nền trên 150 MB — vi phạm NFR-02). |
| **UI Dashboard & Overlay** | **React 19 + TypeScript + Tailwind CSS** | Tốc độ phát triển UI cài đặt đẹp, hiện đại nhanh; TypeScript đảm bảo khớp kiểu dữ liệu (type-safe) với lệnh IPC từ Rust. | **WinUI 3 / XAML** (khó tuyển/phát triển UI tùy biến nhanh, phụ thuộc Windows App SDK lớn). |
| **Local Database** | **SQLite** (`rusqlite` / `sqlx`) | Không cần cài database server, tốc độ truy vấn dưới 1ms, hỗ trợ transaction ACID và chế độ WAL an toàn tuyệt đối. | **Chỉ dùng JSON file** (khó quản lý quan hệ Profile – App – Trigger khi dữ liệu lớn). |
| **Packaging & CI/CD** | **WiX Toolset (.msi) / NSIS (.exe)** + GitHub Actions | Chuẩn đóng gói doanh nghiệp trên Windows, hỗ trợ silent install và ký số (Code Signing) tự động. | Portable ZIP (không đăng ký được khởi động cùng hệ thống mượt mà cho người dùng phổ thông). |

### 9.3. Phân tích rủi ro kỹ thuật & Phương án giảm thiểu (Technical Risk Register)

| Mã rủi ro | Rủi ro kỹ thuật | Mức độ ảnh hưởng | Giải pháp giảm thiểu (Mitigation Strategy) |
| :--- | :--- | :--- | :--- |
| **RISK-01** | **Chặn quyền UIPI (User Interface Privilege Isolation):** Không thể điều khiển cửa sổ đang chạy với quyền Administrator (như Task Manager, IDE chạy Admin). | Cao | Phát hiện mã lỗi `ERROR_ACCESS_DENIED`, hiển thị cảnh báo rõ ràng cho người dùng và cung cấp tùy chọn khởi chạy kèm Windows Task Scheduler với quyền nâng cao có ký số. |
| **RISK-02** | **Cảnh báo nhầm từ phần mềm diệt virus / Anti-Cheat:** Việc dùng `WH_KEYBOARD_LL` có thể bị một số phần mềm bảo mật hoặc game Anti-Cheat đánh dấu nghi ngờ. | Cao | Ưu tiên sử dụng `RegisterHotKey` và Raw Input API (`WM_INPUT`) cho chế độ Toggle/Hover khi có thể; chỉ bật hook nhẹ cho chế độ Peek Hold; ký số bằng chứng chỉ EV Code Signing và gửi whitelist lên Microsoft Defender. |
| **RISK-03** | **Khựng chuột (Mouse Lag) do xử lý nặng trong Low-Level Hook:** Windows sẽ tự ngắt hook nếu callback xử lý lâu hơn `LowLevelHooksTimeout` (thường 300ms). | Cao | Callback của hook **chỉ đẩy tọa độ/mã phím vào một lock-free channel** (MPSC) để luồng nền xử lý và trả về `CallNextHookEx` trong dưới 0.1ms. |
| **RISK-04** | **Cửa sổ UWP / Electron có viền bóng ẩn (Invisible Drop Shadow):** Gọi `GetWindowRect` trả về tọa độ lớn hơn khung nhìn thực 7–8px, làm ngăn kéo bị hở khe ở mép màn hình. | Trung bình | Luôn tính toán khung nhìn thực thông qua `DwmGetWindowAttribute` với cờ `DWMWA_EXTENDED_FRAME_BOUNDS` để bù trừ sai lệch viền bóng chính xác từng pixel. |

---

## 10. Lộ trình triển khai đề xuất (Phased Delivery Roadmap)

| Giai đoạn | Thời lượng dự kiến | Mục tiêu & Sản phẩm bàn giao (Deliverables) |
| :--- | :--- | :--- |
| **Phase 1: Core Engine PoC** | Tuần 1–2 | Lõi Rust điều khiển Win32 (`DeferWindowPos`, `DWMWA_EXTENDED_FRAME_BOUNDS`), Dock/Undock 1 cửa sổ, Peek Hold bằng phím tắt và Watchdog khôi phục cơ bản. |
| **Phase 2: MVP v1.0** | Tuần 3–5 | Hoàn thiện Edge Hover + Edge Guard Zone, giao diện Tauri Settings & Edge Handle, SQLite schema, tự động tạm dừng khi Fullscreen Game, đóng gói `.msi`/`.exe`. |
| **Phase 3: Release v1.1 (Power User)** | Tuần 6–8 | Hỗ trợ xếp chồng đa ứng dụng trong ngăn kéo, Workspace Profiles tự nhận diện app, ghim (Pin) & kéo giãn chiều rộng trực quan, lớp nền Acrylic/Mica tùy biến. |
| **Phase 4: Ecosystem v2.0** | Quý kế tiếp | Hỗ trợ cử chỉ Touchpad (Precision Touchpad swipe), đồng bộ cài đặt qua tệp export/import, nghiên cứu mở rộng phiên bản macOS (Accessibility API). |