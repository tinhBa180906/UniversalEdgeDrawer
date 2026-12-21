---
name: srs-diff-review
description: "Use at the end of a task, milestone, or Phase before reporting completion to audit git diff against docs/SRS.md, detect shortcuts/leaks, and prepare structured context for ask_gemini_architect."
---

# SRS Diff Review & Pre-Completion Gate

## 1. Đối chiếu yêu cầu (SRS Compliance)
- [ ] Chạy `git status` và `git diff` để rà soát toàn bộ file thay đổi đúng phạm vi task (không sửa lạc sang file cấm như `gemini_mcp.py` hoặc ghi đè `AGENTS.md`).
- [ ] Đối chiếu từng thay đổi với FR/NFR và Acceptance Criteria trong `docs/SRS.md` + Invariants trong `docs/PROJECT_CONTEXT.md`.
- [ ] Kiểm tra các tình huống biên: UIPI, Fullscreen Game, Mixed-DPI, rút màn hình phụ, đóng app đột ngột.

## 2. Phát hiện dấu hiệu "lách lỗi" & Rò rỉ tài nguyên
- [ ] Quét diff để chặn: `@ts-ignore`, `@ts-expect-error` không giải thích, `any` tràn lan, `#[allow(dead_code/unused/...)]` che cảnh báo, `.unwrap()` trong production path, hoặc test bị `#[ignore]` / `.skip` / xóa bớt.
- [ ] Kiểm tra không có Win32 handle/hook bị rò rỉ (thiếu `Drop` hoặc `UnhookWindowsHookEx`), không có secret/API key/file `.db`/log lọt vào tracked files.
- [ ] Chạy `powershell -ExecutionPolicy Bypass -File scripts/verify.ps1` và xác nhận exit code `0`.

## 3. Đóng gói ngữ cảnh khi cần gọi `ask_gemini_architect`
Khi gặp quyết định kiến trúc khó hoặc bug Win32 phức tạp, luôn gửi đủ 4 phần:
1. **Mục tiêu & mã FR/NFR liên quan** (trích từ `docs/SRS.md`).
2. **Tóm tắt trạng thái hiện tại & giả thuyết lỗi** (kèm mã lỗi Win32/log thực tế).
3. **Đoạn code/diff tối giản có liên quan** (không dán cả repo).
4. **Câu hỏi chốt phương án cụ thể** (nêu rõ 2 phương án đang phân vân và tiêu chí đánh đổi).
