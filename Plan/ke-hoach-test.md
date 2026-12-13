# Kế hoạch test GitOnLAN

Lập ngày 13/12/2026 từ ba bản phân tích chức năng, kỹ thuật và giao diện. Cập nhật sau khi sửa REVERT_HEAD, giữ `.gitignore`/`.gitattributes` có sẵn, kiểm file bị giữ, `attach.json`, timeout 30 giây và nút Huỷ.

Chuẩn là ba file `PHAN-TICH-*.md`. Thư mục tạm đóng vai ổ chung cho quyết định Git. Khoá SMB, đường dẫn UNC và chủ sở hữu thư mục phải chạy trên share thật.

Mức ưu tiên: **P0** — người dùng mất việc đã làm, lịch sử chung hỏng, hoặc vòng lưu / đẩy / lấy về mỗi ngày không chạy. **P1** — việc làm một lần trên mỗi máy, hoặc tình trạng hiếm và đã có lối ra an toàn.

## Tóm tắt

| | Số |
|---|---|
| Ca trong kế hoạch | 78 |
| P0 | 41 |
| Đã có test | 16 |
| Chưa / một phần | 59 |
| Test đang lệch chuẩn | 3 |
| Ca cần LAN / máy thật | 7 |

## Ba ca test hiện tại không theo bản phân tích

- **M6:** đang đứng `master` vẫn tạo lịch sử trên ổ trống và đẩy lên `refs/heads/main`. Chuẩn là chưa đổi tên thì chưa lấy về và chưa đẩy.
- **D5:** Tạo trên ổ này với đường dẫn chưa có thư mục đang trả thiếu ổ và không tạo thư mục. Chuẩn là `init --bare` cả khi chưa có thư mục lẫn khi thư mục rỗng. Đẩy thường thì đúng là không được tạo repo.
- **C2:** `cargo test` thiếu `dist\mingit` thì các ca Git `return` sớm và vẫn đạt. `dist` nằm trong `.gitignore`, nên bản vừa lấy về luôn như vậy.

## Năm chỗ phân tích đã quyết ngày 13/12

Đã ghi vào ba bản phân tích và đã viết code.

| Chỗ | Quyết định | Ca | Code |
|---|---|---|---|
| Tạo bản gốc khi thư mục đã có `.gitignore` hoặc `.gitattributes` | Giữ file đang có. Chỉ thêm các dòng gợi ý còn chọn mà file chưa có. | G6 | Có |
| `REVERT_HEAD` do công cụ khác để lại | App đánh dấu lần hoàn bằng `refs/gitonlan/revert`. Không khớp hoặc có `sequencer` thì chỉ đọc. Không xoá `sequencer`. | M12, M13 | Có |
| File sắp đổi đang bị tiến trình khác giữ | Kiểm trước khi ghi. Dừng khi chưa đổi gì, nêu tên file. | S5, V1 | Có |
| App tắt giữa lúc ghép | Đánh dấu bằng `.gitonlan\attach.json`. Mở lại hộp ghép, vẫn huỷ được. | S2 | Có |
| Chờ lệnh Git tới ổ | Đọc ổ tự động dừng sau 30 giây. Lấy về và đẩy không giới hạn giờ, có nút Huỷ. Huỷ lúc đẩy thì thả khoá. | S3, U6 | Có |

## Một ổ, bốn việc

Lưu trên `main` chỉ dừng khi ổ tới được, chung gốc, và có commit máy chưa có. Ổ trống và không chung gốc đứng ngoài hai con số.

| Trạng thái ổ | Lưu trên main | Đẩy | Hai con số | Việc trên thẻ |
|---|---|---|---|---|
| Không tới được | Không chặn | Không kết nối được | Bỏ qua | Đẩy sẽ báo không tới |
| Chưa có thư mục | Không chặn | Không tạo repo | Bỏ qua | Tạo trên ổ này mới init --bare |
| Thư mục rỗng hoặc bare chưa có main | Không chặn | Ổ trống, không ghi | Bỏ qua | Tạo trên ổ này |
| Có file, không phải repo | Không chặn | Không ghi | Bỏ qua | Báo đang chứa thứ khác |
| Không chung gốc | Không chặn | Không ghi | Bỏ qua | Ghép với ổ này |
| Khớp / máy có bản mới / ổ có bản mới / lệch | Theo quan hệ | Theo quan hệ | Tính | Lấy về / đẩy |

## Ba lớp kiểm

| Lớp | Chạy bằng | Phải có |
|---|---|---|
| Service | `cargo test`, thư mục tạm | `dist\mingit\cmd\git.exe` |
| Giao diện | Bấm trên cửa sổ | Bản build |
| LAN | Hai máy, share UNC thật | Tài khoản khác nhau, quyền đọc/ghi |

## Danh sách ca theo pha

### Một ngày, hai máy

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| E1 | P0 | Service | Chưa | Hai máy, hai ổ, trọn một ngày |
| E2 | P0 | LAN | Chưa | Cùng ngày đó trên hai máy thật |

#### E1. Hai máy, hai ổ, trọn một ngày

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Hai thư mục app đóng vai máy A và B, hai bare đóng vai ổ. A tạo bản gốc. B ghép. A lưu và đẩy. B lưu thì bị chặn, lấy về, lưu, đẩy. Hai bên sửa cùng file khác đoạn, rồi cùng đoạn.
- **Kỳ vọng:** Mỗi bước ra đúng kết quả của ca lẻ tương ứng. Cuối ngày hai máy và hai ổ đứng cùng một commit, file trong hai thư mục giống nhau, không lần lưu nào của ai rời khỏi lịch sử.

#### E2. Cùng ngày đó trên hai máy thật

- **Pri / lớp / test:** P0 · LAN · Chưa
- **Cho:** Hai máy Windows, hai tài khoản khác nhau, hai share UNC, một máy chỉ thấy một share. Chạy lại chuỗi của E1 bằng nút trên cửa sổ, mỗi bản phát hành một lần.
- **Kỳ vọng:** Như E1. Thêm: không bị từ chối vì chủ sở hữu thư mục, cửa sổ không đứng khi đọc ổ, máy chỉ thấy một share vẫn nhận đủ sau khi máy kia cập nhật ổ cũ.

### Không mất việc

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| S1 | P0 | Service | Chưa | Việc ghi đè file nào cũng để lại bản cũ |
| S2 | P0 | Service | Một phần | Tắt app giữa chừng |
| S3 | P0 | LAN | Chưa | Mạng rớt giữa lúc đọc và ghi ổ |
| S4 | P1 | LAN | Chưa | Share chỉ cho đọc |
| S5 | P0 | Service | Chưa | File sắp đổi đang bị tiến trình khác giữ |

#### S1. Việc ghi đè file nào cũng để lại bản cũ

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Bỏ thay đổi, ghép dùng bản ổ, lấy về có file chưa gửi trùng tên, huỷ ghép. Làm hai lần liền nhau trên cùng một đường dẫn.
- **Kỳ vọng:** Bản cũ nằm trong data\bo-qua theo thời điểm, đúng đường dẫn tương đối, mở ra đúng nội dung. Lần thứ hai không đè lên bản của lần đầu.

#### S2. Tắt app giữa chừng

- **Pri / lớp / test:** P0 · Service · Một phần
- **Cho:** Dừng tiến trình sau từng bước của lấy về: sau stash, sau gộp, trước pop. Dừng giữa lúc ghép, khi main đã theo ổ. Dừng khi đang giữ khoá.
- **Kỳ vọng:** Mở lại không mất file nào. Lấy về dở thì chạy tiếp từ bước pop. Gộp dở thì dải trạng thái có nút mở lại. Khoá còn trên ổ, tín hiệu ngừng, máy khác mở được sau xác nhận. Ghép dở thì hộp ghép mở lại với đúng ổ đó, và Huỷ vẫn đưa thư mục về như trước lúc ghép. Phần ghép dở đã có test: attach_mark_reopens_after_prepare.

#### S3. Mạng rớt giữa lúc đọc và ghi ổ

- **Pri / lớp / test:** P0 · LAN · Chưa
- **Cho:** Rút dây lúc đang fetch, lúc đang push, và lúc đang giữ khoá. Rồi cắm lại.
- **Kỳ vọng:** Danh sách file và lịch sử vẫn xem được. Ổ đó ra không kết nối được, hoặc lỗi kèm chi tiết. Ổ khác vẫn chạy. Commit trên máy còn. main trên ổ là bản cũ hoặc bản mới, không dở dang. Lượt đọc tự động dừng sau 30 giây. Lấy về và đẩy có nút Huỷ. Huỷ lúc đẩy thì thả khoá.

#### S4. Share chỉ cho đọc

- **Pri / lớp / test:** P1 · LAN · Chưa
- **Cho:** Share cho đọc, không cho ghi. Đẩy, rồi lấy về.
- **Kỳ vọng:** Đẩy ra câu không đủ quyền trên thẻ ổ đó, không phải lỗi lạ. Lấy về vẫn chạy. Không để lại file khoá.

#### S5. File sắp đổi đang bị tiến trình khác giữ

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Một tiến trình giữ một file mà lấy về, bỏ thay đổi, hoặc ghép sắp ghi.
- **Kỳ vọng:** App kiểm trước khi ghi. Dừng khi chưa đổi file nào, chưa dời main, chưa stash. Câu báo nêu tên file. Thả file ra rồi làm lại thì chạy.

### Nhiều người một máy

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| A1 | P0 | Service | Chưa | Đổi người sửa giữa hai lần lưu |

#### A1. Đổi người sửa giữa hai lần lưu

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** A lưu. Đổi sang B, lưu, lấy về có gộp, đẩy. Gõ một tên mới. Bỏ một tên. Thêm tên thứ mười một.
- **Kỳ vọng:** Mỗi commit ghi đúng tên đang chọn lúc bấm, kể cả commit gộp và file khoá. Nút đổi thành Lưu với tên B ngay khi đổi. Danh sách tối đa 10, tên vừa dùng lên đầu. Tên chỉ vào danh sách khi Enter hoặc khi chọn, không theo từng phím gõ.

### Mở thư mục

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| M12 | P0 | Service | Có | Lần hoàn commit dở của công cụ khác |
| M13 | P0 | Service | Có | Lần hoàn commit của app bị ngắt |
| M1 | P1 | Service | Có | Năm loại thư mục |
| M2 | P1 | Giao diện | Chưa | Nằm trong repo lớn hơn |
| M3 | P1 | Service | Chưa | .git chưa có commit |
| M4 | P1 | Service | Chưa | Đường dẫn cũ mất, thư mục đã chuyển |
| M5 | P1 | Service | Có | Đổi qua lại hai thư mục |
| M6 | P1 | Service | Lệch | Đang đứng master, chưa có main |
| M7 | P1 | Service | Chưa | Việc dở của công cụ khác |
| M8 | P0 | Service | Chưa | Gộp dở và lấy về dở |
| M9 | P0 | Service | Có | Remote, hook, stash có sẵn |
| M10 | P1 | Service | Có | index.lock |
| M11 | P1 | Giao diện | Chưa | Một cửa sổ mỗi thư mục app |

#### M12. Lần hoàn commit dở của công cụ khác

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Công cụ khác hoàn hai commit và dừng ở commit đầu vì trùng: có REVERT_HEAD và thư mục sequencer. Mở app, thử hoàn một commit và thử xử lý file trùng trong app.
- **Kỳ vọng:** App chỉ đọc. Hoàn, chọn phía, và gộp tiếp đều bị từ chối là việc của công cụ khác. REVERT_HEAD và sequencer còn nguyên, git revert --continue của công cụ đó chạy hết cả hai commit. Test: foreign_revert_keeps_its_queue. Ca M13 phủ lần hoàn của app.

#### M13. Lần hoàn commit của app bị ngắt

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** App hoàn một commit: không trùng, có trùng rồi đóng hộp thoại, app tắt ngay sau lệnh hoàn, dấu còn mà REVERT_HEAD đã mất. Công cụ khác hoàn một commit mà chưa lưu.
- **Kỳ vọng:** Không trùng thì không còn REVERT_HEAD và dấu, phần hoàn là thay đổi chưa lưu. Có trùng thì giữ cả hai, mở lại vẫn mời xử lý file trùng, không bắt đầu lần hoàn khác. Mở thư mục dọn dấu thừa và kết thúc lần hoàn đã hết file trùng. REVERT_HEAD không có dấu là việc của công cụ khác. Test: own_revert_is_marked_and_cleaned.

#### M1. Năm loại thư mục

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Không có .git, nằm trong repo cha, .git là file, .git chưa commit, .git đã có commit.
- **Kỳ vọng:** Phân loại đúng năm kiểu. .gitonlan ghi được và đặt ẩn. Danh sách ổ đọc từ thư mục đó.

#### M2. Nằm trong repo lớn hơn

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Chọn thư mục con của một repo. Huỷ, rồi chọn lại và đồng ý.
- **Kỳ vọng:** Hỏi mở thư mục gốc. Huỷ giữ thư mục đang mở trước. Đồng ý thì không tạo .git lồng.

#### M3. .git chưa có commit

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Thư mục đã có .git nhưng HEAD chưa trỏ commit.
- **Kỳ vọng:** Màn bắt đầu. Tạo bản gốc và ghép dùng .git đó, không init lần hai. Nhánh đầu là main.

#### M4. Đường dẫn cũ mất, thư mục đã chuyển

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** projectPath không còn. Rồi chọn thư mục đã đổi tên, .git và .gitonlan đi theo.
- **Kỳ vọng:** Màn bắt đầu kèm câu không thấy chỗ cũ. Chọn vị trí mới thì vào ba tab, lịch sử và danh sách ổ còn.

#### M5. Đổi qua lại hai thư mục

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Hai thư mục chương trình, mỗi thư mục một danh sách ổ.
- **Kỳ vọng:** Đổi thư mục thì lịch sử, nhánh và ổ tải lại đúng thư mục đó.

#### M6. Đang đứng master, chưa có main

- **Pri / lớp / test:** P1 · Service · Lệch
- **Cho:** Repo có commit trên master, chưa có refs/heads/main.
- **Kỳ vọng:** Hỏi một lần đổi thành main. Để sau thì chỉ lưu được. Lấy về, đẩy, và quan hệ ổ không chạy cho tới khi đổi.

#### M7. Việc dở của công cụ khác

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Có rebase-merge, rebase-apply, CHERRY_PICK_HEAD, hoặc BISECT_LOG. Riêng HEAD không đứng trên nhánh.
- **Kỳ vọng:** Chỉ đọc. Form, lấy về, đẩy, nhánh tắt. Không đứng trên nhánh thì nút lưu tắt.

#### M8. Gộp dở và lấy về dở

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Có MERGE_HEAD. Lần khác còn refs/gitonlan/pull-stash. Stash người dùng nằm riêng.
- **Kỳ vọng:** Dải trạng thái mở lại hộp trùng file. pull-stash còn thì pop đúng stash app đã tạo. Mã không còn thì chỉ xoá ref. Không đụng stash người dùng.

#### M9. Remote, hook, stash có sẵn

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Repo Visual Studio có remote, hook, stash, nhánh khác.
- **Kỳ vọng:** Vào ba tab, không hỏi. Sau một lần lấy về các thứ đó còn nguyên. App không ghi core.worktree, không sửa .git/config.

#### M10. index.lock

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Công cụ khác đang giữ index.lock.
- **Kỳ vọng:** Thử lại khoảng 2 giây, rồi báo có công cụ Git khác trên thư mục này.

#### M11. Một cửa sổ mỗi thư mục app

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Mở lần thứ hai từ cùng thư mục chứa exe.
- **Kỳ vọng:** Một câu thư mục này đang mở, rồi thoát. Không để file khoá trong data.

### Tạo bản gốc

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| G6 | P1 | Service | Có | Thư mục đã có .gitignore hoặc .gitattributes |
| G1 | P1 | Service | Chưa | Commit đầu và file bỏ qua |
| G2 | P1 | Service | Chưa | Một ổ đã có lịch sử |
| G3 | P1 | Service | Chưa | Ổ không tới, hoặc không có ổ |
| G4 | P0 | Service | Có | Tạo lỗi giữa chừng |
| G5 | P1 | Service | Chưa | Xuống dòng không làm cả file đổi |

#### G6. Thư mục đã có .gitignore hoặc .gitattributes

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Thư mục chưa có commit, đã có .gitignore của Visual Studio với quy tắc riêng, trùng một phần với danh sách gợi ý.
- **Kỳ vọng:** Dòng đang có giữ nguyên, đúng thứ tự. Chỉ thêm các dòng gợi ý còn chọn mà file chưa có. Không dòng nào lặp. .gitattributes đang có cũng giữ, thiếu dòng eol=crlf thì thêm. Test: first_commit_keeps_existing_ignore_lines.

#### G1. Commit đầu và file bỏ qua

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Thư mục chưa có lịch sử. Bỏ chọn packages. Huỷ một lần, rồi tiếp tục.
- **Kỳ vọng:** Huỷ không tạo commit. Tiếp tục ghi .gitignore theo mục còn chọn, .gitattributes eol=crlf, câu mô tả theo ngôn ngữ đang chọn. Việc .gitonlan không vào status và không vào commit đã có test.

#### G2. Một ổ đã có lịch sử

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Nhiều ổ, một ổ bare đã có commit.
- **Kỳ vọng:** Dừng cả bước tạo. Không tạo dòng lịch sử thứ hai. Câu trên màn bảo dùng ghép.

#### G3. Ổ không tới, hoặc không có ổ

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Một ổ cổng 445 đóng, một ổ tới được. Lần khác danh sách ổ trống.
- **Kỳ vọng:** Vẫn có lịch sử trên máy. Ổ không tới bị ghi tên và bỏ qua. Không có ổ thì nói chưa có ổ nào nhận bản.

#### G4. Tạo lỗi giữa chừng

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Đã có .git. Bước tạo thất bại hoặc người dùng huỷ.
- **Kỳ vọng:** .git còn, không bị xoá. Thư mục chưa có commit thì vẫn ở màn bắt đầu.

#### G5. Xuống dòng không làm cả file đổi

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Hai máy, cùng nội dung, khác kiểu xuống dòng, đã có .gitattributes.
- **Kỳ vọng:** Không thấy cả file đổi chỉ vì CRLF. Ảnh và file dịch vẫn là nhị phân.

### Ghép

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| H1 | P1 | Service | Chưa | Ba nhóm và mặc định |
| H2 | P0 | Service | Chưa | Chọn dùng bản ổ |
| H3 | P1 | Service | Chưa | Huỷ khi chưa có lịch sử |
| H4 | P0 | Service | Có | Không chung gốc |
| H5 | P1 | Giao diện | Chưa | Chưa tới ổ nào |

#### H1. Ba nhóm và mặc định

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** File chỉ máy, chỉ ổ, và cả hai khác nội dung. bin và obj đã bị .gitignore của ổ bỏ qua.
- **Kỳ vọng:** ?? giữ máy, D lấy ổ, M giữ máy. bin và obj không hiện. .gitignore và .gitattributes lấy theo ổ, không nằm trong bảng. Bản cũ của hai file vào data\bo-qua.

#### H2. Chọn dùng bản ổ

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** File ?? chọn dùng bản ổ. File M và D chọn dùng bản ổ.
- **Kỳ vọng:** ?? chuyển vào data\bo-qua, giữ đường dẫn tương đối, không xoá hẳn. M và D được checkout từ ổ. Phần còn lệch là thay đổi chưa gửi, không tự commit.

#### H3. Huỷ khi chưa có lịch sử

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Ghép xong bước so sánh rồi huỷ.
- **Kỳ vọng:** main bị xoá ref, index trống, hai file trở lại như trước. .git còn và chưa có commit.

#### H4. Không chung gốc

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Máy đã có lịch sử riêng, đang ở main, không gộp dở. Ghép rồi huỷ.
- **Kỳ vọng:** Trước khi dời main, tạo nhánh truoc-ghep kèm thời điểm. Huỷ thì main về chỗ cũ và nhánh đó bị xoá. Không commit nào mất.

#### H5. Chưa tới ổ nào

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Bấm ghép khi mọi ổ đều không kết nối được.
- **Kỳ vọng:** Nói chưa tới ổ nào. Không hiện ba nhóm, không sửa thư mục.

### Lưu và file

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| L1 | P0 | Service | Có | Lưu khi không ổ nào mới hơn |
| L2 | P0 | Service | Có | Ổ có commit máy chưa có |
| L3 | P0 | Service | Chưa | Tổ hợp chặn và không chặn |
| L4 | P1 | Service | Chưa | Nhánh thử |
| L5 | P1 | Service | Có | Câu ghi vào lịch sử |
| L6 | P0 | Service | Chưa | Giữ riêng |
| L7 | P1 | Service | Có | Gỡ và đưa lại |
| L8 | P0 | Service | Chưa | Bỏ thay đổi |
| L9 | P1 | Service | Chưa | Tên file đặc biệt và mã cũ |

#### L1. Lưu khi không ổ nào mới hơn

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Đang main. Ổ khớp, máy mới hơn, không tới, trống, hoặc không chung gốc.
- **Kỳ vọng:** Commit mọi file trừ giữ riêng. Không có gì để gửi thì không tạo commit rỗng. Không đẩy.

#### L2. Ổ có commit máy chưa có

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Đang main. Một ổ chung gốc đang mới hơn, hoặc lệch hai hướng.
- **Kỳ vọng:** Không add, không commit. Form giữ nguyên. Mở xem trước lấy về.

#### L3. Tổ hợp chặn và không chặn

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** A không tới, B có bản mới. Lần khác A trống, B không chung gốc, C máy có bản mới.
- **Kỳ vọng:** B chặn lưu. Bộ kia lưu được. Đẩy sau đó chỉ ghi C. A báo trống, B báo không chung gốc.

#### L4. Nhánh thử

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Đang ở nhánh khác main, có file đổi.
- **Kỳ vọng:** Chỉ commit vào nhánh đó. Không đọc ổ. Nút ghi Lưu vào nhánh kèm tên nhánh. Lấy về và đẩy tắt.

#### L5. Câu ghi vào lịch sử

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Chỉ hai ô bắt buộc. Rồi điền đủ. Đổi ngôn ngữ sau khi lưu.
- **Kỳ vọng:** Ô trống không có dòng. Có ô phụ thì cách một dòng, đúng thứ tự phần, đã sửa, lý do. Chữ loại theo ngôn ngữ lúc bấm. Message cũ không bị viết lại.

#### L6. Giữ riêng

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** App.config đang sửa, đánh dấu giữ riêng, rồi bỏ dấu.
- **Kỳ vọng:** File vẫn trong thư mục và trong nhóm giữ riêng, không vào commit. Danh sách nằm trong .gitonlan của máy này. Bỏ dấu thì lần lưu sau ghi như thường. Bản đã có trên ổ vẫn còn cho máy khác.

#### L7. Gỡ và đưa lại

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Gỡ một file và một thư mục. Gỡ file nằm trong quy tắc cha. Đưa lại đúng một dòng. Thử gỡ .gitignore.
- **Kỳ vọng:** Đĩa không đổi. .gitignore thêm dòng neo bằng dấu gạch chéo đầu. Lần lưu sau mới ghi xoá. Quy tắc cha còn thì không thêm dòng, và đưa lại thì dừng kèm tên quy tắc. .gitignore và .gitattributes không gỡ được.

#### L8. Bỏ thay đổi

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** File đã theo dõi đang sửa. File mới chưa lưu. Người dùng xác nhận.
- **Kỳ vọng:** Bản đang có, nếu còn, vào data\bo-qua rồi về đúng HEAD. File mới chuyển vào data\bo-qua, không xoá hẳn. Nút mặc định và Esc là Huỷ.

#### L9. Tên file đặc biệt và mã cũ

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Tên có ngoặc vuông, sao, tiếng Việt, tiếng Trung. File .cs lưu bằng ANSI của máy.
- **Kỳ vọng:** Tên không bị cắt và không bị hiểu thành mẫu. Diff ANSI đọc được. Tên file, message, tên người vẫn UTF-8.

### Đẩy nhiều ổ

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| D1 | P0 | Service | Chưa | Đẩy một ổ và đẩy theo lựa chọn |
| D2 | P0 | Service | Chưa | Sáu kết quả, một ổ lỗi không chặn |
| D3 | P0 | Service | Chưa | Ổ nhận commit sau lúc kiểm tra |
| D4 | P1 | Service | Có | Gõ sai đường dẫn không sinh repo |
| D5 | P1 | Service | Lệch | Tạo trên ổ khi chưa có thư mục |
| D6 | P0 | Service | Chưa | Hai ổ lệch nhau |
| D7 | P0 | Service | Chưa | Một ổ chứa hết ổ kia |
| D8 | P0 | Service | Chưa | Máy chỉ thấy một ổ |
| D9 | P1 | Giao diện | Chưa | Còn file chưa lưu mà bấm đẩy |

#### D1. Đẩy một ổ và đẩy theo lựa chọn

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Một ổ nhận hai commit liên tiếp. Rồi ba ổ, không chọn ổ nào, rồi chỉ chọn hai.
- **Kỳ vọng:** Sau mỗi lần đẩy, ref trên máy và main của bare trùng commit vừa đẩy. Không chọn thì đẩy mọi đường dẫn đã khai. Có chọn thì chỉ các ổ đó. Không tạo commit mới. Phần một ổ đã có test.

#### D2. Sáu kết quả, một ổ lỗi không chặn

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Lần đẩy gặp đã khớp, không tới, có bản mới, đang khoá, trống, không chung gốc.
- **Kỳ vọng:** Đủ sáu câu kết quả trên đúng ổ. Hai kết quả cuối không ghi gì. Các ổ còn lại vẫn chạy. Có ổ bản mới thì sau cùng mở lấy về.

#### D3. Ổ nhận commit sau lúc kiểm tra

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Fetch lúc đẩy thấy ổ vừa có commit của máy khác. Hoặc push thường bị từ chối.
- **Kỳ vọng:** Không ghi đè. Commit vừa tạo vẫn nằm trên máy. Mở cùng màn lấy về. Đồng ý thì gộp rồi đẩy tiếp các ổ chưa nhận. Để sau thì cửa sổ vẫn báo số chưa đẩy.

#### D4. Gõ sai đường dẫn không sinh repo

- **Pri / lớp / test:** P1 · Service · Có
- **Cho:** Đường dẫn chưa có thư mục. Thư mục rỗng. Thư mục có file không phải repo. Rồi bấm đẩy thường.
- **Kỳ vọng:** Đẩy không tạo repo. Thiếu thư mục là không kết nối. Thư mục rỗng hoặc bare chưa có main là ổ trống. Thư mục có file lạ không bị ghi, file đó còn.

#### D5. Tạo trên ổ khi chưa có thư mục

- **Pri / lớp / test:** P1 · Service · Lệch
- **Cho:** Người dùng bấm Tạo trên ổ này với đường dẫn chưa tồn tại, và với thư mục rỗng.
- **Kỳ vọng:** Hỏi một lần, câu có đường dẫn. Cả hai trường hợp init --bare rồi đẩy main. Thư mục có file lạ thì dừng.

#### D6. Hai ổ lệch nhau

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Hai ổ tới được, không bên nào chứa bên kia. Máy này thấy cả hai.
- **Kỳ vọng:** Không có ổ mới nhất, không cập nhật ổ nào theo ổ nào. Lấy về từng ổ để gộp, rồi đẩy cả hai.

#### D7. Một ổ chứa hết ổ kia

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** B mới hơn A. Bấm cập nhật. Giữa chừng A nhận commit khác.
- **Kỳ vọng:** Cập nhật chỉ sửa lịch sử trên A, không sửa thư mục chương trình. Lấy khoá A. Push thường, không force. Mã A đã đổi thì từ chối và tải lại bảng.

#### D8. Máy chỉ thấy một ổ

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Máy con chỉ tới một ổ. Máy khác tới cả ổ mới và ổ cũ.
- **Kỳ vọng:** Máy con lấy và đẩy đúng ổ nó tới. Máy thấy nhiều ổ cập nhật ổ cũ, để máy con nhận được bản mới.

#### D9. Còn file chưa lưu mà bấm đẩy

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Đã có commit chưa đẩy, thư mục vẫn còn sửa.
- **Kỳ vọng:** Chỉ đẩy commit đã có. Toast nói file chưa lưu không nằm trong lần đẩy.

### Khoá

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| K1 | P0 | Service | Có | Một người giữ, người sau thấy |
| K2 | P0 | Service | Có | Tín hiệu sống và ngừng |
| K3 | P0 | LAN | Chưa | Khoá trên UNC thật |
| K4 | P0 | Service | Chưa | Chờ, bỏ qua, lỗi Git |
| K5 | P0 | LAN | Chưa | Chủ sở hữu thư mục do máy khác tạo |

#### K1. Một người giữ, người sau thấy

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Hai lần tạo khoá cùng lúc trên đĩa local. Người giữ còn tay nắm. Rồi thả.
- **Kỳ vọng:** Một bên giữ. Bên kia thấy đang khoá. Xoá khi tay nắm còn thì báo vẫn đang ghi. Thả xong thì bên kia lấy được. Lấy về không cần khoá.

#### K2. Tín hiệu sống và ngừng

- **Pri / lớp / test:** P0 · Service · Có
- **Cho:** Heartbeat đổi giữa hai lần đọc. Rồi không đổi suốt 30 giây, tính bằng đồng hồ máy đang đọc.
- **Kỳ vọng:** Còn đổi thì nút mở khoá tắt. Không đổi 30 giây thì nút bật. Không so giờ với máy đang giữ, vì hai máy có thể lệch giờ.

#### K3. Khoá trên UNC thật

- **Pri / lớp / test:** P0 · LAN · Chưa
- **Cho:** Hai máy, một share SMB. Cùng bấm đẩy. Rồi máy giữ tắt giữa chừng. Rồi máy giữ chỉ rút mạng tạm.
- **Kỳ vọng:** Một máy giữ file khoá. Ổ khác của máy đang chờ vẫn đẩy được. Tín hiệu ngừng thì mở khoá chỉ sau xác nhận, mặc định Không mở. Máy kia còn giữ file thì khoá chưa mở. App không tự xoá theo giờ.

#### K4. Chờ, bỏ qua, lỗi Git

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Ổ đang khoá. Chọn chờ rồi huỷ. Lần khác Git lỗi sau khi đã lấy khoá.
- **Kỳ vọng:** Esc và bỏ qua không ghi ổ này. Huỷ chờ không cắt lần ghi của máy kia. Lỗi Git vẫn thả khoá.

#### K5. Chủ sở hữu thư mục do máy khác tạo

- **Pri / lớp / test:** P0 · LAN · Chưa
- **Cho:** Bare trên UNC do tài khoản Windows khác tạo. Fetch và push từ máy này.
- **Kỳ vọng:** Không bị Git từ chối vì dubious ownership. safe.directory nằm trong data\gitonlan.gitconfig, không chỉ trong -c.

### Lấy về

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| P1 | P0 | Service | Chưa | Chưa đồng ý thì chưa sửa |
| P2 | P0 | Service | Chưa | Chọn ổ khi nhiều ổ có bản mới |
| P3 | P0 | Giao diện | Chưa | Bốn dấu trên file |
| P4 | P0 | Service | Chưa | Mã trên ổ đổi trước khi ghi |
| P5 | P0 | Service | Chưa | Tiến lên hoặc gộp |
| P6 | P0 | Service | Chưa | Trùng file, ba việc |
| P7 | P0 | Giao diện | Chưa | Đóng hộp trùng giữa chừng |

#### P1. Chưa đồng ý thì chưa sửa

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Một ổ có bản mới. Bấm để sau. Lần khác đang khớp.
- **Kỳ vọng:** Để sau không đổi file nào. Khớp thì một toast, không hộp thoại.

#### P2. Chọn ổ khi nhiều ổ có bản mới

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Hai ổ, một ổ chứa hết commit ổ kia. Lần khác hai ổ lệch nhau.
- **Kỳ vọng:** Ổ chứa hết được đánh dấu đề xuất. Lệch thì không đề xuất, xem trước lần lượt theo danh sách. Một ổ thì mở thẳng, ghi rõ tên ổ.

#### P3. Bốn dấu trên file

- **Pri / lớp / test:** P0 · Giao diện · Chưa
- **Cho:** Máy có commit riêng đụng file. Hai bên sửa cùng đoạn. File chưa gửi, kể cả giữ riêng. File chưa gửi trùng tên file mới trên ổ.
- **Kỳ vọng:** Đủ bốn dấu: đã sửa, sẽ trùng, đang sửa, bản máy vào data\bo-qua. Có một trong ba dấu sau thì nút mặc định là Để sau. Không thì Đồng ý. Esc luôn Để sau. Không có nút nhận một phần.

#### P4. Mã trên ổ đổi trước khi ghi

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Đã xem trước. Trước lúc đồng ý, ổ nhận thêm commit.
- **Kỳ vọng:** Không ghi. Tải lại danh sách trong cùng hộp, nói bản vừa xem đã cũ.

#### P5. Tiến lên hoặc gộp

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Máy chưa có commit riêng. Lần khác máy có commit chưa đẩy và vài file sửa không đụng bản mới.
- **Kỳ vọng:** Chưa có commit riêng thì fast-forward. Có commit riêng thì hộp thoại yêu cầu gõ đúng `confirm` trước khi gộp với tên đang chọn rồi đẩy các ổ tới được. Gõ sai hoặc Huỷ thì chưa gộp. Chỉ stash file đụng. File khác ở lại thư mục.

#### P6. Trùng file, ba việc

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Trùng lúc gộp từ ổ, lúc pop stash sau lấy về, và lúc hoàn commit. Có bộ X.cs, X.Designer.cs, X.resx. Có file ảnh.
- **Kỳ vọng:** Giao diện chỉ nói của mình hay bản kia. Sau stash pop, của mình là phía ngược với lúc gộp. Cả form theo một phía. Ảnh không có sửa tay. Chưa chọn hết thì chưa gộp tiếp.

#### P7. Đóng hộp trùng giữa chừng

- **Pri / lớp / test:** P0 · Giao diện · Chưa
- **Cho:** Còn file chưa chọn, đóng hộp.
- **Kỳ vọng:** Gộp chưa xong. Dải trạng thái giữ câu và nút xử lý file trùng để mở lại.

### Ghi đè

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| O1 | P0 | Service | Chưa | Chỉ khi lệch, lease đúng mã |

#### O1. Chỉ khi lệch, lease đúng mã

- **Pri / lớp / test:** P0 · Service · Chưa
- **Cho:** Ổ lệch hai hướng. Mở ghi đè, xác nhận lần hai. Lần khác mã trên ổ đổi sau khi đã liệt kê.
- **Kỳ vọng:** Nút không đứng cạnh lưu hay lấy về. Cả hai lần mặc định và Esc là Huỷ. Lần hai nút Ghi đè tắt cho tới khi gõ đúng `confirm`. Gõ sai hoặc Huỷ thì chưa ghi. Khớp mã thì force-with-lease đúng mã đã xem. Khác mã thì dừng và tải lại, không ghi.

### Nhánh và lịch sử

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| N1 | P1 | Service | Chưa | Tạo, chuyển, gộp |
| N2 | P1 | Service | Chưa | Hoàn một lần lưu |
| N3 | P1 | Service | Chưa | Danh sách lịch sử |

#### N1. Tạo, chuyển, gộp

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Tạo nhánh thử, lưu vài lần, chuyển về main khi file đang sửa sẽ bị đè, rồi gộp.
- **Kỳ vọng:** Tên nhánh lưu đúng chữ đã gõ. Ô tên nhánh trống sau khi tạo, chuyển, hoặc gộp xong. Bị đè file thì ở nguyên nhánh, câu theo ngôn ngữ, ô giữ chữ đã gõ. Gộp hỏi tên hai nhánh và chỉ chạy sau khi gõ đúng `confirm`. Đưa lên ổ là **Chuyển** trên `main`, gộp nhánh thử, rồi đẩy.

#### N2. Hoàn một lần lưu

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Commit thường. Commit gộp có hai cha.
- **Kỳ vọng:** Commit thường thành thay đổi chưa lưu, tóm tắt điền sẵn theo ngôn ngữ, chưa lưu cho tới khi bấm Lưu. Commit gộp tắt hoàn.

#### N3. Danh sách lịch sử

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Lọc theo message, tên, nhánh, ổ, đầu mã. Tải lại. Chọn commit gộp và commit không đổi file.
- **Kỳ vọng:** Message không dịch. Giữ commit đang xem. Chưa xem thì chọn commit đầu. Diff gộp so với cha thứ nhất. Ổ hiện theo lần đọc gần nhất. Commit gốc liệt kê đúng file đã có test.

### Giao diện

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| U1 | P0 | Giao diện | Chưa | Nút lưu và form |
| U2 | P1 | Giao diện | Chưa | Ba ngôn ngữ, chữ không dịch |
| U3 | P0 | Giao diện | Chưa | Dải trạng thái và số trên tab Ổ chung |
| U4 | P1 | Giao diện | Chưa | Cửa sổ hẹp và diff |
| U5 | P1 | Service | Chưa | Đường dẫn ổ |
| U6 | P1 | Giao diện | Chưa | Việc đang chạy |
| U7 | P1 | Giao diện | Chưa | Lỗi đã biết ra câu thường |

#### U1. Nút lưu và form

- **Pri / lớp / test:** P0 · Giao diện · Chưa
- **Cho:** Thiếu tên, tóm tắt chỉ khoảng trắng, hoặc nhóm sẽ lưu trống. Rồi lưu xong. Ctrl+Enter và Enter.
- **Kỳ vọng:** Thiếu điều kiện thì nút tắt. Có người sửa thì dải nói cần tên khi tên trống. Lưu xong xoá tóm tắt và ba ô phụ, giữ loại và tên. Enter trong tóm tắt không lưu.

#### U2. Ba ngôn ngữ, chữ không dịch

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Đổi vi, zh-CN, en khi một hộp thoại đang mở. Lần đầu Windows là vi, zh, en, và ngôn ngữ khác.
- **Kỳ vọng:** Chữ trên cửa sổ và hộp đổi ngay. Đường dẫn, tên file, code, tên người, tên nhánh, message cũ giữ nguyên. Lần đầu: nhóm zh dùng tiếng Trung, en dùng tiếng Anh, còn lại tiếng Việt.

#### U3. Dải trạng thái và số trên tab Ổ chung

- **Pri / lớp / test:** P0 · Giao diện · Chưa
- **Cho:** Chưa đọc được ổ. Số bằng 0. Đọc lỗi. Nhiều việc cố định cùng lúc.
- **Kỳ vọng:** Thanh đầu không có Lấy về hay Đẩy. Chưa đọc được thì dải không bịa số 0. Bằng 0 thì dải không có dòng lần lưu mới, nút Đẩy trên tab Ổ chung không kèm số. Đọc lỗi giữ số cũ. Mỗi việc một dòng, đóng được tới khi tình trạng đổi. Kết quả vừa xong là toast, không chiếm dải.

#### U4. Cửa sổ hẹp và diff

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** 880×460 và 1100×720. Kéo vạch chia. Ô diff lịch sử quanh 840px và 780px.
- **Kỳ vọng:** Nút không bị cắt. Ray 64px. Vạch không kéo mất một bên, bấm đúp về một phần ba. Lịch sử hai cột từ 840px, về một cột dưới 780px. Tab đang sửa một cột. Diff quá 5000 dòng thì cắt. File không phải chữ không vẽ ảnh.

#### U5. Đường dẫn ổ

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Hộp chọn mở ở Mạng. Ổ đĩa đã ánh xạ. Đường dẫn kết thúc bằng \.git. Thư mục tên ten.git.
- **Kỳ vọng:** Lưu UNC, không lưu ổ ánh xạ. Bỏ thành phần .git cuối. ten.git giữ nguyên.

#### U6. Việc đang chạy

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Đang lưu, đẩy, lấy về. Đang chờ khoá. Đọc ổ định kỳ trong lúc Git đang bận.
- **Kỳ vọng:** Các nút ghi tắt, danh sách vẫn xem được. Huỷ có khi chờ khoá, khi lấy về, và khi đẩy. Đọc định kỳ không tắt nút, không mở hộp, và bỏ lượt nếu Git đang bận. Focus không đọc ổ dày hơn một lần mỗi phút. Status tải lại không bị giới hạn đó.

#### U7. Lỗi đã biết ra câu thường

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Không tới ổ, không đủ quyền, đang khoá, ổ có bản mới, trùng khi gộp, thiếu thư mục git cạnh exe, công cụ Git khác đang chạy, worktree phụ hoặc submodule. Và một lỗi lạ.
- **Kỳ vọng:** Tám lỗi đầu là một câu theo ngôn ngữ đang chọn, trên dải trạng thái hoặc trên thẻ ổ. Lỗi lạ có câu ngắn và nút Chi tiết. Chữ Git trả về chỉ nằm trong ô chi tiết.

### Khung app

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| C3 | P1 | Service | Chưa | Máy đã cài Git, và máy chưa có Git |
| C1 | P1 | LAN | Chưa | Portable và chỗ ghi |
| C2 | P0 | Service | Lệch | Thiếu MinGit trong bộ test |

#### C3. Máy đã cài Git, và máy chưa có Git

- **Pri / lớp / test:** P1 · Service · Chưa
- **Cho:** Máy có Git khác trên PATH, cấu hình chung đặt autocrlf, tên người, và hook mẫu. Biến GIT_DIR đang đặt. Rồi máy không có Git nào.
- **Kỳ vọng:** App chỉ chạy git\cmd\git.exe cạnh exe. Commit ghi tên đang chọn. .git mới không có hook. Cấu hình chung của máy không bị đọc và không bị ghi. Máy không có Git vẫn chạy đủ.

#### C1. Portable và chỗ ghi

- **Pri / lớp / test:** P1 · LAN · Chưa
- **Cho:** Copy cả thư mục app sang máy khác. Đặt vào Program Files. Máy chưa có WebView2.
- **Kỳ vọng:** Mở được, dữ liệu chỉ trong data cạnh exe, hồ sơ webview ở data\webview. Program Files không ghi được data thì không chạy như app đã cài. Thiếu WebView2 thì một câu theo ngôn ngữ rồi thoát, trước khi tạo webview. Không có dll loader, runtime, hay bộ cài trong thư mục phát hành.

#### C2. Thiếu MinGit trong bộ test

- **Pri / lớp / test:** P0 · Service · Lệch
- **Cho:** Chạy cargo test khi dist\mingit\cmd\git.exe không có. dist nằm trong .gitignore, nên bản vừa lấy về luôn ở tình trạng này.
- **Kỳ vọng:** Ca nào cần Git phải lỗi. Không được return sớm rồi báo đạt.

### Máy thật

| Id | Pri | Lớp | Test | Tiêu đề |
|---|---|---|---|---|
| V1 | P1 | Giao diện | Chưa | Visual Studio mở cùng lúc |
| Z1 | P1 | LAN | Chưa | Dự án cỡ thật |

#### V1. Visual Studio mở cùng lúc

- **Pri / lớp / test:** P1 · Giao diện · Chưa
- **Cho:** Solution đang mở trong Visual Studio. Commit bằng Visual Studio. Lấy về khi một file sắp đổi đang bị tiến trình khác giữ.
- **Kỳ vọng:** Commit của Visual Studio hiện trong lịch sử và đi lên ổ. index.lock ra câu công cụ Git khác đang chạy. File bị giữ lúc lấy về thì dừng trước khi đổi gì, như ca S5.

#### Z1. Dự án cỡ thật

- **Pri / lớp / test:** P1 · LAN · Chưa
- **Cho:** Bản sao một dự án WinForms thật: vài nghìn file, có ảnh và file dịch, ổ chung qua mạng.
- **Kỳ vọng:** Tạo bản gốc, đẩy lần đầu, và tải lại danh sách khi quay về cửa sổ đều không làm đứng cửa sổ. Ghi lại thời gian từng việc để so giữa các bản.

## Nút mặc định và Esc

| Việc | Nút mặc định | Esc |
|---|---|---|
| Xem trước, không có dấu cần chú ý | Đồng ý | Để sau |
| Xem trước, có file sẽ trùng hoặc đang sửa | Để sau | Để sau |
| Khoá | Bỏ qua ổ này | Bỏ qua ổ này |
| Mở khoá | Không mở | Không mở |
| Cập nhật ổ cũ, ghi đè cả hai lần, bỏ thay đổi, hoàn, gộp nhánh, gộp hai bên lúc lấy về, bỏ ổ, tạo trên ổ trống | Huỷ | Huỷ |
| Đổi tên nhánh thành main | Đổi tên | Để sau |
| Mở thư mục gốc của repo lớn hơn | Mở thư mục gốc | Huỷ |

