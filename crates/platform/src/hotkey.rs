//! A system-wide shortcut through Carbon, which needs no privacy permission.

use crate::{PlatformError, Result};
use objc2::MainThreadMarker;
use objc2_app_kit::NSEventModifierFlags;
use std::ffi::c_void;
use std::fmt;
use std::ptr::{self, NonNull};
use std::str::FromStr;

type OsStatus = i32;
const NO_ERR: OsStatus = 0;
const EVENT_HOT_KEY_EXISTS: OsStatus = -9878;

#[repr(C)]
#[derive(Clone, Copy)]
struct EventTypeSpec {
    class: u32,
    kind: u32,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct EventHotKeyId {
    signature: u32,
    id: u32,
}

const HOT_KEY_PRESSED: EventTypeSpec =
    EventTypeSpec { class: u32::from_be_bytes(*b"keyb"), kind: 5 };
const OWN_ID: EventHotKeyId = EventHotKeyId { signature: u32::from_be_bytes(*b"rCst"), id: 1 };
/// Fail if the key is taken instead of sharing it with its owner.
const EXCLUSIVE: u32 = 1;

type Handler = extern "C-unwind" fn(*mut c_void, *mut c_void, *mut c_void) -> OsStatus;

#[link(name = "Carbon", kind = "framework")]
extern "C" {
    fn GetApplicationEventTarget() -> *mut c_void;
    fn InstallEventHandler(
        target: *mut c_void,
        handler: Handler,
        type_count: usize,
        types: *const EventTypeSpec,
        user_data: *mut c_void,
        out: *mut *mut c_void,
    ) -> OsStatus;
    fn RemoveEventHandler(handler: *mut c_void) -> OsStatus;
    fn RegisterEventHotKey(
        key_code: u32,
        modifiers: u32,
        id: EventHotKeyId,
        target: *mut c_void,
        options: u32,
        out: *mut *mut c_void,
    ) -> OsStatus;
    fn UnregisterEventHotKey(hot_key: *mut c_void) -> OsStatus;
}

/// The modifiers in the order macOS shows them, with their Carbon flags.
const MODIFIERS: [(char, NSEventModifierFlags, u32); 4] = [
    ('⌃', NSEventModifierFlags::Control, 1 << 12),
    ('⌥', NSEventModifierFlags::Option, 1 << 11),
    ('⇧', NSEventModifierFlags::Shift, 1 << 9),
    ('⌘', NSEventModifierFlags::Command, 1 << 8),
];

/// Virtual key codes and their names. A code is a position on the keyboard;
/// the names are those of the US layout.
#[rustfmt::skip]
const KEYS: &[(u16, &str)] = &[
    (0, "A"), (11, "B"), (8, "C"), (2, "D"), (14, "E"), (3, "F"), (5, "G"), (4, "H"), (34, "I"),
    (38, "J"), (40, "K"), (37, "L"), (46, "M"), (45, "N"), (31, "O"), (35, "P"), (12, "Q"),
    (15, "R"), (1, "S"), (17, "T"), (32, "U"), (9, "V"), (13, "W"), (7, "X"), (16, "Y"), (6, "Z"),
    (29, "0"), (18, "1"), (19, "2"), (20, "3"), (21, "4"), (23, "5"), (22, "6"), (26, "7"),
    (28, "8"), (25, "9"),
    (50, "`"), (27, "-"), (24, "="), (33, "["), (30, "]"), (42, "\\"), (41, ";"), (39, "'"),
    (43, ","), (47, "."), (44, "/"),
    (SPACE, "Space"), (36, "Return"), (48, "Tab"), (51, "Delete"),
    (123, "←"), (124, "→"), (125, "↓"), (126, "↑"),
    (115, "Home"), (119, "End"), (116, "PageUp"), (121, "PageDown"),
    (122, "F1"), (120, "F2"), (99, "F3"), (118, "F4"), (96, "F5"), (97, "F6"), (98, "F7"),
    (100, "F8"), (101, "F9"), (109, "F10"), (103, "F11"), (111, "F12"), (105, "F13"),
    (107, "F14"), (113, "F15"), (106, "F16"), (64, "F17"), (79, "F18"), (80, "F19"), (90, "F20"),
];
const SPACE: u16 = 49;

/// A key with its modifiers, known to be usable system-wide. Its text form
/// can be parsed again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shortcut {
    key_code: u16,
    name: &'static str,
    /// Carbon flags.
    modifiers: u32,
}

impl Shortcut {
    /// Refuses combinations that would take a key away from typing or from
    /// the usual commands of other applications.
    pub fn new(key_code: u16, flags: NSEventModifierFlags) -> Result<Self> {
        let &(_, name) = KEYS
            .iter()
            .find(|(code, _)| *code == key_code)
            .ok_or(PlatformError::ShortcutUnsupported)?;
        let modifiers =
            MODIFIERS.iter().filter(|m| flags.contains(m.1)).fold(0, |all, m| all | m.2);
        let shortcut = Shortcut { key_code, name, modifiers };
        let is_function_key = name.len() > 1 && name.starts_with('F');
        let free = NSEventModifierFlags::Control | NSEventModifierFlags::Option;
        if is_function_key || flags.intersects(free) {
            Ok(shortcut)
        } else if !flags.contains(NSEventModifierFlags::Command) {
            Err(PlatformError::ShortcutNeedsModifier)
        } else if key_code == SPACE {
            Ok(shortcut)
        } else {
            Err(PlatformError::ShortcutReserved(shortcut.to_string()))
        }
    }
}

impl Default for Shortcut {
    /// Option+Space.
    fn default() -> Self {
        Shortcut { key_code: SPACE, name: "Space", modifiers: 1 << 11 }
    }
}

impl fmt::Display for Shortcut {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for (symbol, _, carbon) in MODIFIERS {
            if self.modifiers & carbon != 0 {
                write!(f, "{symbol}")?;
            }
        }
        f.write_str(self.name)
    }
}

impl FromStr for Shortcut {
    type Err = PlatformError;

    fn from_str(text: &str) -> Result<Self> {
        let mut flags = NSEventModifierFlags::empty();
        let mut name = text;
        for (symbol, flag, _) in MODIFIERS {
            if let Some(rest) = name.strip_prefix(symbol) {
                flags |= flag;
                name = rest;
            }
        }
        let key = KEYS.iter().find(|(_, n)| *n == name);
        let &(key_code, _) = key.ok_or(PlatformError::ShortcutUnsupported)?;
        Shortcut::new(key_code, flags)
    }
}

type Callback = Box<dyn Fn()>;

/// A registered shortcut; dropping it gives the shortcut back.
pub struct HotKey {
    hot_key: *mut c_void,
    handler: *mut c_void,
    callback: NonNull<Callback>,
}

extern "C-unwind" fn pressed(
    _next: *mut c_void,
    _event: *mut c_void,
    user_data: *mut c_void,
) -> OsStatus {
    // SAFETY: `user_data` is the callback leaked by `HotKey::register`. It is
    // freed only after this handler is removed, on this same main thread.
    let callback = unsafe { &*user_data.cast::<Callback>() };
    callback();
    NO_ERR
}

impl HotKey {
    /// Calls `callback` on the main thread each time the shortcut is pressed,
    /// while the application's event loop runs. The callback must not drop the
    /// returned value.
    pub fn register(
        shortcut: Shortcut,
        _main_thread: MainThreadMarker,
        callback: impl Fn() + 'static,
    ) -> Result<Self> {
        let callback: NonNull<Callback> =
            NonNull::from(Box::leak(Box::new(Box::new(callback) as Callback)));
        // From here on `Drop` cleans up, including on the error paths.
        let mut this = HotKey { hot_key: ptr::null_mut(), handler: ptr::null_mut(), callback };
        // SAFETY: on the main thread, as Carbon requires. The out pointers and
        // the type list are valid for the call, and `callback` outlives the
        // handler (see `Drop`).
        let status = unsafe {
            InstallEventHandler(
                GetApplicationEventTarget(),
                pressed,
                1,
                &HOT_KEY_PRESSED,
                callback.as_ptr().cast(),
                &mut this.handler,
            )
        };
        if status != NO_ERR {
            return Err(PlatformError::HotKeyFailed(status));
        }
        // SAFETY: as above.
        let status = unsafe {
            RegisterEventHotKey(
                shortcut.key_code.into(),
                shortcut.modifiers,
                OWN_ID,
                GetApplicationEventTarget(),
                EXCLUSIVE,
                &mut this.hot_key,
            )
        };
        match status {
            NO_ERR => Ok(this),
            EVENT_HOT_KEY_EXISTS => Err(PlatformError::HotKeyTaken(shortcut.to_string())),
            other => Err(PlatformError::HotKeyFailed(other)),
        }
    }
}

impl Drop for HotKey {
    fn drop(&mut self) {
        // SAFETY: the raw pointers keep this type off other threads, so this is
        // the main thread. Each reference is null or owned by this value, and
        // the callback is freed last, when nothing can call it any more.
        unsafe {
            if !self.hot_key.is_null() {
                UnregisterEventHotKey(self.hot_key);
            }
            if !self.handler.is_null() {
                RemoveEventHandler(self.handler);
            }
            drop(Box::from_raw(self.callback.as_ptr()));
        }
    }
}
