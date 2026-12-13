---
name: viet-thong-bao
description: >-
  Writes GitOnLAN button labels, status chips, banners, and errors in vi, zh-CN,
  and en. Use when adding or editing UI copy, l10n JSON, thông báo, thông báo lỗi,
  tên nút, nhãn trạng thái, or strings in src/l10n.
---

# Viết thông báo

Chữ trên màn nằm ở `src/l10n/vi.json`, `zh-CN.json`, `en.json`. Ba file cùng một bộ khoá. Quy tắc việc và động từ nằm ở mục **Chữ và nút mặc định** trong `PHAN-TICH-THIET-KE-UI.md`.

## Một câu, một việc

Thông báo nói việc vừa xảy ra. Không giải thích nguyên nhân có thể, không hướng dẫn cách sửa trong cùng câu.

- Nhãn trên thẻ: hai đến bốn chữ. `Không kết nối được`
- Dải trạng thái, toast, lỗi: một câu. `Không kết nối được tới ổ chung.`

Cùng một việc thì cùng một cách nói. Không đổi giữa `Không tới`, `Không thấy thư mục`, và `Không kết nối được`.

## Chỗ trống

`{0}` chỉ khi giá trị luôn có. Tên ổ, tên máy, tên người có thể trống thì viết câu không cần chỗ đó.

```text
Sai: Không thấy thư mục trên {0}.
Ra: Không thấy thư mục trên .

Đúng: Không kết nối được tới ổ chung.
```

## Không dịch

Đường dẫn, tên file, code, tên người, tên nhánh, và message đã lưu giữ nguyên ở cả ba ngôn ngữ. `main` giữ nguyên.

Tiếng Việt và tiếng Trung không viết hoa toàn bộ. Tiếng Anh không viết hoa kiểu tiêu đề trên câu thường.

## Từ cố định

| Việc | vi | zh-CN | en |
|---|---|---|---|
| Ổ chung | ổ chung | 共享盘 | shared drive |
| Không nối được | Không kết nối được tới ổ chung. | 连不上共享盘。 | Cannot connect to the shared drive. |
| Lưu trên máy | Lưu | 保存 | Save |
| Đưa lên ổ | Đẩy | 推送 | Push |
| Mang về máy | Lấy về | 取回 | Pull |
| Lần đã lưu | lần lưu | 记录 | version |
| Thư mục chương trình | thư mục chương trình | 程序文件夹 | program folder |
| Người sửa | người sửa | 修改人 | author |
| Nhánh thử | nhánh thử | 试用分支 | try-out branch |
| Giữ riêng | Giữ riêng máy này | 仅本机保留 | Keep on this computer |
| Gỡ khỏi bản chung | Gỡ khỏi bản chung | 移出共同版本 | Remove from the shared copy |
| Ghép | Ghép máy này | 接入本机 | Attach this computer |
| Ghi đè | Ghi đè ổ này | 覆盖此盘 | Overwrite this drive |
| Khoá | Khoá | 锁定 | Lock |

Mỗi việc một động từ. Không dùng động từ của việc này cho việc khác.
