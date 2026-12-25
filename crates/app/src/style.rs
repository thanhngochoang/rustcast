//! Colours, fonts and original line art, drawn with the tokens of `core::theme`.

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::AnyThread;
use objc2_app_kit::{
    NSBezierPath, NSColor, NSFont, NSFontAttributeName, NSForegroundColorAttributeName,
    NSImage, NSLineCapStyle,
};
use objc2_foundation::{
    ns_string, NSAttributedString, NSDictionary, NSPoint, NSRect, NSSize, NSString,
};
use rustcast_core::theme::{Color, Theme, LIGHT};
use std::cell::Cell;

thread_local! {
    static THEME: Cell<Theme> = const { Cell::new(LIGHT) };
}

/// The theme every view draws with.
pub fn theme() -> Theme {
    THEME.get()
}

pub fn set_theme(theme: Theme) {
    THEME.set(theme);
}

pub fn color(token: Color) -> Retained<NSColor> {
    let [r, g, b] = token.rgb();
    NSColor::colorWithSRGBRed_green_blue_alpha(r, g, b, 1.0)
}

pub fn rect(x: f64, y: f64, width: f64, height: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(width, height))
}

pub fn styled(text: &str, size: f64, token: Color) -> Retained<NSAttributedString> {
    // SAFETY: immutable constants that AppKit always defines.
    let keys = unsafe { [NSFontAttributeName, NSForegroundColorAttributeName] };
    let (font, color) = (NSFont::systemFontOfSize(size), color(token));
    let values: [&AnyObject; 2] = [&font, &color];
    let attributes = NSDictionary::from_slices(&keys, &values);
    // SAFETY: the values have the types that these two keys require.
    unsafe {
        NSAttributedString::initWithString_attributes(
            NSAttributedString::alloc(),
            &NSString::from_str(text),
            Some(&attributes),
        )
    }
}

/// The fill and side bar that mark a selected row, so that selection is
/// visible by shape as well as by colour. For flipped views.
pub fn draw_selection(bounds: NSRect) {
    color(theme().selection_bg).setFill();
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bounds, 4.0, 4.0).fill();
    color(theme().focus).setFill();
    let bar = rect(bounds.origin.x, bounds.origin.y + 6.0, 3.0, bounds.size.height - 12.0);
    NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(bar, 1.5, 1.5).fill();
}

/// Strokes a 16-point magnifier with its top left corner at `x`, `y` of a
/// flipped view, in the current stroke colour.
pub fn stroke_magnifier(x: f64, y: f64) {
    let path = NSBezierPath::bezierPathWithOvalInRect(rect(x + 2.0, y + 2.0, 9.0, 9.0));
    path.setLineWidth(1.5);
    path.setLineCapStyle(NSLineCapStyle::Round);
    path.moveToPoint(NSPoint::new(x + 9.8, y + 9.8));
    path.lineToPoint(NSPoint::new(x + 14.0, y + 14.0));
    path.stroke();
}

/// A square image that takes its colour from where it is shown.
fn template(side: f64, draw: impl Fn() + 'static) -> Retained<NSImage> {
    let handler = RcBlock::new(move |_: NSRect| {
        NSColor::blackColor().set();
        draw();
        Bool::YES
    });
    let image =
        NSImage::imageWithSize_flipped_drawingHandler(NSSize::new(side, side), true, &handler);
    image.setTemplate(true);
    image
}

/// The rustCast mark: an upright bar and a quarter disc, an abstract "r".
/// `scripts/icon.py` draws the same shape for the application icon.
pub fn menu_bar_image() -> Retained<NSImage> {
    let image = template(18.0, || {
        NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(rect(4.0, 3.0, 3.5, 12.0), 0.8, 0.8)
            .fill();
        // Straight edges on the left and top, the arc facing down and right.
        let corner = NSPoint::new(9.0, 3.0);
        let disc = NSBezierPath::bezierPath();
        disc.moveToPoint(corner);
        disc.appendBezierPathWithArcWithCenter_radius_startAngle_endAngle(corner, 6.0, 0.0, 90.0);
        disc.closePath();
        disc.fill();
    });
    image.setAccessibilityDescription(Some(ns_string!("rustCast")));
    image
}
