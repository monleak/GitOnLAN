# GitOnLAN — Phân tích thiết kế giao diện

Cách xếp cửa sổ cho đúng [PHAN-TICH-CHUC-NANG.md](PHAN-TICH-CHUC-NANG.md). Cách gọi Git nằm ở [PHAN-TICH-KY-THUAT.md](PHAN-TICH-KY-THUAT.md). File này chọn bố cục, từng màn, chữ trên màn, và kiểu nhìn của trang Tauri.

Người dùng ít gõ lệnh Git. Một máy có nhiều người. Việc lặp lại mỗi ngày là xem có bản mới không, xem file đã sửa, điền form, gửi, và lấy bản về sau khi đã xem.

## Các app Git desktop làm thế nào

| App | Cửa sổ | Việc mỗi ngày | Điểm dễ trượt với người mới |
|---|---|---|---|
| [GitHub Desktop](https://github.com/desktop/desktop/issues/549) | Một cửa sổ. Thanh trên có repo, nhánh, và một nút đổi theo trạng thái: Fetch, Pull, Push. Hai tab Changes và History. Danh sách bên trái, chi tiết bên phải. Form commit nằm dưới tab Changes | Commit trong cửa sổ. Đẩy khi remote có commit mới thì báo phải fetch và pull trước. [Bỏ thay đổi một file thì file vào Thùng rác](https://simpledev.io/lesson/discard-changes-gh-desktop-1/) | Ô tick từng file. Một remote tên origin |
| [Visual Studio, cửa sổ Git Changes](https://learn.microsoft.com/en-us/visualstudio/version-control/git-make-commit?view=visualstudio) | Một panel cạnh trình soạn code. Trên cùng là nhánh, bốn nút Fetch, Pull, Push, Sync, và dòng `1 outgoing / 0 incoming`. Dưới là ô message, nút Commit All, rồi danh sách file | Commit All gửi mọi file không cần stage. [Đẩy khi nhánh đang cũ hơn thì hỏi Pull then Push](https://learn.microsoft.com/en-us/visualstudio/version-control/git-push-remote?view=vs-2022). Force push phải bật trong Options mới hiện | Staged Changes, chữ Git để nguyên |
| [Anchorpoint](https://docs.anchorpoint.app/git/settings-and-commands/) | App cho người không rành Git. Một dòng thời gian các commit, mục Changed Files, ô message và nút Sync | Sync gom commit, fetch, pull, push vào một nút. [Khoá từng file](https://docs.anchorpoint.app/git/file-locking/), hiện ai đang giữ | Cần tài khoản và máy chủ riêng cho khoá |
| [Fork](https://www.fork.dev/) | Cột trái là repo và nhánh. Giữa là danh sách commit kèm đồ thị. Diff nằm dưới hoặc cạnh, có kiểu hai cột | Stage từng dòng, commit, kéo commit để rebase | Đồ thị, stage từng dòng, rebase |
| [GitKraken](https://help.gitkraken.com/gitkraken-desktop/interface/) | Ba phần từ trái sang: Left Panel là nhánh và remote, Commit Graph, Commit Panel. Thanh trên có Undo, Redo, Pull, Push, Branch, Stash, Pop | Bấm dòng WIP trên đồ thị để stage và commit | Đồ thị nhiều làn, nhiều panel |
| [Sourcetree](https://support.atlassian.com/sourcetree/kb/viewing-log-history-of-a-repository/) | Cột trái là File Status, nhánh, tag, remote. Vùng chính là đồ thị Log/History, hoặc [File Status với Staged files và Unstaged files](https://support.atlassian.com/sourcetree/kb/viewing-file-status-of-a-repository/) | Tick file để stage, rồi commit | Nhiều mục trên cột trái, chữ Git để nguyên |
| [Git Extensions](https://git-extensions-documentation.readthedocs.io/en/main/browse_repository.html) | Cửa sổ Browse: thanh công cụ, đồ thị commit, panel trái là nhánh và remote, các tab Commit, Diff, File tree | Duyệt đồ thị. Commit là một tab hoặc hộp thoại | Đồ thị và nhiều tab |
| [TortoiseGit](https://tortoisegit.org/docs/tortoisegit/tgit-dug-commit.html) | Không có cửa sổ làm việc chính. Commit, Log, Diff là hộp thoại riêng, mở từ Explorer | Commit trong hộp thoại, tick file, gõ message | Tick từng file. Phụ thuộc menu chuột phải của Explorer |
| [Sublime Merge](https://www.sublimemerge.com/docs/getting_started) | Phần Overview có các cột Locations, Commits, Files. Phần Details hiện message và diff của commit đang chọn | Diff trong cửa sổ, ít thanh công cụ | Cần cửa sổ rộng. Nhiều phím tắt |

GitHub Desktop từng bỏ bố cục ba cột vì cửa sổ hẹp thì chật, và vẽ lại cho chiều ngang tối thiểu 1000 pixel. Cửa sổ của họ để tab Changes và History cạnh danh sách, phần bên phải chỉ là chi tiết của dòng đang chọn.

Visual Studio là app người dùng của GitOnLAN mở mỗi ngày, nên chữ và thứ tự trên cửa sổ Git Changes là thứ họ đã quen mắt nhất.

## Chỗ lấy theo

Về bố cục:

- Một cửa sổ. Danh sách bên trái, chi tiết bên phải. Đang sửa và lịch sử là hai tab cùng kiểu (GitHub Desktop).
- Form gửi nằm trong cửa sổ, không phải hộp thoại (GitHub Desktop, Visual Studio).
- Nhánh là một nút trên thanh, mở danh sách. Không có cột nhánh thường trực (GitHub Desktop).
- Chọn một commit thì thấy message đầy đủ, rồi file, rồi diff, ngay tại chỗ (GitHub Desktop, Sublime Merge, Fork).
- Khi chưa có gì để làm, màn hình có một câu và một nút chính (GitHub Desktop).

Về luồng:

- Lưu mọi file đang đổi, không có bước stage (Commit All của Visual Studio, Sync của Anchorpoint).
- Số commit chờ lấy và chưa đẩy luôn nằm trên cửa sổ, do app tự đọc remote (Visual Studio, GitHub Desktop).
- Đẩy mà remote có bản mới thì đường chính là lấy về rồi đẩy tiếp (Visual Studio, GitHub Desktop, Anchorpoint).
- Ghi đè không nằm cạnh nút chính (Visual Studio).
- Hỏi trước khi bỏ thay đổi của một file (GitHub Desktop).
- Nút gửi nói rõ gửi vào đâu, như Commit to main của GitHub Desktop. Ở đây nút nói rõ gửi với tên ai.
- Khoá cho thấy ai đang giữ (Anchorpoint).

Về chi tiết:

- Trạng thái file luôn có chữ: thêm, sửa, xóa. Màu chỉ đi kèm (TortoiseGit).
- Diff một cột: dòng mất và dòng thêm.
- File trùng khi gộp là một danh sách riêng: giữ bản mình, lấy bản kia, hoặc sửa rồi tiếp (Fork).

## Chỗ không mang sang

Những thứ dưới đây có ở app kia và không có trên giao diện GitOnLAN.

- Đồ thị nhiều làn. Ổ chung chỉ có `main`, lịch sử hiện thành danh sách như GitHub Desktop. Commit gộp là một dòng thường.
- Tick từng file hoặc từng đoạn khi lưu.
- Lấy một phần bản về. Màn xem trước liệt kê đủ, hai nút nhận đủ hoặc để sau.
- Diff hai cột, so ảnh, blame, rebase, cherry-pick, tag, amend, console.
- Cột repo. Mỗi lúc app mở một thư mục chương trình, đổi thư mục bằng một nút trên thanh.
- Danh sách remote của Git. Thư mục đã có Git và có remote thì app không hiện và không dùng remote đó.
- Nút Pull request, ô đăng nhập, ô URL `https://`.
- Đẩy nhánh phụ. Đang ở nhánh khác `main` thì không có lấy về và đẩy.

## Kiểu nhìn

Trang là một mặt bàn làm việc sáng, một màu nhấn lục, không khung trình duyệt bọc ngoài app. Mẫu ở `DesignPromt.md` là một sản phẩm chat. GitOnLAN lấy màu, chữ, bo góc, ray, và thẻ. Không lấy luồng chat, ô soạn, hay trang đích giả.

| Việc | Giá trị |
|---|---|
| Nền cửa sổ | `#fcfdfc` |
| Mực | `#131815` |
| Chữ phụ | `#5b655e` |
| Viền tóc | `#e4e9e4` |
| Ray | `#eef1ed` |
| Sàn đọc diff | `#f1f5f1` |
| Màu nhấn | `#0ea968`, chữ trên nền sáng `#0b8a54` |
| Nền nhấn nhạt | `#e7f4ec`, viền `#cde7d7` |
| Dòng đang chọn | `#e8f4ee`, viền `#d2e9db` |
| Chip trung tính | `#f4f7f4`, viền tóc |
| Dòng thêm trong diff | nền `#b7e4c9`, số dòng và dấu `+` là `#085c38` |
| Dòng mất trong diff | nền `#f0cfc4`, chữ `#4e332d` |
| Bo góc | 10px cho chip và dòng, 12px cho thẻ, 16px cho hộp thoại |
| Bóng | chỉ nút chính và thẻ hộp thoại, pha lục, rất nhẹ |

Một màu nhấn cho cửa sổ. Lục dùng cho dấu app, mục ray đang chọn, chữ liên kết, dấu đã xong, và nút chính. Nền dòng thêm trong diff dùng lục đậm hơn nền nhấn nhạt, để không lẫn vào sàn. Nút ghi đè, gỡ, và mở khoá không dùng lục. Không tím, không chàm, không lục neon trên nút, ray, hay thẻ.

Riêng ô diff tô token trong file chữ, để đọc code như một IDE. Từ khoá `#1d4f91`. Chuỗi `#a31515`. Ghi chú nghiêng `#5e6a63`. Số `#0b7a52`. Tên kiểu `#1a6b82`. Chỉ thị `#6b4a42`. Tên thuộc tính `#8a5a12`. Những màu này không dùng ở chỗ khác.

Space Grotesk cho tên thư mục, tiêu đề nhóm, và số lớn. Inter cho câu, nhãn, và nút. JetBrains Mono cho đường dẫn, tên file, tên nhánh, số commit, mã, và dòng giờ. Nhãn phụ có thể cách bằng dấu chấm giữa. Tiếng Việt và tiếng Trung giữ kiểu chữ của ngôn ngữ đó, không viết hoa toàn bộ.

Nút chính là nút đặc `#0ea968`, chữ trắng, bo 12px. Nút thường là nền trắng, viền tóc. Nút đang tắt giảm độ đậm, vẫn đọc được.

Nút việc có icon nét 16px, cùng màu chữ, đứng trước nhãn. Nút cạnh ô đường dẫn ổ chung chỉ còn icon: thư mục là chọn thư mục, dấu cộng là thêm, dấu trừ là gỡ. **Kiểm tra lại** và **Xem khoá** cũng chỉ còn icon. Trên tab Đang sửa, hàng dưới danh sách file và đầu ô diff cũng chỉ còn icon: bỏ tất cả thay đổi, gỡ file hoặc thư mục, bỏ thay đổi file đang chọn, ghi file và huỷ khi đang sửa nội dung, sửa khi file trùng, và ba nút xử lý trùng. **Bỏ đoạn này** trên diff cũng chỉ còn icon. Tooltip giữ nguyên chữ của nút. Nút ghi đè và mở khoá dùng màu chữ của dòng mất, không dùng lục.

## Cửa sổ chính

Một cửa sổ, không viền của Windows. Thanh tác vụ vẫn hiện tiêu đề `GitOnLAN —` cộng tên thư mục chương trình. Chưa có thư mục thì tiêu đề là `GitOnLAN`. Trong trang, mép phải của thanh trên có ba nút thu nhỏ, phóng, và đóng.

Các cỡ dưới đây là pixel CSS. WebView2 phóng theo DPI của màn hình.

- Mở lần đầu 1100×720, hoặc bằng vùng làm việc nếu màn hình nhỏ hơn.
- Thu nhỏ tới 880×460. Màn 1366×768 đặt tỉ lệ 150% chỉ còn khoảng 910×470 cho một cửa sổ, nên mọi màn phải dùng được ở cỡ này.
- Nhỏ hơn thì danh sách và diff cuộn bên trong, nút không bị cắt. Ray giữ 64px.

Cửa sổ mở ở 1100×720, giữa màn hình. Không nhớ cỡ hay vị trí giữa các lần mở. Không ghi registry.

Vạch chia danh sách và diff kéo được. Mỗi bên có bề rộng tối thiểu, nên không kéo tới mức một bên mất hẳn. Tỉ lệ chỉ giữ trong phiên, mặc định danh sách một phần ba. Bấm đúp vạch chia thì về mặc định.

```text
┌────┬ QuanLy                                                [main]  — □ × ┐
│ dấu│ D:\ChuongTrinh\QuanLy                                              │
│    ├ Dải trạng thái ───────────────────────────────────────────────────┤
│ sửa│                                                                    │
│ sử │  Danh sách                         │  Diff, nền #f1f5f1           │
│ ổ  │                                    │                              │
│    ├ Dòng dưới cùng: đang chạy gì, lần đọc ổ gần nhất ─────────────────┤
│ VI └────────────────────────────────────────────────────────────────────┘
```

Ray rộng 64px, nền `#eef1ed`, viền tóc bên phải. Trên cùng là dấu app: `GitOnLAN.png`, ô bo góc 10px. Giữa là ba nút 40px: đang sửa, lịch sử, ổ chung. Nút đang chọn có nền `#e7f4ec`, viền `#cde7d7`, nét icon `#0ea968`. Dưới cùng là nút ngôn ngữ, nền trắng, viền bo `#cde7d7`, chữ mono ngắn `VI`, `中`, hoặc `EN`. Thẻ ngôn ngữ có ba dòng, mỗi dòng một cờ cạnh tên: Việt Nam, Trung Quốc, Anh.

Ba nút ray chỉ hiện khi thư mục chương trình đang mở đã có lịch sử. Chưa có lịch sử thì ray chỉ còn dấu và ngôn ngữ. Vùng chính là màn bắt đầu, mục [Khi chưa có lịch sử](#khi-chưa-có-lịch-sử). File này vẫn gọi ba chỗ đó là tab.

Cửa sổ thứ hai từ cùng thư mục app không mở. Một câu: thư mục này đang mở. Rồi thoát.

Không thanh menu. Mọi việc nằm trên ray, trên thanh, trong thẻ mở từ một nút, trong menu chuột phải của một dòng, hoặc trong hộp thoại.

Khi người dùng quay về cửa sổ app, danh sách file đang sửa tải lại. F5 cũng tải lại và đọc lại các ổ.

Kéo cửa sổ bằng thanh trên, trừ các nút. Danh sách và diff không phải vùng kéo.

## Thanh đầu

Một hàng dính trên vùng chính, viền tóc phía dưới. Từ trái:

- **Thư mục chương trình.** Dòng trên là tên thư mục, Space Grotesk khoảng 15px. Dòng dưới là đường dẫn, JetBrains Mono, chữ phụ, cắt giữa bằng dấu lửng khi hẹp. Tooltip là cả đường dẫn. Bấm mở một thẻ: các thư mục đã mở gần đây, thư mục đang mở có dấu chọn, rồi **Chọn thư mục khác…**. Danh sách trong thẻ cuộn khi dài. Chọn một mục là đổi sang thư mục đó. Danh sách file, lịch sử, nhánh, và danh sách ổ chung tải lại theo `.git` và `.gitonlan` của thư mục mới.
- **Nhánh.** Chip mono, icon nhánh, hiện tên nhánh đang đứng. Bấm mở hộp thoại nhánh.

Bên phải hàng là nút thu nhỏ, phóng to, và đóng. Thanh này không có **Lấy về** và **Đẩy**.

**Ngôn ngữ** nằm ở đáy ray. Bấm mở ba mục: Tiếng Việt, 简体中文, English. Đổi là đổi chữ trên cửa sổ đang mở, kể cả hộp thoại đang mở. Đường dẫn, tên file, tên người, tên nhánh, và message cũ giữ nguyên.

**Lưu** không nằm trên thanh. Nó nằm trong form tab Đang sửa, vì phải có loại và tóm tắt.

**Đẩy** không tạo lần lưu. Nút đẩy ở tab Ổ chung. **Lưu** trên `main` đọc các ổ trước. Ổ có bản mới thì chưa lưu, form giữ nguyên, hộp thoại xem trước mở ngay. Không có bản mới thì chỉ lưu trên máy. Đang có file chưa lưu mà bấm **Đẩy** thì chỉ đẩy các lần lưu đã có. Toast nói rõ các file chưa lưu không nằm trong lần đẩy này.

**Lấy về** chưa ghi file. Mở từ **Lấy về ổ này** trên tab Ổ chung, hoặc từ **Xem bản mới** trên dải trạng thái. Có nhiều ổ đang giữ bản mới thì hỏi lấy từ ổ nào, ổ mới nhất có dấu đề xuất. Rồi mở hộp thoại xem trước. Một ổ thì mở thẳng hộp đó. Đang khớp thì một toast báo đang khớp.

Đang ở nhánh khác `main` thì lấy về và đẩy không chạy. Dải trạng thái giữ một câu: đang ở nhánh thử, chuyển về `main` để lấy về và đẩy.

Chưa khai ổ nào thì dải trạng thái nói chưa có ổ chung.

## Dải trạng thái

Nằm dưới thanh, ẩn khi không có việc cố định nào còn đúng. Chỉ việc đang dở và nhắc nhở còn đúng thì ở đây: gộp dở, việc của công cụ khác, chưa có nhánh `main`, không đứng trên nhánh, thiếu người sửa, đang ở nhánh thử, chưa có ổ, ổ có lần lưu mới, ổ chưa có lịch sử, chưa đọc được ổ, thiếu thư mục `git`.

Mỗi việc một dòng. Nhiều việc thì nhiều dòng, xếp dọc, không đè lên nhau. Mỗi dòng có icon và nền theo loại: xong nền `#e7f4ec` chữ `#0b8a54`, lỗi nền `#f8efec` chữ `#8a3a30`, cảnh báo nền `#fbf6ea` chữ `#6e5316`, nhắc nền `#eef3f7` chữ `#2a4558`. Có việc thì nút thường đứng cạnh câu. Nút đóng ẩn dòng đó cho đến khi tình trạng đổi, hoặc đến khi mở thư mục khác.

```text
Đang gộp dở, còn 2 file trùng.                         [Xử lý file trùng]  ×
Thư mục này chưa có nhánh main, đang đứng ở master.   [Đổi tên thành main] ×
Ổ có 2 lần lưu mới của Trần Thị B.                     [Xem bản mới]       ×
MAY-5 chưa có lịch sử.                                 [Xem ổ]             ×
```

**Xem bản mới** mở hộp thoại xem trước. **Xem ổ** chuyển sang tab Ổ chung.

Kết quả vừa xong không chiếm dải này. Lưu xong, đang khớp, đẩy xong, chưa lưu vì ổ có bản mới, file chưa lưu không nằm trong lần đẩy: một toast góc dưới phải. Toast dùng cùng các loại màu đó và có icon. Tự biến sau vài giây. Có nút thì nút nằm trên toast. Đưa chuột vào thì toast chờ thêm. Đóng được bằng ×.

## Tab Đang sửa

Giống Changes của GitHub Desktop, bỏ ô tick file.

```text
┌ File đang sửa ─────────────┬ Diff file đang chọn ───────────────────┐
│ Sẽ lưu (2)     Cây Phẳng  │ Form\DonHang.cs                        │
│   Form\DonHang.cs    Sửa   │ - lưu khi thiếu số lượng               │
│   Form\In.cs         Thêm  │ + lưu sau khi có số lượng              │
├────────────────────────────┴────────────────────────────────────────┤
│ Loại [Sửa lỗi ▾]  Tóm tắt [Sửa nút lưu đơn hàng__________________]  │
│ Phần [___________]  Đã sửa [______________]  Lý do [______________]  │
│ Sẽ ghi: [Sửa lỗi] Sửa nút lưu đơn hàng   [Lưu với tên Nguyễn Văn A] │
└─────────────────────────────────────────────────────────────────────┘
```

Danh sách có nhóm **Sẽ lưu**: mọi file đang đổi đi vào lần lưu sau. Nhóm trống thì ẩn. File đúng `.gitignore` không hiện. `.gitonlan` cũng không hiện.

Mỗi dòng có icon loại file, tên, rồi trạng thái bằng chữ. Chữ trạng thái là Thêm, Sửa, Xóa theo ngôn ngữ đang chọn. Thêm đi với nền `#e7f4ec`, Xóa đi với nền `#f8f1ee`. Màu trạng thái chỉ đi kèm chữ. Icon lấy từ Material Icon Theme, giấy phép MIT, nhúng trong exe. Không gọi extension, không tải icon lúc chạy.

Cạnh **Sẽ lưu** có công tắc **Cây** và **Phẳng**. Cùng một lựa chọn với danh sách file ở tab Lịch sử, nhớ cho lần mở sau. **Cây** nhóm theo thư mục. Thư mục đứng trước file, rồi sắp theo tên. Mỗi dòng chỉ hiện tên của cấp đó, chữ mono, thụt theo cấp. Dòng dài thì cắt, tooltip là cả đường dẫn. Bấm thư mục thì đóng hoặc mở cấp đó. Mở sẵn mọi thư mục. File ở thư mục gốc thẳng hàng với icon thư mục. Danh sách không có thư mục con thì **Cây** cũng hiện từng file, không thêm một dòng thư mục trống. **Phẳng** là một dòng một file, cả đường dẫn tương đối, sắp theo đường dẫn.

Đầu danh sách có công tắc hai kiểu nhìn: **Đang sửa** và **Cả thư mục**. Không thêm tab thứ tư trên ray. Form lưu vẫn nằm dưới, vì sau khi gỡ, phần xoá hiện ở **Đang sửa** và người dùng tự bấm **Lưu**.

**Đang sửa** là danh sách ở trên. Dưới danh sách có nút **Gỡ file hoặc thư mục…** cho đường dẫn không hiện trong danh sách. Hộp thoại chỉ liệt kê thư mục chương trình, mở từng cấp. Mỗi dòng có ô chọn. Chọn được nhiều file và nhiều thư mục cùng lúc. Chọn một thư mục là chọn cả thư mục đó; file bên trong không được chọn thêm. `.git` và `.gitonlan` không hiện. `.gitignore` và `.gitattributes` hiện nhưng không chọn được. Đường dẫn đang bị bỏ qua có nhãn **Bỏ qua** và không chọn để gỡ. Ô tìm chỉ lọc trong dự án này. Cùng hộp thoại có **Đưa lại vào bản chung**: danh sách các quy tắc đúng một đường dẫn, mỗi dòng một ô chọn. Nút việc tắt khi chưa chọn gì. Nút mặc định là **Huỷ**.

**Cả thư mục** là cây của thư mục chương trình, mở từng cấp. `.git` và `.gitonlan` không hiện. Thư mục đứng trước file, rồi sắp theo tên. Mỗi dòng là tên, không phải cả đường dẫn, chữ mono, thụt theo cấp. Dòng dài thì cắt, tooltip là cả đường dẫn.

Dòng không có nhãn là file đang nằm trong bản chung và chưa sửa. File đang đổi dùng cùng chữ Thêm, Sửa, Xóa. File đang bị bỏ qua có nhãn **Bỏ qua**, chữ nhạt. Bấm thư mục thì tải cấp con của thư mục đó, không tải cả cây một lần.

Chọn file chữ đang đổi thì diff bên phải như kiểu nhìn Đang sửa. Chọn file đang nằm trong bản chung và chưa sửa thì ô diff một câu: đang nằm trong bản chung, chưa có sửa. Không mở nội dung file để sửa.

Chuột phải một file hoặc một thư mục trong cây:

- **Gỡ khỏi bản chung…** khi đường dẫn còn trong bản chung hoặc chưa từng lưu. Hỏi một lần. Câu hỏi nói bản trên máy này vẫn giữ, lần lưu tới ghi là đã xoá, và không nhận lại. Nút mặc định là **Huỷ**.
- **Đưa lại vào bản chung** khi chính đường dẫn đó đang bị bỏ qua.
- Với file đang đổi: thêm **Bỏ thay đổi…**.

Chuột phải một file trong kiểu nhìn Đang sửa, hoặc phím menu:

- **Gỡ khỏi bản chung…** Hỏi một lần, cùng câu với trên cây. Nút mặc định là **Huỷ**.
- **Bỏ thay đổi…** Hỏi một lần. Nút mặc định là **Huỷ**.

Dưới danh sách file, hai nút chỉ icon: **Bỏ tất cả thay đổi** và **Gỡ file hoặc thư mục…**. Bỏ tất cả hỏi một lần, cùng câu kiểu bỏ từng file nhưng cho mọi thay đổi chưa lưu. File đang trùng không bị bỏ. Nút mặc định là **Huỷ**.

Chưa có dòng nào: giữa vùng danh sách là câu không có thay đổi. Nhóm **Sẽ lưu** trống thì nút lưu tắt.

Chọn một file thì diff bên phải đổi theo.

- File chữ: một cột, vài dòng ngữ cảnh, dòng mất và dòng thêm. Dòng mất một màu nền, dòng thêm màu nền khác, có dấu `-` và `+` phía trước. Mỗi đoạn có nút icon **Bỏ đoạn này**. Hỏi một lần. Nút mặc định là **Huỷ**.
- Đầu diff có nút icon **Bỏ thay đổi…**. File chữ đang đổi sửa kiểu VS Code Source Control: ô rộng thì **Trước** (bản cũ, chỉ xem) | mũi tên từng đoạn (trái→phải = bỏ đoạn đó) | **Sau** (bản mới có nền thêm/mất, gõ trực tiếp); bấm dòng ở Trước thì con trỏ Sau nhảy tới dòng tương ứng. Ô hẹp thì một luồng inline: dòng mất hiện đỏ xen kẽ (không sửa), dòng file hiện tại sửa tại chỗ. Đã sửa nội dung thì hiện **Ghi file** và **Huỷ**. **Ghi file** ghi vào thư mục chương trình. File trùng thì vẫn có **Sửa** mở cả ô. File không phải chữ và file đã xoá thì không sửa được.
- File mới: toàn dòng thêm.
- File xóa: toàn dòng mất.
- File không phải chữ: tên file, trạng thái, một câu không xem từng dòng. Không vẽ ảnh.
- Diff dài hơn 5.000 dòng thì cắt, dòng cuối nói còn bao nhiêu dòng chưa hiện.

Diff dùng JetBrains Mono. Chữ giao diện dùng Inter, tiêu đề dùng Space Grotesk. Ba font nhúng trong exe.

### Form gửi

Form là một thẻ trắng, bo 12px, viền tóc, dính dưới tab Đang sửa. Nút gửi là nút chính. Năm ô, đúng bản chức năng.

| Ô | Cách nhập | Bắt buộc |
|---|---|---|
| Loại | Danh sách: Thêm chức năng, Sửa lỗi, Chỉnh giao diện, Cập nhật khác | Có |
| Tóm tắt | Một dòng | Có |
| Màn hình / phần chương trình | Một dòng | Không |
| Đã sửa gì | Một dòng | Không |
| Lý do | Một dòng | Không |

Loại không có mục trống. Bốn nhãn loại đổi theo ngôn ngữ đang chọn. Câu lưu vào lịch sử dùng ngôn ngữ lúc bấm gửi. Nhãn ô bắt buộc có dấu `*` đỏ ngay sau chữ: Loại, Tóm tắt, Người sửa. Ba ô kia không có dấu này.

Cạnh ô **Tóm tắt** là nút **Người sửa**, có icon người và hiện tên đang chọn. Nhãn có dấu `*` đỏ. Bấm mở một thẻ: danh sách tên đã dùng, tên vừa dùng đứng đầu, tối đa 10. Danh sách cuộn. Ô gõ tên mới nằm dưới danh sách và luôn hiện. Bấm một tên là chọn tên đó. Mỗi dòng có nút **Bỏ**. Bỏ thì dòng dưới lên thế chỗ, thẻ không đổi vị trí, và thẻ vẫn mở. Enter trong ô gõ thì thêm và chọn tên đó. Tên này đi vào commit, commit gộp, và khoá. Trống thì nút lưu tắt, dải trạng thái nói cần có người sửa. Màn chưa có lịch sử cũng có nút này, vì commit đầu cần tên.

Dưới form, ô chỉ đọc nhãn **Sẽ ghi**, cao ba dòng. Nội dung là message ghép sẵn, ô trống thì không có dòng đó. Để người dùng thấy câu sẽ nằm trong lịch sử trước khi lưu.

Chữ trên nút lưu:

| Đang ở | Chữ trên nút | Việc làm |
|---|---|---|
| `main` | Lưu với tên Nguyễn Văn A | Đọc ổ trước. Không có bản mới thì chỉ lưu trên máy |
| Nhánh khác | Lưu vào nhánh `thu-in-don` | Chỉ commit, không đẩy |

Tên người và tên nhánh trên nút không dịch. Đổi người sửa trong ô cạnh tóm tắt thì chữ trên nút đổi ngay.

Nút lưu bật khi đã có người sửa, tóm tắt không chỉ là khoảng trắng, và nhóm **Sẽ lưu** có file. Đang gộp dở thì form tắt cho tới khi hết file trùng.

Commit vừa tạo thì tóm tắt và ba ô phụ xoá ngay, danh sách file đang sửa tải lại ngay. Loại và tên người giữ nguyên. Chưa đẩy. Toast nói đã lưu trên máy, kèm nút sang tab Ổ chung. Kết quả từng ổ hiện khi người dùng bấm **Đẩy** ở tab đó.

Ổ có bản mới thì chưa tạo commit. Form giữ nguyên. Toast nói chưa gửi, kèm nút xem bản mới, và hộp thoại xem trước mở ngay. Đây là đường đi thường ngày khi hai người cùng gửi trong một buổi, không phải lỗi.

Nếu ổ vừa nhận commit của máy khác sau lúc kiểm tra, commit vừa tạo vẫn nằm trên máy và hộp thoại xem trước vẫn mở.

Ctrl+Enter ở trong form thì bấm nút lưu nếu nút đang bật. Enter trong ô tóm tắt chỉ chuyển xuống ô sau, không lưu.

## Tab Lịch sử

```text
┌ Lịch sử ──────────────────────────────┬ Commit đang chọn ─────────────────────────┐
│ [Lọc theo mô tả, tên người, hoặc mã]  │ [Sửa lỗi] Sửa nút lưu đơn hàng            │
│                                       │                                           │
│ main  [Sửa lỗi] Sửa nút lưu đơn hàng  │ Phần: Màn hình đơn hàng                   │
│ Nguyễn Văn A · 10/12 20:25 · 8ce8260  │ Đã sửa: Nút lưu không ghi đơn…            │
│ · MAY-1                               │ Nguyễn Văn A · 10/12 20:25 · 8ce8260      │
│                                       │ · MAY-1                                   │
│ Gộp bản từ ổ chung                    ├ Đường dẫn              Trạng thái ───────┤
│ Nguyễn Văn A · 10/12 19:02 · a1b2c3d  │ Form\DonHang.cs        Sửa                │
│                                       │ Form\InDon.cs          Thêm               │
│ [Thêm chức năng] In đơn               ├ Sửa   Form\DonHang.cs ────────────────────┤
│ Trần Thị B · 09/12 16:40 · f9fdf0c    │ … void Luu()                              │
│ · MAY-3                               │ 14        if (don == null) return;       │
│                                       │    −      Ghi(don);                      │
│                                       │ 14 +      if (!KiemTra(don)) return;     │
│                                       │ 15 +      Ghi(don);                      │
└───────────────────────────────────────┴───────────────────────────────────────────┘
```

Bên trái là danh sách commit của nhánh đang đứng. Mỗi commit một hàng, hai dòng. Không có tiêu đề cột.

Dòng trên là câu mô tả đúng chữ đã lưu, không dịch. Nhánh cục bộ nào trỏ vào commit thì tên nhánh đứng trước câu mô tả.

Dòng dưới là tên người, giờ địa phương, mã commit ngắn bảy ký tự, và tên máy của các ổ đang đứng ở commit đó theo lần đọc ổ gần nhất. Chưa đọc được ổ thì không có tên. Dòng dài thì cắt bằng dấu lửng. Phần cắt vẫn đọc đủ trong ô message bên phải.

Ô lọc phía trên danh sách. Lọc theo nội dung message, tên người, tên nhánh, tên ổ, hoặc đầu mã commit. Xoá ô lọc thì hiện lại đủ. Không có dòng khớp thì một câu trong danh sách.

Mở lịch sử và mỗi lần tải lại thì commit đang xem được giữ. Chưa xem commit nào thì chọn commit đầu.

Bên phải, từ trên xuống:

- **Message đầy đủ.** Đúng message đã lưu, kể cả các dòng Phần, Đã sửa, Lý do nếu có. Cuối ô là tên người, giờ, mã commit ngắn, và ổ nếu có. Message dùng Inter, mã và tên file dùng JetBrains Mono. Cao tối đa sáu dòng, dài hơn thì cuộn trong ô. Đây là chỗ đọc lại ba ô phụ của form gửi, và đọc ổ nào đang đứng ở commit đó.
- **File** của commit đó, cùng kiểu với tab Đang sửa: icon, tên hoặc đường dẫn, rồi trạng thái bằng chữ có màu nền nhạt. Công tắc **Cây** / **Phẳng** dùng chung với tab Đang sửa. Cao theo số file, tối đa khoảng tám dòng, nhiều hơn thì cuộn. Commit không đổi file thì một câu trong bảng, không có công tắc.
- **Dòng đang xem:** trạng thái và đường dẫn của file đang chọn, đường dẫn bằng JetBrains Mono, dài thì cắt cuối.
- **Diff** của file đang chọn. Chọn commit thì file đầu được chọn, diff hiện ngay. Commit gộp thì so với bản của máy đã gộp, tức cha thứ nhất.

Diff dùng JetBrains Mono, trong khung bo 12px trên sàn `#f1f5f1`. Ô diff rộng từ 840px thì hai cột: trái là bản trước, phải là bản sau, tiêu đề cột theo ngôn ngữ đang chọn. Dòng ngữ cảnh đứng cùng hàng hai bên. Số dòng cột trái là bản cũ, cột phải là bản mới. Dòng mất chỉ ở cột trước, dòng thêm chỉ ở cột sau. Hai bên lệch số dòng thì phía ngắn chừa hàng trống để đoạn sau vẫn thẳng hàng. Ô hẹp hơn 840px thì một cột. Đang sửa file chữ trên tab Đang sửa: rộng thì Trước | mũi tên bỏ từng đoạn | Sau (tô màu thêm, sửa tại chỗ); hẹp thì inline như VS Code — dòng mất đỏ xen kẽ, dòng hiện tại sửa tại chỗ. Bấm dòng ở Trước (khi hai cột) thì con trỏ Sau nhảy tới dòng bản sau. Kéo vạch chia hoặc đổi cỡ cửa sổ thì đổi kiểu theo bề rộng đó; khi đang hai cột, chỉ về một cột / inline sau khi ô hẹp hơn 780px, để kéo sát ngưỡng không nhấp nháy. Không hiện dòng máy của Git (`diff --git`, `index`, `---`, `+++`). Mỗi dòng code có số dòng ở rãnh trái, rồi dấu `+` hoặc `-` nếu dòng thêm hoặc mất. Ở một cột, dòng ngữ cảnh chỉ có số dòng của bản mới, dòng mất lấy số dòng của bản cũ. Đoạn nào Git có tên hàm thì một dòng `…` cộng tên đó, nền `#eef1ed`, không có số dòng.

Nền dòng thêm `#b7e4c9`, số dòng và dấu `+` là `#085c38`. Nền dòng mất `#f0cfc4`, chữ `#4e332d`. Đoạn chữ thực sự đổi trong một dòng được tô đậm hơn: thêm `#86d0ac`, mất `#e7b4a8`. Token giữ màu của ô diff, kể cả khi nằm trên nền thêm hoặc mất. File mới toàn dòng thêm, số dòng từ 1. File xoá toàn dòng mất. File không phải chữ: tên, trạng thái, một câu không xem từng dòng. Không vẽ ảnh. Diff dài hơn 5.000 dòng thì cắt, dòng cuối nói còn bao nhiêu dòng chưa hiện. Không có dòng chữ thì một câu trong ô diff.

Chuột phải một lần lưu: **Hoàn lần lưu này**. Không có xoá lần lưu, không có sửa message, không có cherry-pick. Với lần lưu gộp, mục này tắt, kèm một câu: lần lưu gộp không hoàn được.

**Hoàn** hỏi một lần. Đồng ý thì đảo lần lưu đó thành thay đổi chưa lưu, mở tab Đang sửa, điền sẵn tóm tắt `Hoàn: ` cộng câu mô tả cũ, theo ngôn ngữ đang chọn (`撤销: `, `Revert: `). Loại để người dùng chọn. Chưa lưu cho đến khi bấm nút lưu. Trùng file thì sang tab Đang sửa trước.

## Tab Ổ chung

Các app kia chỉ có danh sách remote với URL và nút fetch. Ở đây mỗi ổ có kết nối, quan hệ với máy này, kết quả lần đẩy gần nhất, và khoá.

Danh sách ổ là của thư mục chương trình đang mở, đọc từ `.gitonlan` trong thư mục đó. Đổi thư mục thì bảng đổi theo.

```text
[ \\MAY-1\dev\quan-ly.git                    ] [thư mục] [+]

Ổ            Kết nối    Quan hệ                            Lần đẩy vừa rồi     Khoá   Commit trên ổ
\\MAY-1\...  Tới được   Khớp, cũ hơn MAY-2                 Đã đẩy              —      8ce8260 [Sửa lỗi] Sửa…  Văn A  10/12
\\MAY-2\...  Tới được   Ổ có bản mới                       Ổ có bản mới        —      f9fdf0c [Thêm chức…     Thị B  10/12
\\MAY-3\...  Tới được   Máy này có bản mới, cũ hơn MAY-2   Đang bị khoá        PC-01  de892ac [Sửa lỗi] Lỗi…  Văn A  09/12
\\MAY-4\...  Không tới  —                                  Không kết nối được  —      —
\\MAY-5\...  Tới được   Ổ trống                            Ổ trống, chưa tạo   —      —

Đọc lần cuối 20:31
[Kiểm tra lại] [Lấy về ổ này] [Cập nhật ổ cũ] [Xem khoá]              [Bỏ khỏi danh sách] [Ghi đè ổ này…]
```

Cột đường dẫn cắt giữa, tooltip là cả UNC. Trên thẻ chỉ có hai nhãn. Kết nối là **Kết nối được** hoặc **Không kết nối được**. Commit so với máy này chỉ hiện khi khác nhau: **Mới hơn máy**, **Cũ hơn máy**, hoặc **Cần gộp** khi hai bên rẽ nhánh. Khớp thì không thêm nhãn. Ổ trống, không chung gốc, và có file sẵn không thành nhãn; nút trên thẻ vẫn theo tình trạng đó.

Ổ trống là đường dẫn tới được nhưng chưa có lịch sử. Không chung gốc là ổ và máy này không có commit chung nào, gặp khi thư mục chương trình đã có Git riêng từ trước.

Các cột còn lại: kết quả lần đẩy gần nhất, khoá, rồi commit trên ổ gồm mã ngắn, câu mô tả, tên người, và lúc.

Các nút nằm dưới bảng và bật theo dòng đang chọn. Menu chuột phải của dòng có cùng các mục.

| Nút | Bật khi | Việc làm |
|---|---|---|
| **Kiểm tra lại** | Luôn bật | Đọc từng ổ tới được. Không ghi gì lên ổ, không sửa thư mục chương trình |
| **Đẩy** | Đang ở `main` và còn ổ chưa khớp | Không chọn ổ nào thì đẩy `main` hiện tại lên mọi ổ đã khai, trừ ổ đã khớp commit với máy này. Đang chọn một hoặc nhiều ổ thì chỉ đẩy các ổ đó, cũng bỏ qua ổ đã khớp. Không tạo commit. Không chọn thì chữ trên nút kèm số commit chưa đẩy. Đang chọn thì chữ kèm số ổ còn phải đẩy. Mọi ổ trong lần đẩy đã khớp thì nút ẩn |
| **Lấy về ổ này** | Ổ đang chọn có bản mới hoặc lệch hai hướng | Mở hộp thoại xem trước với ổ đó |
| **Tạo trên ổ này** | Ổ đang chọn là ổ trống, và máy này đang ở `main` | Hỏi một lần, câu hỏi ghi cả đường dẫn. Rồi tạo repo bare trên ổ và đẩy `main` của máy này lên |
| **Ghép với ổ này…** | Ổ đang chọn không chung gốc với máy này, và máy này đang ở `main` | Đưa `main` theo ổ đó và mở tab Đang sửa |
| **Cập nhật ổ cũ** | Có ổ cũ hơn một ổ khác đang tới được | Hỏi một lần, kể tên các ổ sẽ được cập nhật. Rồi lấy khoá từng ổ cũ và đưa lên bằng ổ mới nhất |
| **Xem khoá** | Ổ đang chọn bị khoá | Mở hộp thoại khoá |
| **Bỏ khỏi danh sách** | Có ổ đang chọn, không đang đẩy ổ đó | Hỏi một lần, rồi bỏ ổ khỏi `.gitonlan` của thư mục đang mở. Không xoá gì trên ổ |
| **Ghi đè ổ này…** | Ổ đang chọn lệch hai hướng với máy này | Mở hộp thoại ghi đè |

**Ghi đè ổ này…** đứng tách về bên phải, cạnh **Bỏ khỏi danh sách**, không đứng chung cụm với các nút thường.

**Lấy về ổ này**, **Tạo trên ổ này**, và **Ghép với ổ này…** dùng chung một chỗ trên hàng nút, vì một ổ chỉ ở một trong ba tình trạng đó. Chữ trên nút theo quan hệ của ổ đang chọn. Ổ không ở tình trạng nào thì nút mang chữ **Lấy về ổ này** và tắt. Hàng nút nhờ vậy vẫn vừa cửa sổ 880 pixel.

Mỗi thẻ là một hình chữ nhật nằm ngang. Danh sách hẹp thì một cột, thẻ hết bề rộng. Bề ngang đủ cho hai thẻ từ khoảng 640px mỗi thẻ thì chia thêm cột, số cột tăng theo chỗ trống. Trái là ô chọn, tên máy và đường dẫn. Giữa là kết nối, quan hệ, lần đẩy và commit trên ổ. Phải là các nút của thẻ. Mỗi thẻ ổ có ô chọn và nút **Đẩy ổ này**, trừ ổ trống, ổ không chung gốc, và ổ đã khớp commit với máy này. Ổ đã có commit thì thẻ có thêm **Xem lịch sử**. Bấm nút đó, bấm dòng commit trên thẻ, hoặc chọn mục đó trong menu thì mở hộp thoại. App đọc ổ, không lấy khoá, không sửa thư mục chương trình. Trái là danh sách commit của `main` trên ổ, cùng hai dòng với tab Lịch sử. Phải là message đầy đủ, danh sách file, và diff. Không có hoàn lần lưu. Đường dẫn ổ nằm trên danh sách. Ổ đã khớp thì nút đẩy trên thẻ và trong menu ẩn. Lần đẩy gần nhất hiện trên thẻ khi vừa đẩy: đã đẩy, không kết nối được, mới hơn máy, đang bị khoá, hoặc lỗi kèm câu Git. Trong lúc đẩy, thẻ đó ghi đang đẩy. Dấu **Đề xuất** chỉ nằm trong hộp chọn ổ lúc lấy về, không nằm trên thẻ.

Thêm một ổ chỉ lưu đường dẫn vào `.gitonlan` của thư mục đang mở, rồi đọc ổ đó. Ổ chưa có lịch sử hiện là ổ trống. App không tự tạo repo bare khi thêm ổ hay khi đẩy. Việc đó chỉ chạy ở lần tạo bản gốc và ở nút **Tạo trên ổ này**, để gõ sai đường dẫn không sinh ra một repo lạ.

**Chọn thư mục** mở hộp chọn thư mục của Windows, cùng kiểu với **Chọn thư mục khác…**. Lần đầu mở ở mục Mạng để trỏ thư mục máy khác đang chia sẻ, sau đó nhớ chỗ vừa chọn. Chọn thư mục là đủ, không chọn file `.git`. Đường dẫn kết thúc bằng `\.git` thì app lưu thư mục chứa nó. Thư mục bare tên `ten.git` giữ nguyên. Chọn xong thì đường dẫn được thêm như bấm **Thêm**. Thư mục nằm trên ổ đĩa đã ánh xạ thì app lưu dạng UNC. Ô đường dẫn vẫn để dán UNC, kể cả thư mục chưa có. Ô gợi ý là `\\MAY\share\thu-muc`.

## Khi chưa có lịch sử

Màn này thay ba tab khi chưa chọn thư mục, khi thư mục đang mở chưa có `.git`, hoặc khi `.git` chưa có commit nào. Ngôn ngữ vẫn ở ray. Người sửa nằm trên màn này, vì commit đầu cần tên. **Nhánh** tắt.

Từ trên xuống: đường dẫn thư mục chương trình và nút **Chọn thư mục**, danh sách ổ chung với ô UNC và ba nút icon **Chọn thư mục**, **Thêm**, **Bỏ**, danh sách ổ đã khai (cuộn khi dài), ô **Người sửa**, rồi hai nút việc. Dưới mỗi nút việc một câu. **Chọn thư mục** cạnh ô UNC mở hộp thư mục của Windows, mặc định ở mục Mạng.

Danh sách ổ chung là của thư mục đang chọn. Chọn thư mục xong, app đọc `.gitonlan` trong đó và hiện ngay các ổ đã khai, nếu có. Thêm hay gỡ một ổ thì ghi thẳng vào `.gitonlan` của thư mục đó. Chưa chọn thư mục thì phần danh sách ổ tắt.

**Tạo bản gốc.** Thư mục đang chọn là bản đúng nhất. App sẽ tạo lịch sử trên máy này rồi đẩy lên các ổ tới được.

**Ghép máy này.** Ổ chung đã có lịch sử. App so file với một ổ máy này nối được.

Chưa chọn thư mục chương trình thì cả hai nút tắt. Tạo bản gốc không chặn khi danh sách ổ trống. Xong việc, kết quả nói chưa có ổ nào nhận bản. Có ổ mà không tới được thì vẫn tạo lịch sử trên máy, rồi liệt kê ổ bỏ qua.

Thư mục đã lưu không còn thì cùng màn này, thêm một câu ở trên: không thấy thư mục chương trình ở chỗ cũ, hãy chọn lại. Thư mục đã chuyển chỗ hoặc đổi tên thì chọn vị trí mới là vào thẳng ba tab, vì lịch sử và danh sách ổ nằm trong chính thư mục đó.

### Thư mục đã có Git

Chọn một thư mục đã có `.git` và đã có commit thì không qua màn bắt đầu. Cửa sổ vào thẳng ba tab, tab Ổ chung hiện danh sách đọc từ `.gitonlan`. App không hỏi gì về lịch sử cũ, remote, hay stash có sẵn, vì app không đụng tới chúng.

| Gặp | Trên màn |
|---|---|
| Chưa khai ổ nào | Dải trạng thái: chưa có ổ chung, nút **Xem ổ** |
| Chưa có nhánh `main` | Hộp hỏi một lần: ổ chung chỉ nhận `main`, đổi tên nhánh `master` đang đứng thành `main`? **Đổi tên** và **Để sau**. Để sau thì dải trạng thái giữ câu đó và nút **Đổi tên thành main** |
| Thư mục nằm trong một repo lớn hơn | Hộp hỏi ghi đường dẫn thư mục gốc của repo. **Mở thư mục gốc** và **Huỷ**. Huỷ thì giữ thư mục đang mở trước đó |
| `.git` là file | Một câu: thư mục này là worktree phụ hoặc submodule, app không mở |
| Đang dở rebase, cherry-pick, bisect, hoặc một lần hoàn commit do công cụ khác bắt đầu | Dải trạng thái: hãy hoàn tất bằng công cụ đã bắt đầu việc đó. Form gửi, **Lấy về**, **Đẩy**, **Nhánh**, và **Hoàn lần lưu này** tắt |
| Đang dở một lần hoàn do app bắt đầu, còn file trùng | Dải trạng thái giữ câu còn file trùng và nút **Xử lý file trùng**, như một lần gộp dở |

Việc tiếp theo nằm ở tab Ổ chung, theo quan hệ của từng ổ: **Tạo trên ổ này** với ổ trống, **Ghép với ổ này…** với ổ không chung gốc, còn lại lấy về và đẩy như thường.

### Tạo bản gốc

1. Đã có thư mục và tên người. Thiếu tên thì dừng ở thanh, chưa mở hộp thoại.
2. Hộp thoại file bỏ qua. Bấm **Tiếp tục** thì app ghi `.gitignore` theo mục còn chọn, ghi `.gitattributes`, file nào đã có thì chỉ thêm dòng còn thiếu, commit câu `Bản đầu tiên` theo ngôn ngữ đang chọn, rồi đẩy.
3. Trong lúc chạy, màn bắt đầu hiện tên ổ đang đẩy. Chưa xong thì chưa vào ba tab.
4. Xong, vào tab Ổ chung. Toast kể ổ đã đẩy và ổ không tới được. Ổ đã có lịch sử thì dừng cả bước tạo, câu trên màn nói hãy dùng **Ghép máy này**, không tạo dòng lịch sử thứ hai.

### Ghép

Bấm **Ghép máy này** hoặc **Ghép với ổ này…** thì app đưa `main` theo ổ và mở tab Đang sửa. Không có hộp thoại chọn file. File chỉ có trên ổ được lấy vào thư mục. Phần còn lệch là thay đổi chưa gửi. Form trống để người dùng gửi. App không tự commit lúc ghép.

Trên tab có một dải: đang ghép với ổ nào, nhánh `truoc-ghep-...` nếu có, **Huỷ ghép**, và **Xong ghép** khi không còn thay đổi. **Huỷ ghép** hỏi một lần, nút mặc định là **Huỷ**.

App bị tắt khi lần ghép chưa lưu và chưa huỷ thì lần mở sau vào tab Đang sửa với đúng ổ đó. Một câu trên dải: lần ghép trước chưa xong. **Huỷ ghép** vẫn đưa thư mục về như trước lúc ghép.

## Hộp thoại

Hộp thoại là một thẻ giữa cửa sổ, bo 16px, viền tóc, nền trắng, bóng nhẹ. Phía sau là một lớp mờ trên nền cửa sổ. Esc luôn là huỷ hoặc để sau, không bao giờ là ghi đè, mở khoá, hay đồng ý lấy về.

Hộp thoại có danh sách và diff thì đổi cỡ được, cùng cỡ tối thiểu với cửa sổ chính. Riêng **Chọn thư mục khác…** và **Chọn thư mục** cạnh ô ổ chung mở hộp chọn thư mục của Windows, vì đó là hộp của hệ thống. Hộp của ổ chung mở mặc định ở mục Mạng.

### File không đưa vào lịch sử

Hộp thoại trước commit đầu. Danh sách ô chọn, mặc định được chọn. Nhãn là đúng mẫu file, không dịch: `bin/`, `obj/`, `Exe/`, `.vs/`, `*.user`, `*.suo`, `TestResults/`, `*.log`, `*.pdb`, `*.cache`, `UpgradeLog*.htm`, `_UpgradeReport_Files/`, `packages/`.

Dòng `packages/` có thêm một câu: bỏ chọn nếu nhóm vẫn đưa gói NuGet vào lịch sử vì máy build không restore được.

Thư mục đã có `.gitignore` thì một câu trên danh sách: file đang có được giữ nguyên, app chỉ thêm các mục chưa có. Mục đã có sẵn trong file thì ô chọn tắt, kèm chữ **Đã có**, vì app không xoá dòng nào của file đó.

**Tiếp tục** ghi các mục còn chọn. **Huỷ** không tạo commit.

### Ghép máy

Không còn hộp thoại. Bấm **Ghép máy này** ở màn bắt đầu, hoặc **Ghép với ổ này…** trên tab Ổ chung, thì vào tab Đang sửa như mục Ghép. File khác nội dung: cột diff ghi **Bản trên ổ** và **Bản trên máy**, có nút **Dùng bản trên ổ** và **Tôi đã sửa tay xong**, hoặc bỏ từng đoạn / bỏ cả file. Sau **Lưu**, mọi file còn lệch lúc đó hiện trong lịch sử của lần lưu đó.

Chưa tới ổ nào thì nói vậy và không ghép. Mở từ tab Ổ chung thì dải trên tab Đang sửa nói lịch sử đang có trên máy được giữ trong nhánh `truoc-ghep-<thời điểm>`, còn `main` theo ổ chung.

Mặc định giữ những file đang nằm trên máy, và lấy những file máy này chưa có. `.gitignore` và `.gitattributes` lấy theo ổ chung. `bin/`, `obj/` và các mục đã bỏ qua không hiện.

### Xem trước lúc lấy về

Mở từ **Lấy về** sau khi đã chọn ổ, từ **Lấy về ổ này**, hoặc tự mở khi lưu hay đẩy gặp ổ có bản mới. Nhiều ổ có bản mới thì **Lấy về** hỏi ổ trước, rồi mới mở hộp này.

```text
Bản mới trên \\MAY-2\dev\quan-ly.git

2 commit sắp lấy
  [Thêm chức năng] In đơn hàng           Trần Thị B   10/12 19:40
  [Sửa lỗi] Sai tổng tiền                Trần Thị B   10/12 20:02

┌ File sẽ đổi (3) ──────────────────────┬ Diff ──────────────────────────┐
│ Sửa   Form\DonHang.cs   Sẽ trùng      │ - dòng sẽ mất                  │
│ Thêm  Form\In.cs                      │ + dòng sẽ thêm                 │
│ Sửa   App.config        Máy này đang sửa │                             │
└───────────────────────────────────────┴────────────────────────────────┘
Máy này có 1 commit chưa đẩy. Sau khi lấy về, app gộp hai bên với tên
Nguyễn Văn A rồi đẩy lên các ổ.
                                                   [Đồng ý] [Để sau]
```

Dòng đầu ghi tên ổ. Các ổ lệch nhau thì hộp thoại mở lần lượt cho từng ổ.

Bảng commit sắp lấy: câu mô tả, tên người, lúc. Cao ba dòng, nhiều hơn thì cuộn.

Bảng file sẽ đổi có ba cột: trạng thái, đường dẫn, và dấu.

| Dấu | Nghĩa |
|---|---|
| Máy này đã sửa | Máy này có commit riêng đụng file đó, và hai bên gộp được |
| Sẽ trùng | Hai bên sửa cùng một đoạn. Sau khi đồng ý sẽ phải chọn giữ bản nào |
| Máy này đang sửa | File có thay đổi chưa gửi. Có thể trùng |
| Bản của máy vào `data\bo-qua` | Máy này có file chưa gửi trùng tên với file mới trên ổ |

Chọn file thì diff cùng kiểu tab Đang sửa. File không phải chữ chỉ có tên và trạng thái.

Câu phía trên hai nút nói việc sẽ xảy ra sau khi đồng ý:

- Máy này không có commit riêng: thư mục tiến lên bản mới.
- Máy này có commit chưa đẩy: app gộp hai bên với tên người đang chọn, rồi đẩy lên các ổ.
- Còn thay đổi chưa gửi: một câu nói trước, không đợi người dùng tự nhận ra.

Hai nút: **Đồng ý**, **Để sau**. Không có nút nhận một phần. **Để sau** không đổi file nào.

Có dòng mang dấu sẽ trùng, đang sửa, hoặc vào `data\bo-qua` thì nút mặc định là **Để sau**. Không có dòng nào như vậy thì nút mặc định là **Đồng ý**.

Máy này không có lần lưu chưa đẩy thì **Đồng ý** ghi ngay. Máy này có lần lưu chưa đẩy thì **Đồng ý** chưa gộp. Hộp thoại tiếp theo nhắc lại việc gộp và có ô gõ. Ô được focus. Nút việc tắt cho tới khi ô đúng chữ `confirm`. Chữ này không dịch. Enter trong ô chỉ chạy khi chữ đã khớp. **Huỷ** và Esc đưa về màn xem trước, chưa đổi file.

**Đồng ý** ghi đúng danh sách đã hiện. Mã commit trên ổ đã khác mã vừa xem thì không ghi, tải lại danh sách trong cùng hộp thoại, một câu nói bản vừa xem đã cũ.

### Khoá đang giữ

Hiện khi một lần ghi gặp ổ đang khoá, hoặc khi bấm **Xem khoá**. Một ổ một hộp thoại. Trong lúc hộp thoại mở, các ổ không bị khoá vẫn chạy tiếp.

```text
\\MAY-3\dev\quan-ly.git đang bị khoá

Máy giữ khoá:   PC-01
Người sửa:      Nguyễn Văn A
Bắt đầu:        20:25
Tín hiệu:       Máy đó vẫn đang ghi

                         [Chờ rồi đẩy] [Bỏ qua ổ này]     [Mở khoá…]
```

Dòng tín hiệu có ba trạng thái:

- Đang xem: vài giây đầu, app chưa biết.
- Máy đó vẫn đang ghi. **Mở khoá…** tắt.
- Không còn tín hiệu, kèm số giây đã chờ. **Mở khoá…** bật.

Hai lựa chọn thường:

- **Chờ rồi đẩy.** Hộp thoại đổi thành đang chờ, có **Huỷ**. Huỷ là bỏ chờ ổ này, không cắt lần ghi đang chạy trên máy kia. Hết chờ thì ghi ổ này.
- **Bỏ qua ổ này.** Không ghi ổ này. Esc là nút này.

**Mở khoá…** đứng tách về bên phải, không phải nút mặc định. Bấm ra hộp thoại nữa. Câu nhắc: máy kia có thể chỉ mất mạng tạm thời. **Mở khoá** và **Không mở**. Mặc định là **Không mở**. Xoá mà máy kia vẫn giữ file thì báo máy kia vẫn đang ghi, khoá chưa mở.

### Ghi đè một ổ

Chỉ mở từ nút **Ghi đè ổ này…** trên tab Ổ chung.

Dòng đầu ghi tên ổ. Một câu: bản trên máy này sẽ thay nhánh trên ổ đó, các commit sau đây rời khỏi nhánh. Nếu chỉ muốn có cả hai bên thì đóng hộp thoại này và bấm **Lấy về ổ này**.

Bảng commit sẽ rời nhánh: câu mô tả, tên người, lúc. Rồi nút **Ghi đè**. Bấm nút này chưa chạy. Hộp thoại thứ hai hỏi lại. Ô gõ được focus. Nút **Ghi đè** tắt cho tới khi ô đúng chữ `confirm`. Chữ này không dịch. Enter trong ô chỉ chạy khi chữ đã khớp. Mặc định khi chưa gõ, và Esc, là **Huỷ** ở cả hai lần. Mã trên ổ đã khác danh sách vừa hiện thì dừng, tải lại danh sách.

### Nhánh

Một câu trên cùng: nhánh là chỗ thử trên máy này, ổ chung chỉ nhận `main`.

Ô **Tên nhánh** và nút **Tạo và chuyển** nằm cùng một hàng. Nhãn ô có dấu `*` đỏ. Trống thì nút tắt. Enter trong ô chạy tạo khi đã có tên. Tên không dịch, lưu đúng chữ đã gõ. Bấm một dòng nhánh không điền tên vào ô.

Dưới là tiêu đề **Nhánh đang có** và bảng trong khung. Nhánh hiện tại đứng đầu, nền `#e8f4ee`, nhãn đang đứng, không có nút việc. Mỗi nhánh khác có **Chuyển** và **Gộp vào nhánh hiện tại** ngay trên dòng.

- **Chuyển.** Git từ chối vì sẽ đè file đang sửa thì hiện câu theo ngôn ngữ đang chọn, nhánh không đổi.
- **Gộp vào nhánh hiện tại.** Hỏi một lần, câu hỏi ghi tên hai nhánh. Ô gõ được focus, nút gộp tắt cho tới khi đúng chữ `confirm`. Esc là **Huỷ**. Trùng file thì sang tab Đang sửa.

Tạo, chuyển, hoặc gộp xong thì ô tên nhánh trống lại. Việc chưa xong thì câu lỗi hiện trong hộp thoại và ô giữ chữ đã gõ. Huỷ lúc hỏi gộp thì ô cũng giữ nguyên. **Đóng** và Esc đóng hộp thoại.

Đưa phần thử lên ổ chung: **Chuyển** trên `main`, **Gộp vào nhánh hiện tại** trên nhánh thử, rồi **Đẩy**.

### Trùng file khi gộp

Dùng cho lấy về có gộp, gộp một nhánh vào nhánh hiện tại, và hoàn commit. Mở tab Đang sửa, không mở hộp thoại.

```text
Còn 3 file trùng

File                          Lựa chọn
Form\DonHang.cs               Chưa chọn
Form\DonHang.Designer.cs      Chưa chọn
BaoCao\Tong.cs                Giữ bản của mình

[Giữ bản của mình] [Dùng bản kia] [Tôi đã sửa tay xong]          [Gộp tiếp]
```

Danh sách là những file đang trùng, nhãn **Trùng**. Chọn một file thì diff bên phải là hai phía, và có ba nút icon **Giữ bản của mình**, **Dùng bản kia**, **Tôi đã sửa tay xong** (tooltip giữ đủ chữ). Nút của phía không còn file thì tắt.

File còn cả hai bản thì so hai cột khi ô từ 840px: cột trái là bản của mình, cột phải là bản kia. Lúc hoàn một lần lưu, hai phía dùng đúng chữ của hai nút. File chỉ còn một bản thì hiện nội dung bản đó, một cột. File không phải chữ chỉ có tên và một câu không xem từng dòng, nút sửa tay tắt.

- **Giữ bản của mình** và **Dùng bản kia**. Khi hoàn một lần lưu, hai nút mang chữ **Giữ như đang có** và **Dùng bản đã hoàn**.
- **Tôi đã sửa tay xong.** Người dùng bấm **Sửa**, ghi file, rồi bấm nút này. File không phải chữ thì nút này tắt.

Các file trùng của cùng một form, là `X.cs`, `X.Designer.cs`, `X.resx`, chọn cùng một phía. Một câu dưới các nút nói lý do: trộn hai phía thì form không mở được.

Lần gộp đang chờ người dùng thì **Gộp tiếp** bật khi mọi file đã chọn. **Để sau** để lần gộp dở. Dải trạng thái giữ câu đang gộp dở và nút **Xử lý file trùng** để về tab Đang sửa.

### Lỗi

Lỗi đã biết là một câu theo ngôn ngữ đang chọn, hiện trên dải trạng thái và trên dòng ổ nếu gắn với một ổ: không tới ổ, không đủ quyền, đang khoá, ổ có bản mới, trùng khi gộp, thiếu thư mục `git` cạnh exe, công cụ Git khác đang chạy trên thư mục này, file đang bị chương trình khác giữ.

File đang bị chương trình khác giữ: câu lỗi nêu tên file, nhiều file thì vài tên đầu rồi số file còn lại. Câu nói thêm rằng chưa có gì bị đổi, hãy đóng chương trình đang mở file rồi làm lại. Gặp ở bỏ thay đổi, ở bỏ một đoạn, ở **Đồng ý** của màn xem trước, và lúc ghép.

Lỗi lạ: một câu ngắn theo ngôn ngữ đang chọn, nút **Chi tiết** mở ô chỉ đọc với phần Git trả về. Ô chi tiết không dịch.

## Việc đang chạy

Mọi lần đọc hoặc ghi ổ chạy ngoài luồng vẽ. Dòng dưới cùng của cửa sổ hiện việc đang làm, kèm tên ổ nếu có: đang kiểm tra, đang đẩy, đang lấy, đang chờ khoá. Không có việc gì thì dòng này ghi giờ đọc ổ gần nhất.

Trong lúc lưu, đẩy, hoặc lấy về, các nút **Lưu**, **Đẩy**, **Lấy về**, **Kiểm tra lại**, nút thư mục chương trình, tạo nhánh và chuyển nhánh tắt. Danh sách file và lịch sử vẫn xem được.

Lượt đọc ổ tự động không tắt nút nào và không hiện hộp thoại. Nó đổi dải trạng thái, số trên nút **Đẩy** của tab Ổ chung, và dòng dưới cùng. Đọc lỗi thì giữ số cũ. Một ổ không trả lời trong 30 giây thì lượt này bỏ ổ đó, cũng giữ số cũ.

Việc tới ổ chạy vì người dùng bấm thì không giới hạn giờ. **Huỷ** nằm cạnh tên việc trên dòng dưới cùng, trong lúc đang chờ khoá, đang đọc ổ, hoặc đang đẩy.

| Huỷ lúc | Kết quả |
|---|---|
| Đang chờ khoá | Bỏ chờ ổ đó |
| Đang đọc ổ: trước khi lưu, lấy về, kiểm tra lại | Việc dừng. Thư mục chương trình chưa đổi gì, form giữ nguyên |
| Đang đẩy | App dừng lệnh và mở khoá của ổ đó. Thẻ ổ ghi **Đã huỷ**. Các ổ chưa tới lượt không chạy. Lần lưu vẫn nằm trên máy |

Lúc app đang ghi vào thư mục chương trình, như gộp sau khi đã **Đồng ý** ở màn xem trước, không có **Huỷ**. Dừng giữa chừng sẽ để lại thư mục dở.

Một ổ lỗi không đổi các ổ đã xong.

## Mảnh trên trang

Trang tự vẽ. Không control Win32 cho danh sách, form, hay diff.

| Chỗ | Cách vẽ |
|---|---|
| Ngôn ngữ | Nút mono ở đáy ray, nền trắng, viền bo. Mở thẻ ba ngôn ngữ. Mỗi dòng có cờ: Việt Nam, Trung Quốc, Anh |
| Người sửa | Nút cạnh ô tóm tắt. Thẻ có danh sách, nút gỡ trên mỗi dòng, và ô gõ tên mới |
| Thư mục chương trình | Tên và đường dẫn trên thanh, bấm để chọn thư mục khác |
| Ba tab | Ba nút trên ray |
| Nhánh | Chip trên thanh |
| Danh sách commit | Dòng hai hàng: câu mô tả bằng Inter, phía dưới là người, giờ, và mã bằng mono |
| Bảng file, ổ, file trùng | Dòng chọn cả hàng. Hàng đang chọn dùng nền `#e8f4ee` |
| Danh sách nhánh | Nhánh đang đứng dùng nền `#e8f4ee`. Nút việc nằm trên dòng |
| Nhóm file sẽ lưu, ba nhóm lúc ghép | Tiêu đề nhóm Space Grotesk, rồi các dòng |
| File bỏ qua | Dòng có ô chọn. Mẫu file là mono, không dịch |
| Diff | Khối mono trên sàn `#f1f5f1`, rãnh số dòng. Ô rộng từ 840px thì hai cột trước và sau, hẹp hơn thì một cột; đang sửa file chữ thì rộng Trước\|mũi tên bỏ đoạn\|Sau (tô màu, sửa), hẹp thì inline (dòng mất đỏ xen kẽ). Dòng thêm nền `#b7e4c9`. Dòng mất nền `#f0cfc4`. Token có màu trong ô diff. Đoạn chữ đổi trong dòng được tô đậm hơn |
| Sẽ ghi, message đầy đủ | Khối chỉ đọc. Message lịch sử dùng Inter, tên file trong đó vẫn mono |
| Chi tiết lỗi | Khối mono chỉ đọc |
| Vạch chia | Vạch tóc 1px, kéo bằng chuột |
| Dải trạng thái | Nhiều dòng dưới thanh khi có nhiều việc cố định. Mỗi dòng có icon, màu theo loại, và nút đóng. Kết quả vừa xong là toast góc dưới phải |
| Dòng dưới cùng | Chữ phụ, mono, sát mép dưới |
| Nút gửi | Nút chính, chữ trắng trên `#0ea968` |

Việc trên một dòng đi qua các nút dưới bảng và menu chuột phải. Lựa chọn trong bảng là một cột chữ, đổi bằng nút dưới bảng, không phải một control nằm trong ô.

Cột co theo chữ của ngôn ngữ đang chọn. Chữ trạng thái tiếng Việt dài hơn tiếng Anh, như `Không kết nối được`, nên không cố một chiều rộng tính bằng tiếng Anh.

## Chữ và nút mặc định

Ba bộ chữ `vi`, `zh-CN`, `en`. Mọi nút, nhãn, trạng thái, hộp xác nhận, thông báo lỗi, và bốn loại lần lưu đổi theo. Không dịch đường dẫn, tên file, nội dung code, tên người, tên nhánh, message đã có trong lịch sử.

Mỗi việc một động từ. Không dùng lại động từ đó cho việc khác.

| Việc | Động từ |
|---|---|
| Ghi một mốc trên máy này | **Lưu** |
| Đưa mốc đã lưu lên ổ | **Đẩy** |
| Mang mốc từ ổ về máy | **Lấy về** |
| Lần lưu tới ghi đường dẫn là đã xoá, và không nhận lại | **Gỡ khỏi bản chung** |
| Chọn nội dung file lúc ghép hoặc lúc trùng | **Giữ**, **Dùng**, hoặc **Tôi đã sửa tay xong** |
| Bỏ một ổ khỏi danh sách của máy này | **Bỏ** |

| Việc | Nút mặc định | Esc |
|---|---|---|
| Xem trước, không có dấu cần chú ý | Đồng ý | Để sau |
| Xem trước, có file sẽ trùng hoặc đang sửa | Để sau | Để sau |
| Khoá | Bỏ qua ổ này | Bỏ qua ổ này |
| Mở khoá | Không mở | Không mở |
| Cập nhật ổ cũ | Huỷ | Huỷ |
| Ghi đè, cả hai lần hỏi | Huỷ | Huỷ |
| Bỏ thay đổi của một file | Huỷ | Huỷ |
| Hoàn lần lưu | Huỷ | Huỷ |
| Gộp một nhánh | Huỷ | Huỷ |
| Gộp hai bên lúc lấy về | Huỷ | Huỷ |
| Bỏ một ổ khỏi danh sách | Huỷ | Huỷ |
| Tạo trên ổ trống | Huỷ | Huỷ |
| Đổi tên nhánh đang đứng thành `main` | Đổi tên | Để sau |
| Mở thư mục gốc của thư mục chương trình lớn hơn | Mở thư mục gốc | Huỷ |

## Luồng trên màn hình

Tạo bản gốc: màn bắt đầu, hộp thoại file bỏ qua, đang đẩy từng ổ, tab Ổ chung.

Ghép: màn bắt đầu, tab Đang sửa với form trống.

Lưu, khi ổ chưa có gì mới: tab Đang sửa, form, nút lưu, danh sách hết file vừa lưu, toast nói đã lưu trên máy. Chưa đẩy.

Lưu, khi ổ có bản mới: nút lưu, chưa tạo lần lưu, form giữ nguyên, hộp thoại xem trước.

Đẩy: tab Ổ chung, **Đẩy ổ này** trên một thẻ, hoặc chọn nhiều thẻ rồi **Đẩy**. Ổ đã khớp commit với máy này thì không có nút đó và không nằm trong lần đẩy. Không chọn thì nút trên thanh đẩy mọi ổ còn lại. Mọi ổ đã khớp thì nút trên thanh ẩn. Kết quả và lỗi hiện trên thẻ. Ổ có bản mới thì hộp thoại chọn ổ rồi xem trước. Ổ đang khoá thì hộp thoại khoá cho ổ đó, các ổ khác vẫn chạy.

Lấy về: dải trạng thái có **Xem bản mới**, hoặc tab Ổ chung bấm **Lấy về ổ này**. Nhiều ổ thì chọn ổ, ổ đề xuất được đánh dấu. Rồi hộp thoại xem trước. Không có lần lưu chưa đẩy thì **Đồng ý** rồi thư mục mới đổi. Có lần lưu chưa đẩy thì còn phải gõ `confirm`. **Để sau** thì thư mục giữ nguyên.

Kiểm tra ổ: tab Ổ chung, **Kiểm tra lại** chỉ đọc. **Cập nhật ổ cũ** ghi lên ổ sau một lần hỏi, không đụng thư mục chương trình.

Thử trên nhánh: hộp thoại nhánh, tạo và chuyển, **Lưu vào nhánh** vài lần, chuyển về `main`, gộp, **Đẩy**.

Ghi đè: tab Ổ chung, chọn ổ đang lệch hai hướng, **Ghi đè ổ này…**, hai lần hỏi, lần hai gõ `confirm`.

Mở thư mục đã có Git: nút thư mục trên thanh, **Chọn thư mục khác…**, vào thẳng ba tab với danh sách ổ của thư mục đó. Chưa có ổ thì tab Ổ chung, **Thêm**, rồi **Tạo trên ổ này** nếu ổ trống, hoặc **Ghép với ổ này…** nếu ổ không chung gốc.

Đổi thư mục: bấm tên thư mục trên thanh, chọn thư mục khác, cả cửa sổ tải lại theo thư mục đó.
