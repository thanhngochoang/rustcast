use objc2_app_kit::NSEventModifierFlags as Flags;
use rustcast_platform::hotkey::Shortcut;
use rustcast_platform::PlatformError;

const S: u16 = 1;
const SPACE: u16 = 49;
const ESCAPE: u16 = 53;
const F5: u16 = 96;

#[test]
fn the_default_shortcut_is_option_space() {
    assert_eq!(Shortcut::default().to_string(), "⌥Space");
    assert_eq!(Shortcut::new(SPACE, Flags::Option), Ok(Shortcut::default()));
}

#[test]
fn a_shortcut_reads_back_from_its_own_text() {
    let all = Flags::Control | Flags::Option | Flags::Shift | Flags::Command;
    for (key, flags, text) in [
        (S, all, "⌃⌥⇧⌘S"),
        (SPACE, Flags::Command, "⌘Space"),
        (F5, Flags::Function, "F5"),
        (126, Flags::Control, "⌃↑"),
    ] {
        let shortcut = Shortcut::new(key, flags).unwrap();
        assert_eq!(shortcut.to_string(), text);
        assert_eq!(text.parse(), Ok(shortcut));
    }
}

#[test]
fn keys_needed_for_typing_and_for_other_apps_are_refused() {
    // Caps Lock and the like do not count as modifiers.
    for flags in [Flags::empty(), Flags::Shift, Flags::CapsLock] {
        assert_eq!(Shortcut::new(S, flags), Err(PlatformError::ShortcutNeedsModifier));
    }
    for flags in [Flags::Command, Flags::Command | Flags::Shift] {
        assert!(matches!(Shortcut::new(S, flags), Err(PlatformError::ShortcutReserved(_))));
    }
    assert_eq!(Shortcut::new(ESCAPE, Flags::Option), Err(PlatformError::ShortcutUnsupported));
}

#[test]
fn damaged_text_is_not_a_shortcut() {
    for text in ["", "⌥", "S", "⌘C", "⌥Nope", "⌥⌥S", "Space⌥"] {
        assert!(text.parse::<Shortcut>().is_err(), "{text}");
    }
}
