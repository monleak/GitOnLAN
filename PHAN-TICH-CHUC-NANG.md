# GitOnLAN — Phân tích chức năng

Ứng dụng desktop Windows cho người ít dùng Git. App là một thư mục portable: copy cả thư mục sang máy khác rồi chạy, không cài đặt và không tải thêm. Mỗi máy giữ một thư mục chương trình. Lịch sử chung nằm trên các ổ trong LAN. App nhúng sẵn Git, máy không cần cài Git thêm.

## Bối cảnh

- Nhiều máy Windows trong cùng mạng LAN, cùng nối tới một hoặc nhiều ổ chung.
- Mỗi máy đã có sẵn thư mục chương trình. Các bản có thể khác nhau một ít. Phần lớn chưa có Git. Thư mục nào đã có Git thì app dùng tiếp lịch sử đó.
- Chương trình thường là C# WinForms, .NET Framework 4.5.2.
- Một máy có nhiều người dùng chung, nên tên người commit phải đổi nhanh được.
- Máy con có thể chỉ kết nối được một trong số các ổ chung.
- Không có máy chủ Git. Không có đăng nhập, không có phân quyền.
- Máy dùng là Windows 10 64-bit trở lên.

Máy chứa ổ chung chỉ cần bật chia sẻ file của Windows. Máy đó không cài Git và không chạy server Git.

## Thư mục app

App chạy từ một thư mục. Trong đó có file exe, bản Git nhúng sẵn, và dữ liệu riêng của app.

```text
GitOnLAN\
  GitOnLAN.exe
  git\
  data\
    settings.json
    bo-qua\
    tmp\
    logs\
```

Dữ liệu riêng của app chỉ ghi trong `data\`. Không ghi ra AppData, registry, hay thư mục tạm của Windows. File tạm của app và của Git cũng nằm trong `data\tmp`.

Thư mục app phải để chỗ ghi được, như Desktop, ổ dữ liệu, hoặc USB.

`settings.json` nhớ:

- Ngôn ngữ đang chọn
- Các tên người đã dùng, và tên đang chọn
- Thư mục chương trình đang mở, và các thư mục đã mở gần đây

Lịch sử Git và danh sách ổ chung không nằm ở đây. Chúng nằm trong từng thư mục chương trình, xem mục [Thư mục chương trình](#thư-mục-chương-trình).

Cùng lúc chỉ một cửa sổ chạy từ một thư mục app.

Copy cả thư mục GitOnLAN sang máy khác thì ngôn ngữ, tên người, và danh sách thư mục gần đây đi theo. Lịch sử và danh sách ổ chung không nằm trong thư mục app, nên không đi theo. Người dùng chọn thư mục chương trình của máy đó.

## Thư mục chương trình

Mỗi thư mục chương trình tự mang lịch sử và danh sách ổ chung của nó.

```text
QuanLy\
  .git\
  .gitonlan\
  .gitignore
  .gitattributes
  ...
```

`.git` là lịch sử Git của bản trên máy này. Thư mục đã có `.git` thì app dùng tiếp, chưa có thì app tạo khi tạo bản gốc hoặc ghép. Đây là repo Git thường, nên Visual Studio và công cụ Git khác đọc được cùng lịch sử đó.

`.gitonlan` giữ danh sách ổ chung của thư mục này. Nó đóng vai remote của Git: ghi rõ thư mục này gửi lên và lấy về ở những ổ nào. `.gitonlan` chỉ nằm trên máy. App tự loại nó khỏi Git, nên nó không vào commit, không lên ổ chung, và không hiện trong danh sách file đang sửa. Mỗi máy khai danh sách ổ của riêng mình.

Chọn một thư mục chương trình là app mở đúng lịch sử và hiện đúng danh sách ổ của thư mục đó. Mỗi lúc app mở một thư mục. Thanh đầu cửa sổ có các thư mục đã mở gần đây để đổi qua lại; danh sách cuộn khi dài.

Thư mục chương trình chuyển chỗ, đổi tên, hoặc được copy nguyên sang máy khác thì `.git` và `.gitonlan` đi theo. Người dùng chọn thư mục ở vị trí mới là làm tiếp được: commit chưa đẩy, nhánh trên máy, và danh sách ổ vẫn còn.

## Ngôn ngữ

Giao diện có ba ngôn ngữ: tiếng Việt, tiếng Trung giản thể, tiếng Anh.

Ô chọn ngôn ngữ luôn nằm trên cửa sổ chính, vì một máy có nhiều người dùng. Lựa chọn ghi trong `settings.json` và nhớ cho lần mở sau. Lần đầu mở, app dùng ngôn ngữ hiển thị của Windows nếu đó là một trong ba ngôn ngữ trên. Trường hợp còn lại dùng tiếng Việt.

Mọi nút, nhãn, trạng thái, hộp xác nhận và thông báo lỗi đổi theo ngôn ngữ đang chọn. Bốn loại trong form commit cũng đổi theo. Commit bản đầu dùng câu mô tả của ngôn ngữ đang chọn.

Không dịch: đường dẫn, tên file, nội dung code, tên người commit, tên nhánh, và message đã có trong lịch sử. Message mới lưu đúng chữ người dùng đã gõ, kèm loại lần lưu theo ngôn ngữ lúc bấm lưu. Đổi ngôn ngữ sau đó không viết lại message cũ.

## Mô hình

Mỗi người sửa bản trên máy mình. Lịch sử cục bộ của bản đó nằm trong `.git` của thư mục chương trình. Ổ chung chỉ chứa lịch sử chung, dạng repo bare:

```text
\\MÁY\thư-mục\ten-chuong-trinh.git
```

Có một dòng lịch sử chung, là nhánh `main` trên ổ chung. Máy đang giữ bản đúng nhất tạo commit đầu tiên và đẩy lên mọi ổ mà máy đó kết nối được. Máy khác ghép thư mục chương trình đã có vào dòng lịch sử đó.

Đường dẫn `\\TÊN-MÁY\...` là địa chỉ chuẩn. App tự xử lý lỗi Git từ chối thư mục do máy khác tạo (dubious ownership).

## Luồng chính

**1. Tạo bản gốc (một lần)**

Dành cho thư mục chưa có lịch sử Git. Thư mục đã có thì xem bước 5.

Chọn thư mục chương trình đúng nhất. Trước commit đầu, app hiện danh sách file nên bỏ qua. Người dùng bỏ chọn từng mục được. Xem mục [File không đưa vào lịch sử](#file-không-đưa-vào-lịch-sử).

App tạo `.git` và `.gitonlan` trong thư mục chương trình. App cũng ghi `.gitignore` theo các mục còn được chọn, và ghi `.gitattributes` để file chữ xuống dòng theo kiểu Windows. Hai file này thuộc nội dung công việc và đi lên ổ chung cùng commit đầu. Nhờ `.gitattributes`, các máy không thấy cả file đổi chỉ vì cách xuống dòng.

Thư mục đã có sẵn `.gitignore` hoặc `.gitattributes`, thường do Visual Studio tạo, thì app giữ file đó. App chỉ thêm vào cuối file các dòng còn thiếu: các mục gợi ý còn được chọn mà `.gitignore` chưa có, và dòng xuống dòng kiểu Windows mà `.gitattributes` chưa có. App không xoá và không sửa dòng nào đang có.

Commit bản đầu dùng câu mô tả của ngôn ngữ đang chọn. App tạo repo bare trên từng ổ chung nhìn thấy được, rồi đẩy lên. Ổ không kết nối được thì bỏ qua và ghi rõ tên ổ.

**2. Ghép máy khác**

Trỏ app vào thư mục chương trình đã có và một ổ chung máy đó kết nối được. Bấm ghép thì app đưa `main` theo ổ đó và mở tab Đang sửa. Không mở hộp thoại chọn file. Không tạo commit đầu rồi `merge`: chưa có lịch sử thì chỉ `init`, neo `main` theo ổ, phần lệch để ở thư mục cho người dùng lưu một lần.

File chỉ có trên ổ được lấy vào thư mục. File chỉ có trên máy này, và file cả hai phía nhưng khác nội dung, hiện là thay đổi chưa lưu. Người dùng sửa file ngay trên tab đó, dùng bản trên ổ, bỏ một đoạn, hoặc bỏ cả file, rồi lưu bằng form. Lần lưu đó nằm trên dòng `main` của ổ; mọi file còn lệch lúc lưu đều hiện trong lịch sử, không chỉ file từng chọn xử lý tay.

`.gitignore` và `.gitattributes` luôn lấy theo ổ chung. Máy này đã có sẵn hai file đó thì bản cũ chuyển vào `data\bo-qua`. Nhờ vậy `bin/`, `obj/` và các mục đã bỏ qua không hiện trong danh sách thay đổi.

App bị tắt giữa lúc ghép, khi người dùng chưa lưu và chưa bấm **Huỷ ghép**, thì lần mở sau vẫn ở tab Đang sửa với đúng ổ đó. **Huỷ ghép** đưa thư mục về như trước lúc ghép. Lưu xong thì lần ghép kết thúc.

**3. Làm việc hằng ngày**

Sửa code trên máy mình, điền form, bấm **Lưu**. Trên `main`, app đọc các ổ tới được trước khi lưu. Ổ nào có lần lưu mà máy này chưa có thì app không lưu: form giữ nguyên, màn lấy bản về mở ra. Người dùng lấy bản mới, rồi lưu lại. Lần lưu mới nằm trên bản mới nhất, nên lần đẩy không phải gộp hai lần lưu vừa tạo. Không ổ nào có bản mới thì app lưu trên máy và dừng. Không đẩy. Người dùng sang tab Ổ chung và tự bấm đẩy khi muốn.

App cũng đọc các ổ khi mở cửa sổ và báo số commit đang chờ lấy. Khi lấy bản mới về, app chỉ hiện những gì sẽ đổi. File trong thư mục giữ nguyên cho đến khi người dùng đồng ý.

**4. Máy chỉ thấy một ổ**

Máy đó lấy và gửi qua đúng ổ nó kết nối được. Lấy về phải xem trước, theo mục [Lấy bản về](#lấy-bản-về). Máy nào thấy nhiều ổ thì mở màn kiểm tra và bấm cập nhật các ổ đang cũ hơn, để máy con vẫn nhận được bản mới.

**5. Thư mục chương trình đã có Git**

Chọn một thư mục đã có `.git` và đã có commit thì app dùng luôn lịch sử đó. App không tạo lịch sử thứ hai và không qua bước tạo bản gốc. Commit cũ, nhánh cũ, và thay đổi chưa gửi giữ nguyên. Commit tạo bằng Visual Studio hay công cụ Git khác hiện trong lịch sử của app và đi lên ổ chung như mọi commit.

Danh sách ổ đọc từ `.gitonlan`. Thư mục chưa từng mở bằng app thì danh sách trống. Người dùng khai ổ bằng hộp chọn thư mục của Windows, mở mặc định ở mục Mạng để trỏ thư mục máy khác đang chia sẻ, hoặc bằng đường dẫn UNC. Chọn thư mục là đủ, không chọn file `.git`. Đường dẫn kết thúc bằng `\.git` thì app lưu thư mục chứa nó. Thư mục bare tên `ten.git` vẫn là một thư mục và được giữ nguyên. Rồi làm theo tình trạng của từng ổ:

- **Ổ trống.** Người dùng bấm tạo trên ổ đó, app tạo repo bare rồi đẩy `main` của máy này lên. Lịch sử có sẵn trên máy thành bản gốc của ổ.
- **Ổ có lịch sử chung gốc với máy này.** Lấy về và đẩy như bước 3.
- **Ổ có lịch sử không chung gốc.** Hai nơi đã tạo lịch sử riêng từ đầu, nên không gộp được. Người dùng ghép máy này vào ổ đó như bước 2. Trước khi ghép, app giữ dòng lịch sử cũ của máy trong một nhánh `truoc-ghep-<thời điểm>`. Không commit nào mất.

Ổ chung chỉ nhận `main`. Thư mục chưa có nhánh `main`, ví dụ nhánh chính tên `master`, thì app hỏi một lần để đổi tên nhánh đang đứng thành `main`. Chưa đổi thì chưa lấy về và đẩy được.

Các trường hợp còn lại:

- `.git` chưa có commit nào: coi như thư mục chưa có lịch sử. Người dùng tạo bản gốc hoặc ghép, app dùng `.git` đó.
- Thư mục được chọn nằm bên trong một repo Git lớn hơn: app đề nghị mở thư mục gốc của repo đó, không tạo `.git` lồng bên trong.
- `.gitignore` và `.gitattributes` đang có thì dùng đúng như vậy. Danh sách gợi ý file bỏ qua chỉ hiện ở bước tạo bản gốc.
- Remote đã khai trong `.git`, như GitHub, app không dùng và không sửa.
- Thư mục đang dở một việc app không làm, như rebase hay cherry-pick: app chỉ cho xem, và báo hãy hoàn tất bằng công cụ đã bắt đầu việc đó.
- Thư mục đang dở một lần hoàn commit do công cụ khác bắt đầu: cũng chỉ cho xem. App chỉ làm tiếp lần hoàn do chính app bắt đầu. App không xoá gì của lần hoàn kia, nên công cụ đó vẫn làm tiếp được.

## Chức năng

### Commit

Ô **Người sửa** là một nút cạnh ô tóm tắt trong form lưu, và trên màn chưa có lịch sử. Bấm nút mở danh sách tên đã dùng. Chọn một tên, bỏ một tên ngay trên dòng của tên đó, hoặc gõ tên mới ở cuối danh sách. App nhớ vài tên, ghi trong `settings.json`. Commit ghi đúng tên đang chọn. Nút lưu ghi kèm tên đó, để khỏi lưu nhầm tên người dùng máy trước.

| Ô | Bắt buộc |
|---|---|
| Loại: Thêm chức năng, Sửa lỗi, Chỉnh giao diện, Cập nhật khác | Có |
| Tóm tắt, một dòng | Có |
| Màn hình / phần chương trình | Không |
| Đã sửa gì | Không |
| Lý do | Không |

Ô để trống thì không ghi vào message. Ví dụ khi chỉ điền hai ô bắt buộc:

```text
[Sửa lỗi] Sửa nút lưu đơn hàng
```

Ví dụ khi điền đủ:

```text
[Sửa lỗi] Sửa nút lưu đơn hàng

Phần: Màn hình đơn hàng
Đã sửa: Nút lưu không ghi đơn khi thiếu số lượng
Lý do: Người dùng bấm lưu nhưng dữ liệu không vào kho
```

Một lần lưu gồm mọi file đang đổi. Không chọn từng file cho một lần lưu.

### File đang sửa

Danh sách file đã đổi, file mới, và file xoá tự tải lại khi người dùng quay về cửa sổ app.

Với từng file, người dùng làm được:

- **Gỡ khỏi bản chung.** Dùng khi muốn lần lưu tới ghi file hoặc cả thư mục là đã xoá, rồi không nhận lại. Bản trên đĩa máy này giữ nguyên. App thêm một dòng vào `.gitignore`. Máy khác khi lấy về cũng không còn đường dẫn đó. File không đang sửa, nên không có trong danh sách Đang sửa, vẫn gỡ được: chọn trong kiểu nhìn **Cả thư mục**, hoặc chọn nhiều file và thư mục bằng ô chọn ở nút **Gỡ file hoặc thư mục…**. Hộp thoại chỉ hiện thư mục chương trình. `.gitignore` và `.gitattributes` không gỡ được.
- **Đưa lại vào bản chung.** Bỏ đúng dòng vừa thêm trong `.gitignore` và đưa file trên đĩa vào lần lưu sau. Đường dẫn đang nằm trong một quy tắc rộng hơn, như file trong `bin/` khi quy tắc là cả thư mục `bin/`, thì không gỡ quy tắc rộng đó.
- **Sửa kiểu VS Code.** File chữ trên tab Đang sửa: rộng thì Trước (chỉ xem) | mũi tên bỏ từng đoạn | Sau (tô màu thay đổi, sửa tại chỗ); hẹp thì inline — dòng mất đỏ xen kẽ, dòng hiện tại sửa tại chỗ. Bấm dòng ở Trước (khi hai cột) thì con trỏ nhảy tới dòng tương ứng trên ô Sau. Ghi thì ghi vào thư mục chương trình. File trùng vẫn mở ô sửa riêng khi cần.
- **Bỏ đoạn.** Đưa một đoạn trong diff về đúng bản của lần lưu gần nhất, sau khi xác nhận.
- **Bỏ thay đổi.** Đưa cả file về đúng bản của lần lưu gần nhất, sau khi xác nhận. File mới chưa lưu thì xoá khỏi thư mục chương trình.
- **Bỏ tất cả thay đổi.** Cùng cách với bỏ từng file, áp cho mọi file đang sửa (trừ file đang trùng). Hỏi một lần.

Trước khi đổi file trong thư mục chương trình, app kiểm các file sắp đổi. Việc này áp cho bỏ thay đổi, lấy bản về, và ghép. File nào đang bị chương trình khác giữ, như Visual Studio hoặc chính chương trình đang chạy thử, thì app dừng khi chưa đổi gì và nêu tên file. Người dùng đóng chương trình đó rồi làm lại.

### Đẩy lên nhiều ổ

Nút đẩy nằm ở tab Ổ chung. Mỗi ổ có nút đẩy riêng, trừ ổ đã khớp commit với máy này: nút đó ẩn vì không còn gì để đẩy. Chọn nhiều ổ rồi bấm đẩy hàng loạt thì chỉ đẩy các ổ đang chọn, và bỏ qua ổ đã khớp. Không chọn ổ nào thì nút trên thanh đẩy mọi đường dẫn đã khai, trừ ổ đã khớp. Mọi ổ trong lần đẩy đã khớp thì nút trên thanh ẩn. Lưu trên máy không bấm nút này. Kết quả, và câu lỗi nếu có, hiện trên thẻ của ổ đó. Từng ổ một kết quả:

- Đã đẩy
- Không kết nối được
- Ổ có bản mới, phải lấy về trước
- Đang bị máy khác khoá
- Ổ trống, chưa tạo lịch sử
- Không chung gốc với máy này
- Đã huỷ

Ổ trống và ổ không chung gốc là app không ghi gì lên ổ đó. Cách xử lý nằm ở mục [Kiểm tra các ổ](#kiểm-tra-các-ổ).

Đẩy không giới hạn giờ, vì mạng chậm vẫn có thể xong. Trong lúc đẩy có nút **Huỷ**. Huỷ thì app dừng lệnh đang chạy, mở khoá của ổ đó, và không đẩy các ổ chưa tới lượt. Lần lưu vẫn nằm trên máy. Lần đọc ổ kế tiếp cho biết ổ đó đã nhận bản hay chưa.

Một ổ lỗi không chặn các ổ còn lại. Trước khi ghi, app lấy khoá của ổ đó. Xem mục [Khoá khi ghi lên ổ chung](#khoá-khi-ghi-lên-ổ-chung).

Ổ có bản mới là chuyện thường ngày: hai người cùng gửi trong một buổi thì người gửi sau gặp ngay, trước khi commit của họ được tạo. Thay đổi vẫn nằm trong thư mục, form giữ nguyên. App mở màn [Lấy bản về](#lấy-bản-về). Đồng ý thì app lấy bản trên ổ về, rồi người dùng gửi lại. Để sau thì chưa có commit mới.

Nếu một ổ nhận commit của máy khác sau lúc kiểm tra và trước lúc đẩy, commit vừa tạo vẫn nằm trên máy. App mở cùng màn lấy bản về. Đồng ý khi máy này có lần lưu chưa đẩy thì hộp thoại tiếp theo yêu cầu gõ chữ `confirm` trước khi app gộp bản trên ổ với bản của máy này, rồi đẩy tiếp. Gõ sai hoặc huỷ thì chưa gộp. Để sau thì chưa có gì lên ổ đó, và cửa sổ chính vẫn báo số commit chưa đẩy.

### Khoá khi ghi lên ổ chung

Mỗi ổ chung có một khoá. Mọi thao tác ghi lên ổ đó phải giữ khoá: gửi bản mới, tạo lịch sử trên ổ trống, cập nhật ổ đang cũ hơn, và ghi đè. Lấy bản về và xem lịch sử không lấy khoá, vì không ghi lên ổ.

Chỉ một máy giữ khoá của một ổ tại một thời điểm. Các ổ khác vẫn nhận bản từ máy khác bình thường.

Ổ đang bị khoá thì app không ghi vào ổ đó. Màn hình hiện tên máy đang giữ, tên người sửa, giờ bắt đầu, và máy đó còn báo tín hiệu hay đã ngừng. Người dùng chọn:

- **Chờ rồi đẩy:** đợi khoá mở, rồi ghi tiếp ổ này
- **Bỏ qua ổ này:** không ghi ổ này

Khoá mở khi việc ghi trên ổ đó kết thúc, dù thành công, lỗi, hay bị huỷ.

Máy đang giữ khoá cứ vài giây báo tín hiệu một lần. Máy đó tắt giữa chừng thì khoá vẫn còn, nhưng tín hiệu ngừng.

- Còn tín hiệu: máy kia đang ghi. App không cho mở khoá.
- Tín hiệu đã ngừng: người khác mở khoá được sau khi xác nhận. App nhắc rằng máy kia có thể chỉ mất mạng tạm thời. Không mở khoá nếu chưa xác nhận.

### Theo dõi ổ chung

App tự đọc các ổ tới được khi mở, khi người dùng quay về cửa sổ app, và vài phút một lần. Việc này chỉ đọc: không lấy khoá, không sửa thư mục chương trình, không sửa ổ chung.

Cửa sổ chính luôn hiện hai con số:

- Số commit trên ổ chung mà máy này chưa có
- Số commit của máy này chưa lên đủ các ổ tới được

Ổ trống và ổ không chung gốc với máy này không tính vào hai con số.

Một ổ không trả lời trong 30 giây thì lượt đọc tự động bỏ ổ đó và giữ con số cũ, để một ổ đứng mạng không chặn các việc khác của app.

Nhờ vậy người dùng biết có bản mới trước khi bắt tay vào sửa, không phải đợi tới lúc gửi.

### Lấy bản về

Bấm lấy code thì app chưa sửa thư mục chương trình. App đọc mọi ổ tới được. Có nhiều ổ đang giữ bản máy này chưa có thì hỏi lấy từ ổ nào. Ổ mới nhất được đánh dấu đề xuất. Các ổ lệch nhau thì không có một ổ đề xuất, người dùng chọn từng ổ. Chỉ một ổ thì lấy thẳng ổ đó. Màn xem trước hiện ra trước, và ghi rõ tên ổ.

Việc đọc ổ do người dùng bấm không giới hạn giờ và có nút **Huỷ**. Huỷ lúc đang đọc thì thư mục chương trình chưa đổi gì. Lúc app đang ghi vào thư mục, sau khi người dùng đã đồng ý, thì không có nút huỷ.

Màn xem trước có:

- Các commit sắp lấy: ai, lúc nào, câu mô tả.
- Danh sách file sẽ đổi, mỗi file một trạng thái: thêm, sửa, hoặc xóa. Chọn một file thì thấy nội dung sẽ đổi: dòng mất đi và dòng thêm vào. File không phải chữ (ảnh, file dịch) chỉ hiện tên và trạng thái, vì không xem từng dòng được.
- Dấu trên file mà máy này cũng đã sửa, dù đã commit hay chưa gửi. File nào hai bên sửa trùng một đoạn thì ghi rõ là sẽ trùng.

Người dùng còn thay đổi chưa gửi: app nói rõ trước.

- **Đồng ý:** ghi đúng các thay đổi đã hiện vào thư mục.
- **Để sau:** không đổi file nào.

Không có nút ghi một phần. Muốn nhận bản đó thì nhận đủ những gì màn xem trước đã liệt kê.

Máy này chưa có commit riêng thì lấy về chỉ là tiến lên bản mới. Máy này có commit chưa đẩy thì sau khi đồng ý, hộp thoại yêu cầu gõ đúng chữ `confirm`. Chữ này không dịch. Đúng chữ thì app gộp hai bên bằng một commit gộp, ghi tên người đang chọn, rồi đẩy bản gộp lên các ổ tới được. Gõ sai hoặc huỷ thì chưa gộp. Cả hai trường hợp đều qua cùng màn xem trước.

Chỗ hai bên sửa trùng thì xử lý theo mục [Trùng file khi gộp](#trùng-file-khi-gộp).

File chưa gửi trên máy trùng tên với một file mới trên ổ: bản của máy chuyển vào `data\bo-qua`, bản trên ổ vào thư mục. Màn xem trước ghi rõ từng file như vậy.

### Kiểm tra các ổ

Bảng từng đường dẫn: kết nối được hay không, mã commit, người commit, thời điểm, câu mô tả, quan hệ với máy này, khoá nếu có, và kết quả lần đẩy gần nhất. Bấm kiểm tra lại chỉ đọc các ổ, không ghi gì.

Quan hệ của một ổ với máy này:

- Khớp: trùng commit.
- Ổ có bản mới: ổ chứa toàn bộ commit của máy này và có thêm. Lấy bản về.
- Máy này có bản mới: máy này chứa toàn bộ commit của ổ và có thêm. Đẩy.
- Lệch hai hướng: hai bên đều có commit bên kia chưa có. Lấy bản về để gộp, rồi đẩy.
- Ổ trống: đường dẫn tới được nhưng chưa có lịch sử. Người dùng bấm tạo trên ổ này, app hỏi một lần, rồi tạo repo bare và đẩy `main` của máy này lên. Dùng cả khi nhóm thêm một ổ chung mới về sau.
- Không chung gốc: ổ và máy này không có commit chung nào. Ghép máy này vào ổ đó, theo bước 5 của luồng chính.

Ổ trống và ổ không chung gốc đứng ngoài phép so giữa các ổ dưới đây.

Giữa các ổ với nhau, ổ nào chứa toàn bộ commit của các ổ kia là ổ mới nhất. Ổ cũ hơn vẫn được nhận ra để cập nhật, nhưng thẻ không hiện nhãn so giữa các ổ. Người dùng bấm cập nhật thì app lấy khoá ổ cũ rồi đưa nó lên bằng ổ mới nhất. Bước này chỉ sửa lịch sử trên ổ chung, không sửa thư mục chương trình.

Hai ổ lệch nhau thì không ổ nào là mới nhất, app không cập nhật ổ nào theo ổ nào. Máy thấy cả hai lấy về từng ổ để gộp, rồi đẩy lên cả hai.

### Ghi đè một ổ

Dành cho trường hợp xấu, khi bản trên ổ sai và không nên gộp vào. Chỉ mở được từ màn kiểm tra các ổ, trên một ổ đang lệch hai hướng với máy này. Không nằm cạnh nút gửi hay nút lấy về.

Bản trên máy này thay thế nhánh trên ổ chung. App liệt kê các commit trên ổ sẽ bị đưa ra khỏi nhánh, nút riêng, rồi hộp thoại xác nhận lần hai. Lần hai nút ghi đè tắt cho tới khi gõ đúng chữ `confirm`. Chữ này không dịch. Không chạy nếu người dùng chưa gõ đúng. Ghi đè cũng phải giữ khoá của ổ đó.

### Thao tác Git trên giao diện

Nhãn theo ngôn ngữ đang chọn. Người dùng không gõ lệnh Git.

- Xem file đã đổi, file mới, file xóa. Bỏ thay đổi của một file, hoặc bỏ tất cả thay đổi
- Lấy bản về: xem file và nội dung sẽ đổi, đồng ý rồi mới ghi
- Tạo nhánh, chuyển nhánh
- Gộp một nhánh vào nhánh hiện tại, sau khi gõ đúng chữ `confirm`
- Hoàn một commit đã chọn bằng một commit mới (revert). Lịch sử cũ vẫn còn. Commit gộp không hoàn được
- Xem lịch sử: ai, lúc nào, nội dung đầy đủ của message, ổ nào đang đứng ở commit đó
- Xem lịch sử của một ổ: ai, lúc nào, message đầy đủ, file và dòng đổi của `main` trên ổ đó. Không lấy khoá

Nhánh là chỗ thử trên máy này. Ổ chung chỉ có `main`. Đang ở nhánh khác `main` thì nút gửi chỉ lưu commit vào nhánh đó, không đẩy. Lấy về và đẩy chỉ chạy khi đang ở `main`. Muốn đưa phần thử lên ổ chung thì chuyển về `main`, gộp nhánh đó vào, rồi đẩy.

### Trùng file khi gộp

Dùng chung cho lấy về có gộp, gộp một nhánh, và hoàn commit. Việc này nằm trên tab Đang sửa, không mở hộp thoại riêng.

App chỉ rõ file. Còn cả hai bản thì thấy phần khác: cột trái là bản của mình, cột phải là bản kia. Chỉ còn một bản thì thấy nội dung bản đó, nút phía không còn file thì tắt. Người dùng giữ bản của mình, lấy bản kia, sửa file ngay trên tab, rồi bấm **Tôi đã sửa tay xong**. Hết file trùng thì lần gộp tiếp tục.

Một form WinForms gồm `X.cs`, `X.Designer.cs`, và `X.resx`. Các file đang trùng của cùng một form được chọn cùng một phía, vì trộn hai phía thì form không mở được. File không phải chữ không có lựa chọn sửa tay.

## File không đưa vào lịch sử

Gợi ý cho C# WinForms .NET Framework 4.5.2. Mặc định được chọn, bỏ chọn được trước commit đầu. Các mục còn chọn được ghi thành `.gitignore` trong thư mục chương trình. Thư mục đã có `.gitignore` thì app chỉ thêm các mục file đó chưa có.

- `bin/`, `obj/`, `Exe/`
- `.vs/`
- `*.user`, `*.suo`
- `TestResults/`
- `*.log`, `*.pdb`, `*.cache`
- `UpgradeLog*.htm`, `_UpgradeReport_Files/`
- `packages/` — bỏ chọn nếu nhóm vẫn commit gói NuGet vì máy build không restore được

Vẫn đưa vào Git: `*.cs`, `*.Designer.cs`, `*.resx`, `*.csproj`, `*.sln`, `App.config`, `packages.config`, `Properties/`.

`App.config` vẫn nằm trong Git.

## Ngoài phạm vi

- Máy chủ Git, tài khoản, phân quyền, HTTPS
- macOS và Linux
- Sửa chung một thư mục chương trình trên ổ mạng
- Rebase, cherry-pick, tag, merge request
- Chọn từng file hoặc từng đoạn cho một commit
- Nhánh trên ổ chung ngoài `main`
- Remote đã khai trong `.git`, submodule, Git LFS, worktree phụ
