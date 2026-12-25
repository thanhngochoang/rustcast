use rustcast_core::model::Item;
use rustcast_core::search::{SearchIndex, Usage};
use std::collections::HashMap;
use std::time::{Duration, Instant};

const NOW: i64 = 1_800_000_000;
const DAY: i64 = 86_400;

fn app(title: &str) -> Item {
    Item { id: title.into(), title: title.into(), other_names: vec![], path: title.into() }
}

fn also_named(title: &str, other: &str) -> Item {
    Item { other_names: vec![other.into()], ..app(title) }
}

fn index(items: &[Item], usage: &HashMap<String, Usage>) -> SearchIndex {
    let mut index = SearchIndex::new(items);
    for (at, item) in items.iter().enumerate() {
        index.set_usage(at, usage.get(&item.id).copied().unwrap_or_default());
    }
    index
}

fn used(entries: &[(&str, u32, i64)]) -> HashMap<String, Usage> {
    entries
        .iter()
        .map(|&(id, count, age)| (id.to_string(), Usage { count, last_used: NOW - age }))
        .collect()
}

fn run(items: &[Item], query: &str, usage: &HashMap<String, Usage>) -> Vec<String> {
    let mut hits = Vec::new();
    index(items, usage).search(query, NOW, &mut hits);
    hits.into_iter().map(|h| items[h.index].title.clone()).collect()
}

fn titles(names: &[&str], query: &str) -> Vec<String> {
    let items: Vec<_> = names.iter().map(|n| app(n)).collect();
    run(&items, query, &HashMap::new())
}

#[test]
fn drops_items_that_do_not_match() {
    assert_eq!(titles(&["Safari", "Mail"], "saf"), ["Safari"]);
    assert!(titles(&["Safari"], "safx").is_empty());
    assert!(titles(&["Safari"], "irafas").is_empty());
}

#[test]
fn better_match_kinds_rank_first() {
    let names = ["Nocturnal Edits", "Keynotes", "My Note Pad", "Noteworthy", "Note"];
    assert_eq!(
        titles(&names, "note"),
        ["Note", "Noteworthy", "My Note Pad", "Keynotes", "Nocturnal Edits"]
    );
}

#[test]
fn initials_beat_scattered_letters() {
    assert_eq!(
        titles(&["Envisioned Scape", "Visual Studio Code"], "vsc")[0],
        "Visual Studio Code"
    );
    assert_eq!(titles(&["Aftereffects", "FaceTime"], "ft")[0], "FaceTime");
}

#[test]
fn shorter_title_wins_among_equal_prefixes() {
    assert_eq!(titles(&["Calendar Helper", "Calendar"], "cal"), ["Calendar", "Calendar Helper"]);
}

#[test]
fn query_words_match_in_any_order() {
    assert_eq!(titles(&["Visual Studio Code", "Code"], "code visual"), ["Visual Studio Code"]);
}

#[test]
fn ignores_case_diacritics_and_surrounding_space() {
    assert_eq!(titles(&["Đồng hồ"], "  DONG HO "), ["Đồng hồ"]);
    // Decomposed form, as macOS may return for file names.
    assert_eq!(titles(&["Lich vie\u{0302}\u{0323}t"], "việt").len(), 1);
}

#[test]
fn frequency_breaks_ties_between_similar_matches() {
    let items = [app("Notes"), app("Notion")];
    let usage = used(&[("Notes", 2, 10 * DAY), ("Notion", 40, 10 * DAY)]);
    assert_eq!(run(&items, "not", &usage), ["Notion", "Notes"]);
}

#[test]
fn recency_breaks_ties_at_equal_frequency() {
    let items = [app("Notes"), app("Notion")];
    let usage = used(&[("Notes", 5, 60 * DAY), ("Notion", 5, 60)]);
    assert_eq!(run(&items, "not", &usage), ["Notion", "Notes"]);
}

#[test]
fn heavy_usage_never_beats_an_exact_or_much_better_match() {
    let items = [app("Codecs"), app("Code")];
    let usage = used(&[("Codecs", 100_000, 0)]);
    assert_eq!(run(&items, "code", &usage)[0], "Code");

    let items = [app("Nocturnal Edits"), app("My Note Pad")];
    let usage = used(&[("Nocturnal Edits", 100_000, 0)]);
    assert_eq!(run(&items, "note", &usage)[0], "My Note Pad");
}

#[test]
fn other_names_rank_below_title_matches() {
    let items = [also_named("Safari", "browser"), app("Browser Tools")];
    assert_eq!(run(&items, "browser", &HashMap::new()), ["Browser Tools", "Safari"]);
}

#[test]
fn empty_query_lists_everything_most_used_first() {
    let items = [app("B"), app("A"), app("C")];
    let usage = used(&[("C", 3, DAY)]);
    assert_eq!(run(&items, "", &usage), ["C", "A", "B"]);
}

#[test]
fn future_timestamp_does_not_inflate_score() {
    let items = [app("Notes"), app("Notion")];
    let usage = used(&[("Notes", 5, 0), ("Notion", 5, -1000 * DAY)]);
    let mut hits = Vec::new();
    index(&items, &usage).search("not", NOW, &mut hits);
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| h.score.is_finite()));
    assert_eq!(run(&items, "not", &usage)[0], "Notes");
}

#[test]
fn an_index_gives_the_same_answer_after_other_queries() {
    let items: Vec<_> = ["Visual Studio Code", "Notes", "Đồng hồ"].map(app).into();
    let mut reused = SearchIndex::new(&items);
    let mut hits = Vec::new();
    for query in ["code visual", "", "zzzz", "vdc", "n", "dong  ho", "note"] {
        reused.search(query, NOW, &mut hits);
        let mut fresh = Vec::new();
        SearchIndex::new(&items).search(query, NOW, &mut fresh);
        assert_eq!(hits, fresh, "{query}");
    }
}

/// The 16 ms budget is a release-mode budget, so it is only enforced there.
/// Run: cargo test --release -p rustcast-core --test search -- --nocapture perf
#[test]
fn perf_5000_items_within_frame_budget() {
    const WORDS: [&str; 16] = [
        "Studio", "Visual", "Photo", "Calendar", "Terminal", "Network", "Utility", "Manager",
        "System", "Editor", "Music", "Remote", "Desktop", "Notes", "Monitor", "Player",
    ];
    let items: Vec<_> = (0..5000)
        .map(|i| {
            let title = format!("{} {} {i}", WORDS[i % 16], WORDS[(i / 16) % 16]);
            also_named(&title, WORDS[(i / 256) % 16])
        })
        .collect();
    let usage: HashMap<_, _> = items
        .iter()
        .step_by(3)
        .enumerate()
        .map(|(n, item)| {
            (item.id.clone(), Usage { count: n as u32 % 50, last_used: NOW - n as i64 * 600 })
        })
        .collect();
    let start = Instant::now();
    let mut index = index(&items, &usage);
    println!("index build: {:.2?}", start.elapsed());

    let mut hits = Vec::new();
    // Debug timings are not judged, so a few samples are enough there.
    let samples = if cfg!(debug_assertions) { 3 } else { 500 };
    let (mut worst_p99, mut worst) = (Duration::ZERO, Duration::ZERO);
    for query in ["", "e", "st", "stud", "calendar", "vsmgr", "monitor visual 12", "zzzz"] {
        let mut times: Vec<_> = (0..samples)
            .map(|_| {
                let start = Instant::now();
                index.search(query, NOW, std::hint::black_box(&mut hits));
                start.elapsed()
            })
            .collect();
        times.sort();
        let (median, p99, max) = (times[samples / 2], times[samples * 99 / 100], times[samples - 1]);
        println!("{query:20} median {median:.2?}  p99 {p99:.2?}  max {max:.2?}");
        worst_p99 = worst_p99.max(p99);
        worst = worst.max(max);
    }
    println!("worst p99 {worst_p99:.2?}, worst single run {worst:.2?}");
    if !cfg!(debug_assertions) {
        // The maximum is only printed: one pre-empted sample must not fail the suite.
        assert!(worst_p99 < Duration::from_millis(16), "p99 was {worst_p99:?}");
    }
}
