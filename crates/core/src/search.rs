//! Fuzzy search ranked by match quality, then frequency and recency of use.
//!
//! Match kinds occupy separate score bands. Usage adds at most
//! [`MAX_USAGE_BONUS`], so habits reorder similar matches but cannot lift a
//! scattered-letter match over a whole-word one, or anything over an exact one.

use crate::model::Item;

const EXACT: f32 = 1200.0;
const PREFIX: f32 = 850.0;
const WORD_START: f32 = 700.0;
const INITIALS: f32 = 650.0;
const SUBSTRING: f32 = 500.0;
const FUZZY_MIN: f32 = 100.0;
const FUZZY_MAX: f32 = 450.0;
/// Added within a band in proportion to how much of the text was typed.
const COVERAGE: f32 = 50.0;
const OTHER_NAME_WEIGHT: f32 = 0.6;
const SPLIT_WORDS_WEIGHT: f32 = 0.9;

const MAX_FREQUENCY_BONUS: f32 = 120.0;
const MAX_RECENCY_BONUS: f32 = 80.0;
pub const MAX_USAGE_BONUS: f32 = MAX_FREQUENCY_BONUS + MAX_RECENCY_BONUS;
const FREQUENCY_SCALE: f32 = 20.0;
const RECENCY_HALF_LIFE_SECS: f32 = 7.0 * 86_400.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Usage {
    pub count: u32,
    /// Unix time in seconds.
    pub last_used: i64,
}

impl Usage {
    fn bonus(self, now: i64) -> f32 {
        if self.count == 0 {
            return 0.0;
        }
        let age = now.saturating_sub(self.last_used).max(0) as f32;
        let frequency = 1.0 - (-(self.count as f32) / FREQUENCY_SCALE).exp();
        let recency = 0.5_f32.powf(age / RECENCY_HALF_LIFE_SECS);
        MAX_FREQUENCY_BONUS * frequency + MAX_RECENCY_BONUS * recency
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hit {
    /// Position in the slice given to [`SearchIndex::new`].
    pub index: usize,
    pub score: f32,
}

/// Text prepared for matching: lower case, without diacritics.
struct Text {
    chars: Box<[char]>,
    /// Whether each character starts a word, including `camelCase` humps.
    starts: Box<[bool]>,
}

impl Text {
    fn new(source: &str) -> Self {
        let (mut chars, mut starts) = (Vec::new(), Vec::new());
        let mut previous: Option<char> = None;
        for c in source.chars() {
            let Some(folded) = fold(c) else { continue };
            let starts_word = c.is_alphanumeric()
                && previous.is_none_or(|p| {
                    !p.is_alphanumeric()
                        || (p.is_lowercase() && c.is_uppercase())
                        || (p.is_alphabetic() && c.is_numeric())
                });
            chars.push(folded);
            starts.push(starts_word);
            previous = Some(c);
        }
        Text { chars: chars.into(), starts: starts.into() }
    }
}

struct Entry {
    title: Text,
    other_names: Box<[Text]>,
    usage: Usage,
    /// Place in title order, which settles equal scores.
    order: u32,
}

impl Entry {
    fn score(&self, query: &[char], best: &mut Vec<i32>) -> Option<f32> {
        let title = contiguous(&self.title, query)
            .or_else(|| initials(&self.title, query))
            .or_else(|| fuzzy(&self.title, query, best));
        let others = self.other_names.iter().filter_map(|name| {
            contiguous(name, query)
                .or_else(|| initials(name, query))
                .or_else(|| fuzzy(name, query, best))
                .map(|s| s * OTHER_NAME_WEIGHT)
        });
        title.into_iter().chain(others).reduce(f32::max)
    }

    /// Scores the words of `query` separately, so that their order is free.
    fn score_words(&self, query: &[char], best: &mut Vec<i32>) -> Option<f32> {
        let (mut total, mut words) = (0.0, 0);
        for word in query.split(|c| *c == ' ') {
            total += self.score(word, best)?;
            words += 1;
        }
        Some(total / words as f32 * SPLIT_WORDS_WEIGHT)
    }
}

/// Index over a list of items; rebuild it when the list changes. It keeps its
/// working memory, so that typing does not allocate.
pub struct SearchIndex {
    entries: Vec<Entry>,
    query: Vec<char>,
    best: Vec<i32>,
}

impl SearchIndex {
    pub fn new(items: &[Item]) -> Self {
        let mut entries: Vec<Entry> = items
            .iter()
            .map(|item| Entry {
                title: Text::new(&item.title),
                other_names: item.other_names.iter().map(|name| Text::new(name)).collect(),
                usage: Usage::default(),
                order: 0,
            })
            .collect();
        let mut by_title: Vec<usize> = (0..entries.len()).collect();
        by_title.sort_by(|a, b| entries[*a].title.chars.cmp(&entries[*b].title.chars));
        for (order, at) in by_title.into_iter().enumerate() {
            entries[at].order = order as u32;
        }
        Self { entries, query: Vec::new(), best: Vec::new() }
    }

    /// Sets how the item at `index` was used, for later searches.
    pub fn set_usage(&mut self, index: usize, usage: Usage) {
        self.entries[index].usage = usage;
    }

    /// Replaces `hits` with all matches, best first. An empty query matches
    /// everything, so it lists the most used items first.
    pub fn search(&mut self, query: &str, now: i64, hits: &mut Vec<Hit>) {
        let Self { entries, query: folded, best } = self;
        fold_query(query, folded);
        let several_words = folded.contains(&' ');

        hits.clear();
        for (index, entry) in entries.iter().enumerate() {
            let matched = if folded.is_empty() {
                Some(0.0)
            } else {
                let whole = entry.score(folded, best);
                let words = several_words.then(|| entry.score_words(folded, best)).flatten();
                better(whole, words)
            };
            if let Some(score) = matched {
                hits.push(Hit { index, score: score + entry.usage.bonus(now) });
            }
        }
        hits.sort_unstable_by(|a, b| {
            let order = |hit: &Hit| entries[hit.index].order;
            b.score.total_cmp(&a.score).then_with(|| order(a).cmp(&order(b)))
        });
    }
}

/// Folds `query` into `out` with single spaces between its words.
fn fold_query(query: &str, out: &mut Vec<char>) {
    out.clear();
    for c in query.chars().filter_map(fold) {
        if !c.is_whitespace() {
            out.push(c);
        } else if out.last().is_some_and(|last| *last != ' ') {
            out.push(' ');
        }
    }
    if out.last() == Some(&' ') {
        out.pop();
    }
}

fn better(a: Option<f32>, b: Option<f32>) -> Option<f32> {
    a.into_iter().chain(b).reduce(f32::max)
}

/// Scores the best unbroken occurrence of `query`.
fn contiguous(text: &Text, query: &[char]) -> Option<f32> {
    let mut found = None;
    for (at, window) in text.chars.windows(query.len()).enumerate() {
        if window != query {
            continue;
        }
        let band = match at {
            0 if text.chars.len() == query.len() => return Some(EXACT),
            0 => PREFIX,
            _ if text.starts[at] => WORD_START,
            _ => SUBSTRING,
        };
        found = better(found, Some(band));
        if band > SUBSTRING {
            break; // Nothing later can score higher.
        }
    }
    found.map(|band| band + coverage(text, query))
}

/// Matches the first letters of consecutive words, starting at the first word.
fn initials(text: &Text, query: &[char]) -> Option<f32> {
    if query.len() < 2 {
        return None;
    }
    let mut letters =
        text.chars.iter().zip(&*text.starts).filter(|(_, starts)| **starts).map(|(c, _)| c);
    query.iter().all(|q| letters.next() == Some(q)).then(|| INITIALS + coverage(text, query))
}

/// Matches letters in order with gaps. Each letter earns 3 at a word start, 2
/// right after the previous match and 1 elsewhere; dynamic programming finds
/// the best total, in the scratch space `best`.
fn fuzzy(text: &Text, query: &[char], best: &mut Vec<i32>) -> Option<f32> {
    let mut remaining = query.iter().peekable();
    for c in &*text.chars {
        remaining.next_if_eq(&c);
    }
    if remaining.peek().is_some() {
        return None;
    }

    const NONE: i32 = i32::MIN / 2;
    // best[j]: best total so far with the latest query letter matched at j.
    best.clear();
    best.resize(text.chars.len(), NONE);
    for (i, q) in query.iter().enumerate() {
        let mut adjacent = NONE; // best[j - 1] of the previous row
        let mut earlier = if i == 0 { 0 } else { NONE }; // max of best[..j - 1]
        for (j, slot) in best.iter_mut().enumerate() {
            let previous_row = *slot;
            *slot = if text.chars[j] == *q {
                let start = if text.starts[j] { 3 } else { 1 };
                (adjacent + start.max(2)).max(earlier + start)
            } else {
                NONE
            };
            earlier = earlier.max(adjacent);
            adjacent = previous_row;
        }
    }
    let top = best.iter().copied().max().filter(|total| *total > 0)?;
    let quality = top as f32 / (3 * query.len()) as f32;
    Some(FUZZY_MIN + (FUZZY_MAX - FUZZY_MIN) * quality)
}

fn coverage(text: &Text, query: &[char]) -> f32 {
    COVERAGE * query.len() as f32 / text.chars.len() as f32
}

/// Lower-cases and strips Latin diacritics (including Vietnamese). Returns
/// `None` for combining marks, so composed and decomposed text match.
fn fold(c: char) -> Option<char> {
    if c.is_ascii() {
        return Some(c.to_ascii_lowercase());
    }
    if ('\u{0300}'..='\u{036F}').contains(&c) {
        return None;
    }
    let lower = c.to_lowercase().next().unwrap_or(c);
    Some(match lower {
        'à' | 'á' | 'ả' | 'ã' | 'ạ' | 'ă' | 'ằ' | 'ắ' | 'ẳ' | 'ẵ' | 'ặ' | 'â' | 'ầ' | 'ấ' | 'ẩ'
        | 'ẫ' | 'ậ' | 'ä' | 'å' | 'ā' | 'ą' => 'a',
        'è' | 'é' | 'ẻ' | 'ẽ' | 'ẹ' | 'ê' | 'ề' | 'ế' | 'ể' | 'ễ' | 'ệ' | 'ë' | 'ē' | 'ė' | 'ę'
        | 'ě' => 'e',
        'ì' | 'í' | 'ỉ' | 'ĩ' | 'ị' | 'î' | 'ï' | 'ī' => 'i',
        'ò' | 'ó' | 'ỏ' | 'õ' | 'ọ' | 'ô' | 'ồ' | 'ố' | 'ổ' | 'ỗ' | 'ộ' | 'ơ' | 'ờ' | 'ớ' | 'ở'
        | 'ỡ' | 'ợ' | 'ö' | 'ø' | 'ō' | 'ő' => 'o',
        'ù' | 'ú' | 'ủ' | 'ũ' | 'ụ' | 'ư' | 'ừ' | 'ứ' | 'ử' | 'ữ' | 'ự' | 'û' | 'ü' | 'ū' | 'ů'
        | 'ű' => 'u',
        'ỳ' | 'ý' | 'ỷ' | 'ỹ' | 'ỵ' | 'ÿ' => 'y',
        'đ' | 'ď' => 'd',
        'ç' | 'ć' | 'č' => 'c',
        'ñ' | 'ń' | 'ň' => 'n',
        'ś' | 'š' | 'ş' => 's',
        'ź' | 'ż' | 'ž' => 'z',
        'ł' => 'l',
        'ř' => 'r',
        'ğ' => 'g',
        other => other,
    })
}
