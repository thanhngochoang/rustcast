//! Small text files: `usage.tsv` with one `id, count, last used` line per
//! application, `theme.txt` and `shortcut.txt`.

use crate::search::Usage;
use std::collections::HashMap;
use std::fs;
use std::io::{self, ErrorKind};
use std::path::{Path, PathBuf};

const USAGE_FILE: &str = "usage.tsv";
const THEME_FILE: &str = "theme.txt";
const SHORTCUT_FILE: &str = "shortcut.txt";

pub struct Storage {
    folder: PathBuf,
    usage: HashMap<String, Usage>,
}

impl Storage {
    /// Reads the folder, creating it if needed. A file that exists but cannot
    /// be read is an error, so that it is never replaced by an empty one.
    pub fn open(folder: impl Into<PathBuf>) -> io::Result<Self> {
        let folder = folder.into();
        fs::create_dir_all(&folder)?;
        let usage = parse(&read(&folder.join(USAGE_FILE))?);
        Ok(Self { folder, usage })
    }

    /// Usage by item id.
    pub fn usage(&self) -> &HashMap<String, Usage> {
        &self.usage
    }

    /// Counts one use at `now` (Unix seconds). The count is kept in memory
    /// even when writing fails.
    pub fn record_use(&mut self, id: &str, now: i64) -> io::Result<()> {
        let usage = self.usage.entry(id.to_string()).or_default();
        usage.count = usage.count.saturating_add(1);
        usage.last_used = usage.last_used.max(now);
        write(&self.folder.join(USAGE_FILE), &render(&self.usage))
    }

    pub fn theme(&self) -> Option<String> {
        self.setting(THEME_FILE)
    }

    pub fn set_theme(&self, name: &str) -> io::Result<()> {
        write(&self.folder.join(THEME_FILE), &format!("{name}\n"))
    }

    /// The shortcut that opens the window, as it is shown to the user.
    pub fn shortcut(&self) -> Option<String> {
        self.setting(SHORTCUT_FILE)
    }

    pub fn set_shortcut(&self, shortcut: &str) -> io::Result<()> {
        write(&self.folder.join(SHORTCUT_FILE), &format!("{shortcut}\n"))
    }

    fn setting(&self, file: &str) -> Option<String> {
        let text = read(&self.folder.join(file)).ok()?;
        Some(text.trim().to_string()).filter(|text| !text.is_empty())
    }
}

/// A missing file reads as empty.
fn read(path: &Path) -> io::Result<String> {
    match fs::read(path) {
        Ok(bytes) => Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() == ErrorKind::NotFound => Ok(String::new()),
        Err(error) => Err(error),
    }
}

/// Replaces the file in one step, so a crash cannot leave half of it.
fn write(path: &Path, text: &str) -> io::Result<()> {
    let temporary = path.with_extension("tmp");
    fs::write(&temporary, text)?;
    fs::rename(&temporary, path)
}

/// Skips lines it does not understand.
fn parse(text: &str) -> HashMap<String, Usage> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split('\t');
            let id = fields.next().filter(|id| !id.is_empty())?;
            let count = fields.next()?.parse().ok()?;
            let last_used = fields.next()?.parse().ok()?;
            fields.next().is_none().then(|| (id.to_string(), Usage { count, last_used }))
        })
        .collect()
}

fn render(usage: &HashMap<String, Usage>) -> String {
    let mut lines: Vec<String> = usage
        .iter()
        // An id can be a path, and a path may hold the characters that
        // separate fields. Such an app is only ranked until the next start.
        .filter(|(id, _)| !id.contains(['\t', '\n', '\r']))
        .map(|(id, u)| format!("{id}\t{}\t{}\n", u.count, u.last_used))
        .collect();
    lines.sort_unstable();
    lines.concat()
}
