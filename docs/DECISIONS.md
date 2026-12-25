# rustCast - các quyết định kỹ thuật

Cập nhật: 2026-12-24 (bản tối giản). Mỗi mục phân biệt **đã đo/kiểm chứng** và **chưa kiểm chứng**.

## 0. Phạm vi: chỉ còn app launcher

Người dùng yêu cầu: "Chỉ cần tìm app thôi, bỏ hết các tính năng khác, làm cho nó nhẹ và nhanh nhất có thể."
rustCast chỉ làm một việc: `⌥Space` → gõ tên app → `↵`. Quyết định này **thay thế** danh sách tính năng, bố cục có
thanh danh mục/khung chi tiết và yêu cầu SQLite trong SPEC.md và HANDOFF.md.

Đã bỏ: máy tính, đơn vị, ngày tháng, clipboard, alias, thanh danh mục, khung chi tiết, Action Panel, thanh gợi ý phím
phía dưới, SQLite. Các nguyên tắc còn lại (sản phẩm nguyên bản, bảng màu, không mạng, không web view) giữ nguyên.

## 1. Kiểm chứng GPUI: CHƯA CÓ KẾT LUẬN

Môi trường: macOS 14.4.1 arm64, chỉ có Command Line Tools, cargo/rustc 1.98.1 (Homebrew).

Đã tạo project tạm với `gpui = "*"` và chạy `cargo check`. Lệnh dừng ở bước tải index, **trước khi
biên dịch bất cứ thứ gì**:

```
warning: spurious network error (3 tries remaining): [56] Failure when receiving data from the peer (CONNECT tunnel failed, response 403)
error: failed to get `gpui` as a dependency of package `gpui-check v0.0.0`
  ... download of config.json failed
  [56] Failure when receiving data from the peer (CONNECT tunnel failed, response 403)
```

Sandbox ghi `deny network-outbound index.crates.io:443 (user denied)`. Không tìm cách vượt qua. Chạy lại
với `--offline`: `error: no matching package named gpui found` (cache cargo không có gpui).

Vì vậy:
- **Không có** phiên bản gpui nào được thử và **không có** lỗi build thực tế nào của gpui.
- Điều đã xác nhận: máy thiếu Metal compiler.
  `xcrun: error: unable to find utility "metal", not a developer tool or in PATH` (`metallib` cũng vậy).
- Dự đoán, chưa kiểm chứng: cấu hình mặc định của gpui biên dịch shader lúc build nên sẽ cần `metal`.
  Theo trí nhớ, gpui có feature `runtime_shaders` biên dịch shader lúc chạy và có thể tránh được yêu cầu
  này. Do đó không được ghi "GPUI không build được" như một sự thật.

Thư mục test tạm đã xóa. Để có kết luận, cho phép truy cập `index.crates.io` và `static.crates.io`, rồi
chạy trong một thư mục tạm:

```
cargo init --name gpui-check && cargo add gpui && cargo check
cargo add gpui --features runtime_shaders && cargo check
```

## 2. UI toolkit: AppKit native qua `objc2`

Chọn `objc2` + `objc2-app-kit` + `objc2-foundation`. Quyết định này không phụ thuộc kết quả GPUI: launcher
cần `NSPanel`, `NSStatusBar`, `NSWorkspace` dù dùng toolkit nào.

**Đã kiểm chứng trên máy này:** chương trình thử (đã xóa) dùng `objc2` 0.6.5, `objc2-app-kit` 0.3.2,
`objc2-foundation` 0.3.2, tham chiếu `NSPanel`, `NSSearchField`, `NSTableView`, `NSStatusBar` và link
`RegisterEventHotKey` của Carbon. Build release thành công chỉ với Command Line Tools; binary 459.696 byte,
chưa strip; chạy được và nạp được các class.

Số đo và phần chưa thử tay: xem STATUS.

So sánh theo hiểu biết chung, không benchmark:

| Toolkit | Lý do không chọn |
|---|---|
| egui | Tự vẽ toàn bộ; text input, IME và accessibility không phải control hệ thống. |
| iced | Kéo theo wgpu hoặc renderer phần mềm; menu bar và panel vẫn phải gọi AppKit. |
| Tauri | Dùng web view, trái yêu cầu "no web view" trong SPEC. |
| GPUI | Mục 1; thêm một renderer GPU mà danh sách ngắn không cần. |

Cái giá phải trả: code UI dài hơn, chỉ chạy trên macOS, có `unsafe`/`MainThreadMarker`. Giới hạn chúng trong
`platform` và `app`.

## 3. Lưu trữ: file văn bản, không dùng SQLite

Trong `~/Library/Application Support/rustCast/`: `usage.tsv` (mỗi dòng `id<TAB>số lần<TAB>lần cuối`), `theme.txt` và
`shortcut.txt` (đúng như chữ hiện trên menu, ví dụ `⌃⌥K`).
Code ở `core/src/storage.rs`, không còn liên kết `libsqlite3` và không còn `unsafe` trong `core`.

- Ghi ra file tạm rồi đổi tên, nên app dừng giữa chừng không để lại file dở. Dòng hỏng bị bỏ qua.
- Nếu `usage.tsv` có nhưng không đọc được thì không ghi đè; lỗi hiện trong ô tìm kiếm trống.
- `data.db` của bản cũ không được đọc và không bị xóa. Trên máy này cả ba bảng của nó đều trống, có thể tự xóa.

## 4. Hotkey: mặc định Option+Space, qua Carbon `RegisterEventHotKey`

API này không cần quyền Accessibility, khác với event tap. `platform/src/hotkey.rs` đăng ký với
`kEventHotKeyExclusive`, để macOS báo lỗi `-9878` khi trùng thay vì cả hai app cùng nhận phím. Khi lỗi, menu hiện
lý do kèm "Thử lại" và app vẫn mở được từ menu. `Drop` hủy đăng ký.

**Đã kiểm chứng ngoài sandbox:** đăng ký thành công (`⌃⌥⇧K`) và báo trùng (`⌥Space` lúc đó do app khác giữ). Trong
sandbox, Carbon trả `-9868` kể cả khi không ai giữ phím. **Chưa kiểm chứng:** app kia đăng ký không độc quyền. Header của Apple cũng tự mâu thuẫn: một đoạn nói lỗi khi app khác giữ phím theo bất kỳ kiểu nào, đoạn khác
nói chỉ khi app kia cũng đăng ký độc quyền. Nếu đoạn sau đúng, rustCast sẽ lấy phím của app kia mà không báo.
Kiểm tra bằng `cargo run --offline -p rustcast-platform --example hotkey_probe`.

Đổi phím: menu "Đổi phím tắt…" mở cửa sổ ở chế độ chờ phím. Lúc đó phím cũ được nhả ra để có thể nhấn lại chính nó.
- Phím mới phải đăng ký được rồi mới lưu. Lỗi thì giữ phím cũ và chờ tổ hợp khác. `Esc` hoặc mất focus là hủy, `⌫` là
  về mặc định.
- Cần có ⌃ hoặc ⌥, hoặc là phím F, hoặc ⌘Space. Từ chối `⌘C` và tương tự vì sẽ chiếm lệnh của mọi app khác.
- Tên phím theo bố cục US. Bố cục khác vẫn nhận đúng vị trí phím nhưng tên có thể lệch.
- Tổ hợp do macOS giữ (như ⌘Space của Spotlight) có thể không tới được rustCast.

## 5. Màu: thêm token riêng cho chữ

Đo bằng công thức WCAG 2 trong `theme.rs`. Mã màu của SPEC giữ nguyên.

| Theme sáng | trên #F0FDFA | trên #FFFFFF | Chữ nhỏ (4.5:1) |
|---|---|---|---|
| teal `focus` #0D9488 | 3.59 | 3.74 | **Không đạt** |
| cam `action` #EA580C | 3.41 | 3.56 | **Không đạt** |
| `danger` #DC2626 | 4.63 | 4.83 | Đạt |
| `focus_text` #0F766E (thêm) | 5.25 | 5.47 | Đạt |
| `action_text` #C2410C (thêm) | 4.97 | 5.18 | Đạt |
| `text` #134E4A | 9.09 | 9.48 | Đạt |
| `muted_text` #475569 | 7.27 | 7.58 | Đạt |

- Teal và cam gốc vẫn đạt 3:1, dùng được cho viền focus, icon, nền nút.
- Chữ trắng trên teal/cam gốc chỉ 3.74 / 3.56, nên nhãn trên nền này dùng #0B1615: 4.92 / 5.18.
- Theme tối: mọi màu chữ đạt; thấp nhất là `danger` trên card, 6.02.
- `border` chỉ để trang trí, không được là dấu hiệu duy nhất của một control.
- `selection_bg` (thêm sau) là nền dòng đang chọn, luôn đi kèm thanh dọc màu `focus`:

| Trên `selection_bg` | Sáng #D5F7F0 | Tối #1B3A36 |
|---|---|---|
| `text` | 8.30 | 11.76 |
| `muted_text` | 6.64 | 5.73 |
| `focus_text` | 4.79 | 6.62 |
| `action_text` | 4.54 | 5.44 |
| thanh `focus` (cần 3:1) | 3.28 | 6.62 |

  `action_text` ở theme sáng chỉ vừa đạt, nên không làm nền sáng đậm hơn. `danger_text` không được đo và không
  dùng trên nền này.

## 6. Tìm kiếm

Mỗi kiểu khớp có dải điểm riêng: tên chính xác > tiền tố > đầu từ > chữ cái đầu > chuỗi con > rải rác. Tên phụ (tên
file, tên trong Info.plist) tính 60%. Thói quen dùng cộng tối đa 200 điểm (tần suất 120, độ mới 80, chu kỳ bán rã
7 ngày), nên không đẩy được kết quả nào vượt tên khớp chính xác. Bỏ dấu tiếng Việt ở cả hai dạng Unicode.

`SearchIndex` giữ và dùng lại vùng nhớ làm việc giữa các lần gõ. Thứ tự tên và lượt dùng được gắn sẵn vào từng mục,
nên không tra bảng băm hay so chuỗi khi xếp hạng.

## 7. Tối ưu dung lượng

`opt-level = "z"`, `lto = true`, `codegen-units = 1`, `panic = "abort"`, `strip = true`. Đã đo binary: `"z"` 440 KB,
`"s"` 473 KB, `3` 506 KB. Ở 5.000 mục, `"z"` có median cao hơn `3` tối đa khoảng 0,35 ms, không đáng kể với hơn 100 app.

## 8. Lệnh clippy trên máy này

`cargo clippy` báo chưa cài: cargo chọn proxy rustup trong `~/.cargo/bin` trước, mà toolchain rustup không có
clippy. Bản Homebrew thì có. Không đổi cấu hình máy, chạy trực tiếp:

```
PATH=/opt/homebrew/bin:$PATH /opt/homebrew/bin/cargo-clippy clippy --workspace --all-targets -- -D warnings
```

## 9. Giao diện

- `NSPanel` 600×393 pt: ô tìm kiếm và `NSTableView` 9 dòng. Trạng thái nằm trong `core/src/launcher.rs`, có test.
- Panel dạng nonactivating: app đang dùng vẫn ở phía trước và nhận lại bàn phím khi panel đóng. Mất focus thì tự ẩn.
- Cửa sổ hiện ở màn hình có con trỏ chuột. `NSScreen::mainScreen` là màn hình đang giữ bàn phím nên không dùng được,
  chỉ để dự phòng.
- Phím điều hướng nhận qua `control:textView:doCommandBySelector:`, tức là sau khi bộ gõ xử lý xong.
- App menu bar không có menu Edit, nên panel tự xử lý ⌘A/C/V/X/Z cho ô nhập. `⌘R` hiện app trong Finder.
- Trước lần mở đầu tiên bảng trả về 0 dòng, nên app nghỉ không tạo dòng và không nạp icon.
- Icon chỉ nạp cho dòng cần vẽ, từng icon một sau khi khung hình đã hiện, nên cửa sổ và việc gõ không phải chờ. Đổi
  lại, icon có thể hiện sau tên app một chút ở lần đầu. Cache theo đường dẫn, tối đa 64, cỡ 24×24 pt.
- Đã thử tự vẽ icon ra bitmap 48×48 px rồi bỏ: trong sandbox macOS trả ảnh tạm, và không kiểm chứng được là ngoài
  sandbox không xảy ra. Nếu có, app sẽ giữ khung trống mãi.
- Lỗi mở app hiện thay cho danh sách, đến lần nhập tiếp theo.
- Id của app là bundle ID, nên lượt dùng vẫn còn khi chuyển app sang chỗ khác. Bản sao thứ hai dùng đường dẫn.

## 10. Đóng gói và kiểm tra giao diện

- "Kiểm tra bản mới" chỉ chạy khi người dùng bấm, nên app vẫn không tự dùng mạng. Nó dùng `curl` có sẵn của macOS hỏi
  `<repo>/releases/latest` và đọc link chuyển hướng, nên không cần thư viện HTTP/JSON. Có bản mới thì mở trang release;
  không tự tải hay tự cài. Repo đặt ở `repository` trong `Cargo.toml`; để trống thì mục này bị ẩn. Tag phải dạng `v1.2.3`.
- Version chỉ đặt ở `[workspace.package]` trong `Cargo.toml`. Menu, `rustcast --version` và `Info.plist` đều lấy từ đó.
- `scripts/icon.py` vẽ icon chỉ bằng thư viện chuẩn Python và tự ghi `.icns`, vì `iconutil` báo
  `Failed to generate ICNS` trong sandbox.
- `--measure-show [n]` đo từ lúc gọi hàm mà hotkey gọi đến khi (a) khung hình đã gửi cho window server và (b) macOS
  báo cửa sổ đang hiện. Không tính thời gian từ lúc nhấn phím đến khi Carbon gọi app,
  và không tính icon (nạp sau khung hình đầu). Thêm `--stay` để app ở lại sau khi đo, dùng đo RAM sau khi đã mở cửa sổ.
- `--snapshot <thư mục>` chỉ có trong bản debug: chạy cửa sổ thật qua 6 bước và lưu ảnh của chính nó.
