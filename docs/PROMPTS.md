# Bộ Prompt tái sử dụng — Universal Edge Drawer

---

## Prompt 1: Khởi động chạy tự động một Phase (Coder)

```text
Hãy triển khai toàn bộ Phase <X> theo đúng lộ trình trong `docs/PLAN.md` và tuân thủ nghiêm ngặt mọi quy tắc trong `AGENTS.md`:
1. Xử lý từng task một theo thứ tự (`[ ]` -> `[~]` -> `[x]`), đọc đúng mục liên quan trong `docs/SRS.md` trước khi code.
2. Gọi `ask_gemini_architect` khi task dựng kiến trúc mới, đổi schema SQLite hoặc sửa >= 3 file (kèm trích dẫn SRS, danh sách file và rủi ro Windows).
3. Viết code testable-by-default kèm unit test, sau đó chạy `powershell -ExecutionPolicy Bypass -File scripts/verify.ps1`.
4. Nếu fail quá 3 lần thì dừng task đó, ghi rõ nguyên nhân vào `docs/PLAN.md` và báo cáo.
5. Khi pass, tự đối chiếu `git diff` với `docs/SRS.md`, đánh dấu `[x]` và tạo 1 commit gọn cho từng task.
6. Hoàn thành hết Phase <X> thì DỪNG LẠI báo cáo tổng kết (không tự chạy sang Phase tiếp theo).
```

---

## Prompt 2: Reviewer độc lập cuối Phase (mở phiên chat mới `+`)

```text
Bạn đóng vai Reviewer độc lập cho Phase <X> của dự án Universal Edge Drawer.
QUY TẮC: CHỈ đọc và phân tích — KHÔNG chỉnh sửa bất kỳ file nào và KHÔNG chạy lệnh thay đổi repo.

Hãy kiểm tra:
1. Đọc `docs/SRS.md`, `docs/PLAN.md` và xem `git log` / `git diff` của toàn bộ các commit trong Phase <X>.
2. Đối chiếu từng yêu cầu trong SRS để tìm phần làm thiếu, làm lệch hoặc giả định sai.
3. Soi kỹ bug tiềm ẩn trên Windows: DPI scaling, đa màn hình (tọa độ âm/khác scale), focus stealing, z-order/topmost, click-through, tài nguyên Win32 handle và transaction/migration SQLite.
4. Soi dấu hiệu lách lỗi: test bị skip/comment/yếu, `@ts-ignore`, `any`, `#[allow(...)]`, nuốt lỗi im lặng.

Xuất báo cáo ngắn gọn gồm:
- Danh sách lỗi theo mức độ (Blocker / Major / Minor) kèm file, dòng code và lý do.
- Danh sách mục cần test tay trên Windows trước khi duyệt sang Phase kế tiếp.
```

---

## Prompt 3: Bàn giao danh sách lỗi để tự sửa (Fix loop)

```text
Dưới đây là danh sách lỗi phát hiện sau khi review độc lập và kiểm thử thực tế Phase <X>:

<Dán danh sách lỗi từ Reviewer / kết quả test tay vào đây>

Hãy tuân thủ `AGENTS.md` để xử lý từng lỗi một:
1. Thêm hoặc cập nhật unit test tái hiện lỗi (với tầng logic) trước/cùng lúc sửa.
2. Sửa triệt để nguyên nhân gốc (không lách lint/test).
3. Chạy `powershell -ExecutionPolicy Bypass -File scripts/verify.ps1` đến khi pass sạch (nếu lỗi UI và chạy được dev server, kiểm tra thêm bằng MCP `chrome_devtools`).
4. Tự rà soát `git diff` đối chiếu `docs/SRS.md`, tạo commit gọn `fix(...): ...` cho từng nhóm lỗi và báo cáo tóm tắt những gì đã sửa.
```
