//! Debug builds only, `--snapshot <folder>`: drives the real window through
//! its main screens and saves each one as a PNG. Draws only rustCast's own
//! view, runs no action, and prints the state behind each picture.

use crate::app::App;
use crate::measure::{after, print, quit};
use objc2::rc::Retained;
use objc2::sel;
use objc2_app_kit::{NSBitmapImageFileType, NSEventModifierFlags};
use objc2_foundation::NSDictionary;
use std::path::{Path, PathBuf};
use std::time::Duration;

type Scene = (&'static str, fn(&App));

const SCENES: &[Scene] = &[
    ("light-all", |app| {
        app.set_theme(1);
        app.show();
    }),
    ("light-search", |app| {
        app.type_text("ca");
        app.command(sel!(moveDown:));
    }),
    ("light-empty", |app| app.type_text("zzqqzz")),
    ("dark-cleared", |app| {
        app.set_theme(2);
        app.command(sel!(cancelOperation:));
    }),
    ("dark-scrolled", |app| {
        app.command(sel!(scrollPageDown:));
        app.command(sel!(scrollPageDown:));
    }),
    ("dark-recording", App::start_recording),
    ("dark-refused", |app| app.press(1, NSEventModifierFlags::empty())),
    // Escape keeps the shortcut and closes the window.
    ("dark-hidden", |app| app.press(53, NSEventModifierFlags::empty())),
];

pub fn start(folder: PathBuf) {
    after(Duration::from_millis(200), move |app| step(app, folder, 0));
}

fn step(app: &App, folder: PathBuf, index: usize) {
    let Some((name, act)) = SCENES.get(index) else {
        print(app);
        quit();
        return;
    };
    act(app);
    after(Duration::from_millis(250), move |app| {
        println!("{name}: {}", app.summary());
        if let Err(error) = save(app, &folder.join(format!("{name}.png"))) {
            eprintln!("{name}: {error}");
        }
        step(app, folder, index + 1);
    });
}

fn save(app: &App, path: &Path) -> Result<(), String> {
    let view = app.root();
    let bounds = view.bounds();
    let bitmap = view.bitmapImageRepForCachingDisplayInRect(bounds).ok_or("no bitmap")?;
    view.cacheDisplayInRect_toBitmapImageRep(bounds, &bitmap);
    // SAFETY: an empty property dictionary is valid for every format.
    let png: Option<Retained<_>> = unsafe {
        bitmap.representationUsingType_properties(NSBitmapImageFileType::PNG, &NSDictionary::new())
    };
    std::fs::write(path, png.ok_or("no PNG data")?.to_vec()).map_err(|e| e.to_string())
}
