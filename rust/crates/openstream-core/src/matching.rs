//! Source-neutral title matching.

#![forbid(unsafe_code)]
use unicode_casefold::UnicodeCaseFold;
use unicode_normalization::{UnicodeNormalization, char::is_combining_mark};

pub fn normalize_text(value: String) -> Result<String, String> {
    Ok(normalize(&value))
}

fn normalize(value: &str) -> String {
    let decomposed: String = value.nfkd().filter(|c| !is_combining_mark(*c)).collect();
    let folded: String = decomposed.case_fold().collect();
    folded
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn compact_text(value: String) -> Result<String, String> {
    Ok(normalize(&value).replace(' ', ""))
}

fn meaningful<'a>(tokens: &[&'a str]) -> Vec<&'a str> {
    tokens
        .iter()
        .copied()
        .filter(|t| !matches!(*t, "a" | "an" | "the" | "of" | "and" | "in" | "to" | "for"))
        .collect()
}

fn prefix(text: &str) -> String {
    text.chars().take(4).collect()
}

// Ratios use the same longest matching block rule as difflib.SequenceMatcher.
fn ratio(a: &str, b: &str) -> f64 {
    let a: Vec<char> = a.chars().collect();
    let b: Vec<char> = b.chars().collect();
    if a.is_empty() && b.is_empty() {
        return 1.0;
    }
    let mut popular = std::collections::HashMap::<char, usize>::new();
    if b.len() >= 200 {
        for &c in &b {
            *popular.entry(c).or_default() += 1;
        }
    }
    let mut ranges = vec![(0, a.len(), 0, b.len())];
    let mut matched = 0;
    while let Some((alo, ahi, blo, bhi)) = ranges.pop() {
        let (mut best_i, mut best_j, mut size) = (alo, blo, 0);
        let mut previous = std::collections::HashMap::<usize, usize>::new();
        for (i, &ac) in a.iter().enumerate().take(ahi).skip(alo) {
            let mut current = std::collections::HashMap::new();
            for (j, &bc) in b.iter().enumerate().take(bhi).skip(blo) {
                if ac == bc && popular.get(&bc).copied().unwrap_or(0) <= b.len() / 100 + 1 {
                    let n = if j > blo {
                        previous.get(&(j - 1)).copied().unwrap_or(0) + 1
                    } else {
                        1
                    };
                    current.insert(j, n);
                    if n > size {
                        best_i = i + 1 - n;
                        best_j = j + 1 - n;
                        size = n;
                    }
                }
            }
            previous = current;
        }
        while best_i > alo && best_j > blo && a[best_i - 1] == b[best_j - 1] {
            best_i -= 1;
            best_j -= 1;
            size += 1;
        }
        while best_i + size < ahi && best_j + size < bhi && a[best_i + size] == b[best_j + size] {
            size += 1;
        }
        if size > 0 {
            matched += size;
            if alo < best_i && blo < best_j {
                ranges.push((alo, best_i, blo, best_j));
            }
            if best_i + size < ahi && best_j + size < bhi {
                ranges.push((best_i + size, ahi, best_j + size, bhi));
            }
        }
    }
    2.0 * matched as f64 / (a.len() + b.len()) as f64
}

fn anchor(query: &[&str], title: &[&str]) -> bool {
    let query = meaningful(query);
    if query.is_empty() {
        return false;
    }
    for token in &query {
        if title.contains(token) {
            return true;
        }
        if token.chars().count() < 4 {
            continue;
        }
        let p = prefix(token);
        if title
            .iter()
            .any(|candidate| candidate.starts_with(&p) || token.starts_with(&prefix(candidate)))
        {
            return true;
        }
        if title
            .iter()
            .any(|candidate| ratio(token, candidate) >= 0.72)
        {
            return true;
        }
    }
    let cq = query.concat();
    let ct = title.concat();
    !cq.is_empty()
        && !ct.is_empty()
        && (ct.starts_with(&prefix(&cq)) || cq.starts_with(&prefix(&ct)))
        && ratio(&cq, &ct) >= 0.72
}

fn ordered(needles: &[&str], haystack: &[&str]) -> bool {
    let mut position = 0;
    for needle in needles {
        let Some(offset) = haystack[position..].iter().position(|v| v == needle) else {
            return false;
        };
        position += offset + 1;
    }
    true
}

fn score(title: &str, query: &str, mode: &str) -> Option<(u8, f64)> {
    let t = normalize(title);
    let q = normalize(query);
    if q.is_empty() || t.is_empty() {
        return None;
    }
    if mode == "strict" {
        return t.contains(&q).then_some((2, 1.0));
    }
    if t == q {
        return Some((5, 1.0));
    }
    let ct = t.replace(' ', "");
    let cq = q.replace(' ', "");
    if ct == cq {
        return Some((4, 1.0));
    }
    let tt: Vec<_> = t.split_whitespace().collect();
    let qt: Vec<_> = q.split_whitespace().collect();
    if ct.contains(&cq) && anchor(&qt, &tt) {
        return Some((
            4,
            cq.chars().count() as f64 / ct.chars().count().max(1) as f64,
        ));
    }
    let mq = meaningful(&qt);
    let mt = meaningful(&tt);
    let set: std::collections::HashSet<_> = mt.iter().copied().collect();
    if !mq.is_empty()
        && mq
            .iter()
            .all(|token| set.contains(token) || (token.chars().count() >= 4 && ct.contains(*token)))
    {
        let in_title: Vec<_> = mq
            .iter()
            .copied()
            .filter(|token| set.contains(token))
            .collect();
        let bonus = if ordered(&in_title, &tt) { 0.05 } else { 0.0 };
        return Some((3, mq.len() as f64 / set.len().max(1) as f64 + bonus));
    }
    if t.contains(&q) {
        return Some((
            2,
            q.chars().count() as f64 / t.chars().count().max(1) as f64,
        ));
    }
    if cq.chars().count() < 4 || !anchor(&qt, &tt) {
        return None;
    }
    let r = ratio(&cq, &ct);
    if r >= 0.84 {
        return Some((1, r));
    }
    let queries: Vec<_> = mq.into_iter().filter(|s| s.chars().count() >= 3).collect();
    let titles: Vec<_> = mt.into_iter().filter(|s| s.chars().count() >= 3).collect();
    if queries.is_empty() || titles.is_empty() {
        return None;
    }
    let mut total = 0.0;
    for token in &queries {
        let best = titles
            .iter()
            .map(|candidate| ratio(token, candidate))
            .fold(0.0, f64::max);
        if best < 0.88 {
            return None;
        }
        total += best;
    }
    Some((1, total / queries.len() as f64 - 0.05))
}

pub fn match_score(
    title: String,
    query: String,
    mode: String,
) -> Result<Option<serde_json::Value>, String> {
    Ok(score(&title, &query, &mode)
        .map(|(tier, value)| serde_json::json!({"$tuple": [tier, value]})))
}

pub fn matches(title: String, query: Option<String>, mode: String) -> Result<bool, String> {
    Ok(query
        .as_deref()
        .is_none_or(|q| q.is_empty() || score(&title, q, &mode).is_some()))
}
