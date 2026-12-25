use rustcast_platform::apps::{launch_app, scan, Root};
use std::fs;
use std::path::{Path, PathBuf};

/// A folder that is removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rustcast-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Folder(path.canonicalize().unwrap())
    }

    fn app(&self, relative: &str, plist: Option<&str>) {
        let contents = self.0.join(relative).join("Contents");
        fs::create_dir_all(&contents).unwrap();
        if let Some(keys) = plist {
            let plist = format!(
                r#"<?xml version="1.0" encoding="UTF-8"?><plist version="1.0"><dict>{keys}</dict></plist>"#
            );
            fs::write(contents.join("Info.plist"), plist).unwrap();
        }
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn root(path: &Path, subfolders: bool) -> Root {
    Root { path: path.to_path_buf(), subfolders }
}

#[test]
fn reads_name_bundle_id_and_path() {
    let folder = Folder::new("read");
    folder.app(
        "Notes Plus.app",
        Some("<key>CFBundleIdentifier</key><string>x.notes</string><key>CFBundleName</key><string>NP</string>"),
    );
    let apps = scan(&[root(&folder.0, false)]).unwrap();
    assert_eq!(apps.len(), 1);
    assert_eq!(apps[0].name, "Notes Plus");
    assert_eq!(apps[0].bundle_id.as_deref(), Some("x.notes"));
    assert_eq!(apps[0].other_names, ["NP"]);
    assert_eq!(apps[0].path, folder.0.join("Notes Plus.app"));
}

#[test]
fn an_app_without_a_readable_plist_is_still_listed() {
    let folder = Folder::new("noplist");
    folder.app("draw.io.app", None);
    let apps = scan(&[root(&folder.0, false)]).unwrap();
    assert_eq!((apps[0].name.as_str(), &apps[0].bundle_id), ("draw.io", &None));
}

#[test]
fn looks_one_folder_deep_only_when_asked_and_never_inside_an_app() {
    let folder = Folder::new("deep");
    folder.app("Suite/Inner.app", None);
    folder.app("Suite/More/TooDeep.app", None);
    folder.app("Outer.app", None);
    folder.app("Outer.app/Helper.app", None);
    let names = |subfolders| -> Vec<String> {
        scan(&[root(&folder.0, subfolders)]).unwrap().into_iter().map(|a| a.name).collect()
    };
    assert_eq!(names(false), ["Outer"]);
    assert_eq!(names(true), ["Outer", "Inner"]);
}

#[test]
fn skips_rustcast_itself_and_repeated_paths() {
    let folder = Folder::new("self");
    folder.app("rustCast.app", None);
    folder.app("Renamed.app", Some("<key>CFBundleIdentifier</key><string>dev.rustcast.app</string>"));
    folder.app("Other.app", None);
    let apps = scan(&[root(&folder.0, false), root(&folder.0, true)]).unwrap();
    assert_eq!(apps.iter().map(|a| a.name.as_str()).collect::<Vec<_>>(), ["Other"]);
}

#[test]
fn a_missing_folder_is_ignored_unless_all_are_missing() {
    let folder = Folder::new("missing");
    folder.app("A.app", None);
    let missing = root(Path::new("/nonexistent-rustcast"), true);
    assert_eq!(scan(&[missing.clone(), root(&folder.0, false)]).unwrap().len(), 1);
    assert!(scan(&[missing]).is_err());
}

#[test]
fn launching_a_missing_app_is_an_error() {
    let error = launch_app(Path::new("/nonexistent-rustcast/X.app")).unwrap_err();
    assert!(error.to_string().contains("/nonexistent-rustcast/X.app"));
}
