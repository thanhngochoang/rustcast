//! The one thing rustCast lists.

use std::path::PathBuf;

/// An installed application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Item {
    /// Stable across launches; usage is stored against it.
    pub id: String,
    pub title: String,
    /// Extra names to search for; they are not shown.
    pub other_names: Vec<String>,
    pub path: PathBuf,
}
