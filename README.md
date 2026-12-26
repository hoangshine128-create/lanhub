# lanhub

Chạy trên máy chủ có Rust và IPv4 trong mạng LAN tin cậy.

```sh
cargo run -- --dir ./shared --name "PC" --http-port 8080 --ftp-port 2121
```

- Mặc định tạo thư mục `shared` trong thư mục làm việc. Dùng thư mục riêng vì FTP cho phép sửa và xóa file.
- Mở địa chỉ HTTP in trên terminal bằng trình duyệt. Mỗi lần gửi một file. Khi trùng tên, HTTP thêm ` (1)`, ` (2)` trước phần mở rộng.
- Trên console có FTP client, nhập IP máy chủ, cổng 2121, chọn passive và đăng nhập anonymous. Nếu chạy với `--pin 1234`, dùng 1234 làm mật khẩu FTP. Dùng `--no-ftp` để tắt FTP.
- HTTP luôn mở cho người truy cập được cổng HTTP. Cả HTTP và FTP đều truyền không mã hóa. PIN có thể hiện trong lịch sử shell và danh sách tiến trình.
- Các máy chạy lanhub tìm nhau qua multicast UDP 239.255.42.99 cổng 41234. Xem terminal hoặc `/api/peers`. Nếu Wi-Fi chặn multicast, nhập IP trực tiếp.
- Nếu cần cấu hình tường lửa, giới hạn trong LAN với TCP 8080, TCP 2121, TCP 50000–50050 cho FTP passive và UDP 41234. Thay cổng HTTP và FTP nếu đã chỉnh CLI.

Trình duyệt cũ và console đóng vai trò máy khách. Các thiết bị chỉ có FTP server cần thêm FTP client để kết nối đến lanhub.
