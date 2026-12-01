# VN Launcher

VN Launcher là launcher mã nguồn mở cho Minecraft: Java Edition, viết bằng Rust với `eframe`/`egui`. Giao diện chính bằng tiếng Việt; mã nguồn được phát hành theo giấy phép MIT.

## Tính năng

- Quản lý nhiều instance Minecraft độc lập: tạo, đổi tên, đổi phiên bản/loader và xoá riêng thư mục instance.
- Khởi chạy Minecraft Vanilla hoặc các instance dùng Fabric, Forge và NeoForge.
- Tự tải Java phù hợp với yêu cầu của phiên bản Minecraft; hỗ trợ các runtime Adoptium 8, 17 và 21.
- Đăng nhập offline và Microsoft; hỗ trợ Client ID Microsoft do người dùng cấu hình. Token không được ghi vào log.
- Tìm kiếm và quản lý mod, resource pack, shader và modpack qua Modrinth.
- Nhập `.mrpack` vào instance mới; kiểm tra metadata Minecraft/loader, đường dẫn archive, SHA-1 và giới hạn kích thước trước khi hoàn tất cài đặt.
- Điều chỉnh JVM/RAM, tối ưu thiết lập đồ hoạ và cấu hình Distant Horizons.
- Quản lý worlds, sao lưu thế giới, máy chủ do người dùng tự lưu và nhật ký game.
- Giao diện sáng/tối, ghi nhớ lựa chọn sau khi khởi động lại.
- Tự kiểm tra bản cập nhật; updater Windows chỉ chọn đúng installer asset theo version.

Các tính năng tuỳ chọn như Fabric API, Sodium, Lithium, FerriteCore, Iris, shader và resource pack chỉ được cài khi người dùng yêu cầu. VN Launcher không tự thêm mod vào instance Vanilla.

## Yêu cầu phát triển

- Rust stable và Cargo.
- Windows: Visual Studio Build Tools 2022 với workload C++ và Windows SDK khi build native MSVC.
- Linux: các thư viện phát triển GUI/X11/Wayland và OpenSSL. Trên Ubuntu/Debian có thể cài các gói CI sử dụng:

  ```bash
  sudo apt-get update
  sudo apt-get install -y \
    libgtk-3-dev libxcb-render0-dev libxcb-shape0-dev \
    libxcb-xfixes0-dev libxkbcommon-dev libssl-dev pkg-config
  ```

- macOS: Xcode Command Line Tools.

## Build và chạy

```bash
cargo build --release
cargo run
```

Trên Windows, CI và quy trình phát hành sử dụng target MSVC `x86_64-pc-windows-msvc`.

## Kiểm tra chất lượng

Chạy bộ test tự động tại thư mục gốc dự án:

```bash
cargo test --locked --all-targets
```

GitHub Actions chạy test trên Windows, Ubuntu và macOS. Release workflow cũng phải vượt qua test trước khi build các gói phát hành.

Một số kiểm thử tương tác với máy thật được giữ lại dưới dạng ignored test vì cần dữ liệu Minecraft/Java đã chuẩn bị, hoặc quyền truy cập dịch vụ bên ngoài. Ví dụ `verify_runtime_flows` không thuộc bộ test CI mặc định. Chỉ chạy thủ công trên máy kiểm thử đã chuẩn bị đầy đủ:

```bash
cargo test verify_runtime_flows -- --ignored --nocapture
```

## Đăng nhập Microsoft

VN Launcher không nhúng Client ID Microsoft của bên thứ ba. Để đăng nhập Microsoft:

1. Tạo app registration trong Microsoft Entra/Azure Portal và cấu hình loại tài khoản, public client flow theo hướng dẫn Microsoft.
2. Dùng Client ID của ứng dụng đã đăng ký trong tab **Tài khoản**.
3. Hoàn tất xác thực trên trang liên kết Microsoft được launcher hiển thị.

Việc đăng nhập Minecraft có thể cần Microsoft phê duyệt Client ID theo chính sách Xbox/Minecraft. Lỗi từ Microsoft/Xbox được hiển thị trong nhật ký hoặc thông báo của launcher.

## Giao diện

Có thể chuyển đổi giữa chế độ sáng và tối bằng nút ở thanh điều hướng hoặc trong Cài đặt. Lựa chọn được lưu trong cấu hình launcher.

## Dữ liệu người dùng

- Thư mục dữ liệu mặc định được đặt dưới thư mục dữ liệu hệ thống với tên `.vn_launcher`.
- Có thể bật portable mode để lưu `vn_launcher_data` cạnh executable, hoặc chọn thư mục dữ liệu tuỳ chỉnh.
- Cấu hình launcher được lưu riêng; tài khoản được lưu trong vùng dữ liệu cấu hình người dùng. Portable mode của dữ liệu game không đồng nghĩa với việc di chuyển kho token tài khoản.
- Khi gỡ launcher, dữ liệu instance, worlds, runtime và tài khoản không nên bị xoá cùng executable.

## Cấu trúc mã nguồn

- `src/main.rs` — khởi tạo ứng dụng, điều phối trạng thái và luồng nền.
- `src/config.rs` — cấu hình, instance, loader và thư mục dữ liệu.
- `src/auth.rs` — tài khoản offline/Microsoft và xử lý token.
- `src/mojang.rs`, `src/fabric.rs`, `src/modloader.rs` — metadata, tải Minecraft và cài loader.
- `src/java.rs` — tìm/tải runtime Java.
- `src/modrinth.rs` — Modrinth API, cài nội dung và nhập `.mrpack`.
- `src/optimize_pack.rs`, `src/optimizer.rs` — tối ưu mod, JVM và cấu hình game.
- `src/launcher.rs` — chuẩn bị và khởi chạy Minecraft.
- `src/updater.rs`, `src/windows_app.rs` — cập nhật và tích hợp Windows.
- `src/ui/` — các module giao diện đang được khai báo và sử dụng.
- `installer_wizard.cs` — Windows setup wizard.
- `.github/workflows/` — CI và quy trình phát hành.

## Phát hành

Tag phát hành phải khớp version trong `Cargo.toml`, theo dạng `v<version>`. Windows release gồm executable chạy trực tiếp và setup asset `VN-Launcher-Setup-v<version>.exe`; updater chỉ chọn setup asset khớp chính xác version.

## Giấy phép

MIT. Xem [LICENSE](LICENSE).
