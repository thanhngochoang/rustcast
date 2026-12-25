//! Version numbers and the release links of GitHub.

/// Whether `candidate` is a later release than `current`. `None` unless both
/// are plain `1.2.3` numbers, with an optional leading `v`.
pub fn is_newer(candidate: &str, current: &str) -> Option<bool> {
    Some(parse(candidate)? > parse(current)?)
}

fn parse(text: &str) -> Option<[u32; 3]> {
    let mut parts = text.strip_prefix('v').unwrap_or(text).split('.');
    let mut next = || parts.next()?.parse().ok();
    let version = [next()?, next()?, next()?];
    parts.next().is_none().then_some(version)
}

/// The tag in a link such as `<repository>/releases/tag/v1.2.3`. Links to any
/// other place are refused, since the user is sent there.
pub fn release_tag<'a>(link: &'a str, repository: &str) -> Option<&'a str> {
    let tag = link.strip_prefix(repository)?.strip_prefix("/releases/tag/")?;
    (!tag.is_empty() && !tag.contains('/')).then_some(tag)
}
