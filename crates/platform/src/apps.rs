//! Finding, launching and revealing applications.

use crate::{PlatformError, Result};
use objc2::rc::{autoreleasepool, Retained};
use objc2::runtime::AnyObject;
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};

const OWN_BUNDLE_ID: &str = "dev.rustcast.app";
const OWN_FILE_NAME: &str = "rustCast.app";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledApp {
    /// The app's actual bundle name (not localized by system/app language).
    pub name: String,
    /// Other bundle names worth searching for (e.g. `CFBundleDisplayName` / `CFBundleName`).
    pub other_names: Vec<String>,
    pub bundle_id: Option<String>,
    pub path: PathBuf,
}

/// A folder to scan, optionally with its direct subfolders.
#[derive(Debug, Clone)]
pub struct Root {
    pub path: PathBuf,
    pub subfolders: bool,
}

pub fn standard_roots() -> Vec<Root> {
    let root = |path: &str, subfolders| Root { path: path.into(), subfolders };
    let mut roots = vec![
        root("/Applications", true),
        root("/System/Applications", false),
        root("/System/Applications/Utilities", false),
    ];
    if let Some(home) = std::env::home_dir() {
        roots.push(Root { path: home.join("Applications"), subfolders: false });
    }
    roots
}

/// Lists the applications in `roots`, by path within each folder. Reads the
/// disk, so call it off the main thread. Unreadable folders are skipped; it is
/// an error only when no root can be read.
pub fn scan(roots: &[Root]) -> Result<Vec<InstalledApp>> {
    let mut paths = Vec::new();
    let mut failure = None;
    let mut readable = false;
    for root in roots {
        match app_paths(root) {
            Ok(found) => {
                readable = true;
                paths.extend(found);
            }
            Err(error) => failure = Some(format!("{}: {error}", root.path.display())),
        }
    }
    if let (false, Some(reason)) = (readable, failure) {
        return Err(PlatformError::NoAppFolder(reason));
    }
    let mut seen = HashSet::new();
    paths.retain(|path| seen.insert(path.canonicalize().unwrap_or_else(|_| path.clone())));
    Ok(paths.into_iter().filter_map(|path| autoreleasepool(|_| read_app(path))).collect())
}

fn app_paths(root: &Root) -> std::io::Result<Vec<PathBuf>> {
    let mut found = Vec::new();
    for path in sorted_entries(&root.path)? {
        if is_app(&path) {
            found.push(path);
        } else if root.subfolders && path.is_dir() {
            let inner = sorted_entries(&path).unwrap_or_default();
            found.extend(inner.into_iter().filter(|p| is_app(p)));
        }
    }
    Ok(found)
}

fn sorted_entries(folder: &Path) -> std::io::Result<Vec<PathBuf>> {
    let mut entries: Vec<PathBuf> =
        fs::read_dir(folder)?.filter_map(|entry| Some(entry.ok()?.path())).collect();
    entries.sort();
    Ok(entries)
}

fn is_app(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("app")) && path.is_dir()
}

/// `None` for rustCast itself.
fn read_app(path: PathBuf) -> Option<InstalledApp> {
    let file_name = path.file_name()?.to_string_lossy().into_owned();
    let plist = InfoPlist::read(&path.join("Contents/Info.plist"));
    let bundle_id = plist.string("CFBundleIdentifier");
    if file_name == OWN_FILE_NAME || bundle_id.as_deref() == Some(OWN_BUNDLE_ID) {
        return None;
    }
    let name = strip_app(&file_name).to_string();
    let candidates = [plist.string("CFBundleDisplayName"), plist.string("CFBundleName")];
    let mut other_names: Vec<String> = Vec::new();
    for other in candidates.into_iter().flatten() {
        if other != name && !other_names.contains(&other) {
            other_names.push(other);
        }
    }
    Some(InstalledApp { name, other_names, bundle_id, path })
}

fn strip_app(name: &str) -> &str {
    name.strip_suffix(".app").unwrap_or(name)
}

/// An Info.plist, XML or binary; behaves as empty when it cannot be read.
struct InfoPlist(Option<Retained<NSDictionary<NSString, AnyObject>>>);

impl InfoPlist {
    fn read(path: &Path) -> Self {
        let url = NSURL::fileURLWithPath(&ns_path(path));
        // SAFETY: property list dictionaries always have string keys, and the
        // values are only used after a checked downcast.
        #[allow(deprecated)]
        InfoPlist(unsafe { NSDictionary::dictionaryWithContentsOfURL(&url) })
    }

    fn string(&self, key: &str) -> Option<String> {
        let value = self.0.as_ref()?.objectForKey(&NSString::from_str(key))?;
        let text = value.downcast_ref::<NSString>()?.to_string();
        (!text.trim().is_empty()).then_some(text)
    }
}

fn ns_path(path: &Path) -> Retained<NSString> {
    NSString::from_str(&path.to_string_lossy())
}

fn existing(path: &Path) -> Result<Retained<NSURL>> {
    if path.exists() {
        Ok(NSURL::fileURLWithPath(&ns_path(path)))
    } else {
        Err(PlatformError::AppMissing(path.display().to_string()))
    }
}

/// Opens an application, or brings it to the front if it is running.
pub fn launch_app(path: &Path) -> Result<()> {
    let url = existing(path)?;
    if NSWorkspace::sharedWorkspace().openURL(&url) {
        Ok(())
    } else {
        Err(PlatformError::LaunchFailed(path.display().to_string()))
    }
}

pub fn reveal_in_finder(path: &Path) -> Result<()> {
    let url = existing(path)?;
    NSWorkspace::sharedWorkspace()
        .activateFileViewerSelectingURLs(&NSArray::from_retained_slice(&[url]));
    Ok(())
}
