//! Design tokens from docs/SPEC.md and WCAG 2 contrast measurement.

use std::fmt;

/// An opaque sRGB colour stored as `0xRRGGBB`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    /// Red, green and blue, each from 0 to 1.
    pub fn rgb(self) -> [f64; 3] {
        [16, 8, 0].map(|shift| f64::from((self.0 >> shift) & 0xFF) / 255.0)
    }

    /// WCAG relative luminance, from 0 (black) to 1 (white).
    pub fn luminance(self) -> f64 {
        let [r, g, b] = self.rgb().map(|c| {
            if c <= 0.04045 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        });
        0.2126 * r + 0.7152 * g + 0.0722 * b
    }

    /// WCAG contrast ratio, from 1 to 21, in either argument order.
    pub fn contrast(self, other: Color) -> f64 {
        let (a, b) = (self.luminance(), other.luminance());
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "#{:06X}", self.0)
    }
}

/// `focus`, `action` and `danger` are for rings, icons and fills. For small
/// text use the matching `*_text` token, and for a label on top of a fill use
/// the matching `on_*` token: those are the ones that reach 4.5:1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Theme {
    pub background: Color,
    pub card: Color,
    /// Fill of the selected row; always paired with a `focus` bar so that
    /// selection does not depend on colour alone.
    pub selection_bg: Color,
    pub text: Color,
    pub muted_text: Color,
    /// Decorative separator only; it is too faint to be the sole cue for a control.
    pub border: Color,
    pub focus: Color,
    pub action: Color,
    pub danger: Color,
    pub focus_text: Color,
    pub action_text: Color,
    pub danger_text: Color,
    pub on_focus: Color,
    pub on_action: Color,
    pub on_danger: Color,
}

pub const LIGHT: Theme = Theme {
    background: Color(0xF0FDFA),
    card: Color(0xFFFFFF),
    selection_bg: Color(0xD5F7F0),
    text: Color(0x134E4A),
    muted_text: Color(0x475569),
    border: Color(0x99F6E4),
    focus: Color(0x0D9488),
    action: Color(0xEA580C),
    danger: Color(0xDC2626),
    focus_text: Color(0x0F766E),
    action_text: Color(0xC2410C),
    danger_text: Color(0xDC2626),
    on_focus: Color(0x0B1615),
    on_action: Color(0x0B1615),
    on_danger: Color(0xFFFFFF),
};

pub const DARK: Theme = Theme {
    background: Color(0x0B1615),
    card: Color(0x11211F),
    selection_bg: Color(0x1B3A36),
    text: Color(0xE6FFFA),
    muted_text: Color(0x94B8B3),
    border: Color(0x24433F),
    focus: Color(0x2DD4BF),
    action: Color(0xFB923C),
    danger: Color(0xF87171),
    focus_text: Color(0x2DD4BF),
    action_text: Color(0xFB923C),
    danger_text: Color(0xF87171),
    on_focus: Color(0x0B1615),
    on_action: Color(0x0B1615),
    on_danger: Color(0x0B1615),
};
