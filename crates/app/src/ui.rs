//! Builds the window and draws launcher state into it.

use crate::style::{color, menu_bar_image, rect, styled, theme};
use crate::views::{
    Panel, ResultCell, ResultTable, RootView, HEIGHT, PADDING, ROW, SEARCH, VISIBLE_ROWS, WIDTH,
};
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject, Sel};
use objc2::{sel, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAccessibility, NSColor, NSEvent, NSFloatingWindowLevel, NSFocusRingType, NSFont, NSImage, NSMenu,
    NSMenuItem, NSScreen, NSScrollView, NSScrollerStyle, NSStatusBar, NSStatusItem, NSTableColumn,
    NSTableViewStyle, NSTextAlignment, NSTextField, NSTextView, NSVariableStatusItemLength,
    NSWindowAnimationBehavior, NSWindowCollectionBehavior,
};
use objc2_foundation::{ns_string, NSIndexSet, NSPoint, NSRange, NSRect, NSSize, NSString};
use rustcast_core::launcher::{Launcher, Screen};
use std::cell::RefCell;

const TEXT: f64 = 15.0;

/// Text shown in place of the list, and whether it is an error.
pub type Notice = (String, bool);

pub struct Window {
    pub panel: Retained<Panel>,
    pub root: Retained<RootView>,
    pub field: Retained<NSTextField>,
    table: Retained<ResultTable>,
    scroll: Retained<NSScrollView>,
    message: Retained<NSTextField>,
}

impl Window {
    /// The caller connects the delegates.
    pub fn new(
        mtm: MainThreadMarker,
        panel: Retained<Panel>,
        root: Retained<RootView>,
        target: &AnyObject,
    ) -> Self {
        // SAFETY: this code owns the panel, so closing must not release it too.
        unsafe { panel.setReleasedWhenClosed(false) };
        panel.setOpaque(false);
        panel.setBackgroundColor(Some(&NSColor::clearColor()));
        panel.setHasShadow(true);
        panel.setLevel(NSFloatingWindowLevel);
        panel.setHidesOnDeactivate(false);
        panel.setAnimationBehavior(NSWindowAnimationBehavior::None);
        panel.setCollectionBehavior(
            NSWindowCollectionBehavior::CanJoinAllSpaces
                | NSWindowCollectionBehavior::FullScreenAuxiliary,
        );
        panel.setTitle(ns_string!("rustCast"));

        let field = NSTextField::new(mtm);
        field.setBezeled(false);
        field.setDrawsBackground(false);
        // The root view draws a stronger ring around the whole search box.
        field.setFocusRingType(NSFocusRingType::None);
        field.setFont(Some(&NSFont::systemFontOfSize(TEXT)));
        field.setUsesSingleLineMode(true);
        field.setAccessibilityLabel(Some(ns_string!("Tìm ứng dụng")));
        field.setFrame(rect(44.0, 18.0, WIDTH - 66.0, 20.0));
        root.addSubview(&field);

        let table = ResultTable::new(mtm);
        table.setHeaderView(None);
        table.setStyle(NSTableViewStyle::Plain);
        table.setIntercellSpacing(NSSize::new(0.0, 0.0));
        table.setRowHeight(ROW);
        table.setBackgroundColor(&NSColor::clearColor());
        table.setAccessibilityLabel(Some(ns_string!("Ứng dụng")));
        let column =
            NSTableColumn::initWithIdentifier(NSTableColumn::alloc(mtm), ns_string!("result"));
        column.setWidth(WIDTH);
        table.addTableColumn(&column);
        // SAFETY: the application object lives until the process ends and
        // implements both methods.
        unsafe {
            table.setTarget(Some(target));
            table.setAction(Some(sel!(clickRow:)));
            table.setDoubleAction(Some(sel!(openRow:)));
        }
        let scroll = NSScrollView::new(mtm);
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setScrollerStyle(NSScrollerStyle::Overlay);
        scroll.setAutohidesScrollers(true);
        scroll.setFrame(rect(0.0, SEARCH + 1.0 + PADDING, WIDTH, ROW * VISIBLE_ROWS as f64));
        scroll.setDocumentView(Some(&table));
        root.addSubview(&scroll);

        let message = NSTextField::wrappingLabelWithString(ns_string!(""), mtm);
        message.setSelectable(false);
        message.setAlignment(NSTextAlignment::Center);
        message.setFont(Some(&NSFont::systemFontOfSize(14.0)));
        message.setFrame(rect(40.0, SEARCH + 110.0, WIDTH - 80.0, 90.0));
        root.addSubview(&message);

        panel.setContentView(Some(&root));
        panel.setInitialFirstResponder(Some(&field));
        Window { panel, root, field, table, scroll, message }
    }

    /// Centred, with the top edge in the upper part of the screen that has the
    /// mouse pointer.
    pub fn place(&self, mtm: MainThreadMarker) {
        let mouse = NSEvent::mouseLocation();
        let pointed = NSScreen::screens(mtm).iter().find(|screen| holds(screen.frame(), mouse));
        // `mainScreen` is the one with the keyboard focus, often another one.
        let Some(screen) = pointed.or_else(|| NSScreen::mainScreen(mtm)) else { return };
        let area = screen.visibleFrame();
        let x = area.origin.x + (area.size.width - WIDTH) / 2.0;
        let gap = (area.size.height * 0.16).min((area.size.height - HEIGHT).max(0.0));
        let y = area.origin.y + area.size.height - gap - HEIGHT;
        self.panel.setFrameOrigin(NSPoint::new(x.round(), y.round()));
    }

    /// Recolours what does not read the theme while drawing.
    pub fn apply_theme(&self) {
        self.field.setTextColor(Some(&color(theme().text)));
        self.root.setNeedsDisplay(true);
    }

    /// `problem` takes the place of the usual placeholder, `hint`.
    pub fn set_field(&self, text: &str, hint: &str, problem: Option<&str>) {
        let (placeholder, ink) = match problem {
            Some(problem) => (problem, theme().danger_text),
            None => (hint, theme().muted_text),
        };
        // A placeholder changed while there is text stays stale once it shows.
        self.field.setStringValue(ns_string!(""));
        self.field.setPlaceholderAttributedString(Some(&styled(placeholder, TEXT, ink)));
        self.field.setStringValue(&NSString::from_str(text));
        if let Some(editor) = self.field.currentEditor() {
            let end = text.encode_utf16().count();
            editor.setSelectedRange(NSRange::new(end, 0));
        }
    }

    pub fn focus_field(&self) {
        self.panel.makeFirstResponder(Some(&self.field));
        let editor = self.field.currentEditor();
        if let Some(editor) = editor.and_then(|e| e.downcast::<NSTextView>().ok()) {
            editor.setInsertionPointColor(Some(&color(theme().focus)));
        }
    }

    /// Redraws the list, or `notice` in its place.
    pub fn show_results(&self, launcher: &RefCell<Launcher>, notice: Option<Notice>) {
        // The table asks its data source for rows, which borrows the launcher,
        // so no mutable borrow may be alive here.
        self.table.reloadData();
        let state = launcher.borrow();
        let message = notice.or_else(|| message(state.screen(), state.query()));
        self.message.setHidden(message.is_none());
        self.scroll.setHidden(message.is_some());
        if let Some((message, is_error)) = message {
            let ink = if is_error { theme().danger_text } else { theme().muted_text };
            self.message.setTextColor(Some(&color(ink)));
            self.message.setStringValue(&NSString::from_str(&message));
        }
        drop(state);
        self.show_selection(launcher);
    }

    pub fn show_selection(&self, launcher: &RefCell<Launcher>) {
        let Some(row) = launcher.borrow().selected() else { return };
        self.table.selectRowIndexes_byExtendingSelection(&NSIndexSet::indexSetWithIndex(row), false);
        self.table.scrollRowToVisible(row as isize);
    }

    /// Fills in an icon that arrived after its row was drawn.
    pub fn show_icon(&self, row: usize, icon: &NSImage) {
        let view = self.table.viewAtColumn_row_makeIfNecessary(0, row as isize, false);
        if let Some(cell) = view.and_then(|view| view.downcast::<ResultCell>().ok()) {
            cell.set_icon(Some(icon));
        }
    }
}

/// Whether the pointer is on the screen with this frame. The pointer's `y`
/// runs from just above the bottom edge up to and including the top edge, so
/// that a point on a shared edge belongs to one screen only.
fn holds(frame: NSRect, point: NSPoint) -> bool {
    let (x, y) = (point.x - frame.origin.x, point.y - frame.origin.y);
    x >= 0.0 && x < frame.size.width && y > 0.0 && y <= frame.size.height
}

/// What to say when there are no rows.
fn message(screen: Screen, query: &str) -> Option<Notice> {
    match screen {
        Screen::Rows => None,
        Screen::Loading => Some(("Đang quét ứng dụng…".into(), false)),
        Screen::Empty if query.trim().is_empty() => {
            Some(("Chưa tìm thấy ứng dụng nào".into(), false))
        }
        Screen::Empty => Some((format!("Không có kết quả cho “{}”", query.trim()), false)),
        Screen::Error(message) => Some((message.into(), true)),
    }
}

/// The menu bar icon and its menu.
pub struct StatusMenu {
    _item: Retained<NSStatusItem>,
    open: Retained<NSMenuItem>,
    hotkey_problem: Retained<NSMenuItem>,
    themes: Vec<Retained<NSMenuItem>>,
    update: Retained<NSMenuItem>,
}

const CHECK_UPDATE: &str = "Kiểm tra bản mới";

pub const THEMES: [(&str, &str); 3] =
    [("system", "Hệ thống"), ("light", "Sáng"), ("dark", "Tối")];

impl StatusMenu {
    pub fn new(mtm: MainThreadMarker, target: &AnyObject) -> Self {
        let entry = |title: &str, action: Option<Sel>| {
            // SAFETY: every action used below is a method of `target` taking
            // one object, and `target` lives until the process ends.
            unsafe {
                let item = NSMenuItem::initWithTitle_action_keyEquivalent(
                    NSMenuItem::alloc(mtm),
                    &NSString::from_str(title),
                    action,
                    ns_string!(""),
                );
                item.setTarget(Some(target));
                item
            }
        };
        let open = entry("Mở rustCast", Some(sel!(openFromMenu:)));
        let hotkey_problem = entry("", Some(sel!(retryHotKey:)));
        hotkey_problem.setHidden(true);

        let theme_menu = NSMenu::new(mtm);
        let themes: Vec<_> = THEMES
            .iter()
            .enumerate()
            .map(|(i, (_, name))| {
                let item = entry(name, Some(sel!(pickTheme:)));
                item.setTag(i as isize);
                theme_menu.addItem(&item);
                item
            })
            .collect();
        let theme = entry("Giao diện", None);
        theme.setSubmenu(Some(&theme_menu));

        let menu = NSMenu::new(mtm);
        menu.addItem(&open);
        menu.addItem(&hotkey_problem);
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        menu.addItem(&entry("Đổi phím tắt…", Some(sel!(changeHotKey:))));
        menu.addItem(&theme);
        menu.addItem(&entry("Tải lại ứng dụng", Some(sel!(reloadApps:))));
        menu.addItem(&NSMenuItem::separatorItem(mtm));
        // Without an action macOS shows it greyed out, as plain information.
        menu.addItem(&entry(crate::VERSION, None));
        let update = entry(CHECK_UPDATE, Some(sel!(checkUpdate:)));
        update.setHidden(crate::REPOSITORY.is_empty());
        menu.addItem(&update);
        menu.addItem(&entry("Thoát", Some(sel!(quit:))));

        let item = NSStatusBar::systemStatusBar().statusItemWithLength(NSVariableStatusItemLength);
        if let Some(button) = item.button(mtm) {
            button.setImage(Some(&menu_bar_image()));
            button.setAccessibilityLabel(Some(ns_string!("rustCast")));
        }
        item.setMenu(Some(&menu));
        StatusMenu { _item: item, open, hotkey_problem, themes, update }
    }

    pub fn set_checking(&self, checking: bool) {
        let title = if checking { "Đang kiểm tra bản mới…" } else { CHECK_UPDATE };
        self.update.setTitle(&NSString::from_str(title));
    }

    pub fn set_theme(&self, index: usize) {
        for (i, item) in self.themes.iter().enumerate() {
            item.setState(isize::from(i == index));
        }
    }

    pub fn set_hotkey(&self, shortcut: &str, problem: Option<&str>) {
        let title = match problem {
            None => format!("Mở rustCast ({shortcut})"),
            Some(_) => "Mở rustCast".into(),
        };
        self.open.setTitle(&NSString::from_str(&title));
        self.hotkey_problem.setHidden(problem.is_none());
        if let Some(problem) = problem {
            self.hotkey_problem.setTitle(&NSString::from_str(&format!("{problem} - Thử lại")));
        }
    }
}

/// Kept separate so that the delegate types are checked in one place.
pub fn connect<T>(window: &Window, app: &T)
where
    T: objc2::Message
        + objc2_app_kit::NSTextFieldDelegate
        + objc2_app_kit::NSTableViewDataSource
        + objc2_app_kit::NSTableViewDelegate
        + objc2_app_kit::NSWindowDelegate,
{
    window.panel.setDelegate(Some(ProtocolObject::from_ref(app)));
    // SAFETY: these are weak references to an object that lives until the
    // process ends.
    unsafe {
        window.field.setDelegate(Some(ProtocolObject::from_ref(app)));
        window.table.setDataSource(Some(ProtocolObject::from_ref(app)));
        window.table.setDelegate(Some(ProtocolObject::from_ref(app)));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_point_is_on_exactly_one_of_two_adjacent_screens() {
        let primary = rect(0.0, 0.0, 1440.0, 900.0);
        // One to the left and one above.
        let others = [rect(-1920.0, -100.0, 1920.0, 1080.0), rect(0.0, 900.0, 1440.0, 900.0)];
        for (x, y, expected) in [
            (0.0, 900.0, [true, false, false]),
            (1439.5, 1.0, [true, false, false]),
            (-0.5, 500.0, [false, true, false]),
            (700.0, 900.5, [false, false, true]),
            (5000.0, 5.0, [false, false, false]),
        ] {
            let point = NSPoint::new(x, y);
            let found = [primary, others[0], others[1]].map(|frame| holds(frame, point));
            assert_eq!(found, expected, "{x}, {y}");
        }
    }

    #[test]
    fn every_screen_without_rows_has_a_message() {
        let info = |text: &str| Some((text.to_string(), false));
        assert_eq!(message(Screen::Rows, ""), None);
        assert_eq!(message(Screen::Loading, ""), info("Đang quét ứng dụng…"));
        assert_eq!(message(Screen::Empty, " xyz"), info("Không có kết quả cho “xyz”"));
        assert_eq!(message(Screen::Empty, " "), info("Chưa tìm thấy ứng dụng nào"));
        assert_eq!(message(Screen::Error("hỏng"), ""), Some(("hỏng".into(), true)));
    }
}
