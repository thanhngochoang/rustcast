//! The application object: receives every event and connects the launcher
//! state, the window, the system and the stored data.

use crate::icons::Icons;
use crate::measure::Measurement;
use crate::style::set_theme;
use crate::ui::{connect, Notice, StatusMenu, Window, THEMES};
use crate::views::{Panel, PanelKeys, ResultCell, ResultRow, RootView, VISIBLE_ROWS};
use crate::{catalog, measure};
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, NSObject, NSObjectProtocol, Sel};
use objc2::{define_class, msg_send, sel, DefinedClass, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSAppearanceNameAqua, NSAppearanceNameDarkAqua,
    NSApplication, NSApplicationDelegate, NSControl, NSControlTextEditingDelegate, NSEvent,
    NSEventModifierFlags, NSMenuItem, NSTableColumn, NSTableRowView, NSTableView,
    NSTableViewDataSource, NSTableViewDelegate, NSTextFieldDelegate, NSTextView, NSView,
    NSWindowDelegate, NSWindowOcclusionState,
};
use objc2_foundation::{ns_string, NSInteger, NSNotification};
use rustcast_core::launcher::{Escape, Launcher};
use rustcast_core::storage::Storage;
use rustcast_core::theme::{DARK, LIGHT};
use rustcast_core::version::{is_newer, release_tag};
use rustcast_platform::appearance::Appearance;
use rustcast_platform::apps::{self, InstalledApp};
use rustcast_platform::hotkey::{HotKey, Shortcut};
use rustcast_platform::update;
use std::cell::{Cell, OnceCell, RefCell};
use std::collections::HashMap;
use std::io;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

const PAGE: isize = VISIBLE_ROWS as isize;
const ESCAPE_KEY: u16 = 53;
const DELETE_KEY: u16 = 51;

thread_local! {
    static APP: OnceCell<Retained<App>> = const { OnceCell::new() };
}

/// Runs `f` with the application object. Does nothing during start-up or off
/// the main thread, so callbacks need no other check.
pub fn with_app(f: impl FnOnce(&App)) {
    if let Some(app) = APP.with(|app| app.get().cloned()) {
        f(&app);
    }
}

/// What to do once the applications are loaded.
#[derive(Debug, Clone, Default)]
pub struct Options {
    /// Show the window this many times, then print the timings and quit.
    pub measure_show: Option<usize>,
    /// Keep running, hidden, after measuring instead of quitting.
    pub stay: bool,
    /// Draw the main screens into this folder and quit.
    #[cfg(debug_assertions)]
    pub snapshot: Option<std::path::PathBuf>,
}

impl Options {
    /// Whether to do without a window server.
    pub fn offscreen(&self) -> bool {
        #[cfg(debug_assertions)]
        return self.snapshot.is_some();
        #[cfg(not(debug_assertions))]
        false
    }
}

pub struct State {
    pub options: Options,
    launcher: RefCell<Launcher>,
    window: OnceCell<Window>,
    menu: OnceCell<StatusMenu>,
    hotkey: RefCell<Option<HotKey>>,
    /// The chosen shortcut, whether or not it could be registered.
    shortcut: Cell<Shortcut>,
    /// The window is waiting for a new shortcut. Nothing is registered then,
    /// so that the current shortcut can be pressed like any other.
    recording: Cell<bool>,
    /// A check for updates is on its way.
    checking: Cell<bool>,
    /// `None` if the stored data could not be read; then nothing is saved.
    storage: RefCell<Option<Storage>>,
    /// Shown in the empty search field: data is not being saved.
    storage_problem: RefCell<Option<String>>,
    /// Whether the window was ever shown. Until then the list stays empty, so
    /// that an idle rustCast has drawn no row and loaded no icon.
    opened: Cell<bool>,
    icons: RefCell<Icons>,
    pub measurement: RefCell<Measurement>,
}

define_class!(
    // SAFETY: NSObject has no subclassing requirements and this type does not
    // implement Drop.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = State]
    #[name = "RustCastApp"]
    pub struct App;

    // SAFETY: NSObjectProtocol has no safety requirements.
    unsafe impl NSObjectProtocol for App {}

    // SAFETY: the method signatures match the protocol.
    unsafe impl NSApplicationDelegate for App {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn did_finish_launching(&self, _notification: &NSNotification) {
            self.start();
        }

        /// Opening the app again from Finder shows the window.
        #[unsafe(method(applicationShouldHandleReopen:hasVisibleWindows:))]
        fn should_handle_reopen(&self, _app: &NSApplication, _visible: bool) -> bool {
            self.show();
            false
        }

        #[unsafe(method(applicationWillTerminate:))]
        fn will_terminate(&self, _notification: &NSNotification) {
            self.ivars().hotkey.take();
        }
    }

    // SAFETY: the method signatures match the protocol.
    unsafe impl NSWindowDelegate for App {
        #[unsafe(method(windowDidResignKey:))]
        fn did_resign_key(&self, _notification: &NSNotification) {
            self.hide();
        }

        #[unsafe(method(windowDidChangeOcclusionState:))]
        fn did_change_occlusion(&self, _notification: &NSNotification) {
            if self.window().panel.occlusionState().contains(NSWindowOcclusionState::Visible) {
                self.ivars().measurement.borrow_mut().visible();
            }
        }
    }

    // SAFETY: the method signatures match the protocol.
    unsafe impl NSControlTextEditingDelegate for App {
        #[unsafe(method(controlTextDidChange:))]
        fn text_did_change(&self, _notification: &NSNotification) {
            let query = self.window().field.stringValue().to_string();
            self.launcher().borrow_mut().set_query(&query, now());
            self.render(None);
        }

        /// Keys arrive here only after the input method is done with them, so
        /// Return and the arrows keep working while composing text.
        #[unsafe(method(control:textView:doCommandBySelector:))]
        fn do_command(&self, _control: &NSControl, _view: &NSTextView, command: Sel) -> bool {
            self.command(command)
        }
    }

    // SAFETY: the protocol adds only optional methods.
    unsafe impl NSTextFieldDelegate for App {}

    // SAFETY: the method signatures match the protocol.
    unsafe impl NSTableViewDataSource for App {
        #[unsafe(method(numberOfRowsInTableView:))]
        fn number_of_rows(&self, _table: &NSTableView) -> NSInteger {
            let rows = if self.ivars().opened.get() { self.launcher().borrow().len() } else { 0 };
            rows as NSInteger
        }
    }

    // SAFETY: the method signatures match the protocol.
    unsafe impl NSTableViewDelegate for App {
        #[unsafe(method_id(tableView:viewForTableColumn:row:))]
        fn cell(
            &self,
            table: &NSTableView,
            _column: Option<&NSTableColumn>,
            row: NSInteger,
        ) -> Option<Retained<NSView>> {
            usize::try_from(row).ok().and_then(|row| self.cell_for(table, row))
        }

        #[unsafe(method_id(tableView:rowViewForRow:))]
        fn row_view(&self, _table: &NSTableView, _row: NSInteger) -> Option<Retained<NSTableRowView>> {
            Some(ResultRow::new(self.mtm()).into_super())
        }
    }

    impl App {
        #[unsafe(method(clickRow:))]
        fn click_row(&self, sender: &NSTableView) {
            if let Ok(row) = usize::try_from(sender.clickedRow()) {
                self.launcher().borrow_mut().select(row);
            }
            // Also restores the highlight when the click hit no row.
            self.window().show_selection(self.launcher());
        }

        #[unsafe(method(openRow:))]
        fn open_row(&self, sender: &NSTableView) {
            if sender.clickedRow() >= 0 {
                self.open();
            }
        }

        #[unsafe(method(openFromMenu:))]
        fn open_from_menu(&self, _sender: Option<&AnyObject>) {
            self.show();
        }

        #[unsafe(method(pickTheme:))]
        fn pick_theme(&self, sender: &NSMenuItem) {
            let index = sender.tag() as usize;
            if let Some((key, _)) = THEMES.get(index) {
                self.set_theme(index);
                self.save(|storage| storage.set_theme(key));
            }
        }

        #[unsafe(method(reloadApps:))]
        fn reload_apps(&self, _sender: Option<&AnyObject>) {
            scan_in_background();
        }

        #[unsafe(method(retryHotKey:))]
        fn retry_hotkey(&self, _sender: Option<&AnyObject>) {
            self.register_hotkey();
        }

        #[unsafe(method(changeHotKey:))]
        fn change_hotkey(&self, _sender: Option<&AnyObject>) {
            self.start_recording();
        }

        #[unsafe(method(checkUpdate:))]
        fn check_update(&self, _sender: Option<&AnyObject>) {
            self.start_update_check();
        }

        #[unsafe(method(quit:))]
        fn quit(&self, _sender: Option<&AnyObject>) {
            NSApplication::sharedApplication(self.mtm()).terminate(None);
        }
    }
);

/// Creates the application object and makes it the delegate of `NSApp`.
pub fn install(mtm: MainThreadMarker, options: Options) {
    let state = State {
        options,
        launcher: RefCell::new(Launcher::new()),
        window: OnceCell::new(),
        menu: OnceCell::new(),
        hotkey: RefCell::new(None),
        shortcut: Cell::default(),
        recording: Cell::new(false),
        checking: Cell::new(false),
        storage: RefCell::new(None),
        storage_problem: RefCell::new(None),
        opened: Cell::new(false),
        icons: RefCell::default(),
        measurement: RefCell::default(),
    };
    let this = App::alloc(mtm).set_ivars(state);
    // SAFETY: the designated initializer of NSObject.
    let app: Retained<App> = unsafe { msg_send![super(this), init] };
    NSApplication::sharedApplication(mtm)
        .setDelegate(Some(objc2::runtime::ProtocolObject::from_ref(&*app)));
    // Keeps the object alive until the process ends; delegates are weak.
    let first = APP.with(|slot| slot.set(app).is_ok());
    assert!(first, "installed once");
}

#[derive(Debug, PartialEq, Eq)]
enum Update {
    Newer,
    Current,
    /// None yet, or none with a version number.
    NoRelease,
}

/// What the link to the latest release of `repository` means for this version.
fn update_in(link: &str, repository: &str) -> Update {
    let tag = release_tag(link, repository);
    match tag.and_then(|tag| is_newer(tag, env!("CARGO_PKG_VERSION"))) {
        Some(true) => Update::Newer,
        Some(false) => Update::Current,
        None => Update::NoRelease,
    }
}

/// The modifiers that tell shortcuts apart; not Caps Lock, for example.
fn modifiers() -> NSEventModifierFlags {
    NSEventModifierFlags::Command
        | NSEventModifierFlags::Shift
        | NSEventModifierFlags::Option
        | NSEventModifierFlags::Control
}

/// Unix time in seconds.
fn now() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64)
}

fn open_storage() -> io::Result<Storage> {
    let home = std::env::home_dir().ok_or_else(|| io::Error::other("no home folder"))?;
    Storage::open(home.join("Library/Application Support/rustCast"))
}

fn scan_in_background() {
    std::thread::spawn(|| {
        let found = apps::scan(&apps::standard_roots()).map_err(|e| e.to_string());
        DispatchQueue::main().exec_async(move || with_app(|app| app.apps_loaded(found)));
    });
}

impl App {
    fn window(&self) -> &Window {
        self.ivars().window.get().expect("the window is created at start-up")
    }

    fn launcher(&self) -> &RefCell<Launcher> {
        &self.ivars().launcher
    }

    /// Runs once, when the system reports that launching finished.
    pub fn start(&self) {
        let (mtm, state) = (self.mtm(), self.ivars());
        if state.window.get().is_some() {
            return;
        }
        match open_storage() {
            Ok(storage) => *state.storage.borrow_mut() = Some(storage),
            Err(error) => self.storage_failed(&error),
        }

        let ask = |handle: fn(&App, &NSEvent) -> bool| {
            Box::new(move |event: &NSEvent| {
                let mut handled = false;
                with_app(|app| handled = handle(app, event));
                handled
            })
        };
        let panel = Panel::new(
            mtm,
            PanelKeys { key_down: ask(App::record), key_equivalent: ask(App::key_equivalent) },
        );
        let root = RootView::new(mtm, Box::new(|| with_app(App::appearance_changed)));
        let window = Window::new(mtm, panel, root, self);
        connect(&window, self);
        let _ = state.window.set(window);
        // AppKit ends the process if the menu bar is used without a window server.
        if !state.options.offscreen() {
            let _ = state.menu.set(StatusMenu::new(mtm, self));
        }

        let saved = state.storage.borrow().as_ref().and_then(Storage::theme);
        let index = THEMES.iter().position(|(key, _)| Some(*key) == saved.as_deref()).unwrap_or(0);
        self.set_theme(index);
        let saved = state.storage.borrow().as_ref().and_then(Storage::shortcut);
        if let Some(saved) = saved {
            match saved.parse() {
                Ok(shortcut) => state.shortcut.set(shortcut),
                Err(error) => eprintln!("rustcast: shortcut {saved:?}: {error}"),
            }
        }
        self.register_hotkey();
        scan_in_background();
    }

    fn apps_loaded(&self, found: Result<Vec<InstalledApp>, String>) {
        self.ivars().icons.borrow_mut().clear();
        {
            let storage = self.ivars().storage.borrow();
            let unused = HashMap::new();
            let usage = storage.as_ref().map_or(&unused, Storage::usage);
            self.launcher().borrow_mut().set_apps(found.map(catalog::items), usage, now());
        }
        self.render(None);
        if let Some(rounds) = self.ivars().options.measure_show {
            measure::start(rounds);
        }
        #[cfg(debug_assertions)]
        if let Some(folder) = &self.ivars().options.snapshot {
            crate::snapshot::start(folder.clone());
        }
    }

    fn register_hotkey(&self) {
        // Give up the old registration first, or it would conflict with itself.
        self.ivars().hotkey.take();
        let shortcut = self.ivars().shortcut.get();
        let result = HotKey::register(shortcut, self.mtm(), || with_app(App::toggle));
        let problem = result.as_ref().err().map(ToString::to_string);
        if let Some(problem) = &problem {
            eprintln!("rustcast: {problem}");
        }
        if let Some(menu) = self.ivars().menu.get() {
            menu.set_hotkey(&shortcut.to_string(), problem.as_deref());
        }
        *self.ivars().hotkey.borrow_mut() = result.ok();
    }

    // --- Changing the shortcut ---

    /// Asks for a new shortcut in the window. Hiding the window cancels.
    pub fn start_recording(&self) {
        self.ivars().hotkey.take();
        self.ivars().recording.set(true);
        self.launcher().borrow_mut().set_query("", now());
        self.show();
        self.show_query();
    }

    /// Uses a key press while recording; otherwise leaves it alone.
    fn record(&self, event: &NSEvent) -> bool {
        if !self.ivars().recording.get() {
            return false;
        }
        if event.isARepeat() {
            return true;
        }
        let (key, flags) = (event.keyCode(), event.modifierFlags() & modifiers());
        let shortcut = match key {
            ESCAPE_KEY if flags.is_empty() => {
                self.hide();
                return true;
            }
            DELETE_KEY if flags.is_empty() => Ok(Shortcut::default()),
            _ => Shortcut::new(key, flags),
        };
        let notice = match shortcut.and_then(|shortcut| self.use_shortcut(shortcut)) {
            Ok(()) => {
                // Also shows a failure to save.
                self.show_query();
                (format!("Đã đổi phím mở rustCast thành {}", self.ivars().shortcut.get()), false)
            }
            Err(error) => {
                let current = self.ivars().shortcut.get();
                (format!("{error}.\nNhấn tổ hợp khác, hoặc Esc để giữ {current}."), true)
            }
        };
        self.render(Some(notice));
        true
    }

    /// Changes nothing if the shortcut cannot be registered.
    fn use_shortcut(&self, shortcut: Shortcut) -> rustcast_platform::Result<()> {
        let hotkey = HotKey::register(shortcut, self.mtm(), || with_app(App::toggle))?;
        let state = self.ivars();
        *state.hotkey.borrow_mut() = Some(hotkey);
        state.shortcut.set(shortcut);
        state.recording.set(false);
        if let Some(menu) = state.menu.get() {
            menu.set_hotkey(&shortcut.to_string(), None);
        }
        self.save(|storage| storage.set_shortcut(&shortcut.to_string()));
        Ok(())
    }

    // --- Updates ---

    /// Only ever runs when the user asks: rustCast uses no network by itself.
    fn start_update_check(&self) {
        if self.ivars().checking.replace(true) {
            return;
        }
        if let Some(menu) = self.ivars().menu.get() {
            menu.set_checking(true);
        }
        std::thread::spawn(|| {
            let found = update::latest_release(crate::REPOSITORY).map_err(|e| e.to_string());
            DispatchQueue::main().exec_async(move || with_app(|app| app.update_checked(found)));
        });
    }

    /// Opens the page of a newer release; says so in the window if there is none.
    fn update_checked(&self, found: Result<String, String>) {
        self.ivars().checking.set(false);
        if let Some(menu) = self.ivars().menu.get() {
            menu.set_checking(false);
        }
        let notice = match found.map(|link| (update_in(&link, crate::REPOSITORY), link)) {
            Err(error) => (error, true),
            Ok((Update::Newer, link)) => match update::open_page(&link) {
                Ok(()) => return,
                Err(error) => (error.to_string(), true),
            },
            Ok((Update::Current, _)) => {
                (format!("Bạn đang dùng bản mới nhất ({}).", crate::VERSION), false)
            }
            Ok((Update::NoRelease, _)) => ("Chưa có bản phát hành nào.".into(), false),
        };
        self.show();
        self.render(Some(notice));
    }

    // --- Window ---

    pub fn toggle(&self) {
        if self.window().panel.isVisible() {
            self.hide();
        } else {
            self.show();
        }
    }

    pub fn show(&self) {
        let started = Instant::now();
        let window = self.window();
        if !self.ivars().opened.replace(true) {
            self.render(None);
        }
        if !window.panel.isVisible() {
            window.place(self.mtm());
        }
        self.ivars().measurement.borrow_mut().begin(started);
        window.panel.makeKeyAndOrderFront(None);
        window.focus_field();
        let options = &self.ivars().options;
        if options.measure_show.is_some() || options.offscreen() {
            window.panel.displayIfNeeded();
            measure::flush_to_screen();
            self.ivars().measurement.borrow_mut().drawn();
        }
    }

    /// Hides the window and prepares it, off screen, for the next time.
    pub fn hide(&self) {
        if self.ivars().recording.replace(false) {
            self.register_hotkey();
        }
        let window = self.window();
        if !window.panel.isVisible() {
            return;
        }
        window.panel.orderOut(None);
        self.launcher().borrow_mut().set_query("", now());
        self.show_query();
    }

    /// Shows the matches, or `notice` until the next input.
    fn render(&self, notice: Option<Notice>) {
        if self.ivars().opened.get() {
            self.ivars().icons.borrow_mut().forget_wanted();
            let notice = notice.or_else(|| self.ivars().recording.get().then(|| self.prompt()));
            self.window().show_results(self.launcher(), notice);
        }
    }

    /// What to do while recording.
    fn prompt(&self) -> Notice {
        let (current, default) = (self.ivars().shortcut.get(), Shortcut::default());
        let text = format!(
            "Nhấn tổ hợp phím mới để mở rustCast.\nHiện tại: {current}\n\n\
             Esc: giữ nguyên  ·  ⌫: về mặc định {default}"
        );
        (text, false)
    }

    pub fn set_theme(&self, index: usize) {
        // SAFETY: immutable constants that AppKit always defines.
        let name = unsafe {
            match THEMES[index].0 {
                "light" => Some(NSAppearanceNameAqua),
                "dark" => Some(NSAppearanceNameDarkAqua),
                _ => None,
            }
        };
        let appearance = name.and_then(NSAppearance::appearanceNamed);
        self.window().panel.setAppearance(appearance.as_deref());
        if let Some(menu) = self.ivars().menu.get() {
            menu.set_theme(index);
        }
        self.appearance_changed();
    }

    /// Follows the window, which follows the system unless a theme was picked.
    fn appearance_changed(&self) {
        let Some(window) = self.ivars().window.get() else { return };
        set_theme(match Appearance::of(&window.panel.effectiveAppearance()) {
            Appearance::Light => LIGHT,
            Appearance::Dark => DARK,
        });
        window.apply_theme();
        self.show_query();
    }

    fn cell_for(&self, table: &NSTableView, row: usize) -> Option<Retained<NSView>> {
        let launcher = self.launcher().borrow();
        let item = launcher.item(row)?;
        // SAFETY: no owner is passed; the view is only ever a `ResultCell`.
        let reused = unsafe { table.makeViewWithIdentifier_owner(ns_string!("result"), None) };
        let cell = reused
            .and_then(|view| view.downcast::<ResultCell>().ok())
            .unwrap_or_else(|| ResultCell::new(self.mtm()));
        let icon = self.ivars().icons.borrow_mut().get(&item.path);
        cell.show(icon.as_deref(), &item.title);
        Some(cell.into_super())
    }

    /// Loads one requested icon and puts it in its row.
    pub fn load_icon(&self) {
        let Some((path, icon)) = self.ivars().icons.borrow_mut().load_next() else { return };
        let row = {
            let launcher = self.launcher().borrow();
            (0..launcher.len()).find(|row| launcher.item(*row).is_some_and(|i| i.path == path))
        };
        if let Some(row) = row {
            self.window().show_icon(row, &icon);
        }
    }

    // --- Input ---

    /// Editing commands from the search field; false lets the field handle it.
    pub fn command(&self, command: Sel) -> bool {
        if command == sel!(moveDown:) {
            self.move_by(1);
        } else if command == sel!(moveUp:) {
            self.move_by(-1);
        } else if command == sel!(scrollPageDown:) {
            self.move_by(PAGE);
        } else if command == sel!(scrollPageUp:) {
            self.move_by(-PAGE);
        } else if command == sel!(insertNewline:) {
            self.open();
        } else if command == sel!(insertTab:) || command == sel!(insertBacktab:) {
            // There is nowhere else for the keyboard to go.
        } else if command == sel!(cancelOperation:) {
            self.escape();
        } else {
            return false;
        }
        true
    }

    fn key_equivalent(&self, event: &NSEvent) -> bool {
        if self.record(event) {
            return true;
        }
        if event.modifierFlags() & modifiers() != NSEventModifierFlags::Command {
            return false;
        }
        let characters = event.charactersIgnoringModifiers().map(|c| c.to_string());
        let key = characters.and_then(|c| c.chars().next());
        key.is_some_and(|key| self.command_key(key.to_ascii_lowercase()))
    }

    /// ⌘R, and the usual editing shortcuts. Those normally come from an Edit
    /// menu, which a menu bar agent does not have.
    fn command_key(&self, key: char) -> bool {
        if key == 'r' {
            self.reveal();
            return true;
        }
        let Some(editor) = self.window().field.currentEditor() else { return false };
        let command = match key {
            'a' => sel!(selectAll:),
            'c' => sel!(copy:),
            'v' => sel!(pasteAsPlainText:),
            'x' => sel!(cut:),
            'z' => {
                if let Some(undo) = editor.undoManager().filter(|u| u.canUndo()) {
                    undo.undo();
                }
                return true;
            }
            _ => return false,
        };
        // SAFETY: all four are standard methods that take an optional sender.
        unsafe { editor.tryToPerform_with(command, None) }
    }

    fn move_by(&self, step: isize) {
        self.launcher().borrow_mut().move_by(step);
        self.window().show_selection(self.launcher());
    }

    fn escape(&self) {
        let outcome = self.launcher().borrow_mut().escape(now());
        match outcome {
            Escape::Hide => self.hide(),
            Escape::ClearedQuery => self.show_query(),
        }
    }

    /// Puts the launcher's query into the field and redraws.
    fn show_query(&self) {
        let query = self.launcher().borrow().query().to_string();
        let hint = if self.ivars().recording.get() { "Đổi phím tắt" } else { "Tìm ứng dụng" };
        self.window().set_field(&query, hint, self.ivars().storage_problem.borrow().as_deref());
        self.render(None);
    }

    // --- Actions ---

    /// Opens the selected application, counts the use and hides the window.
    fn open(&self) {
        let Some(item) = self.launcher().borrow().current().cloned() else { return };
        if let Err(error) = apps::launch_app(&item.path) {
            self.render(Some((error.to_string(), true)));
            return;
        }
        self.save(|storage| storage.record_use(&item.id, now()));
        if let Some(storage) = &*self.ivars().storage.borrow() {
            self.launcher().borrow_mut().set_usage(storage.usage());
        }
        self.hide();
    }

    fn reveal(&self) {
        let Some(item) = self.launcher().borrow().current().cloned() else { return };
        match apps::reveal_in_finder(&item.path) {
            Ok(()) => self.hide(),
            Err(error) => self.render(Some((error.to_string(), true))),
        }
    }

    /// A failure to save is shown but stops nothing.
    fn save(&self, write: impl FnOnce(&mut Storage) -> io::Result<()>) {
        let mut storage = self.ivars().storage.borrow_mut();
        let Some(storage) = storage.as_mut() else { return };
        match write(storage) {
            Ok(()) => *self.ivars().storage_problem.borrow_mut() = None,
            Err(error) => self.storage_failed(&error),
        }
    }

    fn storage_failed(&self, error: &io::Error) {
        eprintln!("rustcast: storage: {error}");
        *self.ivars().storage_problem.borrow_mut() = Some(format!("Không lưu được dữ liệu: {error}"));
    }

    /// Types `text` as the user would; for `--snapshot`.
    #[cfg(debug_assertions)]
    pub fn type_text(&self, text: &str) {
        self.window().field.setStringValue(&objc2_foundation::NSString::from_str(text));
        let _: () =
            // SAFETY: calls the method above, which ignores the notification.
            unsafe { msg_send![self, controlTextDidChange: &*NSNotification::notificationWithName_object(ns_string!("typed"), None)] };
    }

    /// Presses a key in the window as the user would; for `--snapshot`.
    #[cfg(debug_assertions)]
    pub fn press(&self, key_code: u16, flags: NSEventModifierFlags) {
        let event = NSEvent::keyEventWithType_location_modifierFlags_timestamp_windowNumber_context_characters_charactersIgnoringModifiers_isARepeat_keyCode(
            objc2_app_kit::NSEventType::KeyDown,
            objc2_foundation::NSPoint::new(0.0, 0.0),
            flags,
            0.0,
            self.window().panel.windowNumber(),
            None,
            ns_string!("s"),
            ns_string!("s"),
            false,
            key_code,
        );
        self.window().panel.sendEvent(&event.expect("a valid key event"));
    }

    #[cfg(debug_assertions)]
    pub fn root(&self) -> &RootView {
        &self.window().root
    }

    #[cfg(debug_assertions)]
    pub fn summary(&self) -> String {
        let launcher = self.launcher().borrow();
        format!(
            "rows={} screen={:?} current={:?} field={:?} visible={} hotkey={} recording={}",
            launcher.len(),
            launcher.screen(),
            launcher.current().map(|i| &i.title),
            self.window().field.stringValue().to_string(),
            self.window().panel.isVisible(),
            self.ivars().hotkey.borrow().is_some(),
            self.ivars().recording.get(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_link_is_compared_with_this_version() {
        let repository = "https://github.com/a/b";
        let of = |path: &str| update_in(&format!("{repository}{path}"), repository);
        assert_eq!(of("/releases/tag/v999.0.0"), Update::Newer);
        assert_eq!(of(concat!("/releases/tag/v", env!("CARGO_PKG_VERSION"))), Update::Current);
        assert_eq!(of("/releases"), Update::NoRelease);
        assert_eq!(update_in("", repository), Update::NoRelease);
    }
}
