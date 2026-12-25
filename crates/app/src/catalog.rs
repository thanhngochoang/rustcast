//! Turns installed applications into launcher items.

use rustcast_core::model::Item;
use rustcast_platform::apps::InstalledApp;
use std::collections::HashSet;

/// The id is the bundle id, so usage survives moving an app; a second copy, or
/// an app without a bundle id, uses its path.
pub fn items(apps: Vec<InstalledApp>) -> Vec<Item> {
    let mut seen = HashSet::new();
    apps.into_iter()
        .map(|app| {
            let id = app
                .bundle_id
                .filter(|id| seen.insert(id.clone()))
                .unwrap_or_else(|| app.path.to_string_lossy().into_owned());
            Item { id, title: app.name, other_names: app.other_names, path: app.path }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, bundle_id: Option<&str>, path: &str) -> InstalledApp {
        InstalledApp {
            name: name.into(),
            other_names: vec![format!("{name} alt")],
            bundle_id: bundle_id.map(Into::into),
            path: path.into(),
        }
    }

    #[test]
    fn ids_survive_a_move_but_stay_unique() {
        let items = items(vec![
            app("A", Some("x.a"), "/1/A.app"),
            app("A copy", Some("x.a"), "/2/A.app"),
            app("B", None, "/1/B.app"),
        ]);
        let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
        assert_eq!(ids, ["x.a", "/2/A.app", "/1/B.app"]);
        assert_eq!((items[0].title.as_str(), &items[0].other_names[..]), ("A", &["A alt".into()][..]));
    }
}
