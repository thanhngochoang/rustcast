use rustcast_core::launcher::{Escape, Launcher, Screen};
use rustcast_core::model::Item;
use rustcast_core::search::Usage;
use std::collections::HashMap;

const NOW: i64 = 1_000_000;

fn app(name: &str) -> Item {
    Item {
        id: format!("a.{}", name.to_lowercase()),
        title: name.into(),
        other_names: vec![format!("{name} other")],
        path: format!("/A/{name}.app").into(),
    }
}

fn launcher() -> Launcher {
    let mut l = Launcher::new();
    l.set_apps(Ok(["Calendar", "Mail", "Maps"].map(app).into()), &HashMap::new(), NOW);
    l
}

fn titles(l: &Launcher) -> Vec<&str> {
    (0..l.len()).map(|i| l.item(i).unwrap().title.as_str()).collect()
}

#[test]
fn shows_loading_until_apps_arrive() {
    let mut l = Launcher::new();
    assert_eq!(l.screen(), Screen::Loading);
    l.set_apps(Ok(vec![]), &HashMap::new(), NOW);
    assert_eq!(l.screen(), Screen::Empty);
    l.set_apps(Err("no access".into()), &HashMap::new(), NOW);
    assert_eq!(l.screen(), Screen::Error("no access"));
}

#[test]
fn a_query_typed_while_loading_is_applied_when_apps_arrive() {
    let mut l = Launcher::new();
    l.set_query("map", NOW);
    l.set_apps(Ok(["Mail", "Maps"].map(app).into()), &HashMap::new(), NOW);
    assert_eq!(titles(&l), ["Maps"]);
}

#[test]
fn the_most_used_app_comes_first() {
    let mut l = launcher();
    assert_eq!(titles(&l), ["Calendar", "Mail", "Maps"]);
    l.set_usage(&[("a.maps".to_string(), Usage { count: 3, last_used: 999_000 })].into());
    l.set_query("", NOW);
    assert_eq!(titles(&l), ["Maps", "Calendar", "Mail"]);
}

#[test]
fn apps_are_found_by_their_other_names() {
    let mut l = launcher();
    l.set_query("mail other", NOW);
    assert_eq!(titles(&l), ["Mail"]);
}

#[test]
fn selection_stays_inside_the_list_and_resets_with_the_query() {
    let mut l = launcher();
    l.move_by(-1);
    assert_eq!(l.selected(), Some(0));
    l.move_by(1);
    l.move_by(50);
    assert_eq!(l.selected(), Some(2));
    l.select(9);
    assert_eq!(l.selected(), Some(2));
    l.set_query("ma", NOW);
    assert_eq!(l.selected(), Some(0));
    l.set_query("zzzz", NOW);
    l.move_by(1);
    assert_eq!((l.selected(), l.current()), (None, None));
}

#[test]
fn reloading_apps_keeps_the_selected_app() {
    let mut l = launcher();
    l.select(2);
    l.set_apps(Ok(["Atlas", "Maps"].map(app).into()), &HashMap::new(), NOW);
    assert_eq!(l.current().unwrap().title, "Maps");
    l.set_apps(Ok(["Atlas", "Mail"].map(app).into()), &HashMap::new(), NOW);
    assert_eq!(l.selected(), Some(0));
}

#[test]
fn escape_clears_the_query_before_hiding() {
    let mut l = launcher();
    l.set_query("ma", NOW);
    assert_eq!(l.escape(NOW), Escape::ClearedQuery);
    assert_eq!((l.query(), l.len()), ("", 3));
    assert_eq!(l.escape(NOW), Escape::Hide);
}
