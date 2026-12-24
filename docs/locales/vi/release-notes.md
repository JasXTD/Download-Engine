## 3.23.1 — 2026-12-24

### Tiếp tục tải xuống

Khi địa chỉ tạm thời hết hạn, Download Engine có thể mở lại liên kết gốc và đối chiếu dữ liệu đã lưu với máy chủ trước khi tiếp tục tải từ địa chỉ mới. Firefox kiểm tra xem ứng dụng trên máy tính đã sẵn sàng chưa trước khi tạm dừng tải.

### An toàn tệp

Cửa sổ video hiển thị trang web nguồn. Tệp mà trình duyệt nhận diện là video sẽ có phần mở rộng âm thanh hoặc video. Trên Windows, tùy chọn Mở bằng… cũng áp dụng cài đặt quét trước khi mở. Ứng dụng khách MCP chỉ có thể lưu vào thư mục tải xuống, các thư mục danh mục đã thiết lập và thư mục con của chúng.

### Hàng đợi và torrent

Ứng dụng vẫn khởi động khi không đọc được một bản ghi tải xuống. Bộ lập lịch khóa cơ sở dữ liệu ít hơn khi nhàn rỗi. Nếu bạn chọn thêm tệp ngay trước khi torrent tải xong, ứng dụng sẽ kiểm tra tệp đó trước khi đánh dấu torrent là hoàn tất.

## 3.23.0 — 2026-12-12

### Tải video

Chọn chất lượng, âm thanh và thư mục trong cùng một cửa sổ. Ứng dụng ghi nhớ độ phân giải bạn chọn khi đưa video vào hàng đợi và hỗ trợ danh sách phát HLS tối đa 8 MiB mỗi danh sách. Trên YouTube Shorts, nút tải xuất hiện sau hai giây. Ứng dụng thử lại khi bị chuyển hướng đến cùng video và có thể thử trình phát thứ hai cho một số video công khai dành cho trẻ em.

### TikTok trong trình duyệt

Nếu không tải được bài đăng, tiện ích có thể tìm tệp MP4 khớp với video bạn đã nhấp. Với các tệp này, tùy chọn dùng phiên trình duyệt được chọn sẵn. Cookie vẫn nằm trong trình duyệt. Hãy giữ thẻ mở cho đến khi tải xong. Bạn có thể đổi mặc định trong Tùy chọn → Trình duyệt và AI.

### Trình duyệt và hàng đợi

Ứng dụng phát hiện tiện ích đã cài và yêu cầu xác nhận trước khi chuyển sang bản ứng dụng khác. Video tạm dừng hoặc đang chờ vẫn kết nối với thẻ đang mở. Khi khôi phục liên kết, ứng dụng kiểm tra kỹ hơn các lần chuyển hướng và địa chỉ mạng cục bộ.

## 3.22.1 — 2026-12-04

### Chặn máy ngang hàng trong torrent

Trong Tùy chọn → Torrent, bạn có thể chặn máy ngang hàng theo địa chỉ IP, mạng, dải địa chỉ hoặc quốc gia. Bạn có thể nhập danh sách IP bị chặn hoặc bảng đối chiếu IP với quốc gia từ tệp CSV trên máy. Khi bạn lưu quy tắc, ứng dụng ngắt các kết nối phù hợp cả lúc tải xuống lẫn lúc chia sẻ tệp.

### Tiếp tục tải xuống

Sau khi tạm dừng hoặc khi ứng dụng gặp sự cố, ứng dụng kiểm tra dữ liệu HTTP đã lưu trước khi ghi thêm. Các phân đoạn HLS, DASH và các mảnh torrent đã lưu cũng được kiểm tra lại.

### Tải và chuyển đổi video

Với một số bài đăng video, nút tải trong trình duyệt sẽ thử lại liên kết của bài đăng nếu danh sách tệp hiển thị tên chung video.mp4. Khi tải xong tệp âm thanh hoặc video, bạn có thể mở bộ chuyển đổi ngay từ cửa sổ thông báo hoàn tất để lưu tệp dưới dạng MP3 hoặc WAV.

[English details](../../../CHANGELOG.md#3221--2026-12-04)

## 3.22.0 — 2026-11-26

### Chuyển tệp âm thanh và video trên máy sang MP3 hoặc WAV

- Mở bộ chuyển đổi trong trình đơn Công cụ và chọn một hoặc nhiều tệp. Bộ chuyển đổi lấy luồng âm thanh đầu tiên của mỗi tệp và hoạt động ngoại tuyến.
- MP3 hỗ trợ 128, 192, 256 hoặc 320 kbps, mặc định là 192 kbps. WAV dùng PCM 16 bit không nén. Khi hủy chuyển đổi hàng loạt, các tệp đã chuyển đổi xong vẫn được giữ lại.

### Tải xuống và tích hợp trình duyệt

- Các tác vụ FTP, HLS và DASH tránh thử lại liên tục khi hết hạn mức dữ liệu. Tiện ích trình duyệt có thể khôi phục các liên kết đã chọn đang chờ xử lý. Bản này cũng cải thiện việc xử lý tệp và sửa lỗi bộ giải mã Vorbis trong FFmpeg đi kèm.

[English details](../../../CHANGELOG.md#3220--2026-11-26)

## 3.21.0 — 2026-11-20

### Kiểm tra các tệp đã lưu

- Dùng tệp tổng kiểm tra SHA-256 để kiểm tra nhiều lượt tải đã hoàn tất trong một hàng đợi. Với torrent đã tải xong, bạn có thể kiểm tra ngoại tuyến các tệp đã chọn bằng siêu dữ liệu đã lưu.

### Tiếp tục tải khi đĩa có chỗ trống

- Lượt tải đang chờ dung lượng đĩa sẽ nhường chỗ trong hàng đợi. Nếu toàn bộ tệp đã được nhận trong một phản hồi HTTP và lưu vào bộ nhớ đệm, ứng dụng có thể ghi tệp ra đĩa khi có chỗ trống, kể cả khi đã đạt hạn mức truyền dữ liệu.

### Cập nhật ứng dụng máy tính

- Nút mở trang phát hành sẽ mở trình duyệt mặc định và thông báo nếu không thể mở được. Bản Windows hiện cũng hỗ trợ đóng gói theo định dạng MSIX.

[English details](../../../CHANGELOG.md#3210--2026-11-20)

## 3.20.1 — 2026-11-14

### Sửa lỗi tải qua trình duyệt và giao diện

- Cải thiện khả năng tương thích với nhiều trang phát trực tuyến và tải xuống hơn. Yêu cầu bị từ chối có thể thử lại qua thẻ trình duyệt đã được xem xét. Giữ thẻ mở khi tải và cập nhật cả ứng dụng lẫn tiện ích trình duyệt.

- Sửa lỗi đọc luồng lớn, tiếp tục sau khi tạm dừng, hộp thoại không đóng sau khi xuất báo cáo sự cố và danh sách bị dịch chuyển khi mở thư mục. Cập nhật chẩn đoán, thư viện cơ sở dữ liệu và hướng dẫn.

[English details](../../../CHANGELOG.md#3201--2026-11-14)

## 3.20.0 — 2026-11-10

### Plugin tài khoản tùy chọn

- Thêm ba plugin Lua riêng: All Debrid, Real Debrid và Premiumize.me. Xem quyền, bật plugin, kết nối tài khoản của bạn rồi tạo liên kết và chọn tệp. Thông tin xác thực được bảo vệ, có thể dừng tác vụ; gói dịch vụ và giới hạn vẫn áp dụng.

- Ba plugin này được bật mặc định sau khi xem xét quyền và cài đặt. Thao tác chỉ chạy khi bạn bắt đầu; lựa chọn tắt trước đó được giữ nguyên.

- Ba plugin tài khoản phiên bản 1.0.1 chỉ chấp nhận liên kết tải xuống được tạo dùng HTTPS. Nếu đã cài bản phát triển, hãy xem xét và cài đặt bản cập nhật plugin.

[Setup guide (English)](../../debrid-plugins.md) · [English details](../../../CHANGELOG.md#3200--2026-11-10)

## 3.19.1 — 2026-11-10

### Cập nhật gói Linux Wayland

- Gói Linux bật hỗ trợ cửa sổ cha cho hộp thoại gốc và đã vượt qua kiểm thử chọn tệp, lưu, hủy và ghi đè. Phiên bản vẫn là 3.19.1; hãy tải lại thủ công. Các gói Windows và macOS không thay đổi.
- Vui lòng báo lỗi tại [GitHub Issues](https://github.com/JasXTD/Download-Engine/issues) thay vì Reddit để theo dõi báo cáo và cách sửa.

### Sửa lỗi phát hiện Dailymotion và xem trước video

- Sửa lỗi phát hiện video Dailymotion và nút tải xuống. Nếu liên kết đầu tiên không dùng được, ứng dụng thử danh sách phát khác của cùng video. Cải thiện nhật ký chẩn đoán mà không ghi lại dữ liệu nhạy cảm.

[English details](../../../CHANGELOG.md#3191--2026-11-10)

## 3.19.0 — 2026-11-08

### Hỗ trợ BitTorrent v2 và torrent lai

- Hỗ trợ torrent v2 và lai với xác minh SHA-256, chọn tệp, tiếp tục tải và khôi phục. Giữ nguyên hỗ trợ v1 và cài đặt chia sẻ.

[English details](../../../CHANGELOG.md#3190--2026-11-08)

## 3.18.1 — 2026-11-08

- Tải lên bị tắt theo mặc định. Bạn có thể bật trong Tùy chọn → Torrent.
- **Cho phép kết nối đến?** Các máy ngang hàng khác có thể kết nối với ứng dụng này, làm tăng mức độ tiếp xúc với mạng. Cài đặt tường lửa và bộ định tuyến không thay đổi.
- **Bật UPnP?** Bộ định tuyến sẽ được yêu cầu chuyển tiếp cổng TCP của torrent khi torrent chạy. Khi đó các máy ngang hàng khác có thể truy cập ứng dụng này từ internet. Lưu Tùy chọn để áp dụng thay đổi này.

[English details](../../../CHANGELOG.md#3181--2026-11-08)

## 3.18.0 — 2026-11-08

### VPN / giao diện mạng

- Gắn torrent với một địa chỉ giao diện. Truyền dữ liệu dừng nếu địa chỉ mất; các lượt tải khác giữ cài đặt riêng.
- DNS cũng dùng giao diện này. Dùng cùng phiên bản IP với địa chỉ đã chọn. Ánh xạ cổng bộ định tuyến bị tắt khi gắn giao diện.
- TCP / uTP · Đã mã hóa / Không mã hóa

[English details](../../../CHANGELOG.md#3180--2026-11-08)

## 3.17.0 — 2026-11-08

### Mã hóa kết nối ngang hàng, uTP và web seed

Đã thêm tùy chọn mã hóa MSE/PE, kết nối uTP và web seed HTTP/HTTPS. Cả ba đều tắt theo mặc định và có thể bật trong tùy chọn torrent. Từng phần được xác minh và nguồn được lưu để tiếp tục sau khi khởi động lại. Đã cải thiện tạm dừng, tiếp tục và dừng tất cả. Mã hóa không ẩn địa chỉ IP của bạn.

[English details](../../../CHANGELOG.md#3170--2026-11-08)

## 3.16.1 — 2026-11-08

### Sửa lỗi cài đặt và điều khiển

Cài đặt tiện ích giờ lưu được văn bản trống và lưu toàn bộ biểu mẫu trong một giao dịch. Bản sửa chưa lưu được giữ khi chuyển tiện ích; nút Lưu luôn hiện trong cửa sổ nhỏ và giá trị mặc định được tải lại sau cập nhật. Đã sửa menu dừng torrent đang chia sẻ và hiển thị giới hạn tốc độ, giảm việc ghi tiến độ trùng lặp. Rút gọn nhãn Xuất báo cáo và sửa hướng dẫn về bảo vệ hệ thống, cài đặt cập nhật.

[English details](../../../CHANGELOG.md#3161--2026-11-08)

## 3.16.0 — 2026-11-07

### Tiện ích Lua mẫu và quản lý quyền

Bổ sung năm tiện ích Lua đi kèm: tệp công khai trên Internet Archive, bản gốc Wikimedia Commons, tài sản bản phát hành GitHub, sắp xếp tệp hoàn tất theo loại và thông báo khi hàng đợi hoàn tất với tùy chọn chạy hàng đợi tiếp theo. Chọn trong Extensions → Examples và xem quyền trước khi cài; tiện ích không tự chạy chỉ vì được đóng gói sẵn. Cải thiện trang trống, màn hình duyệt cài đặt, quyền theo tác vụ và khả năng cấp hoặc thu hồi quyền truy cập tệp sau khi cài. Có hướng dẫn viết tiện ích đầu tiên.

Từ chối cài đặt nếu nội dung đã thay đổi sau khi duyệt. ID mẫu dành riêng phải khớp hoàn toàn với tệp đi kèm; siêu dữ liệu không được chứa ký tự điều khiển gây hiểu nhầm. Tiện ích vẫn được tìm trong thư mục plugins của ứng dụng. Bổ sung bản dịch báo cáo sự cố và giao diện, cải thiện việc tìm chuỗi dịch và thống nhất tiếng Romansh. Khôi phục ghi chú phát hành cũ còn thiếu; gói macOS/Linux có đủ hướng dẫn và hình ảnh được liên kết để đọc ngoại tuyến.

[English details](../../../CHANGELOG.md#3160--2026-11-07)

## 3.15.0 — 2026-11-06

### Lõi trình cung cấp Lua và phụ đề ASS

HTTP trong Lua bổ sung HEAD, PUT, PATCH, DELETE, OPTIONS, phần thân nhị phân có giới hạn và các phiên được cung cấp rõ ràng, ràng buộc với một nguồn gốc. Thông tin xác thực luôn được mã hóa bên ngoài bộ phân giải, không được lưu trong kế hoạch hay gửi đến bộ xử lý ngoại tuyến. Kế hoạch phương tiện hỗ trợ đoạn chưa biết kích thước; lua_stream xử lý các khối có giới hạn với điểm kiểm tra đã xác minh để tạm dừng, tiếp tục, dừng và khôi phục.

Bổ sung nhập thông tin xác thực nhị phân/RSA được hệ điều hành bảo vệ, byte ngẫu nhiên, SHA-1/SHA-256, HMAC, ký và giải mã RSA, cùng giải mã khối AES. Phụ đề ASS giữ kiểu và định dạng ghi đè nội tuyến trong MKV, còn MP4 chuyển thành phụ đề văn bản. Các tính năng xác thực và phương tiện mới yêu cầu ứng dụng hỗ trợ phiên bản ghi hồ sơ 9; định dạng điểm kiểm tra hiện có vẫn tương thích.

Phòng thử nghiệm CENC ngoại tuyến dành cho tác giả dùng Lua để phân tích một phần giới hạn của mã hóa mẫu AVC/AAC, trao đổi giấy phép ký số mô phỏng, chuyển giao khóa và ghép các luồng đã giải mã với phụ đề ASS. Xác thực trang web, định dạng giấy phép và bộ phân tích bộ chứa vẫn do mã Lua đảm nhiệm. Kiểm thử dùng dữ liệu tạo sẵn, không dùng dịch vụ hay tài khoản thực; đây không phải bản triển khai CENC đầy đủ.

### Chia sẻ và tìm kiếm torrent

Việc chia sẻ torrent đã hoàn tất giờ tự dừng khi đạt tỷ lệ 2.0 hoặc sau một tuần, tùy điều kiện nào đến trước. Tính năng này bật theo mặc định, kể cả với hồ sơ hiện có; có thể đổi hoặc tắt cả hai giới hạn trong Tùy chọn → Torrent. Dữ liệu tải lên trong lúc tải xuống cũng được tính vào tỷ lệ. Cửa sổ trạng thái hiển thị tỷ lệ; torrent bị dừng do giới hạn vẫn giữ tệp và có mục Chia sẻ lại trong menu.

Liên kết magnet không có tracker không còn bị từ chối ngay. Cửa sổ Thêm tải xuống giải thích rằng khi tìm trên DHT, các máy tính khác sẽ thấy bạn muốn torrent nào và địa chỉ IP của bạn, và chỉ tìm sau khi bạn nhấp Tìm trên DHT. Máy tính của bạn chỉ được thông báo là peer khi danh sách tệp đã kiểm tra cho thấy đây là torrent công khai. Torrent riêng tư sẽ dừng việc tìm kiếm, và mỗi lần tìm kết thúc sau 10 phút. Liên kết từ trình duyệt, bảng nhớ tạm hoặc Explorer không bao giờ tự tìm kiếm.

Mới: Tự thiết lập bộ định tuyến (UPnP), mặc định tắt giống như kết nối đến mà tính năng này cần. Tính năng chỉ giao tiếp với bộ định tuyến làm cổng mặc định trong mạng riêng, chỉ yêu cầu một quy tắc chuyển tiếp có hiệu lực một giờ mỗi lần và chỉ gỡ quy tắc của chính nó; trên macOS, tính năng này báo là không khả dụng. Peer và nút DHT tìm thấy mà dùng cổng của dịch vụ khác (dưới 1024, cùng các cổng như SIP 5060) không bao giờ được kết nối. Tải xuống bị dừng vì lý do DHT giờ hiển thị lý do bằng ngôn ngữ đã chọn.

[English details](../../../CHANGELOG.md#3150--2026-11-06)

## 3.10.2 — 2026-11-04

### Báo cáo sự cố cục bộ

Trợ giúp và Nhật ký cho phép xem, sao chép và xuất báo cáo Rust panic hoặc thoát bất thường. Không tự động tải lên; không chứa mật khẩu, URL tải xuống, đường dẫn cá nhân hay bản kết xuất bộ nhớ.

[English details](../../../CHANGELOG.md#3102--2026-11-04)

## 3.10.1 — 2026-11-04

### Bảo mật và độ tin cậy

Cải thiện giới hạn tài nguyên khi tìm kiếm peer torrent, xử lý hủy và lọc địa chỉ mạng. Cập nhật kho thông tin xác thực trên macOS và Linux nhưng vẫn giữ thông tin đăng nhập hiện có, đồng thời ngăn ghi đè đích đã tồn tại khi lưu thư mục torrent.

[English details](../../../CHANGELOG.md#3101--2026-11-04)

## 3.10.0 — 2026-11-03

### macOS và Linux

Thêm gói gốc cho Mac Apple Silicon và Intel cùng tệp nén Linux x64, dùng chung giao diện và bộ máy tải xuống với Windows. Bao gồm FFmpeg, mã nguồn và giấy phép, hộp thoại gốc và kho thông tin xác thực của hệ điều hành. Gói Mac được ký ad hoc, chưa được Apple công chứng. Xem hướng dẫn về yêu cầu và phạm vi kiểm thử.

[Guide / English](../../cross-platform.md)

## 3.9.0 — 2026-11-01

### Quy trình torrent

Hỗ trợ liên kết magnet từ trình duyệt, kéo thả tệp torrent và gợi ý từ bảng nhớ tạm. Chia sẻ sau khi hoàn tất và kết nối đến là hai tùy chọn riêng, mặc định tắt. Có thể quét nhiều tệp, di chuyển hoặc đổi tên thư mục; Dừng tất cả cũng dừng chia sẻ.

[Guide / English](../../user-guide.md#download-torrents)

## 3.8.0 — 2026-11-01

### Mở torrent từ Windows

Mở tệp .torrent từ Explorer hoặc liên kết magnet từ trình duyệt để xem xét. Đăng ký với Windows là tùy chọn, giữ nguyên ứng dụng mặc định và giữ các mục chờ sau khi khởi động lại. Tăng cường bảo vệ torrent; magnet chưa có siêu dữ liệu trong bộ nhớ đệm cần tracker, nếu không hãy dùng tệp .torrent. Đã thêm kiểm thử hồi quy cho cơ chế chống xung đột tên tệp hiện có.

## 3.7.0 — 2026-11-01

### Tải torrent

Hỗ trợ tệp torrent và liên kết magnet, chọn tệp, tạm dừng, tiếp tục và khôi phục phần đã xác minh. Mặc định tắt; bật và quản lý tải lên trong Tùy chọn. Torrent tạm dừng khi bật proxy và ngừng tải lên khi hoàn tất. Bao gồm các bản sửa lỗi 3.6.1 và trình trợ giúp torrent trong gói cài đặt.

### Tích hợp bản phát hành

Đã cập nhật hướng dẫn, README, trang web và kiểm tra trình cài đặt. Sau khi thêm torrent đầu tiên, hồ sơ yêu cầu phiên bản 3.7.0 trở lên để ngăn phiên bản cũ sửa tác vụ torrent. Chỉ bật tính năng không nâng cấp hồ sơ.

## 3.6.1 — 2026-10-31

### Tinh gọn phụ thuộc và phê duyệt tiện ích

Thay fs2 bằng khóa tệp tích hợp của Rust và loại bỏ phụ thuộc winapi cũ, đồng thời giữ nguyên cách khóa và thời gian chờ. Bản cập nhật tiện ích thêm tác vụ, kể cả thay ID tác vụ, nay cần được phê duyệt ngay cả khi tiện ích đang tắt.

## 3.6.0 — 2026-10-31

### Tiện ích mở rộng

Trang Tiện ích mở rộng mới thay thế Tập lệnh, gồm các thẻ Đã cài đặt, Tập lệnh, Quy tắc và Lịch sử chạy. Mỗi tiện ích mở rộng là một tệp .de-extension.json gộp trình đọc trang, nhà cung cấp tải xuống và tác vụ tự động hóa. Chỉ cài đặt từ tệp cục bộ; nhà phát hành chưa được xác minh. Cửa sổ xem xét cho biết tiện ích mở rộng làm được gì, sau khi cài đặt nó ở trạng thái tắt, và bản cập nhật phải hỏi trước khi nhận quyền truy cập mới. Truy cập web chỉ giới hạn ở các máy chủ đã khai báo. Sau khi cài tiện ích mở rộng đầu tiên, ứng dụng cũ không thể ghi vào hồ sơ này.

## 3.5.2 — 2026-10-30

### Kiểm tra cập nhật khi mở ứng dụng

Bật theo mặc định và kiểm tra một lần mỗi khi mở ứng dụng. Khi có phiên bản mới, bạn chọn tải bản cập nhật hoặc để sau. Lỗi ngoại tuyến không mở hộp thoại. Có thể tắt trong Tùy chọn. Tải xuống và cài đặt bản cập nhật từ trang phát hành GitHub chính thức.

## 3.5.1 — 2026-10-29

### Bảo mật trình cung cấp Lua

- Resolve/refresh và transform/finish chạy trong các tiến trình có quyền riêng biệt. Tiến trình xử lý không có `xd.fetch`, kể cả khi nạp mã. Dùng `xd.phase` để khởi tạo theo giai đoạn; biến cục bộ của trình phân giải không được chuyển sang xử lý.
- Kế hoạch đã lưu chỉ giữ kích thước, mã băm và định danh phép biến đổi. URL đã phân giải được làm mới khi cần; bản mã nguồn cố định của tác vụ được bảo vệ bằng DPAPI của người dùng Windows hiện tại. Tác vụ cũ được nâng cấp nguyên tử, giữ liên kết điểm kiểm tra và chặn phiên bản cũ ghi dữ liệu.
- `xd.key` và `scripts protect-key`, đọc khóa từ stdin được chuyển hướng, cung cấp handle khóa AES không lộ nội dung và gắn với trình cung cấp. Không cần đưa khóa bí mật vào mã hay bản xuất. Bản sao lưu cũ và khóa viết trực tiếp trong thư viện không bị xóa; xem `docs/lua-providers.md`.

### Xóa lịch sử

Xóa lịch sử đã hoàn tất nay yêu cầu xác nhận và hiển thị hàng đợi cùng số lượng. Hủy hoặc đóng để giữ lịch sử. Các tệp đã tải xuống luôn được giữ lại.

## 3.5.0 — 2026-10-29

### Lua Provider API 1

Nhà cung cấp tải xuống Lua hỗ trợ xác định nguồn, xử lý byte, xác minh mã băm và tạm dừng/tiếp tục. Mỗi tác vụ giữ nguyên phiên bản mã đã lưu. Chỉ kiểm thử bằng tệp mã hóa được tạo cục bộ. Sau khi lưu nhà cung cấp, ứng dụng cũ không thể ghi vào hồ sơ này.

## 3.4.1 — 2026-10-29

Danh sách tải xuống giảm sao chép bản ghi và tìm kiếm lặp lại trong hàng đợi lớn. Cửa sổ nhỏ dành thêm chỗ cho tên tệp. Bắt đầu hoặc tạm dừng hàng đợi cạnh trạng thái; bắt đầu sẽ ghi đè lịch. Di chuột lên trạng thái để xem giải thích thử lại và lỗi. Truyền dữ liệu, xác minh và định dạng tiếp tục tải không thay đổi.

## 3.4.0 — 2026-10-29

### Bộ sưu tập giao diện

Tùy chọn → Giao diện → Tùy chỉnh có Neon Courier, Reactor Night, Aurora và Moonveil. Điều chỉnh nền và màu nhấn hoặc nhập PNG/JPEG. Lưu giữ bản xem trước; Hủy khôi phục giao diện cũ. Ảnh chỉ lưu cục bộ, có giới hạn kích thước và được xử lý nền.

### Cải tiến hồ sơ và điều khiển

Bản này cũng có bảo vệ phiên bản hồ sơ và kiểm soát truy cập MCP.

## 3.3.3 — 2026-10-28

### Cải thiện giao diện

Trình chỉnh sửa và danh sách tập lệnh đã tải nay có các thẻ riêng. Tìm kiếm hoặc tạo tập lệnh trong danh sách, rồi mở trình chỉnh sửa toàn màn hình từ tiêu đề Lua hoặc PowerShell. Lưu, chạy/dừng và nhật ký tùy chọn được đặt cùng mã; các lệnh tệp nằm trong trình đơn thao tác. Chuyển chế độ xem vẫn giữ mã chưa lưu, cài đặt và vị trí con trỏ.

### Thao tác tải xuống phản hồi nhanh hơn

Làm mới hàng đợi và trạng thái, xử lý yêu cầu video từ trình duyệt và thêm lượt tải chạy trong nền để bộ nhớ chậm không chặn thao tác nhấp. Hộp thoại hiển thị tiến trình, ngăn gửi trùng và giữ bản nháp nếu lưu thất bại. Mở thư mục cũng chạy trong nền; kết quả làm mới cũ không ghi đè hàng đợi vừa chọn.
