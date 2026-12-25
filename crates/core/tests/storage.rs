use rustcast_core::search::Usage;
use rustcast_core::storage::Storage;
use std::fs;
use std::path::PathBuf;

/// A folder that is removed when the test ends.
struct Folder(PathBuf);

impl Folder {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!("rustcast-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        Folder(path)
    }

    fn open(&self) -> Storage {
        Storage::open(&self.0).unwrap()
    }
}

impl Drop for Folder {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn usage_survives_a_restart() {
    let folder = Folder::new("usage");
    let mut s = folder.open();
    for (id, now) in [("x.b", 50), ("x.a", 100), ("x.a", 300), ("x.a", 200)] {
        s.record_use(id, now).unwrap();
    }
    s.record_use("/Ứng dụng/Đồng hồ.app", 7).unwrap();
    let text = fs::read_to_string(folder.0.join("usage.tsv")).unwrap();
    assert_eq!(text, "/Ứng dụng/Đồng hồ.app\t1\t7\nx.a\t3\t300\nx.b\t1\t50\n");
    assert_eq!(folder.open().usage(), s.usage());
    assert_eq!(s.usage()["x.a"], Usage { count: 3, last_used: 300 });
}

#[test]
fn damaged_lines_are_skipped() {
    let folder = Folder::new("damaged");
    fs::create_dir_all(&folder.0).unwrap();
    let bytes = b"x.a\t2\t9\n\nx.b\nx.c\tmany\t1\n\t1\t1\nx.d\t1\t1\t1\n\xFF\t1\nx.e\t1\t-5";
    fs::write(folder.0.join("usage.tsv"), bytes).unwrap();
    let s = folder.open();
    let mut ids: Vec<_> = s.usage().keys().map(String::as_str).collect();
    ids.sort();
    assert_eq!(ids, ["x.a", "x.e"]);
}

#[test]
fn an_id_with_separators_cannot_damage_the_file() {
    let folder = Folder::new("separators");
    let mut s = folder.open();
    s.record_use("/a\tb\n.app", 1).unwrap();
    s.record_use("x.a", 1).unwrap();
    assert_eq!(s.usage().len(), 2);
    assert_eq!(folder.open().usage().keys().collect::<Vec<_>>(), ["x.a"]);
}

#[test]
fn the_theme_is_remembered() {
    let folder = Folder::new("theme");
    let s = folder.open();
    assert_eq!(s.theme(), None);
    s.set_theme("dark").unwrap();
    s.set_theme("light").unwrap();
    assert_eq!(folder.open().theme().as_deref(), Some("light"));
}

#[test]
fn the_shortcut_is_remembered() {
    let folder = Folder::new("shortcut");
    let s = folder.open();
    assert_eq!(s.shortcut(), None);
    s.set_shortcut("⌃⌥K").unwrap();
    assert_eq!(folder.open().shortcut().as_deref(), Some("⌃⌥K"));
}

#[test]
fn problems_are_reported_and_an_unreadable_file_is_kept() {
    assert!(Storage::open("/dev/null/x").is_err());
    let folder = Folder::new("unreadable");
    fs::create_dir_all(folder.0.join("usage.tsv")).unwrap();
    assert!(Storage::open(&folder.0).is_err());
    assert!(folder.0.join("usage.tsv").is_dir());
}
