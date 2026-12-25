# rustCast - trạng thái

Cập nhật: 2026-12-24, sau khi chuyển sang **bản tối giản: chỉ còn app launcher**. Mọi tính năng khác và `libsqlite3`
đã bị bỏ theo yêu cầu người dùng (DECISIONS mục 0). Danh sách 13 nhóm tính năng trong SPEC.md không còn áp dụng.

| Tính năng | Đã kiểm tra tự động | Cần thử tay trên máy |
|---|---|---|
| `⌥Space` bật/tắt, menu bar, theme Hệ thống/Sáng/Tối | Lưu theme; vẽ cả hai theme ngoài màn hình | Nhấn phím thật, dùng menu |
| Đổi phím mở rustCast (menu "Đổi phím tắt…") | Đăng ký, lưu, từ chối phím không hợp lệ, `Esc` giữ phím cũ: đã chạy với sự kiện phím giả lập | Bấm mục menu, nhấn phím thật |
| Version trong menu, "Kiểm tra bản mới" qua GitHub Releases | So sánh version; đã hỏi GitHub thật với repo có, chưa có release và repo không tồn tại | Bấm mục menu |
| Tìm mờ, bỏ dấu tiếng Việt, xếp theo tần suất/độ mới | Có, quét được 116 app thật | Gõ bằng bộ gõ tiếng Việt |
| `↑`/`↓`, `Esc` xóa rồi ẩn | Có | - |
| `↵` mở app và ghi `usage.tsv` | Ghi/đọc file, báo lỗi khi app không còn | Mở app thật |
| `⌘R` hiện trong Finder | Chưa | Thử trực tiếp |
| Icon app nạp khi cần | Chưa: sandbox chặn dịch vụ icon của macOS | Xem icon có hiện đúng không |

## Kiểm tra

- `cargo test --offline --workspace`: **54 đạt, 0 lỗi**.
- clippy `--workspace --all-targets -- -D warnings`: đạt (lệnh ở DECISIONS mục 8).
- Vẽ ngoài màn hình 8 bước (`--snapshot`, bản debug): trạng thái sau mỗi bước đúng.

## Số đo

| Mục | Bản trước | Bản tối giản |
|---|---|---|
| Bundle | 760 KB | **532 KB** (-30%) |
| Binary trong bundle (đã ký) | 725.920 byte | **493.216 byte** (-32%) |
| Tìm trong 5.000 mục, release | median 0,18-0,71 ms; p99 10,75 ms | median 0,33-0,86 ms; **p99 tệ nhất 3,28 ms** |
| RAM nghỉ (RSS, chưa mở cửa sổ) | 60.064 KB (~58,7 MB) | **34.320 KB (~33,5 MB)** (-43%), footprint **11 MB** |
| RAM nghỉ sau khi mở/ẩn 5 lần | chưa đo | **57.328 KB (~56,0 MB)**, footprint **19 MB** |
| CPU nghỉ | 0,0% (0:00.15) | **0,0%** (`0:00.09` ở 4s → `0:00.09` ở 10s) |
| Hiện cửa sổ (vẽ & gửi WindowServer) | median 7,79 ms (đầu 30,54 ms) | median **6,89 ms** (đầu 28,74 ms) |
| Hiện cửa sổ (macOS báo visible) | median 23,27 ms (đầu 66,45 ms) | median **21,06 ms** (đầu 53,45 ms) |

Số đo trên macOS 14.4.1 (Apple Silicon) bằng `scripts/measure.sh` ngoài sandbox. `otool -L` xác nhận binary chỉ còn
link `Carbon`, `AppKit`, `Foundation`, `CoreFoundation`, `libobjc.A.dylib`, `libSystem.B.dylib` (không còn `libsqlite3`).

## Việc còn mở

1. Thử tay trên máy thật: `⌥Space`, "Đổi phím tắt…", cửa sổ hiện ở màn hình có chuột (máy 2 màn hình), icon app (đặc biệt khi mở lần đầu), `↵`, `⌘R`, menu bar và gõ tiếng Việt.
2. Danh sách app chỉ quét lúc khởi động và khi chọn "Tải lại ứng dụng"; app mới cài chưa tự xuất hiện.
