# GitOnLAN — Phân tích kỹ thuật

Cách làm app để đúng [PHAN-TICH-CHUC-NANG.md](PHAN-TICH-CHUC-NANG.md). Hành vi với người dùng nằm ở file đó. Bố cục từng màn nằm ở [PHAN-TICH-THIET-KE-UI.md](PHAN-TICH-THIET-KE-UI.md). File này nói công nghệ, chỗ ghi dữ liệu, và từng luồng gọi Git thế nào.

## Công nghệ

App viết bằng Rust. Bản chạy là một `GitOnLAN.exe` 64-bit. Không có file config của CLR, không kèm runtime của app, không có dll riêng của app.

Biên dịch cho `x86_64-pc-windows-msvc`, CRT tĩnh (`-C target-feature=+crt-static`). Sản phẩm của lệnh build là một file `GitOnLAN.exe`. Trang, ba font, và ba bộ chữ nằm trong file đó. Target MSVC link `WebView2LoaderStatic` vào cùng file, nên không có `WebView2Loader.dll` đứng cạnh. Máy dùng không cài Rust, không cài Visual C++ Redistributable, không cài .NET, không cài Node.

WebView2 Evergreen cài riêng trên máy, bằng bộ cài của Microsoft, trước khi mở app. Bộ cài đó không nằm trong exe, không nằm trong thư mục phát hành, và app không chạy nó. Windows 11 thường đã có sẵn. Windows 10 có sau khi cài runtime hoặc sau bản cập nhật đem theo Microsoft Edge. `bundle.windows.webviewInstallMode` là `skip`. Không dùng `downloadBootstrapper`, `embedBootstrapper`, `offlineInstaller`, hay `fixedRuntime`, vì các kiểu đó nhét bootstrapper hoặc hơn 100 MB runtime vào bản phát hành. Không đóng bộ cài NSIS hay MSI. Máy chưa có runtime thì app hiện một câu theo ngôn ngữ đang chọn bằng hộp thoại Windows rồi thoát, trước khi tạo webview.

Giao diện là Tauri 2. Trang HTML, CSS, và TypeScript build bằng Vite, nhúng vào exe lúc build. Cửa sổ không viền hệ thống (`decorations: false`), nền đặc `#fcfdfc`. Trang vẽ thanh cửa sổ của chính nó: kéo, thu nhỏ, phóng, đóng. WebView2 đã cài trên máy vẽ trang.

Hồ sơ WebView2 (cache, localStorage) là `data\webview`, đặt bằng `WebviewWindowBuilder::data_directory` với đường dẫn tuyệt đối, sau khi tạo thư mục. Không đi qua `dataDirectory` trong file cấu hình Tauri, vì mục đó nằm dưới thư mục dữ liệu của Windows. App không gọi `app_data_dir` hay `app_local_data_dir`. Không dùng plugin store, fs, shell, hay updater của Tauri. Trang không có quyền đọc đĩa. Hộp chọn thư mục chương trình và hộp chọn ổ chung đều là `IFileDialog` trong Rust, mỗi hộp một lệnh. Hộp ổ chung có mã riêng để nhớ chỗ vừa chọn, và mở mặc định ở thư mục Mạng. Đường dẫn trả về là đường dẫn hệ thống. Ổ đĩa đã ánh xạ được đổi thành UNC bằng `WNetGetUniversalNameW` trước khi lưu. Hộp này chỉ nhận thư mục. Thành phần cuối đúng `.git` bị bỏ, app lưu thư mục chứa nó. Thư mục có tên `ten.git` giữ nguyên.

Trang chỉ nói với Rust qua lệnh Tauri. Lệnh gọi service. Lệnh nào chạy Git là lệnh `async`, phần Git vẫn đi qua hàng đợi một lệnh một lúc, webview không bị khoá. Bản phát hành không mở cổng và không chạy Vite. `tauri dev` chỉ dùng trên máy build.

Ba bộ chữ nhúng trong exe bằng `include_str!`. Rust đưa bộ đang chọn cho trang lúc mở và lúc đổi ngôn ngữ. Ba font nhúng trong bản build của trang, file trong `ui\fonts`, không tải từ mạng: Space Grotesk, Inter, JetBrains Mono. `settings.json` đọc ghi bằng `serde_json`. App không ghi ra thư mục tạm của Windows.

Máy build cần Rust ổn định, edition 2024, bộ công cụ MSVC 64-bit, và Node để build trang. Máy dùng không cần Node.

Git là một bản MinGit 64-bit cố định, từ 2.45.1 trở lên. Từ bản đó Git kiểm chủ sở hữu thư mục ở cả tiến trình đọc ghi ổ chung. Cố định một bản để cách đặt `safe.directory` ở mục [Cách gọi Git](#cách-gọi-git) được thử đúng trên bản đem phát hành. Kèm giấy phép của Git trong `git\`. App gọi `git.exe` tách riêng, không sửa mã Git.

## Thư mục phát hành

```text
GitOnLAN\
  GitOnLAN.exe
  git\
    cmd\git.exe
    mingw64\...
    LICENSE.txt
  git-template\          thư mục rỗng, không có hook mẫu
  data\
    settings.json
    gitonlan.gitconfig   app tự ghi, thay cho cấu hình Git của máy
    bo-qua\
    tmp\
    logs\
    webview\           hồ sơ WebView2, app tạo lúc mở, không phải file phát hành
```

Lịch sử Git và danh sách ổ chung không nằm trong thư mục app. Mỗi thư mục chương trình mang phần của nó:

```text
QuanLy\
  .git\                  git dir. Có sẵn thì dùng tiếp, chưa có thì app tạo
    info\exclude         app thêm dòng /.gitonlan/
  .gitonlan\
    config.json          danh sách ổ chung của máy này
  .gitignore
  .gitattributes
  ...                    code
```

Đường dẫn của app lấy từ thư mục chứa exe. Copy cả thư mục sang ổ khác thì các đường dẫn bên trong vẫn đúng, vì app không ghi đường dẫn tuyệt đối của chính nó vào cấu hình Git.

App tự mở file bằng `std::fs`. Với đường dẫn tuyệt đối, thư viện chuẩn thêm tiền tố `\\?\` khi gọi Windows; UNC thành `\\?\UNC\`. Đường dẫn đưa cho `git.exe` giữ dạng thường, kể cả `//máy/share/...`. Git xử lý đường dẫn dài qua `core.longpaths=true`.

Thư mục phải ghi được. Desktop, ổ dữ liệu, hoặc USB thì chạy. `C:\Program Files` thì Windows chặn ghi `data\`.

Cùng lúc một thư mục app chỉ một cửa sổ. Cửa sổ giữ một mutex đặt theo đường dẫn thư mục đó, tạo bằng `CreateMutexW`. Tên mutex không chứa `\`, nên app dùng `Local\GitOnLAN-` cộng mã băm của đường dẫn đã chuẩn hoá. Mutex mất khi tiến trình tắt, không để lại file khoá trong `data\`.

## settings.json

Ghi bằng cách viết `settings.json.tmp` rồi `MoveFileExW` với `MOVEFILE_REPLACE_EXISTING` đè file cũ. Cả hai file đều trong `data\`.

```json
{
  "language": "vi",
  "authors": ["Nguyễn Văn A"],
  "lastAuthor": "Nguyễn Văn A",
  "projectPath": "D:\\ChuongTrinh\\QuanLy",
  "recentProjects": ["D:\\ChuongTrinh\\QuanLy", "D:\\ChuongTrinh\\KhoHang"]
}
```

`language` là `vi`, `zh-CN`, hoặc `en`. `authors` tối đa 10 tên, tên vừa dùng đưa lên đầu. `lastAuthor` là tên đang chọn.

`projectPath` là thư mục chương trình đang mở. `recentProjects` là các thư mục đã mở, tối đa 10, thư mục vừa mở đưa lên đầu. Thư mục không còn trên máy thì bỏ khỏi danh sách lúc mở app. App không nhớ cỡ cửa sổ: mở ở 1100×720, giữa màn hình. Vạch chia danh sách với diff mặc định một phần ba, chỉ giữ trong phiên. Repo Git không ghi `core.worktree`. Mọi lệnh nhận đường dẫn thư mục chương trình qua `--work-tree`.

Khi mở app:

| `projectPath` | Việc làm |
|---|---|
| Trống | Màn bắt đầu, chưa có thư mục |
| Thư mục không còn | Màn bắt đầu, kèm câu không thấy thư mục ở chỗ cũ. Người dùng chọn lại |
| Thư mục còn | Mở theo mục [Mở thư mục chương trình](#mở-thư-mục-chương-trình) |

Thư mục đã chuyển chỗ thì `.git` và `.gitonlan` đi theo nó. Người dùng chọn vị trí mới là app mở lại đúng lịch sử và đúng danh sách ổ.

## .gitonlan

Thư mục `.gitonlan` nằm trong thư mục chương trình, cạnh `.git`. Trong đó có một file `config.json`:

```json
{
  "shares": [
    "\\\\MAY-1\\dev\\quan-ly.git",
    "\\\\MAY-2\\dev\\quan-ly.git"
  ]
}
```

`shares` là đúng chuỗi UNC người dùng đã khai, hoặc đường dẫn hệ thống lấy từ hộp chọn thư mục sau khi đổi ổ ánh xạ thành UNC.

Ghi như `settings.json`: viết `config.json.tmp` trong `.gitonlan\` rồi `MoveFileExW` đè file cũ. App tạo thư mục ở lần ghi đầu và đặt thuộc tính ẩn, như Git làm với `.git`. Thiếu thư mục hoặc thiếu file thì danh sách ổ trống.

`.gitonlan` không vào lịch sử. Mỗi lần mở một thư mục có `.git`, app xem `.git\info\exclude` đã có dòng `/.gitonlan/` chưa, thiếu thì thêm vào cuối file. `info\exclude` chỉ có tác dụng trong repo đó và không được commit, nên app không phải sửa `.gitignore` của nhóm. Visual Studio và công cụ Git khác cũng theo file này.

Trong lúc một lần ghép chưa xong, `.gitonlan` có thêm file `attach.json`. Nội dung và cách dùng nằm ở mục [Ghép máy khác](#ghép-máy-khác).

Danh sách ổ không ghi thành remote trong `.git\config`. App luôn fetch và push bằng đường dẫn. Remote có sẵn trong `.git\config` thì app không đọc và không sửa.

## Cách gọi Git

Một module duy nhất gọi `git\cmd\git.exe` bằng `std::process::Command`, đường dẫn tuyệt đối. Không qua `cmd.exe`, không dùng Git cài trên máy, không ghi `git config --global`.

Mỗi lần gọi có `--git-dir` trỏ `.git` của thư mục chương trình và `--work-tree` trỏ thư mục chương trình. Truyền rõ cả hai để Git không tự dò lên thư mục cha tìm một repo khác.

Mọi lệnh Git của app đi qua một hàng đợi, mỗi lúc một lệnh. Việc đọc ổ định kỳ không chen vào giữa một lần gửi hay lấy về.

`.git` có thể bị Visual Studio hoặc công cụ Git khác dùng cùng lúc. Git báo `index.lock` đang có thì app thử lại trong khoảng 2 giây, rồi báo có công cụ Git khác đang chạy trên thư mục này.

Khởi tạo repo, khi thư mục chương trình chưa có `.git`:

```text
git init <thư mục chương trình>
```

Nhánh đầu là `main` nhờ `init.defaultBranch` ở dưới. `GIT_TEMPLATE_DIR` trỏ thư mục rỗng, nên `.git` mới không có hook mẫu. `.git` đã có mà chưa có commit thì không init lại, chỉ đặt nhánh đầu bằng `git symbolic-ref HEAD refs/heads/main`.

Biến môi trường của tiến trình Git:

| Biến | Giá trị |
|---|---|
| `GIT_CONFIG_NOSYSTEM` | `1` |
| `GIT_CONFIG_GLOBAL` | `data\gitonlan.gitconfig` |
| `GIT_TEMPLATE_DIR` | `git-template` |
| `TEMP`, `TMP` | `data\tmp` |
| `GIT_TERMINAL_PROMPT` | `0` |
| `GCM_INTERACTIVE` | `never` |
| `LC_ALL` | `C.UTF-8` |

`data\gitonlan.gitconfig` do app ghi lúc mở, cùng cách ghi với `settings.json`, nếu file chưa có hoặc khác nội dung này:

```text
[safe]
	directory = *
```

`safe.directory` phải nằm trong file này, không nằm trong `-c`. Khi fetch hoặc push tới một đường dẫn, Git gọi thêm `git-upload-pack` hoặc `git-receive-pack` cho repo trên ổ chung, và xoá phần `-c` khỏi môi trường của tiến trình đó. `GIT_CONFIG_GLOBAL` thì vẫn tới. Tiến trình phía ổ chung mới là nơi kiểm chủ sở hữu của repo bare do máy khác tạo. Thiết lập nào cần có hiệu lực ở phía ổ chung cũng phải nằm trong file này hoặc trong `config` của repo bare. Dòng này cũng cho app dùng `.git` có sẵn do một tài khoản Windows khác tạo.

Tham số gắn sẵn mỗi lệnh, chỉ có tác dụng trong tiến trình của máy này:

```text
-c core.quotepath=false
-c core.longpaths=true
-c core.autocrlf=false
-c i18n.commitEncoding=utf-8
-c i18n.logOutputEncoding=utf-8
-c init.defaultBranch=main
-c advice.detachedHead=false
```

Lệnh nào nhận đường dẫn file thì thêm `--literal-pathspecs`, để tên có `[` hay `*` không bị hiểu thành mẫu.

Đọc stdout và stderr bằng UTF-8. Danh sách file dùng định dạng `-z` để tên tiếng Việt và tiếng Trung không bị cắt.

Nội dung diff là byte của file nguồn, không chắc là UTF-8. Dự án cũ có thể có file `.cs` lưu bằng bảng mã của Windows tiếng Trung hoặc tiếng Việt. Giải mã theo từng file: chuỗi byte hợp lệ UTF-8 thì đọc là UTF-8, không thì đọc bằng bảng mã ANSI của máy qua `MultiByteToWideChar` với `CP_ACP`. Tên file, message, và tên người vẫn là UTF-8.

UNC `\\MÁY\share\app.git` đổi thành `//MÁY/share/app.git` trước khi đưa cho Git. Ref nội bộ không lấy nguyên đường dẫn. Mỗi ổ có một mã ổn định từ chuỗi UNC đã chuẩn hoá, và một ref `refs/gitonlan/shares/<mã>/main`. Mọi lần đọc ổ đều fetch vào đúng ref đó:

```text
git fetch <url> +refs/heads/main:refs/gitonlan/shares/<mã>/main
```

Các ref này chỉ nằm trong `.git` của máy, không bị đẩy lên ổ chung vì app chỉ đẩy đúng ref được chỉ định. Dưới đây gọi ref đó là `<ref ổ>`.

Trước khi gọi Git tới một ổ, thử cổng 445 của máy đó bằng `TcpStream::connect_timeout`, chờ khoảng 2 giây, trên luồng nền. Không mở được thì kết quả là không kết nối được, không gọi Git. Kiểm tra thư mục UNC trên luồng giao diện có thể treo hàng chục giây, nên không dùng cách đó.

Mọi việc mạng chạy ngoài luồng vẽ. Có trạng thái đang chạy. Chờ khoá thì có nút huỷ.

Qua được cổng 445 rồi mạng vẫn có thể rớt, và lệnh Git tới ổ đứng đó. Cách dừng tuỳ ai gọi lệnh:

| Lệnh tới ổ | Giới hạn | Dừng thì |
|---|---|---|
| Fetch của lượt đọc ổ tự động | 30 giây cho mỗi ổ | Ổ đó giữ số cũ, lượt đọc sang ổ sau |
| Fetch và push chạy vì người dùng bấm: đọc ổ trước khi lưu, lấy về, đẩy, kiểm tra lại, cập nhật ổ cũ, tạo trên ổ trống, ghi đè, tạo bản gốc, ghép | Không giới hạn | Người dùng bấm **Huỷ** |

Mỗi tiến trình Git chạy trong một Job Object của Windows. Fetch và push tới một đường dẫn sinh thêm `git-upload-pack` hoặc `git-receive-pack`, nên dừng là `TerminateJobObject`, để tiến trình con không còn chạy với ổ. Module gọi Git chờ tiến trình theo từng nhịp ngắn, mỗi nhịp xem hạn giờ và cờ huỷ.

- Huỷ lúc fetch: việc đang làm dừng ở đó. Thư mục chương trình và `main` chưa đổi gì.
- Huỷ lúc push: dừng lệnh, thả khoá của ổ đó, không ghi `<ref ổ>`. Kết quả của ổ là đã huỷ. Các ổ chưa tới lượt không chạy. Commit vẫn nằm trên máy. Lần đọc ổ kế tiếp cho biết ổ đã nhận bản hay chưa.
- Lệnh chỉ ghi vào `.git` và thư mục chương trình, như `merge`, `checkout`, `stash`, không có **Huỷ**. Dừng giữa chừng sẽ để lại thư mục dở.

Tên người commit truyền lúc gửi:

```text
-c user.name=<tên đang chọn>
-c user.email=local@gitonlan
```

Không hỏi email.

## Ba nơi dữ liệu

| Nơi | Chứa | Ghi khi nào |
|---|---|---|
| Thư mục chương trình | Code, `.gitignore`, `.gitattributes`, git dir `.git\`, và `.gitonlan\` | Sửa code, tạo bản gốc, lấy bản về, ghép, bỏ thay đổi, thêm hoặc gỡ ổ |
| `data\` cạnh exe | Cài đặt của app, file đã chuyển ra, tạm, log | Mọi việc của app |
| `\\MÁY\...\ten.git` | Repo bare và `gitonlan.lock` | Tạo bản gốc, tạo lịch sử trên ổ trống, đẩy, cập nhật ổ cũ, ghi đè |

Ngoài code, app chỉ tạo bốn thứ trong thư mục chương trình: `.git`, `.gitonlan`, `.gitignore`, và `.gitattributes`.

`.gitattributes` ghi lúc tạo bản gốc:

```text
* text=auto eol=crlf
```

Cùng với `core.autocrlf=false`, file chữ xuống dòng theo kiểu Windows và các máy không thấy cả file đổi chỉ vì kiểu xuống dòng. Ảnh và file dịch để Git tự coi là nhị phân qua `text=auto`.

`.gitignore` ghép từ các mục người dùng còn chọn trong danh sách của bản chức năng.

Thư mục đã có sẵn một trong hai file, thường do Visual Studio tạo, thì app không ghi đè và không xoá dòng nào. App chỉ thêm vào cuối file các dòng còn thiếu: với `.gitignore` là các mục còn chọn, với `.gitattributes` là dòng ở trên. So từng dòng sau khi bỏ khoảng trắng hai đầu, trùng đúng chữ mới tính là đã có. File chưa kết thúc bằng dấu xuống dòng thì thêm dấu đó trước. Không thiếu dòng nào thì không ghi file.

File chuyển vào `data\bo-qua` nằm trong `data\bo-qua\<thời điểm>\`, giữ nguyên đường dẫn tương đối. Dùng cho ghép, lấy về, và bỏ thay đổi.

**File đang bị chương trình khác giữ.** Visual Studio, hoặc chính chương trình đang chạy thử, có thể đang mở một file mà app sắp đổi. Git gặp file như vậy giữa chừng thì dừng, khi một phần thư mục đã đổi. Nên trước khi ghi, app mở thử từng file sắp đổi hoặc sắp xoá mà đang có trên đĩa: `CreateFileW` với `OPEN_EXISTING`, quyền `GENERIC_WRITE | DELETE`, chia sẻ đủ đọc, ghi, và xoá, rồi đóng ngay. Lỗi `ERROR_SHARING_VIOLATION` hoặc `ERROR_LOCK_VIOLATION` là file đang bị giữ. Có file như vậy thì dừng khi chưa đổi gì, lỗi trả về kèm danh sách đường dẫn.

| Việc | File kiểm |
|---|---|
| Lấy bản về, sau khi đồng ý và trước bước 1 | File sửa và file xoá trong danh sách sẽ đổi, file `??` sắp chuyển vào `data\bo-qua` |
| Bỏ thay đổi | File đó |
| Ghép, trước bước 4 | `.gitignore` và `.gitattributes` đang có |
| Ghép, lúc bấm **Tiếp tục** | File chọn dùng bản trên ổ mà máy này đang có |

Một chương trình vẫn có thể mở file sau lúc kiểm. Khi đó Git lỗi như cũ và app báo là lỗi lạ, kèm phần Git trả về.

## Khoá trên ổ chung

File `gitonlan.lock` nằm ở thư mục gốc của repo bare, cạnh `HEAD` và `objects`. File này không thuộc lịch sử.

Tạo bằng `CreateFileW`, `CREATE_NEW`, chỉ chia sẻ đọc (`FILE_SHARE_READ`), không cho xoá khi tay nắm còn mở. Hai máy bấm cùng lúc thì một máy giữ tay nắm, máy kia thấy file đã có.

Nội dung:

```json
{
  "machine": "PC-01",
  "user": "Nguyễn Văn A",
  "started": "2026-12-10T20:25:00+07:00",
  "heartbeat": "2026-12-10T20:25:10+07:00"
}
```

`user` là tên đang chọn trên thanh đầu, không phải tên tài khoản Windows. Trong lúc giữ khoá, ghi đè `heartbeat` 5 giây một lần trên cùng tay nắm, không xoá file để viết lại.

Hết việc thì đóng tay nắm và xoá file, kể cả khi lệnh Git lỗi. Việc thả khoá nằm trong `Drop` của kiểu giữ khoá.

Máy khác mở file để đọc với `FILE_SHARE_READ | FILE_SHARE_WRITE`, vì máy giữ khoá đang mở ghi. Màn khoá đọc lại file vài giây một lần:

- Giá trị `heartbeat` đổi giữa hai lần đọc: máy kia còn chạy. Nút mở khoá tắt.
- Giá trị không đổi suốt 30 giây: tín hiệu đã ngừng. Nút mở khoá bật.

Chỉ so hai lần đọc với nhau, tính giờ bằng đồng hồ của máy đang đọc. Không so `heartbeat` với giờ của máy đang đọc, vì giờ các máy có thể lệch nhau.

Muốn phá khoá thì phải xác nhận. Xoá mà file vẫn bị máy kia giữ thì báo máy kia vẫn đang ghi, khoá chưa mở. App không tự xoá khoá theo giờ.

Khoá này là thoả thuận giữa các bản app. Ai ghi được lên ổ chung thì vẫn ghi được lịch sử. Lấy về và xem lịch sử không lấy khoá: `git fetch` chỉ đọc ổ chung và ghi vào `.git` của máy.

## Luồng

### Mở thư mục chương trình

Chạy khi mở app mà `projectPath` còn trên máy, và khi người dùng chọn hoặc đổi thư mục.

| Trong thư mục | Việc làm |
|---|---|
| Không có `.git` | Chạy `git rev-parse --show-toplevel` tại thư mục đó, không kèm `--git-dir`. Lệnh trả về một thư mục cha thì thư mục này nằm trong một repo lớn hơn: đề nghị mở thư mục cha đó, không tạo `.git` lồng. Lệnh lỗi thì vào màn bắt đầu |
| `.git` là file | Worktree phụ hoặc submodule. Không mở, báo rõ |
| `.git` là thư mục, `HEAD` chưa trỏ tới commit nào | Màn bắt đầu. Tạo bản gốc và ghép dùng `.git` đó |
| `.git` là thư mục, đã có commit | Ba tab |

Lệnh ở dòng đầu là lệnh duy nhất app gọi mà không truyền `--git-dir`.

Thư mục nào mở được thì app cũng đọc `.gitonlan\config.json` trong đó, kể cả thư mục chưa có `.git`. Màn bắt đầu hiện danh sách ổ từ file này.

Với thư mục có `.git`, app làm tiếp theo thứ tự:

1. Thêm dòng `/.gitonlan/` vào `.git\info\exclude` nếu thiếu.
2. Thiếu `refs/heads/main` mà đang đứng trên một nhánh: hỏi một lần, đồng ý thì `git branch -m <nhánh đang đứng> main`. Chưa đổi thì app coi như đang ở nhánh thử: gửi chỉ commit, lấy về và đẩy không chạy, bảng ổ không tính quan hệ.
3. Trong `.git` có `rebase-merge`, `rebase-apply`, `CHERRY_PICK_HEAD`, `BISECT_LOG`, `sequencer`, hoặc một `REVERT_HEAD` không phải của app: công cụ khác đang làm dở. App chỉ đọc, các nút ghi tắt, và không xoá hay sửa file nào trong số đó. Không đứng trên nhánh nào thì nút lưu tắt cho tới khi chuyển về một nhánh.
4. Có `MERGE_HEAD`: một lần gộp đang dở, dải trạng thái mời mở lại màn [Trùng file](#trùng-file). Có `refs/gitonlan/pull-stash`: lần lấy về trước còn dở, chạy tiếp theo mục [Lấy bản về](#lấy-bản-về).
5. Có `refs/gitonlan/revert`: app đã bắt đầu một lần hoàn commit. Xử lý theo mục [Nhánh, lịch sử, hoàn commit](#nhánh-lịch-sử-hoàn-commit). Mục đó cũng nói `REVERT_HEAD` nào là của app.

Thư mục có `.gitonlan\attach.json`, dù có `.git` hay chưa, là lần ghép trước còn dở. App vào tab Đang sửa theo mục [Ghép máy khác](#ghép-máy-khác).

App không sửa gì khác trong `.git` có sẵn: không đổi `config`, không đụng remote, hook, stash, và các nhánh khác của người dùng.

### Tạo bản gốc

1. Chọn thư mục chương trình chưa có lịch sử. Hiện danh sách mục bỏ qua, mặc định được chọn.
2. Chưa có `.git` thì tạo như mục cách gọi Git. Thêm `/.gitonlan/` vào `.git\info\exclude`.
3. Ghi `.gitignore` và `.gitattributes` vào thư mục chương trình. File nào đã có thì chỉ thêm dòng còn thiếu, theo mục [Ba nơi dữ liệu](#ba-nơi-dữ-liệu).
4. `git add -A` rồi commit. Câu mô tả theo ngôn ngữ đang chọn: `Bản đầu tiên`, `初始版本`, `Initial version`.
5. Với từng ổ: thử cổng 445. Ổ đã có repo và đã có commit thì dừng cả bước tạo, báo dùng chức năng ghép, không tạo dòng lịch sử thứ hai.
6. Ổ trống hoặc chưa có thư mục: `git init --bare` tại đúng UNC, lấy khoá, `git push <url> main:refs/heads/main`, thả khoá.
7. Ổ không tới được: ghi tên ổ, làm tiếp ổ sau.

### Ghép máy khác

Repo bare trên ổ đã có lịch sử. Thư mục chương trình đã có file, chưa có lịch sử.

Không `git commit` trước rồi `merge --allow-unrelated-histories`. Cách đó tạo commit gộp hai cha; combined diff dễ bỏ file đã gộp sẵn. App neo `main` theo ổ bằng `reset --mixed`, để lệch ở working tree, người dùng lưu một commit thường — lịch sử so với parent đầu liệt kê mọi file còn lệch.

1. Chưa có `.git` thì tạo như mục cách gọi Git. Thêm `/.gitonlan/` vào `.git\info\exclude`. Không commit ở bước này.
2. Fetch ổ vào `<ref ổ>`.
3. `git reset --mixed <ref ổ>`
4. Thư mục đã có `.gitignore` hoặc `.gitattributes` thì chuyển bản đó vào `data\bo-qua`. Rồi `git checkout <ref ổ> -- .gitignore .gitattributes`.
5. `git status --porcelain -z --untracked-files=all`
6. File trạng thái `D`: `git checkout HEAD -- <đường dẫn>`. Đó là file chỉ có trên ổ. File `M` và `??` để nguyên.

Bước 3 trỏ `main` và index theo ổ chung, không sửa file trong thư mục chương trình. Bước 4 phải chạy trước bước 5: Git chỉ đọc `.gitignore` trong thư mục, không đọc từ index. Thiếu bước 4 thì `bin/` và `obj/` hiện ra là file chỉ có trên máy này. Bước 6 chạy sau bước 5. Xong thì mở tab Đang sửa. `attach.json` còn cho tới khi người dùng lưu, bấm **Xong ghép** khi không còn thay đổi, hoặc **Huỷ ghép**.

Bước 5 ra ba nhóm:

| Trạng thái | Nghĩa |
|---|---|
| `??` | Chỉ có trên máy này |
| `D` | Chỉ có trên ổ chung |
| `M` | Hai bên đều có, nội dung khác |

Giữ bản máy này thì để nguyên thư mục. Dùng bản trên ổ với file `M` thì `git checkout` đúng đường dẫn đó từ `<ref ổ>`. File `D` đã là dùng bản trên ổ, không chọn giữ bản máy. File `??` đã là giữ bản máy, không chọn dùng bản trên ổ và không chuyển vào `data\bo-qua`. **Tôi đã sửa tay xong** cũng để nguyên thư mục: người dùng đã sửa file chữ trên đĩa. Phần còn lệch index là thay đổi chưa gửi. Người dùng commit bằng form rồi đẩy.

Nội dung file `M`: `git diff -U3 HEAD -- <đường dẫn>`. Cột trái là bản trên ổ, vì `HEAD` đang là `<ref ổ>`. Cột phải là bản trên máy. File `??` đọc thẳng từ thư mục, một cột, không đánh dấu thêm. File `D` đọc `git cat-file blob HEAD:<đường dẫn>`, một cột. `git diff --numstat` ra hai cột `-`, hoặc file `??` có byte `0` trong phần đầu, thì không xem từng dòng.

Không hiện lại danh sách chọn của lần tạo bản gốc.

**Huỷ ghép:** `git update-ref -d refs/heads/main` và `git read-tree --empty`, rồi đưa `.gitignore` và `.gitattributes` về như trước lúc ghép. Bản cũ lấy lại từ `data\bo-qua`, file trước đó chưa có thì xoá. File vừa lấy từ ổ ở bước 6 thì xoá. `.git` còn lại chưa có commit, thư mục vẫn ở màn bắt đầu. App không xoá `.git`.

**Thư mục đã có lịch sử, không chung gốc với ổ.** Chạy khi đang ở `main` và không có lần gộp nào đang dở. Thêm một bước trước bước 2:

```text
git branch truoc-ghep-<yyyyMMddHHmmss> main
```

Bước 3 khi đó dời `main` sang `<ref ổ>`. Dòng lịch sử cũ nằm nguyên dưới nhánh vừa tạo. Các bước sau giữ nguyên. Huỷ thì `git reset --mixed truoc-ghep-<yyyyMMddHHmmss>` đưa `main` về chỗ cũ, xoá nhánh đó, trả hai file, và xoá các file vừa lấy từ ổ.

**Lần ghép dở.** Từ bước 3 tới lúc người dùng lưu, bấm **Xong ghép**, hoặc **Huỷ ghép**, `main` đã theo ổ. App tắt trong khoảng đó thì lần mở sau phải biết để làm tiếp. Trước bước 2, và trước lệnh tạo nhánh `truoc-ghep-...`, app ghi `.gitonlan\attach.json`, cùng cách ghi với `config.json`:

```json
{
  "share": "\\\\MAY-3\\dev\\quan-ly.git",
  "backupBranch": "truoc-ghep-20261213203000",
  "moved": "20261213203000",
  "had": [".gitignore"]
}
```

`share` là ổ đang ghép. `backupBranch` chỉ có khi thư mục đã có lịch sử. `moved` là tên thư mục trong `data\bo-qua` giữ bản cũ của hai file. `had` là file nào trong hai file đã có trước lúc ghép. `checkedOut` là các file bước 6 đã lấy từ ổ, để huỷ thì xoá. Lưu xong, **Xong ghép**, hoặc **Huỷ ghép** thì xoá file đánh dấu.

Mở thư mục mà file này còn thì app vào tab Đang sửa với ổ đó và chạy lại từ bước 2:

- Nhánh `backupBranch` đã có thì không tạo lại.
- Bản cũ của hai file đã nằm trong `data\bo-qua\<moved>` thì không chuyển lần nữa.
- Không tới được ổ thì dùng `<ref ổ>` đã fetch. Chưa có ref đó thì lần ghép chưa đổi gì: app xoá file đánh dấu, không hiện dải ghép.

**Huỷ ghép** lúc mở lại chạy như trên, lấy tên nhánh, chỗ giữ hai file, và `checkedOut` từ file đánh dấu.

### Theo dõi ổ chung

Chạy khi mở app, khi cửa sổ nhận lại focus (sự kiện focus của Tauri, không dày hơn một lần mỗi phút), và 5 phút một lần. Với từng ổ: thử cổng 445, rồi fetch vào `<ref ổ>`. Không lấy khoá. Việc khác đang dùng Git thì lượt này bỏ.

Hai con số trên cửa sổ chính, tính với các ổ vừa tới được:

```text
git rev-list --count <ref ổ 1> <ref ổ 2> ... --not main     số commit chờ lấy
git rev-list --count main --not <ref ổ>                     số commit chưa lên ổ đó
```

Số chưa đẩy là số lớn nhất trong các ổ tới được. Ổ trống và ổ không chung gốc không tính vào cả hai số. Cách nhận ra hai loại ổ này nằm ở mục [Kiểm tra các ổ](#kiểm-tra-các-ổ).

Mỗi lần cửa sổ được kích hoạt lại, app cũng đọc lại `git status` để tải danh sách file đang sửa. Việc này không ra mạng nên không giới hạn một phút.

### File đang sửa

`git status --porcelain -z --untracked-files=all` cho danh sách. `.gitonlan` không hiện, vì đã nằm trong `.git\info\exclude`.

Bỏ thay đổi của một file:

- File sửa hoặc xoá: chép bản đang có, nếu còn, vào `data\bo-qua`. Rồi `git checkout HEAD -- <đường dẫn>`.
- File mới chưa có trong lịch sử: chuyển vào `data\bo-qua`.

Bỏ một đoạn: chép file vào `data\bo-qua`, rồi đảo đúng một hunk của `git diff -U3 HEAD -- <đường dẫn>` trên file trong thư mục. Sửa trên tab thì ghi thẳng nội dung vào file đó.

### Gửi hằng ngày

Đang ở `main`, trước `git add`: với từng ổ tới được, fetch vào `<ref ổ>`. Ổ có commit mà `HEAD` chưa có, và hai bên chung gốc, thì dừng. Không `add`, không commit, không đẩy. Kết quả là ổ có bản mới. Cửa sổ giữ form và mở luồng lấy bản về. Ổ không tới được, ổ trống, và ổ không chung gốc không chặn lần gửi.

Không có ổ nào như vậy thì:

```text
git add -A
git diff --cached --quiet        mã thoát 0 là không có gì để gửi
git commit -m <message>
```

`git add -A` đã trừ `.gitignore`. Không có gì để gửi thì không tạo commit rỗng. Không có màn chọn từng file để tách một commit.

### Gỡ khỏi bản chung

Cho một file hoặc một thư mục, kể cả khi đường dẫn đã có trong commit:

```text
git rm -r --cached --ignore-unmatch -- <đường dẫn>
```

File trên đĩa không đổi. Rồi thêm một dòng vào `.gitignore`: thư mục là `/đường/dẫn/`, file là `/đường/dẫn`. Dấu `/` đầu neo vào thư mục chương trình, nên không khớp cùng tên ở chỗ khác. Dòng đã có, hoặc một quy tắc thư mục cha đã phủ, thì không thêm dòng mới. `.gitignore` và `.gitattributes` bị từ chối.

Chưa commit. Lần gửi sau mới ghi phần xoá và dòng `.gitignore`. `git add -A` không đưa lại file đang bị bỏ qua.

Hộp thoại đọc thư mục chương trình từng cấp, không mở hộp chọn file của Windows. `.git` và `.gitonlan` không đưa vào danh sách. Ô tìm chỉ đi trong thư mục đó. Nhiều đường dẫn đã chọn thì mỗi đường dẫn một lần lệnh trên. Đường dẫn nằm trong một thư mục cũng được chọn thì bỏ, vì thư mục cha đã phủ.

Đưa lại: xoá đúng dòng đó, rồi `git add -A -- <đường dẫn>`. Quy tắc cha còn phủ thì dừng và nói tên quy tắc đó.

Đang ở `main` hay nhánh khác, commit xong thì dừng. Không đẩy. Đang ở nhánh khác thì không đọc ổ, vì lần gửi đó không đẩy.

Nút **Đẩy** ở tab Ổ chung đẩy `main` hiện tại, không tạo commit mới. Người dùng tự bấm khi muốn đưa commit lên ổ.

Message, loại commit ghi bằng chữ của ngôn ngữ lúc bấm gửi:

| Khoá | vi | zh-CN | en |
|---|---|---|---|
| Loại thêm | Thêm chức năng | 新增功能 | Add feature |
| Loại sửa | Sửa lỗi | 修复缺陷 | Bug fix |
| Loại giao diện | Chỉnh giao diện | 调整界面 | UI change |
| Loại khác | Cập nhật khác | 其他更新 | Other update |
| Ô phần | Phần | 部分 | Part |
| Ô đã sửa | Đã sửa | 已修改 | Changed |
| Ô lý do | Lý do | 原因 | Reason |
| Gộp bản từ ổ | Gộp bản từ ổ chung | 合并共享盘上的版本 | Merge from shared drive |
| Gộp nhánh | Gộp nhánh `<tên>` | 合并分支 `<tên>` | Merge branch `<tên>` |
| Hoàn commit | Hoàn: `<câu cũ>` | 撤销: `<câu cũ>` | Revert: `<câu cũ>` |

Ô trống thì không có dòng đó. Có ít nhất một ô phụ thì cách một dòng trống rồi ghi các ô còn nội dung, đúng thứ tự phần, đã sửa, lý do.

```text
[Sửa lỗi] Sửa nút lưu đơn hàng

Phần: Màn hình đơn hàng
Đã sửa: Nút lưu không ghi đơn khi thiếu số lượng
Lý do: Người dùng bấm lưu nhưng dữ liệu không vào kho
```

### Đẩy một ổ

Chỉ chạy khi đang ở `main`, từ nút **Đẩy** ở tab Ổ chung.

1. Thử cổng 445. Thất bại: không kết nối được.
2. Fetch vào `<ref ổ>` lần nữa, phòng ổ vừa nhận commit sau lúc kiểm tra. Ổ trống, hoặc ổ không chung gốc với `main`, thì không đẩy, kết quả ghi đúng tình trạng đó. Còn lại so bằng `git merge-base --is-ancestor`.
   - Ổ trùng `main`: đã đẩy, không làm gì thêm.
   - Ổ có commit mà `main` chưa có: không đẩy. Kết quả là ổ có bản mới, phải lấy về trước. Commit vừa tạo vẫn nằm trên máy.
3. Lấy khoá. Đang có khoá: đang bị máy khác khoá. Người dùng chờ thì thử lại sau, hoặc bỏ qua ổ này.
4. `git push <url> main:refs/heads/main`, không `--force`. Thành công thì `git update-ref <ref ổ> <commit vừa đẩy>`, để cột commit trên ổ và tên ổ trong lịch sử trỏ đúng bản mới ngay. Ổ vừa nhận commit của máy khác sau bước 2 thì Git từ chối. Kết quả cũng là ổ có bản mới.
5. Thả khoá.

Một ổ lỗi không dừng các ổ sau. Chạy hết các ổ, nếu có ổ báo bản mới thì mở luồng lấy bản về. Lấy xong thì đẩy lại các ổ chưa nhận.

### Lấy bản về

Chỉ chạy khi đang ở `main`. Chưa `merge`, chưa `checkout` cho tới khi người dùng đồng ý.

**Chọn ổ.** Fetch mọi ổ tới được. Lọc các `<ref ổ>` chung gốc với `main` và có commit mà `main` chưa có. Ref nào chứa mọi ref còn lại thì lấy ref đó. Không có ref như vậy thì các ổ đang lệch nhau: lấy lần lượt theo thứ tự trong danh sách ổ, mỗi ổ một lần xem trước.

**Dữ liệu cho màn xem trước.**

| Cần | Lệnh |
|---|---|
| Commit sắp lấy | `git log main..<ref ổ>` |
| File sẽ đổi | `git diff --name-status -z main...<ref ổ>` |
| Nội dung một file chữ | `git diff -U3 main...<ref ổ> -- <đường dẫn>` |
| File nhị phân | `git diff --numstat` ra hai cột `-`. Chỉ hiện tên và trạng thái |
| File máy này đã commit riêng | `git diff --name-only -z <gốc chung> main`, với gốc chung từ `git merge-base main <ref ổ>` |
| File máy này đang sửa chưa gửi | `git status --porcelain -z` |
| File sẽ trùng | `git merge-tree --write-tree --name-only --no-messages -z main <ref ổ>`. Mã thoát 1 là có trùng, kèm danh sách file |

Ba dấu chấm trong `main...<ref ổ>` so từ gốc chung tới bản trên ổ. Đó đúng là phần sẽ đổi trong thư mục, dù máy này có commit riêng hay không. `git merge-tree` thử gộp trong bộ nhớ, không đụng thư mục và không đụng index.

File vừa nằm trong danh sách sẽ đổi vừa nằm trong một trong hai dòng "máy này" thì đánh dấu. `git merge-tree` chỉ biết phần đã commit. File đang sửa chưa gửi mà đụng thì ghi là có thể trùng.

**Ghi.** Trước khi ghi, fetch lại và đối chiếu mã commit đã hiện. Khác thì dừng và lập lại màn xem trước. Khớp thì:

1. File `??` trùng đường dẫn với một file trạng thái thêm của bản sắp lấy: chuyển vào `data\bo-qua`.
2. File đã theo dõi, đang sửa chưa gửi, và nằm trong danh sách sẽ đổi: `git stash push -m gitonlan -- <các đường dẫn đó>`, rồi `git update-ref refs/gitonlan/pull-stash refs/stash` để nhớ mã của đúng stash này. Chỉ stash đúng các file đụng. Các file khác không rời thư mục.
3. `main` là tổ tiên của `<ref ổ>`: `git merge --ff-only <ref ổ>`. Không phải: `git merge -m <câu gộp> <ref ổ>` với tên người đang chọn. Có trùng thì qua mục [Trùng file](#trùng-file), rồi `git commit --no-edit`.
4. Nếu bước 2 có stash: tìm vị trí `n` của mã đã nhớ trong `git stash list --format=%H`, rồi `git stash pop stash@{n}`. Có trùng thì qua mục trùng file, rồi `git reset -q` và `git stash drop stash@{n}`. Xong thì xoá `refs/gitonlan/pull-stash`.
5. `main` có commit chưa lên ổ: chạy đẩy từng ổ.

Để sau thì không chạy bước nào.

Mở thư mục mà `refs/gitonlan/pull-stash` còn thì lần lấy về trước bị dở giữa bước 2 và bước 4. App chạy tiếp từ bước 4. Mã đã nhớ không còn trong danh sách stash thì app chỉ xoá ref đó.

App không dựa vào `refs/stash` để biết việc dở. `.git` dùng chung với công cụ khác, nên trong đó có thể có stash của người dùng. App chỉ pop đúng stash mình đã tạo.

### Trùng file

Danh sách file trùng: `git diff --name-only --diff-filter=U -z`.

Xem hai bản của một file chữ khi cả hai stage còn: `git diff -U3 :2:<đường dẫn> :3:<đường dẫn>`. Cột trái là stage 2, cột phải là stage 3. Lúc gộp và lúc hoàn, stage 2 là bản của mình, stage 3 là bản kia. Sau `stash pop` thì ngược lại. Một stage không còn thì chỉ hiện phía còn lại, đọc bằng `git cat-file blob :<stage>:<đường dẫn>`, một cột, và nút phía thiếu thì tắt. `git diff --numstat` ra hai cột `-` thì không xem từng dòng.

Chọn một phía là `git checkout --ours` hoặc `--theirs` cho đường dẫn đó, rồi `git add`. Phía được chọn đã xoá file thì `git rm`. Sửa tay thì người dùng sửa file trong thư mục chương trình, sau đó `git add`.

Phía nào là bản của mình tuỳ theo việc đang làm:

| Việc | Bản của mình | Bản kia |
|---|---|---|
| `git merge`: lấy về có gộp, gộp một nhánh | `--ours` | `--theirs` |
| `git stash pop` sau khi lấy về | `--theirs` | `--ours` |
| `git revert`: bản đang có và bản sau khi hoàn | `--ours` | `--theirs` |

Sau `stash pop`, `--ours` là bản vừa lấy từ ổ, `--theirs` là phần đang sửa của máy này. Ngược với lúc gộp. Service nhận lựa chọn theo nghĩa "của mình" hay "bản kia" rồi tự đổi ra cờ đúng. Giao diện không biết `--ours` và `--theirs`.

Các file trùng của cùng một form là `X.cs`, `X.Designer.cs`, `X.resx` trong cùng thư mục. Service trả chúng thành một cụm, chọn phía cho một file là chọn cho cả cụm.

### Kiểm tra các ổ

Đọc như mục theo dõi ổ chung. Thêm `git log -1 <ref ổ>` cho người, giờ, và câu mô tả, và đọc `gitonlan.lock` nếu có. Không sửa thư mục chương trình, không ghi lên ổ.

Quan hệ của một ổ với máy này xét theo thứ tự:

1. Fetch báo ổ không có `refs/heads/main`, hoặc đường dẫn chưa phải repo: ổ trống.
2. `git merge-base main <ref ổ>` không ra commit nào: không chung gốc.
3. Còn lại so bằng `git merge-base --is-ancestor`: khớp, ổ có bản mới, máy này có bản mới, hoặc lệch hai hướng.

Trong các ổ tới được và chung gốc, nếu một commit chứa toàn bộ commit của các ổ kia thì đó là bản mới nhất. Hai ổ không bên nào chứa bên kia thì lệch nhau, không cập nhật ổ nào theo ổ nào.

Cập nhật ổ cũ chạy khi người dùng bấm: lấy khoá ổ cũ, đẩy đúng mã của bản mới nhất lên `refs/heads/main` của ổ cũ, không `--force`. Lệnh này không checkout và không merge vào nhánh đang sửa. Mã trên ổ cũ đã đổi kể từ lúc xem thì push thường bị từ chối, app tải lại bảng.

### Tạo lịch sử trên ổ trống

Chạy khi người dùng bấm trên một ổ trống và đang ở `main`. Hỏi một lần, câu hỏi ghi cả đường dẫn.

1. Đường dẫn chưa có thư mục, hoặc thư mục rỗng: `git init --bare` tại đúng UNC. Đã là repo bare chưa có `main` thì bỏ bước này.
2. Thư mục có file mà không phải repo: dừng, báo đường dẫn đang chứa thứ khác.
3. Lấy khoá, `git push <url> main:refs/heads/main`, thả khoá.

Đây là bước 6 của tạo bản gốc, tách ra để chạy được về sau. Thư mục đã có Git dùng nó để đưa lịch sử có sẵn lên ổ. Nhóm thêm một ổ chung mới cũng dùng nó. Thêm một ổ vào danh sách và đẩy hằng ngày không tự tạo repo bare, nên gõ sai đường dẫn không sinh ra một repo lạ.

### Ghi đè một ổ

Mở từ bảng kiểm tra ổ, trên một ổ đang lệch hai hướng với `main`.

`git log main..<ref ổ>` liệt kê commit sẽ rời nhánh. Nút riêng, xác nhận lần hai. Đọc lại mã trên ổ. Khác mã đã liệt kê thì dừng và tải lại danh sách. Khớp thì lấy khoá và:

```text
git push --force-with-lease=refs/heads/main:<mã-đã-xem> <url> main:refs/heads/main
```

Lease đúng mã đã xem nên không ghi đè một bản máy khác vừa đẩy sau lúc xác nhận.

### Nhánh, lịch sử, hoàn commit

Tạo và chuyển nhánh bằng `git switch` và `git switch -c`. Git từ chối vì sẽ đè file đang sửa thì hiện câu theo ngôn ngữ đang chọn.

Nhánh chỉ nằm trong `.git` của máy. App không đẩy ref nào ngoài `main`. Đang ở nhánh khác `main` thì gửi chỉ commit, lấy về và đẩy không chạy.

Gộp một nhánh vào nhánh hiện tại: `git merge -m <câu gộp nhánh> <nhánh>`, dùng cùng màn trùng file.

Lịch sử đọc bằng `git log` của nhánh đang đứng, lấy cả phần thân message. Mỗi ổ hiện mã commit đã fetch lúc đọc gần nhất, để thấy ổ nào đang đứng ở commit nào. Diff của một commit gộp so với cha thứ nhất.

Xem lịch sử một ổ thì `git fetch` vào ref của ổ, không lấy khoá, rồi `git log` ref đó. File và diff theo mã commit, cùng lệnh với lịch sử trên máy.

Hoàn một commit: điền sẵn dòng tóm tắt theo bảng message ở trên. `git revert --no-commit <mã>` rồi commit bằng form, để tên người và kiểu message không đi đường khác. Lịch sử cũ còn. Trùng file thì cùng màn trùng file. Commit có hơn một cha là commit gộp: `git revert` không nhận nếu thiếu `-m`, và hoàn một lần gộp là bỏ cả phần việc của người khác, nên app tắt việc hoàn với commit đó.

`git revert --no-commit` luôn để lại `REVERT_HEAD`, có trùng hay không. Công cụ khác hoàn commit cũng để lại đúng file đó, nên chỉ nhìn `REVERT_HEAD` thì không biết lần hoàn của ai. App đánh dấu lần hoàn của mình, như với lần lấy về dở:

```text
git update-ref refs/gitonlan/revert <mã>      ngay trước git revert --no-commit <mã>
```

| Trong `.git` | Nghĩa |
|---|---|
| `REVERT_HEAD` trỏ đúng mã trong `refs/gitonlan/revert`, và không có `sequencer` | Lần hoàn của app |
| `REVERT_HEAD` mà không có ref đó, hoặc hai mã khác nhau | Việc của công cụ khác, chỉ đọc |
| Có `sequencer` | Việc của công cụ khác, chỉ đọc. Hoàn nhiều commit bằng `git revert a b` giữ các commit còn chờ trong thư mục này |

App không xoá `sequencer`, và không xoá `REVERT_HEAD` của công cụ khác. Xoá chúng thì `git revert --continue` của công cụ kia báo không có việc nào đang dở, và các commit còn chờ mất mà không có câu báo nào.

Lần hoàn của app kết thúc bằng `git update-ref -d REVERT_HEAD` rồi `git update-ref -d refs/gitonlan/revert`. Phần hoàn nằm lại trong index và thư mục, là thay đổi chưa lưu.

- Lệnh hoàn không trùng file: kết thúc ngay.
- Có trùng: giữ cả hai cho tới khi màn trùng file xong. Trong lúc đó dải trạng thái mời mở lại màn trùng file, và app không bắt đầu lần hoàn khác.
- Lệnh hoàn lỗi trước khi đổi gì: xoá ref đánh dấu.
- Mở thư mục mà ref đánh dấu còn: lần hoàn của app còn file trùng thì để nguyên. Không còn file trùng thì kết thúc như trên. `REVERT_HEAD` không còn, hoặc không phải của app, thì chỉ xoá ref đánh dấu.

Service xử lý file trùng cũng từ chối khi thư mục đang dở việc của công cụ khác, để không lệnh nào của trang đụng được vào lần hoàn đó.

## Giao diện và ngôn ngữ

Bố cục, từng hộp thoại, và kiểu nhìn nằm ở [PHAN-TICH-THIET-KE-UI.md](PHAN-TICH-THIET-KE-UI.md). Tóm tắt: một cửa sổ không viền. Ray trái 64px có ba chỗ đang sửa, lịch sử, ổ chung, rồi ngôn ngữ. Thanh trên có tên thư mục, nhánh hiện tại, lấy về và đẩy kèm hai con số. Người sửa nằm cạnh ô tóm tắt. Tạo bản gốc và ghép chỉ hiện khi thư mục đang mở chưa có lịch sử.

Hộp thoại: chọn file bỏ qua, ghép máy, xem trước lúc lấy về, khoá đang giữ, ghi đè một ổ, nhánh, file trùng khi gộp.

Ba bộ chữ `vi`, `zh-CN`, `en` nhúng trong exe. Đổi ngôn ngữ thì Rust gửi lại bộ chữ, trang gán lại chỗ đang mở, kể cả thẻ hộp thoại, không cần khởi động lại. Lần đầu: ngôn ngữ hiển thị của Windows là `vi*`, `zh-CN`, `zh-Hans`, hoặc `zh` thì dùng tiếng Trung giản thể khi là nhóm `zh`; `en*` dùng tiếng Anh; còn lại tiếng Việt.

Chữ trên trang dùng ba font nhúng. Space Grotesk cho tên thư mục, tên nhóm, và số lớn. Inter cho câu và nút. JetBrains Mono cho đường dẫn, tên file, tên nhánh, số commit, và dòng giờ. Cỡ trong trang là pixel CSS. WebView2 tự theo DPI của màn hình, trang không nhân thêm một lần nữa.

Manifest vẫn nhúng vào exe lúc build: DPI theo từng màn hình (`PerMonitorV2`), không xin quyền quản trị (`asInvoker`), bật `longPathAware`. Không còn phụ thuộc Common Controls bản 6.

Lỗi đã biết map sang câu trong bộ chữ: không tới ổ, không đủ quyền, đang khoá, ổ có bản mới, trùng khi gộp, thiếu thư mục `git` cạnh exe, công cụ Git khác đang chạy trên thư mục này, thư mục là worktree phụ hoặc submodule, file đang bị chương trình khác giữ. Lỗi lạ có câu ngắn theo ngôn ngữ đang chọn, phần Git trả về nằm ở mục chi tiết.

## Nhật ký

`data\logs\gitonlan.log`, ghi nối đuôi: giờ, ổ, lệnh, mã thoát, một dòng stderr khi lỗi. Không ghi nội dung file nguồn. Lượt đọc ổ định kỳ chỉ ghi khi lỗi.

## Mã nguồn

```text
Cargo.toml                 edition 2024, phụ thuộc serde, serde_json, tauri, windows
.cargo\config.toml         crt-static cho x86_64-pc-windows-msvc
tauri.conf.json            trang nhúng, cửa sổ không viền, webviewInstallMode skip, không bộ cài
app.manifest               dpi, đường dẫn dài, không xin quyền quản trị
build.rs                   nhúng manifest vào exe
capabilities\              chỉ các lệnh app định nghĩa và nút cửa sổ
ui\
  index.html
  fonts\                   Space Grotesk, Inter, JetBrains Mono
src\
  main.rs                  mutex, data\webview, cửa sổ Tauri, không mở console
  commands.rs              lệnh trang gọi, mỗi lệnh một service
  git\
    runner.rs              tiến trình, hàng đợi, timeout, phân tích -z
  services\
    settings.rs
    project.rs             mở thư mục chương trình, .gitonlan, nhận diện .git có sẵn
    share_probe.rs         cổng 445
    share_lock.rs          khoá và tín hiệu
    share_watch.rs         đọc ổ định kỳ, hai con số
    first_commit.rs
    attach.rs
    working_files.rs       file đang sửa, bỏ thay đổi
    commit.rs
    push.rs
    pull.rs                xem trước, tiến lên hoặc gộp
    conflict.rs            file trùng, phía nào là bản của mình
    share_sync.rs          kiểm tra ổ, cập nhật ổ cũ
    overwrite.rs           ghi đè có lease
    branch.rs
    history.rs             lịch sử, hoàn commit
  l10n\
    vi.json
    zh-CN.json
    en.json
```

Trang chỉ gọi lệnh. Quyết định Git nằm trong service, để kiểm bằng thư mục tạm mà không bấm nút. Lệnh Git chỉ đi qua `git\runner.rs`. Crate `windows` còn cho mutex, `MoveFileExW`, thuộc tính file, bảng mã ANSI, hộp thoại khi thiếu WebView2, và hộp chọn thư mục.

## Build

```text
cargo tauri build --no-bundle --target x86_64-pc-windows-msvc
```

Lệnh này build trang rồi nhúng vào một exe. `.cargo\config.toml` đặt `rustflags` là `-C target-feature=+crt-static` cho target đó. Exe là cửa sổ (`windows_subsystem = "windows"`). Lấy đúng một file `GitOnLAN.exe` trong `target\x86_64-pc-windows-msvc\release\`. File này không chứa runtime WebView2. Workflow phát hành tải MinGit 2.56.1.2 64-bit, kiểm SHA-256, giải nén vào `git\` cạnh exe, tạo `git-template` rỗng, rồi nén exe cùng hai thư mục đó thành zip của release. Không có `WebView2Loader.dll`, không có thư mục runtime, không có bộ cài WebView2 trong zip, không có bộ cài của app.

## Kiểm và thứ tự làm

Kiểm mỗi bước bằng MinGit trong thư mục app, trên thư mục tạm đóng vai ổ chung. Ba thứ phải thử trên đường dẫn `\\máy\share` thật: khoá, UNC, và chủ sở hữu thư mục. Khoá file qua SMB khác thư mục đĩa, và thư mục tạm trên cùng máy không tái hiện được repo do tài khoản khác tạo.

1. Khung portable: build ra một `GitOnLAN.exe`, CRT tĩnh, trang và ba font nằm trong file đó. WebView2 Evergreen đã được cài riêng trên máy. Copy exe và `git\` sang máy rồi mở được. Máy chưa cài runtime thì có một câu rồi thoát. Hồ sơ WebView2 nằm trong `data\webview`. Fetch và push tới repo bare do máy khác tạo không bị từ chối vì chủ sở hữu.
2. Tạo bản gốc: danh sách bỏ qua, commit đầu, bare, đẩy nhiều ổ. `.gitonlan` không hiện trong `git status` và không vào commit.
3. Ghép ba nhóm, file loại chuyển vào `data\bo-qua`. `bin/` và `obj/` không hiện trong ba nhóm.
4. Form gửi, bỏ thay đổi, đẩy nhiều ổ, khoá và tín hiệu, bốn kết quả từng ổ.
5. Theo dõi ổ chung và hai con số.
6. Lấy về có xem trước: tiến lên, gộp, stash đúng file đụng, dừng nếu mã commit đã đổi. Màn trùng file chọn đúng phía trong cả ba việc.
7. Kiểm tra ổ và cập nhật ổ cũ, không sửa thư mục chương trình.
8. Ghi đè có lease đúng mã đã xem.
9. Lịch sử, nhánh, hoàn commit. Một lần hoàn nhiều commit do công cụ khác bắt đầu, sau khi mở bằng app, vẫn `git revert --continue` được hết.
10. Thư mục đã có Git: vào thẳng ba tab, đổi `master` thành `main`, tạo lịch sử trên ổ trống, ghép với ổ không chung gốc và giữ nhánh `truoc-ghep-...`. Stash và remote có sẵn còn nguyên sau một lần lấy về. Đổi qua lại hai thư mục chương trình, mỗi thư mục hiện đúng danh sách ổ của nó.
