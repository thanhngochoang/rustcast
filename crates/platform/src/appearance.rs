//! Light or dark.

use objc2_app_kit::{NSAppearance, NSAppearanceNameAqua, NSAppearanceNameDarkAqua};
use objc2_foundation::NSArray;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Appearance {
    Light,
    Dark,
}

impl Appearance {
    pub fn of(appearance: &NSAppearance) -> Self {
        // SAFETY: immutable string constants that AppKit always defines.
        let (light, dark) = unsafe { (NSAppearanceNameAqua, NSAppearanceNameDarkAqua) };
        let names = NSArray::from_slice(&[light, dark]);
        match appearance.bestMatchFromAppearancesWithNames(&names) {
            Some(name) if *name == *dark => Appearance::Dark,
            _ => Appearance::Light,
        }
    }
}
