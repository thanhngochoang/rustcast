# rustCast

A tiny, keyboard-first app launcher for the macOS menu bar, written in Rust. The interface is in Vietnamese.

rustCast là app launcher nhỏ gọn cho macOS: nhấn phím tắt, gõ vài chữ, nhấn `↵` để mở ứng dụng.

- **Nhẹ:** bundle khoảng 0,5 MB, giao diện AppKit native, không web view, không Electron.
- **Tìm mờ, bỏ dấu tiếng Việt**, xếp hạng theo độ khớp, tần suất và lần dùng gần nhất.
- **Đổi được phím mở.** Mặc định là `⌥Space`.
- **Nhiều màn hình:** cửa sổ hiện ở màn hình có con trỏ chuột.
- **Giao diện** sáng, tối hoặc theo hệ thống.
- **Riêng tư:** không tài khoản, không theo dõi. App chỉ dùng mạng khi bạn bấm "Kiểm tra bản mới".

## Cài đặt

Cần macOS 13 trở lên, Rust và Xcode Command Line Tools. App mới được chạy thử trên macOS 14 (Apple Silicon).

```bash
git clone https://github.com/thanhngochoang/rustcast.git
cd rustcast
cargo fetch
scripts/bundle.sh
ditto target/release/rustCast.app /Applications/rustCast.app
open /Applications/rustCast.app
```

App được ký ad-hoc, chưa được Apple công chứng (notarize).

## Phím tắt

| Phím | Tác dụng |
|---|---|
| `⌥Space` | Hiện hoặc ẩn rustCast |
| `↑` `↓` `PageUp` `PageDown` | Chọn ứng dụng |
| `↵` | Mở ứng dụng |
| `⌘R` | Hiện ứng dụng trong Finder |
| `Esc` | Xóa ô tìm kiếm, nhấn lần nữa để ẩn |

Để đổi phím mở, chọn **Đổi phím tắt…** trên menu bar rồi nhấn tổ hợp mới.

## Dữ liệu

Lượt dùng, giao diện và phím tắt được lưu thành file văn bản trong `~/Library/Application Support/rustCast/`.

## Phát triển

| Crate | Nội dung |
|---|---|
| `crates/core` | Tìm kiếm, xếp hạng, lưu trữ; không phụ thuộc macOS |
| `crates/platform` | API macOS: phím tắt toàn hệ thống, quét và mở ứng dụng |
| `crates/app` | Giao diện AppKit |

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
```

Lý do của các lựa chọn kỹ thuật nằm trong [docs/DECISIONS.md](docs/DECISIONS.md), trạng thái và số đo trong [docs/STATUS.md](docs/STATUS.md).

Version đặt ở `Cargo.toml`. Bản phát hành trên GitHub cần tag dạng `v1.2.3` để "Kiểm tra bản mới" nhận ra.

## Giấy phép

Phát hành theo [giấy phép MIT](LICENSE). Bạn được tự do dùng, sửa và phân phối lại, miễn là giữ thông báo bản quyền.
