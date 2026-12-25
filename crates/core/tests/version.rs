use rustcast_core::version::{is_newer, release_tag};

#[test]
fn versions_compare_as_numbers() {
    for (candidate, current, expected) in [
        ("v0.2.0", "0.1.0", Some(true)),
        ("0.10.0", "0.9.9", Some(true)),
        ("v0.1.0", "0.1.0", Some(false)),
        ("0.1.9", "1.0.0", Some(false)),
        ("nightly", "0.1.0", None),
        ("0.2", "0.1.0", None),
        ("0.2.0-beta", "0.1.0", None),
        ("0.2.0.1", "0.1.0", None),
    ] {
        assert_eq!(is_newer(candidate, current), expected, "{candidate} {current}");
    }
}

#[test]
fn only_release_links_of_the_repository_have_a_tag() {
    let repository = "https://github.com/a/b";
    let tag = |link| release_tag(link, repository);
    assert_eq!(tag("https://github.com/a/b/releases/tag/v1.2.3"), Some("v1.2.3"));
    assert_eq!(tag("https://github.com/a/b/releases"), None);
    assert_eq!(tag("https://github.com/a/b/releases/tag/"), None);
    assert_eq!(tag("https://github.com/x/b/releases/tag/v9.0.0"), None);
    assert_eq!(tag("https://example.com/a/b/releases/tag/v9.0.0"), None);
}
