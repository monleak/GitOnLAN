# Kế hoạch: đưa khung hiện tại sang phân tích mới

Lập ngày 11/12/2026, sau khi đọc toàn bộ `src\` và đối chiếu với ba file `PHAN-TICH-*.md`.

Cửa sổ không còn là control Win32. Khung giao diện là Tauri 2 trên WebView2 của máy, kiểu nhìn ở `PHAN-TICH-THIET-KE-UI.md`. Nhóm A đến F vẫn là việc của service. Nhóm G là cùng các việc trên màn, làm bằng trang trong webview.

## Đánh giá khung hiện tại

Khung build được, 8 test qua, còn 24 cảnh báo. Mã vẫn theo phân tích cũ: lịch sử nằm ở `data\repo`, danh sách ổ và file giữ riêng nằm trong `settings.json`, và app từ chối thư mục đã có `.git`.

**Giữ nguyên được:** khoá trên ổ (`share_lock.rs`), thử cổng 445 (`share_probe.rs`), form gửi và commit (`commit.rs`), ghi đè có lease (`overwrite.rs`), nhánh (`branch.rs`), lịch sử và hoàn commit (`history.rs`), các hộp thoại (`ui\dialogs.rs`), ListView (`ui\list.rs`), cơ chế chạy Git cách ly và biến môi trường trong `git\runner.rs`.

**Phải đổi:**

| Chỗ | Hiện tại | Phân tích mới |
|---|---|---|
| Git dir | `data\repo`, cố định từ lúc mở app | `.git` trong thư mục chương trình, đổi theo thư mục đang mở |
| Thư mục đã có `.git` | Báo lỗi `err.project_git`, không dùng | Dùng tiếp, vào thẳng ba tab |
| Danh sách ổ, file giữ riêng | `settings.json` | `.gitonlan\config.json` trong thư mục chương trình |
| Đổi thư mục | Chữ tĩnh trên thanh đầu, logic "máy cũ / máy khác" | Nút kèm menu thư mục gần đây, không còn logic theo tên máy |
| Quan hệ ổ | 4 loại; ổ trống hiện là "không tới" | Thêm Ổ trống và Không chung gốc |
| Stash lúc lấy về | Dùng mục stash trên cùng | Đánh dấu bằng `refs/gitonlan/pull-stash`, tìm đúng mục của app |

**Ba chỗ sẽ làm mất dữ liệu của người dùng nếu chỉ đổi git dir sang `.git` mà không sửa:**

1. `first_commit.rs` (dòng 52, 75, 96) và `attach.rs` (dòng 54, 58, 63, 119, 223) xoá cả thư mục git khi lỗi hoặc huỷ. Với `.git` có sẵn, đó là xoá lịch sử của người dùng.
2. `pull.rs` coi mọi stash là của app: thấy `refs/stash` là chạy tiếp lần lấy về dở, và `git stash pop` lấy mục trên cùng. Stash người dùng tự tạo bằng Visual Studio sẽ bị bung ra.
3. `conflict.rs` dòng 80 chạy `git stash drop` không chỉ mục nào, nên có thể bỏ nhầm stash của người dùng.

Vì vậy nhóm B phải xong mục B5 trước khi trỏ git dir sang `.git`, và nhóm F phải xong trước khi thử trên thư mục thật.

**Dữ liệu cũ:** trong workspace không có `data\repo` nào. `target\debug\data\settings.json` đang trỏ `C:\Users\Admin\Desktop\Code\HanyuDict`, thư mục này đã có `.git`. Kế hoạch này không có bước chuyển dữ liệu từ `data\repo`; các trường cũ trong `settings.json` tự mất ở lần ghi kế tiếp. Nếu có máy nào đã dùng bản cũ với dự án thật thì thêm một việc chuyển dữ liệu vào nhóm A.

## Việc cần làm

Làm theo thứ tự nhóm. Sau mỗi nhóm, `cargo test --target x86_64-pc-windows-msvc` phải qua.

### A. Dữ liệu: `settings.json` và `.gitonlan`

- [ ] **A1.** `paths.rs`: bỏ `AppPaths.repo`. `util.rs`: bỏ `archive_repo`.
- [ ] **A2.** `settings.rs`: bỏ `machine`, `shares`, `local_only`; thêm `recent_projects` (`recentProjects`, tối đa 10, thư mục vừa mở lên đầu). File cũ còn ba trường kia vẫn đọc được.
- [ ] **A3.** `settings.rs`: bỏ `Startup`, `apply_startup`, `reset_history`, `sync_work_tree`. Lúc mở app: bỏ khỏi `recentProjects` các thư mục không còn; `projectPath` không còn thì vào màn bắt đầu kèm câu không thấy thư mục ở chỗ cũ.
- [ ] **A4.** Tạo `services\project.rs` với `ProjectConfig { shares, local_only }`: đọc `.gitonlan\config.json` (thiếu thư mục hoặc file thì hai danh sách trống), ghi qua `config.json.tmp` rồi `MoveFileExW`, tạo thư mục ở lần ghi đầu và đặt thuộc tính ẩn.
- [ ] **A5.** Chuyển `add_share`, `remove_share`, `set_local_only`, `is_local_only` từ `settings.rs` sang `project.rs`.
- [ ] **A6.** `ctx.rs`: giữ `ProjectConfig` của thư mục đang mở, nạp lại mỗi lần đổi thư mục. Tên máy vẫn giữ trong `Ctx` cho khoá, không ghi vào `settings.json`.
- [ ] **A7.** Đổi mọi chỗ đọc `read_settings().shares` và `.local_only` sang config của thư mục: `first_commit.rs:31`, `push.rs:17`, `pull.rs:221`, `share_watch.rs:46`, `history.rs:161`, `commit.rs:61,97`, `working_files.rs:11,115`, `ui\app.rs:712,722,764,860,878,1090,1251`.

### B. Gọi Git theo `.git` của thư mục chương trình

- [ ] **B1.** `git\runner.rs`: git dir không còn cố định. Một hàm đặt thư mục chương trình, từ đó suy ra `--git-dir <thư mục>\.git` và `--work-tree <thư mục>`. Chưa có thư mục thì lệnh cần repo trả lỗi, không chạy.
- [ ] **B2.** `git\runner.rs`: thêm một lối gọi riêng cho `git rev-parse --show-toplevel`, chạy tại thư mục được chọn, không kèm `--git-dir` và `--work-tree`. Chỉ lệnh này được dùng lối đó.
- [ ] **B3.** `git\runner.rs` + `git\mod.rs`: Git báo `index.lock` đang có thì thử lại trong khoảng 2 giây, rồi trả `AppError::GitBusy`.
- [ ] **B4.** Khởi tạo: bỏ `git init --bare data\repo` và `config core.bare false`. Chưa có `.git` thì `git init <thư mục chương trình>`. `.git` có sẵn mà chưa có commit thì chỉ `git symbolic-ref HEAD refs/heads/main`. Không ghi `core.worktree`.
- [ ] **B5.** Bỏ mọi lệnh xoá thư mục git: `first_commit.rs:52,75,96`, `attach.rs:54,58,63,119,223`. Tạo bản gốc lỗi giữa chừng thì để lại `.git` chưa có commit. Huỷ ghép thì theo D3.

### C. Mở thư mục chương trình

- [ ] **C1.** `project.rs`: hàm mở thư mục, trả một trong năm kết quả: không có `.git`; nằm trong repo lớn hơn (kèm thư mục gốc); `.git` là file; `.git` chưa có commit; `.git` đã có commit.
- [ ] **C2.** `project.rs`: với thư mục có `.git`, thêm dòng `/.gitonlan/` vào cuối `.git\info\exclude` nếu thiếu. Không sửa gì khác trong `.git`.
- [ ] **C3.** `git\mod.rs`, `RepoInfo`: thêm các trạng thái: thiếu `refs/heads/main`; `HEAD` không nằm trên nhánh nào; công cụ khác đang làm dở (`rebase-merge`, `rebase-apply`, `CHERRY_PICK_HEAD`, `BISECT_LOG`); có `refs/gitonlan/pull-stash`.
- [ ] **C4.** `git\mod.rs`, `repo_info()`: hiện coi mọi file trùng không có `MERGE_HEAD` là do lấy về dở. Sửa: chỉ coi vậy khi có `refs/gitonlan/pull-stash`; có dấu hiệu công cụ khác làm dở thì là chế độ chỉ đọc.
- [ ] **C5.** `project.rs`: đổi tên nhánh đang đứng thành `main` bằng `git branch -m <nhánh> main`, chỉ chạy khi người dùng đồng ý.
- [ ] **C6.** `lib.rs`: lúc mở app gọi luồng mở thư mục thay cho `apply_startup` và `sync_work_tree`.
- [ ] **C7.** `error.rs`: bỏ `ProjectHasGit`. Thêm lỗi: thư mục là worktree phụ hoặc submodule; công cụ Git khác đang chạy; thư mục trên ổ có file mà không phải repo.

### D. Tạo bản gốc và ghép trên `.git`

- [ ] **D1.** `first_commit.rs`: bỏ đoạn từ chối khi có `.git`. Chỉ chạy khi thư mục chưa có commit. Thêm bước ghi `/.gitonlan/` vào `info\exclude` sau khi có `.git`.
- [ ] **D2.** `attach.rs`, `prepare`: dùng `.git` có sẵn hoặc tạo mới theo B4, không xoá và tạo lại. Ổ không có lịch sử thì trả `EmptyShare` và để nguyên `.git`.
- [ ] **D3.** `attach.rs`, huỷ ghép: `git update-ref -d refs/heads/main`, `git read-tree --empty`, trả `.gitignore` và `.gitattributes` từ `data\bo-qua`, xoá file trước đó chưa có.
- [ ] **D4.** `attach.rs`: thêm đường ghép khi thư mục đã có lịch sử không chung gốc với ổ. Chỉ chạy khi đang ở `main` và không có lần gộp dở. Tạo `truoc-ghep-<yyyyMMddHHmmss>` trước khi fetch. Huỷ thì `git reset --mixed` về nhánh đó, xoá nhánh, trả hai file.

### E. Ổ trống và ổ không chung gốc

- [ ] **E1.** `model.rs`: thêm `Relation::Empty`, `Relation::Unrelated`, `ShareOutcome::Empty`, `ShareOutcome::Unrelated`.
- [ ] **E2.** `git\mod.rs`, `classify()`: nhận ra fetch báo ổ không có `refs/heads/main` và đường dẫn không phải repo. Thêm hàm `merge_base`.
- [ ] **E3.** `share_watch.rs`, `read_share`: ổ tới được mà fetch báo trống thì là Ổ trống, không phải "không tới". `git merge-base main <ref ổ>` không ra gì thì là Không chung gốc. Hai loại này không tính vào hai con số.
- [ ] **E4.** `push.rs`, `push_one`: xét ổ trống và không chung gốc trước khi so tổ tiên, trả kết quả tương ứng và không đẩy. Hiện ổ trống ra `Failed`, ổ không chung gốc ra `Newer`.
- [ ] **E5.** `pull.rs`, `reachable_ahead` và `share_sync.rs`, `apply_older`: bỏ hai loại ổ này khỏi danh sách chọn ổ để lấy về và khỏi phép so "ổ cũ hơn".
- [ ] **E6.** Service mới "tạo lịch sử trên ổ trống": chỉ khi đang ở `main`. Đường dẫn chưa có hoặc là thư mục rỗng thì `git init --bare`; thư mục có file mà không phải repo thì dừng và báo lỗi. Lấy khoá, `git push <url> main:refs/heads/main`, thả khoá. Dùng lại `publish()` của `first_commit.rs`.
- [ ] **E7.** Kiểm lại: thêm ổ vào danh sách và đẩy hằng ngày không bao giờ tự tạo repo bare.
- [ ] **E8.** Thiếu `main` (chưa đổi tên nhánh): gửi chỉ commit, lấy về và đẩy không chạy, bảng ổ không tính quan hệ.

### F. Lấy về: đánh dấu stash của app

- [ ] **F1.** `pull.rs`, `stash_paths`: `git stash push -m gitonlan -- <đường dẫn>`, rồi `git update-ref refs/gitonlan/pull-stash refs/stash`.
- [ ] **F2.** `pull.rs`, `pop_stash`: tìm vị trí mục có mã trùng `refs/gitonlan/pull-stash` trong `git stash list --format=%H`, rồi `git stash pop stash@{n}`. Xong thì xoá ref đánh dấu.
- [ ] **F3.** `pull.rs`, `stash_exists` và `apply`: chỉ coi là lần lấy về dở khi có `refs/gitonlan/pull-stash`, không nhìn `refs/stash`.
- [ ] **F4.** `conflict.rs:80`: `git stash drop stash@{n}` đúng mục của app, rồi xoá ref đánh dấu.

### G. Giao diện

- [ ] **G1.** Thanh đầu: tên thư mục bấm được. Bấm mở thẻ gồm các thư mục gần đây và "Chọn thư mục khác…". Nút tắt khi có việc đang chạy.
- [ ] **G2.** Đổi thư mục: nạp lại config, đặt lại bảng ổ, hai con số, cột "lần đẩy vừa rồi", dải trạng thái, ba tab.
- [ ] **G3.** Bỏ `Startup`, `moved_ok`, nút `ID_POINT` và `ID_REATTACH`, các câu `welcome.moved`, `welcome.other`.
- [ ] **G4.** Màn bắt đầu: hiện khi chưa có thư mục, thư mục chưa có `.git`, hoặc `.git` chưa có commit. Thêm danh sách ổ và ô thêm ổ, đọc ghi vào `.gitonlan` của thư mục đang chọn. Hiện tại màn này ẩn hết phần ổ.
- [ ] **G5.** Ba hộp hỏi mới, nút mặc định theo bảng trong `PHAN-TICH-THIET-KE-UI.md`: mở thư mục gốc khi thư mục nằm trong repo lớn hơn; đổi tên nhánh thành `main`; tạo lịch sử trên ổ trống. Thêm thông báo từ chối khi `.git` là file.
- [ ] **G6.** Tab Ổ chung: một nút đổi chữ theo dòng đang chọn: Lấy bản này, Tạo trên ổ này, Ghép với ổ này…. Bật tắt các nút theo từng dòng; hiện `sync_buttons` không xét dòng đang chọn.
- [ ] **G7.** Tab Ổ chung: `relation_label` thêm Ổ trống và Không chung gốc; cột "lần đẩy vừa rồi" thêm hai kết quả mới.
- [ ] **G8.** Dải trạng thái: thêm lời nhắc thiếu `main` kèm nút đổi tên, và lời nhắc ổ trống kèm nút xem ổ. Thêm hai giá trị vào `Banner`.
- [ ] **G9.** Chế độ chỉ đọc khi công cụ khác đang làm dở: tắt gửi, lấy về, đẩy, nhánh, hoàn commit, bỏ thay đổi. `HEAD` không trên nhánh nào thì tắt nút gửi.
- [ ] **G10.** `sync_buttons`: hiện coi tên nhánh trống là `main`. Sửa để tên trống không bật lấy về và đẩy.
- [ ] **G11.** Tab Đang sửa: kiểm `.gitonlan` không hiện trong danh sách file.

### H. Chữ ba ngôn ngữ

- [ ] **H1.** Bỏ khoá hết dùng trong `vi.json`, `zh-CN.json`, `en.json`: `err.project_git`, `welcome.moved`, `welcome.other`, `welcome.point_new`, `welcome.reattach`.
- [ ] **H2.** Thêm khoá cho: nút và menu thư mục; câu không thấy thư mục ở chỗ cũ; hai quan hệ và hai kết quả đẩy mới; Tạo trên ổ này; Ghép với ổ này…; đổi tên nhánh thành `main`; mở thư mục gốc; `.git` là file; công cụ Git khác đang chạy; thư mục trên ổ có file; chế độ chỉ đọc; câu nói về nhánh `truoc-ghep-…`.
- [ ] **H3.** 31 trong 212 khoá hiện không được mã nào gọi. Với từng khoá: nối vào giao diện hoặc xoá. Danh sách ở mục I3 và I4.

### I. Lỗi và chỗ dở của khung, thấy khi rà

Các mục này không do phân tích mới sinh ra, nhưng nên sửa cùng đợt.

- [ ] **I1.** Ô Người sửa lưu tên theo từng phím gõ (`ui\app.rs:633`, mã thông báo 5). `settings.json` thật đang có 9 tên rác: "đ", "đu", "đua"… Chỉ lưu khi chọn trong danh sách, khi rời ô, và khi gửi.
- [ ] **I2.** Tiêu đề cột của ba ListView đang trống (`ui\app.rs:369` tạo cột với chữ rỗng). Các khoá `changes.col.*`, `history.col.*`, `shares.col.*` chưa được gọi.
- [ ] **I3.** Dải trạng thái thiếu các câu đã có khoá: `status.need_author`, `status.no_share`, `status.on_branch`, `status.push_skips_dirty`, `status.pushed_locked`.
- [ ] **I4.** Các khoá khác chưa nối: `attach.no_share`, `attach.which`, `changes.empty`, `history.empty`, `common.details`, `foot.waiting`, `form.preview`, `form.type`, `lock.signal`, `overwrite.stale`, `pull.files`, `shares.last_read`, `welcome.has_history`, `welcome.none_received`, `welcome.pushing`, `welcome.skipped`.
- [ ] **I5.** Xoá hàm chết: `mark_older`, `git_contains_note`, `_quiet_config` (`share_watch.rs`), `_watch` (`overwrite.rs`), `_settings_touch` (`working_files.rs`), `_status` (`ui\dialogs.rs:914`). Gỡ các dòng thừa trong `share_sync.rs`, `apply_older`.
- [ ] **I6.** Hết 24 cảnh báo lúc build, gồm `std::mem::forget(handle)` trên kiểu `Copy`.

### K. Kiểm

- [ ] **K1.** `flow_test.rs`: viết lại theo bố cục mới. Bỏ `settings.machine` và phép kiểm "thư mục chương trình không có `.git`". Dùng MinGit ở `dist\mingit` thay cho Git cài trên máy.
- [ ] **K2.** Test `.gitonlan`: đọc ghi `config.json`; `.gitonlan` không hiện trong `git status` và không vào commit.
- [ ] **K3.** Test mở thư mục: đủ năm kết quả của C1, gồm thư mục con của một repo và `.git` là file.
- [ ] **K4.** Test thư mục có sẵn `.git` trên nhánh `master`: đổi thành `main`; chưa đổi thì lấy về và đẩy không chạy.
- [ ] **K5.** Test ổ trống: quan hệ Ổ trống, đẩy không tạo repo, "tạo trên ổ này" tạo được, thư mục có file thì dừng.
- [ ] **K6.** Test ổ không chung gốc: ghép tạo nhánh `truoc-ghep-…`; huỷ thì `main` về chỗ cũ và nhánh đó mất.
- [ ] **K7.** Test stash: tạo sẵn một stash của người dùng, chạy một lần lấy về có file đụng, stash đó còn nguyên và đứng đúng chỗ. Remote có sẵn trong `.git\config` không đổi.
- [ ] **K8.** Test huỷ ghép và tạo bản gốc lỗi: `.git` có sẵn không bị xoá.
- [ ] **K9.** Test đổi qua lại hai thư mục: mỗi thư mục hiện đúng danh sách ổ của nó, `recentProjects` đúng thứ tự.
- [ ] **K10.** Thử tay trên một bản sao của `HanyuDict` (không phải thư mục thật) cùng lúc mở Visual Studio: vào thẳng ba tab, `index.lock` báo đúng câu.
- [ ] **K11.** Thử trên `\\máy\share` thật: tạo lịch sử trên ổ trống, khoá, chủ sở hữu thư mục.

## Chỗ phân tích chưa nói, cần quyết trước khi làm nhóm D

1. **Tạo bản gốc khi thư mục đã có `.gitignore` hoặc `.gitattributes`.** Mã hiện tại ghi đè cả hai file bằng danh sách gợi ý. Trước đây ít gặp, nay thư mục có `.git` chưa commit thường đã có `.gitignore` do Visual Studio tạo. Phân tích chỉ nói giữ nguyên hai file này với thư mục đã có commit.
2. **`REVERT_HEAD` do công cụ khác để lại.** Mã hiện tại coi đó là lần hoàn commit của app, và khi xong thì xoá `REVERT_HEAD` cùng thư mục `sequencer` trong `.git` (`conflict.rs:71-72`). Phân tích liệt kê rebase, cherry-pick, bisect là việc của công cụ khác, chưa nhắc tới hoàn commit nhiều bước.
