# Universal Edge Drawer — Workspace Rules (Level 1 Harness)

Dự án **Universal Edge Drawer** (Windows 10/11, Rust + `windows-rs`, Tauri v2, React 19, TypeScript, Tailwind CSS, SQLite).
Mọi phiên làm việc trong repository này **bắt buộc** tuân thủ 5 nhóm luật dưới đây.

---

## 1. Nguồn sự thật & chia việc

- **Nguồn sự thật duy nhất:** Mọi thiết kế kiến trúc, lược đồ SQLite, hành vi Windows/UI và tiêu chí nghiệm thu đều phải bám sát `docs/SRS.md`.
- **Quản lý tiến độ:** Theo dõi tại `docs/PLAN.md`. Mỗi task phải nhỏ và nguyên tử (thường phạm vi 1–3 file), có tiêu chí **pass/fail đo được** và dùng đúng 3 trạng thái:
  - `[ ]` — Chưa làm
  - `[~]` — Đang làm
  - `[x]` — Đã pass mọi kiểm chứng và đã commit
- **Kỷ luật đơn luồng:** Chỉ xử lý **một task mỗi vòng**; không làm gộp nhiều task cùng lúc.

---

## 2. Thiết kế testable-by-default

- **Tách logic thuần khỏi Win32 FFI:** Mọi logic thuần (tính tọa độ DPI/đa màn hình, state machine đóng/mở drawer, parser/validator cấu hình, CRUD/migration SQLite) phải tách khỏi lời gọi Win32 FFI (`windows-rs`) thông qua trait/adapter để `cargo test` chạy tự động hoàn toàn mà không cần thao tác chuột thật hay cửa sổ thật.
- **Unit test bắt buộc:** Mọi tính năng mới hoặc bug fix ở tầng logic đều phải có unit test đi kèm (bao phủ cả happy path và edge case).
- **Kiểm chứng UI React/Tailwind:** Với thay đổi giao diện React/Tailwind, khi chạy được dev server thì dùng MCP `chrome_devtools` kiểm tra console error, CSS/DOM và chụp ảnh xác nhận.

---

## 3. Quy trình bắt buộc cho mỗi task

1. **Chuẩn bị:** Đọc đúng mục liên quan trong `docs/SRS.md`, sau đó đổi trạng thái task hiện tại sang `[~]` trong `docs/PLAN.md`.
2. **Phản biện kiến trúc (có điều kiện):** Nếu task dựng kiến trúc mới, thay đổi schema SQLite, hoặc dự kiến sửa từ **3 file trở lên**:
   - Gọi MCP tool `ask_gemini_architect` (server `gemini-architect`).
   - Bắt buộc gửi kèm: trích dẫn liên quan từ `docs/SRS.md`, danh sách file dự kiến sửa và các rủi ro Windows (DPI, đa màn hình, focus, z-order, click-through).
   - Yêu cầu phản biện ngắn gọn đúng 3 mục:
     1. *Điểm mù/Rủi ro*
     2. *Mâu thuẫn với SRS*
     3. *Đề xuất sửa cụ thể*
   - Không gọi lắt nhắt cho các chỉnh sửa nhỏ, cục bộ.
3. **Thực thi:** Viết code sạch kèm unit test tương ứng.
4. **Kiểm chứng tự động:** Chạy:
   ```powershell
   powershell -ExecutionPolicy Bypass -File scripts/verify.ps1
   ```
5. **Xử lý khi fail:**
   - Tự đọc `stderr` và sửa tối đa **2 lần**.
   - Nếu lần 2 vẫn fail: gọi `ask_gemini_architect` kèm log lỗi nguyên gốc và đoạn code liên quan để tìm hướng xử lý mới.
   - Nếu quá **3 lần** vẫn fail: **dừng task đó**, ghi rõ nguyên nhân và trạng thái vào `docs/PLAN.md`, rồi báo cáo lại cho người dùng.
6. **Chốt task:** Khi `scripts/verify.ps1` pass hoàn toàn, tự rà soát `git diff` đối chiếu lại với `docs/SRS.md`, đánh dấu `[x]` trong `docs/PLAN.md`, và tạo một commit gọn theo chuẩn (`feat(...): ...` hoặc `fix(...): ...`).

---

## 4. Rào chắn chống lách lỗi (nghiêm cấm)

- **Cấm phá test:** Không xóa, comment hoặc skip test đang fail để ép script kiểm chứng pass.
- **Cấm che lỗi kiểu/lint:** Không thêm `@ts-ignore`, lạm dụng `any`, gắn `#[allow(...)]` hoặc nuốt lỗi im lặng chỉ để vượt `tsc`/`clippy`.
- **Cấm tự ý phình dependency:** Không tự ý thêm dependency nặng ngoài stack chuẩn khi chưa ghi rõ lý do trong `docs/PLAN.md`.
- **Cấm thao tác phá hủy / ngoài phạm vi:** Không chạy lệnh phá lịch sử Git (`git reset --hard`, `git push --force`) và không chỉnh sửa file ngoài repository.

---

## 5. Điểm dừng cuối Phase

- Khi hoàn thành toàn bộ task trong một Phase, **dừng lại và báo cáo tổng kết Phase**.
- Không tự ý chạy sang Phase tiếp theo trước khi người dùng mở phiên chat Reviewer độc lập và kiểm thử thực tế các hành vi Windows/UI (edge trigger, focus, animation, DPI/đa màn hình).
