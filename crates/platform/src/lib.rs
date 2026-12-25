//! macOS system APIs for rustCast. Together with the `app` crate, the only
//! place that talks to Cocoa and Carbon. Error text is shown to the user.

pub mod appearance;
pub mod apps;
pub mod hotkey;
pub mod update;

use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlatformError {
    /// None of the application folders could be read.
    NoAppFolder(String),
    AppMissing(String),
    LaunchFailed(String),
    /// Another application owns this shortcut.
    HotKeyTaken(String),
    /// Any other Carbon failure, with its status code.
    HotKeyFailed(i32),
    /// The key alone, or with Shift, is needed for typing.
    ShortcutNeedsModifier,
    /// Other applications use this combination for their own commands.
    ShortcutReserved(String),
    UpdateCheckFailed(String),
    /// A key rustCast has no name for.
    ShortcutUnsupported,
}

impl fmt::Display for PlatformError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlatformError::NoAppFolder(reason) => {
                write!(f, "Không đọc được thư mục ứng dụng: {reason}")
            }
            PlatformError::AppMissing(path) => write!(f, "Không còn ứng dụng tại {path}"),
            PlatformError::LaunchFailed(path) => write!(f, "macOS không mở được {path}"),
            PlatformError::HotKeyTaken(shortcut) => {
                write!(f, "{shortcut} đang được ứng dụng khác sử dụng")
            }
            PlatformError::HotKeyFailed(status) => {
                write!(f, "Không đăng ký được phím tắt (mã lỗi {status})")
            }
            PlatformError::ShortcutNeedsModifier => {
                write!(f, "Phím tắt cần có ⌃, ⌥ hoặc ⌘, hoặc là một phím F")
            }
            PlatformError::ShortcutReserved(shortcut) => {
                write!(f, "{shortcut} thường là lệnh của ứng dụng khác, hãy thêm ⌃ hoặc ⌥")
            }
            PlatformError::UpdateCheckFailed(reason) => {
                write!(f, "Không kiểm tra được bản mới: {reason}")
            }
            PlatformError::ShortcutUnsupported => write!(f, "Không dùng được phím này"),
        }
    }
}

impl std::error::Error for PlatformError {}

pub type Result<T> = std::result::Result<T, PlatformError>;
