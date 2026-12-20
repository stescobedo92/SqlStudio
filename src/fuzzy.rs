//! Fuzzy matching for the command palette. A text that starts with the query
//! beats one where the query starts its words, which beats one that only
//! holds the query's characters in order. Case is ignored.

/// How a query matched, best first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    /// The text starts with the query.
    Prefix,
    /// The query is made of the beginnings of words of the text, in order,
    /// as `est plan` or `dep` for "Display estimated plan".
    WordStart,
    /// The characters of the query appear in the text in order.
    Subsequence,
}

/// A match. Within a class, a lower cost is a better match.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Match {
    pub class: Class,
    pub cost: usize,
}

/// Longer queries only compare their first characters.
pub const MAX_QUERY: usize = 64;
/// Word starts are looked for in the first words of a text only.
const MAX_WORDS: usize = 32;

fn fold(text: &str) -> Vec<char> {
    text.chars().flat_map(char::to_lowercase).collect()
}

/// Runs of letters and digits, also split where a lowercase letter meets an
/// uppercase one, as in `OrderDetails`.
fn words(text: &str) -> Vec<Vec<char>> {
    let mut words: Vec<Vec<char>> = Vec::new();
    let mut previous: Option<char> = None;
    for c in text.chars() {
        if c.is_alphanumeric() {
            let starts = previous
                .is_none_or(|p| !p.is_alphanumeric() || p.is_lowercase() && c.is_uppercase());
            if starts {
                if words.len() == MAX_WORDS {
                    break;
                }
                words.push(Vec::new());
            }
            if let Some(word) = words.last_mut() {
                word.extend(c.to_lowercase());
            }
        }
        previous = Some(c);
    }
    words
}

/// The query as beginnings of words, in order. The cost counts skipped words.
fn word_start(query: &[char], words: &[Vec<char>]) -> Option<usize> {
    // Positions of the query and first words that cannot finish the match.
    fn rest(
        query: &[char],
        at: usize,
        words: &[Vec<char>],
        from: usize,
        dead: &mut std::collections::HashSet<(usize, usize)>,
    ) -> Option<usize> {
        if at == query.len() {
            return Some(0);
        }
        if dead.contains(&(at, from)) {
            return None;
        }
        for (i, word) in words.iter().enumerate().skip(from) {
            let common = word
                .iter()
                .zip(&query[at..])
                .take_while(|(a, b)| a == b)
                .count();
            for taken in (1..=common).rev() {
                if let Some(skipped) = rest(query, at + taken, words, i + 1, dead) {
                    return Some(skipped + i - from);
                }
            }
        }
        dead.insert((at, from));
        None
    }
    rest(query, 0, words, 0, &mut Default::default())
}

/// The query's characters in order. The cost grows with the gaps between
/// them and with how late the first one appears.
fn subsequence(query: &[char], text: &[char]) -> Option<usize> {
    let mut wanted = query.iter().peekable();
    let (mut first, mut last) = (None, 0);
    for (i, c) in text.iter().enumerate() {
        if wanted.peek() == Some(&c) {
            wanted.next();
            first.get_or_insert(i);
            last = i;
        }
    }
    if wanted.peek().is_some() {
        return None;
    }
    let first = first.unwrap_or(0);
    Some(2 * (last + 1 - first - query.len()) + first)
}

/// How `query` matches `text`, or `None`. An empty query matches everything.
pub fn score(query: &str, text: &str) -> Option<Match> {
    let query: Vec<char> = fold(
        &query
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .chars()
            .take(MAX_QUERY)
            .collect::<String>(),
    );
    if query.is_empty() {
        return Some(Match {
            class: Class::Prefix,
            cost: 0,
        });
    }
    let folded = fold(text);
    if folded.starts_with(&query) {
        return Some(Match {
            class: Class::Prefix,
            cost: folded.len() - query.len(),
        });
    }
    let compact: Vec<char> = query.into_iter().filter(|c| *c != ' ').collect();
    if let Some(cost) = word_start(&compact, &words(text)) {
        return Some(Match {
            class: Class::WordStart,
            cost,
        });
    }
    subsequence(&compact, &folded).map(|cost| Match {
        class: Class::Subsequence,
        cost,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn class(query: &str, text: &str) -> Option<Class> {
        score(query, text).map(|m| m.class)
    }

    #[test]
    fn prefix_beats_word_starts_which_beat_subsequences() {
        assert_eq!(class("", "Anything"), Some(Class::Prefix));
        assert_eq!(class("pl", "Plan"), Some(Class::Prefix));
        assert_eq!(class("  CLOSE   tab ", "Close tab"), Some(Class::Prefix));
        assert_eq!(
            class("plan", "Display estimated plan"),
            Some(Class::WordStart)
        );
        assert_eq!(
            class("est plan", "Display estimated plan"),
            Some(Class::WordStart)
        );
        assert_eq!(
            class("dep", "Display estimated plan"),
            Some(Class::WordStart)
        );
        assert_eq!(class("ordd", "dbo.OrderDetails"), Some(Class::WordStart));
        assert_eq!(class("pestaña", "Cerrar pestaña"), Some(Class::WordStart));
        assert_eq!(
            class("dsp", "Display estimated plan"),
            Some(Class::Subsequence)
        );
        assert_eq!(class("xyz", "Display estimated plan"), None);
        assert_eq!(class("planes", "Plan"), None);
        let ranked = |query: &str| {
            let mut texts = [
                "Display estimated plan",
                "Explain",
                "Plan",
                "Include actual plan",
                "Replace…",
            ];
            texts.sort_by_key(|text| score(query, text).map(|m| (m.class, m.cost)));
            texts
                .into_iter()
                .filter(|text| score(query, text).is_some())
                .collect::<Vec<_>>()
        };
        assert_eq!(
            ranked("pla"),
            [
                "Plan",
                "Display estimated plan",
                "Include actual plan",
                "Explain",
                "Replace…"
            ]
        );
    }

    #[test]
    fn shorter_and_tighter_matches_cost_less() {
        let cost = |query: &str, text: &str| score(query, text).unwrap().cost;
        // Without a query, every text matches equally and keeps its order.
        assert_eq!(cost(" ", "Short"), cost("", "A much longer text"));
        assert!(cost("plan", "Plan") < cost("plan", "Plan cache"));
        assert!(cost("plan", "Display plan") < cost("plan", "Display estimated plan"));
        assert!(cost("sls", "Sales") < cost("sls", "Store locations"));
    }

    #[test]
    fn long_or_repetitive_input_stays_cheap() {
        let text = "a ".repeat(500);
        let query = "a".repeat(10_000);
        assert!(score(&query, &text).is_some());
        assert!(score(&format!("b{query}"), &text).is_none());
    }
}
