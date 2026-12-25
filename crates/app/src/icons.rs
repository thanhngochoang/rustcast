//! Application icons: loaded only for rows on screen, one per pass of the
//! event loop.

use crate::app::with_app;
use crate::views::ICON;
use dispatch2::DispatchQueue;
use objc2::rc::Retained;
use objc2_app_kit::{NSImage, NSWorkspace};
use objc2_foundation::{NSSize, NSString};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

const MAX_CACHED: usize = 64;

#[derive(Default)]
pub struct Icons {
    cache: HashMap<PathBuf, Retained<NSImage>>,
    wanted: Vec<PathBuf>,
}

impl Icons {
    /// The icon if it is ready. If not, it is loaded soon and handed to
    /// `App::icon_loaded`, so that neither the window nor typing waits for it.
    pub fn get(&mut self, path: &Path) -> Option<Retained<NSImage>> {
        let icon = self.cache.get(path).cloned();
        if icon.is_none() && !self.wanted.iter().any(|wanted| wanted == path) {
            self.wanted.push(path.to_path_buf());
            if self.wanted.len() == 1 {
                load_soon();
            }
        }
        icon
    }

    /// Drops requests for rows that are about to be replaced.
    pub fn forget_wanted(&mut self) {
        self.wanted.clear();
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Loads the first wanted icon.
    pub fn load_next(&mut self) -> Option<(PathBuf, Retained<NSImage>)> {
        if self.wanted.is_empty() {
            return None;
        }
        let path = self.wanted.remove(0);
        if !self.wanted.is_empty() {
            load_soon();
        }
        let icon = load(&path);
        if self.cache.len() >= MAX_CACHED {
            self.cache.clear();
        }
        self.cache.insert(path.clone(), icon.clone());
        Some((path, icon))
    }
}

fn load_soon() {
    DispatchQueue::main().exec_async(|| with_app(|app| app.load_icon()));
}

/// The image is resolution independent; at this size AppKit only ever draws,
/// and keeps, the small version of it.
fn load(path: &Path) -> Retained<NSImage> {
    let path = NSString::from_str(&path.to_string_lossy());
    let icon = NSWorkspace::sharedWorkspace().iconForFile(&path);
    icon.setSize(NSSize::new(ICON, ICON));
    icon
}
