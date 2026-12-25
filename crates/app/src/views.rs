//! Custom AppKit views. They draw from `style::theme()` and hold no app state.

use crate::style::{color, draw_selection, rect, stroke_magnifier, theme};
use objc2::rc::Retained;
use objc2::{define_class, msg_send, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSBackingStoreType, NSBezierPath, NSEvent, NSEventType, NSFont, NSImage, NSImageView, NSLineBreakMode,
    NSPanel, NSTableRowView, NSTableView, NSTextField, NSUserInterfaceItemIdentification, NSView,
    NSWindowStyleMask,
};
use objc2_foundation::{ns_string, NSRect, NSString};

pub const WIDTH: f64 = 600.0;
/// Height of the search area.
pub const SEARCH: f64 = 56.0;
pub const ROW: f64 = 36.0;
pub const VISIBLE_ROWS: usize = 9;
/// Space above and below the rows.
pub const PADDING: f64 = 6.0;
pub const HEIGHT: f64 = SEARCH + 1.0 + 2.0 * PADDING + ROW * VISIBLE_ROWS as f64;
/// Side of an application icon.
pub const ICON: f64 = 24.0;
const RADIUS: f64 = 10.0;

/// Returns whether it used the event.
type KeyHandler = Box<dyn Fn(&NSEvent) -> bool>;

pub struct PanelKeys {
    /// Sees every key press before the input method and the search field.
    pub key_down: KeyHandler,
    /// Sees key equivalents, which AppKit offers before the key press itself.
    pub key_equivalent: KeyHandler,
}

define_class!(
    // SAFETY: NSPanel may be subclassed and this type does not implement Drop.
    #[unsafe(super = NSPanel)]
    #[thread_kind = MainThreadOnly]
    #[ivars = PanelKeys]
    #[name = "RustCastPanel"]
    pub struct Panel;

    impl Panel {
        /// Borderless windows refuse the keyboard unless told otherwise.
        #[unsafe(method(canBecomeKeyWindow))]
        fn can_become_key(&self) -> bool {
            true
        }

        #[unsafe(method(performKeyEquivalent:))]
        fn perform_key_equivalent(&self, event: &NSEvent) -> bool {
            // SAFETY: the superclass has this method with this signature.
            (self.ivars().key_equivalent)(event)
                || unsafe { msg_send![super(self), performKeyEquivalent: event] }
        }

        #[unsafe(method(sendEvent:))]
        fn send_event(&self, event: &NSEvent) {
            if event.r#type() == NSEventType::KeyDown && (self.ivars().key_down)(event) {
                return;
            }
            // SAFETY: the superclass has this method with this signature.
            unsafe { msg_send![super(self), sendEvent: event] }
        }
    }
);

impl Panel {
    pub fn new(mtm: MainThreadMarker, keys: PanelKeys) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(keys);
        // Not activating leaves the previous app in front, so that it gets the
        // keyboard back as soon as the panel closes.
        let style = NSWindowStyleMask::Borderless | NSWindowStyleMask::NonactivatingPanel;
        // SAFETY: the designated initializer, called with valid arguments.
        unsafe {
            msg_send![
                super(this),
                initWithContentRect: rect(0.0, 0.0, WIDTH, HEIGHT),
                styleMask: style,
                backing: NSBackingStoreType::Buffered,
                defer: true,
            ]
        }
    }
}

define_class!(
    // SAFETY: NSView may be subclassed and this type does not implement Drop.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Box<dyn Fn()>]
    #[name = "RustCastRootView"]
    pub struct RootView;

    impl RootView {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }

        #[unsafe(method(viewDidChangeEffectiveAppearance))]
        fn appearance_changed(&self) {
            (self.ivars())();
        }

        /// The frame, separator and search box; everything else is a subview.
        #[unsafe(method(drawRect:))]
        fn draw(&self, _dirty: NSRect) {
            let t = theme();
            let outline = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                rect(0.5, 0.5, WIDTH - 1.0, HEIGHT - 1.0),
                RADIUS,
                RADIUS,
            );
            color(t.card).setFill();
            outline.fill();

            color(t.border).setFill();
            NSBezierPath::fillRect(rect(0.0, SEARCH, WIDTH, 1.0));

            // The search field always has the keyboard while the panel is open.
            let field = NSBezierPath::bezierPathWithRoundedRect_xRadius_yRadius(
                rect(12.0, 11.0, WIDTH - 24.0, 34.0),
                6.0,
                6.0,
            );
            color(t.background).setFill();
            field.fill();
            color(t.focus).setStroke();
            field.setLineWidth(2.0);
            field.stroke();
            stroke_magnifier(22.0, 20.0);

            color(t.border).setStroke();
            outline.setLineWidth(1.0);
            outline.stroke();
        }
    }
);

impl RootView {
    pub fn new(mtm: MainThreadMarker, on_appearance_change: Box<dyn Fn()>) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(on_appearance_change);
        // SAFETY: the designated initializer, called with a valid frame.
        unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, WIDTH, HEIGHT)] }
    }
}

define_class!(
    // SAFETY: NSTableView may be subclassed and this type does not implement Drop.
    #[unsafe(super = NSTableView)]
    #[thread_kind = MainThreadOnly]
    #[name = "RustCastResultTable"]
    /// A table that is clicked but never takes the keyboard from the search field.
    pub struct ResultTable;

    impl ResultTable {
        #[unsafe(method(acceptsFirstResponder))]
        fn accepts_first_responder(&self) -> bool {
            false
        }
    }
);

impl ResultTable {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: the designated initializer, called with a valid frame.
        unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 0.0, 0.0)] }
    }
}

define_class!(
    // SAFETY: NSTableRowView may be subclassed and this type does not implement Drop.
    #[unsafe(super = NSTableRowView)]
    #[thread_kind = MainThreadOnly]
    #[name = "RustCastResultRow"]
    pub struct ResultRow;

    impl ResultRow {
        #[unsafe(method(drawSelectionInRect:))]
        fn draw_selection(&self, _dirty: NSRect) {
            let size = self.bounds().size;
            draw_selection(rect(8.0, 1.0, size.width - 16.0, size.height - 2.0));
        }
    }
);

impl ResultRow {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let this = Self::alloc(mtm).set_ivars(());
        // SAFETY: the designated initializer, called with a valid frame.
        unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, 0.0, 0.0)] }
    }
}

pub struct CellViews {
    icon: Retained<NSImageView>,
    title: Retained<NSTextField>,
}

define_class!(
    // SAFETY: NSView may be subclassed and this type does not implement Drop.
    #[unsafe(super = NSView)]
    #[thread_kind = MainThreadOnly]
    #[ivars = CellViews]
    #[name = "RustCastResultCell"]
    /// Icon and title.
    pub struct ResultCell;

    impl ResultCell {
        #[unsafe(method(isFlipped))]
        fn is_flipped(&self) -> bool {
            true
        }
    }
);

impl ResultCell {
    pub fn new(mtm: MainThreadMarker) -> Retained<Self> {
        let title = label(mtm);
        title.setFont(Some(&NSFont::systemFontOfSize(14.0)));
        title.setFrame(rect(54.0, 9.0, WIDTH - 74.0, 19.0));
        let icon = NSImageView::new(mtm);
        icon.setFrame(rect(20.0, (ROW - ICON) / 2.0, ICON, ICON));
        let this = Self::alloc(mtm).set_ivars(CellViews { icon, title });
        // SAFETY: the designated initializer, called with a valid frame.
        let this: Retained<Self> =
            unsafe { msg_send![super(this), initWithFrame: rect(0.0, 0.0, WIDTH, ROW)] };
        this.addSubview(&this.ivars().icon);
        this.addSubview(&this.ivars().title);
        this.setIdentifier(Some(ns_string!("result")));
        this
    }

    pub fn show(&self, icon: Option<&NSImage>, title: &str) {
        self.set_icon(icon);
        let label = &self.ivars().title;
        label.setTextColor(Some(&color(theme().text)));
        label.setStringValue(&NSString::from_str(title));
    }

    pub fn set_icon(&self, icon: Option<&NSImage>) {
        self.ivars().icon.setImage(icon);
    }
}

/// A single-line label that shortens long text.
fn label(mtm: MainThreadMarker) -> Retained<NSTextField> {
    let label = NSTextField::labelWithString(ns_string!(""), mtm);
    label.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    label
}
