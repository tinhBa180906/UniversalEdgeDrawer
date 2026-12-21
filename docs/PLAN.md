# Kế hoạch triển khai — Universal Edge Drawer

> **[LƯU Ý]**
> `docs/PLAN.md` sẽ được điền đầy đủ thành các Phase và task nguyên tử (1–3 file/task) sau khi `docs/SRS.md` có nội dung đặc tả và đã được phản biện kiến trúc qua MCP tool `ask_gemini_architect`.

## Quy ước trạng thái

- `[ ]` Chưa làm
- `[~]` Đang làm (chỉ một task tại một thời điểm)
- `[x]` Đã pass `scripts/verify.ps1`, đã đối chiếu `docs/SRS.md` và đã commit

## Rủi ro & Ghi chú kiến trúc (từ `ask_gemini_architect`)

<!-- Sau khi có docs/SRS.md, ghi tóm tắt phản biện rủi ro Windows (DPI, đa màn hình, focus, z-order, click-through, SQLite) tại đây -->

---

## Phase 1: <!-- Tên Phase -->

| Trạng thái | Mã Task | Mô tả ngắn | Phạm vi file dự kiến (1–3 file) | Tiêu chí Pass/Fail đo được |
| :---: | :--- | :--- | :--- | :--- |
| `[ ]` | `P1-T1` | *(Điền sau khi có `docs/SRS.md`)* | *(TBD)* | *(TBD)* |

**Điểm dừng cuối Phase 1:**
- Dừng báo cáo để mở phiên chat Reviewer độc lập (`Prompt 2` trong `docs/PROMPTS.md`).
- Người dùng kiểm thử thủ công trên Windows (edge trigger, focus, animation, DPI/đa màn hình).

---

## Nhật ký tắc nghẽn / Blocker & Dependency bổ sung

<!-- Ghi lại task bị dừng sau 3 lần fail hoặc lý do nếu cần thêm dependency mới ngoài stack -->
