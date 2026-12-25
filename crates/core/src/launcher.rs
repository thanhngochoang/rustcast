//! State of the launcher window, independent of any UI toolkit. The window
//! forwards input here and draws whatever this reports.

use crate::model::Item;
use crate::search::{Hit, SearchIndex, Usage};
use std::collections::HashMap;

/// What the result area shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Screen<'a> {
    Loading,
    Empty,
    Error(&'a str),
    Rows,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Escape {
    ClearedQuery,
    /// There was nothing to clear.
    Hide,
}

enum Apps {
    Loading,
    Ready,
    Failed(String),
}

/// `now` is always in Unix seconds.
pub struct Launcher {
    apps: Apps,
    items: Vec<Item>,
    index: SearchIndex,
    query: String,
    matches: Vec<Hit>,
    selected: usize,
}

impl Default for Launcher {
    fn default() -> Self {
        Self::new()
    }
}

impl Launcher {
    pub fn new() -> Self {
        Self {
            apps: Apps::Loading,
            items: Vec::new(),
            index: SearchIndex::new(&[]),
            query: String::new(),
            matches: Vec::new(),
            selected: 0,
        }
    }

    /// Replaces the app list, keeping the selection if that app still exists.
    pub fn set_apps(
        &mut self,
        apps: Result<Vec<Item>, String>,
        usage: &HashMap<String, Usage>,
        now: i64,
    ) {
        let selected = self.current().map(|item| item.id.clone());
        (self.apps, self.items) = match apps {
            Ok(items) => (Apps::Ready, items),
            Err(message) => (Apps::Failed(message), Vec::new()),
        };
        self.index = SearchIndex::new(&self.items);
        for item in &mut self.items {
            item.other_names = Vec::new(); // Only the index needs them.
        }
        self.set_usage(usage);
        self.search(now);
        let same = selected.and_then(|id| {
            self.matches.iter().position(|hit| self.items[hit.index].id == id)
        });
        self.selected = same.unwrap_or(0);
    }

    /// Takes effect at the next search.
    pub fn set_usage(&mut self, usage: &HashMap<String, Usage>) {
        for (at, item) in self.items.iter().enumerate() {
            self.index.set_usage(at, usage.get(&item.id).copied().unwrap_or_default());
        }
    }

    pub fn query(&self) -> &str {
        &self.query
    }

    pub fn set_query(&mut self, query: &str, now: i64) {
        self.query.clear();
        self.query.push_str(query);
        self.selected = 0;
        self.search(now);
    }

    pub fn screen(&self) -> Screen<'_> {
        if !self.is_empty() {
            return Screen::Rows;
        }
        match &self.apps {
            Apps::Loading => Screen::Loading,
            Apps::Failed(message) => Screen::Error(message),
            Apps::Ready => Screen::Empty,
        }
    }

    pub fn len(&self) -> usize {
        self.matches.len()
    }

    pub fn is_empty(&self) -> bool {
        self.matches.is_empty()
    }

    pub fn item(&self, row: usize) -> Option<&Item> {
        self.matches.get(row).map(|hit| &self.items[hit.index])
    }

    pub fn selected(&self) -> Option<usize> {
        (!self.is_empty()).then_some(self.selected)
    }

    pub fn current(&self) -> Option<&Item> {
        self.item(self.selected)
    }

    pub fn select(&mut self, row: usize) {
        if row < self.len() {
            self.selected = row;
        }
    }

    pub fn move_by(&mut self, step: isize) {
        let last = self.len().saturating_sub(1);
        self.selected = self.selected.saturating_add_signed(step).min(last);
    }

    pub fn escape(&mut self, now: i64) -> Escape {
        if self.query.is_empty() {
            return Escape::Hide;
        }
        self.set_query("", now);
        Escape::ClearedQuery
    }

    fn search(&mut self, now: i64) {
        self.index.search(&self.query, now, &mut self.matches);
    }
}
