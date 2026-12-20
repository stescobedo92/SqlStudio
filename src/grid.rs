//! Sort, filter and summarize the rows a query already loaded. A view is a
//! list of row indices into the grid. The result itself never changes and
//! nothing here talks to the server.
use crate::db::Grid;
use std::cmp::Ordering;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction {
    Ascending,
    Descending,
}

/// A number exactly as the driver printed it: `digits × 10^exponent`, with
/// neither leading nor trailing zeros in `digits`. Zero has no digits.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Decimal {
    negative: bool,
    digits: Vec<u8>,
    exponent: i64,
}

// Plain or scientific notation, as SqlClient and SQLite format numbers.
// Anything else, such as NaN or a localized separator, is not a number here.
fn split_number(text: &str) -> Option<(bool, &str, &str, i64)> {
    let text = text.trim();
    let (negative, text) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let (mantissa, exponent) = match text.find(['e', 'E']) {
        Some(i) => (&text[..i], text[i + 1..].parse::<i64>().ok()?),
        None => (text, 0),
    };
    let (int, frac) = mantissa.split_once('.').unwrap_or((mantissa, ""));
    if int.is_empty() && frac.is_empty()
        || !int.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit())
        || exponent.unsigned_abs() > 1 << 20
    {
        return None;
    }
    Some((negative, int, frac, exponent))
}

impl Decimal {
    pub fn parse(text: &str) -> Option<Self> {
        let (negative, int, frac, exponent) = split_number(text)?;
        let mut digits: Vec<u8> = int.bytes().chain(frac.bytes()).map(|b| b - b'0').collect();
        let mut exponent = exponent - frac.len() as i64;
        let lead = digits.iter().take_while(|d| **d == 0).count();
        digits.drain(..lead);
        while digits.last() == Some(&0) {
            digits.pop();
            exponent += 1;
        }
        if digits.is_empty() {
            return Some(Self {
                negative: false,
                digits,
                exponent: 0,
            });
        }
        Some(Self {
            negative,
            digits,
            exponent,
        })
    }

    fn sign(&self) -> i8 {
        match (self.digits.is_empty(), self.negative) {
            (true, _) => 0,
            (false, true) => -1,
            (false, false) => 1,
        }
    }
}

impl Ord for Decimal {
    fn cmp(&self, other: &Self) -> Ordering {
        let sign = self.sign();
        if sign != other.sign() || sign == 0 {
            return sign.cmp(&other.sign());
        }
        // Compare the position of the leading digit, then the digits themselves.
        let magnitude = (self.digits.len() as i64 + self.exponent)
            .cmp(&(other.digits.len() as i64 + other.exponent))
            .then_with(|| {
                let n = self.digits.len().max(other.digits.len());
                (0..n)
                    .map(|i| {
                        let digit = |d: &Self| d.digits.get(i).copied().unwrap_or(0);
                        digit(self).cmp(&digit(other))
                    })
                    .find(|o| o.is_ne())
                    .unwrap_or(Ordering::Equal)
            });
        if sign < 0 {
            magnitude.reverse()
        } else {
            magnitude
        }
    }
}

impl PartialOrd for Decimal {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// `units / 10^scale` with the scale the text was written with, if it fits.
fn scaled(text: &str) -> Option<(i128, u32)> {
    let (negative, int, frac, exponent) = split_number(text)?;
    let mut units: i128 = 0;
    for b in int.bytes().chain(frac.bytes()) {
        units = units.checked_mul(10)?.checked_add(i128::from(b - b'0'))?;
    }
    let scale = frac.len() as i64 - exponent;
    let (units, scale) = if scale < 0 {
        (
            units.checked_mul(10i128.checked_pow(u32::try_from(-scale).ok()?)?)?,
            0,
        )
    } else {
        (units, u32::try_from(scale).ok().filter(|s| *s <= 38)?)
    };
    Some((if negative { -units } else { units }, scale))
}

fn rescale(units: i128, from: u32, to: u32) -> Option<i128> {
    units.checked_mul(10i128.checked_pow(to.checked_sub(from)?)?)
}

fn add((a, sa): (i128, u32), (b, sb): (i128, u32)) -> Option<(i128, u32)> {
    let scale = sa.max(sb);
    Some((
        rescale(a, sa, scale)?.checked_add(rescale(b, sb, scale)?)?,
        scale,
    ))
}

fn format(units: i128, scale: u32) -> String {
    let digits = units.unsigned_abs().to_string();
    let sign = if units < 0 { "-" } else { "" };
    if scale == 0 {
        return format!("{sign}{digits}");
    }
    let scale = scale as usize;
    let padded = format!("{digits:0>width$}", width = scale + 1);
    let (int, frac) = padded.split_at(padded.len() - scale);
    format!("{sign}{int}.{frac}")
}

// Six more digits than the values have, rounded half away from zero.
fn average(units: i128, scale: u32, count: usize) -> Option<String> {
    const EXTRA: u32 = 6;
    let total = rescale(units, 0, EXTRA)?;
    let count = i128::try_from(count).ok()?;
    let mut quotient = total / count;
    if (total % count).unsigned_abs() * 2 >= count.unsigned_abs() {
        quotient = quotient.checked_add(total.signum())?;
    }
    let text = format(quotient, scale + EXTRA);
    let keep = text.len() - EXTRA as usize;
    let trimmed = text[keep..].trim_end_matches('0');
    let text = format!("{}{trimmed}", &text[..keep]);
    Some(text.trim_end_matches('.').to_owned())
}

/// The marker the driver sent for one cell: `n` number, `b` boolean, `s` text.
pub fn kind(grid: &Grid, row: usize, col: usize) -> u8 {
    grid.kinds
        .get(row)
        .and_then(|kinds| kinds.as_bytes().get(col))
        .copied()
        .unwrap_or(b's')
}

enum Key {
    Number(Decimal),
    Bool(bool),
    Text(String),
}

impl Key {
    // NULL is `None`. A value the driver marked as a number or a boolean but
    // that does not parse as one sorts with text, after the typed values.
    fn of(grid: &Grid, row: usize, col: usize) -> Option<Self> {
        let text = grid.rows.get(row)?.get(col)?.as_deref()?;
        let typed = match kind(grid, row, col) {
            b'n' => Decimal::parse(text).map(Key::Number),
            b'b' => match text.trim().to_ascii_lowercase().as_str() {
                "true" | "1" => Some(Key::Bool(true)),
                "false" | "0" => Some(Key::Bool(false)),
                _ => None,
            },
            _ => None,
        };
        Some(typed.unwrap_or_else(|| Key::Text(text.to_lowercase())))
    }

    fn rank(&self) -> u8 {
        match self {
            Key::Number(_) => 0,
            Key::Bool(_) => 1,
            Key::Text(_) => 2,
        }
    }

    fn compare(&self, other: &Self) -> Ordering {
        match (self, other) {
            (Key::Number(a), Key::Number(b)) => a.cmp(b),
            (Key::Bool(a), Key::Bool(b)) => a.cmp(b),
            (Key::Text(a), Key::Text(b)) => a.cmp(b),
            _ => self.rank().cmp(&other.rank()),
        }
    }
}

/// Loaded rows that contain `filter` in any column, in the requested order.
/// The match ignores case and never matches NULL. The sort is stable, so equal
/// values keep their loaded order in both directions, and NULLs always go last.
pub fn order(grid: &Grid, sort: Option<(usize, Direction)>, filter: &str) -> Vec<usize> {
    let needle = filter.to_lowercase();
    let rows = (0..grid.rows.len()).filter(|&i| {
        needle.is_empty()
            || grid.rows[i]
                .iter()
                .flatten()
                .any(|value| value.to_lowercase().contains(&needle))
    });
    let Some((col, direction)) = sort.filter(|(col, _)| *col < grid.columns.len()) else {
        return rows.collect();
    };
    let mut keyed: Vec<_> = rows.map(|i| (i, Key::of(grid, i, col))).collect();
    keyed.sort_by(|(_, a), (_, b)| match (a, b) {
        (None, None) => Ordering::Equal,
        (None, Some(_)) => Ordering::Greater,
        (Some(_), None) => Ordering::Less,
        (Some(a), Some(b)) if direction == Direction::Descending => b.compare(a),
        (Some(a), Some(b)) => a.compare(b),
    });
    keyed.into_iter().map(|(i, _)| i).collect()
}

/// Totals for a selection. Numeric values stay exact. `None` means overflow.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Summary {
    pub count: usize,
    pub numbers: usize,
    pub sum: Option<String>,
    pub avg: Option<String>,
    pub min: Option<String>,
    pub max: Option<String>,
}

/// Count non-null cells. Cells the driver marked as numbers also get an exact
/// sum and average in scaled integers, plus the smallest and largest value as
/// written. A sum or average that leaves the `i128` range is `None`.
pub fn summarize<'a>(cells: impl IntoIterator<Item = (Option<&'a str>, u8)>) -> Summary {
    let mut summary = Summary::default();
    let mut total = Some((0, 0));
    let mut low: Option<(Decimal, &str)> = None;
    let mut high: Option<(Decimal, &str)> = None;
    for (value, kind) in cells {
        let Some(text) = value else { continue };
        summary.count += 1;
        let Some(number) = (kind == b'n').then(|| Decimal::parse(text)).flatten() else {
            continue;
        };
        summary.numbers += 1;
        total = total.and_then(|sum| add(sum, scaled(text)?));
        let text = text.trim();
        if low.as_ref().is_none_or(|(min, _)| number < *min) {
            low = Some((number.clone(), text));
        }
        if high.as_ref().is_none_or(|(max, _)| number > *max) {
            high = Some((number, text));
        }
    }
    if summary.numbers > 0 {
        summary.sum = total.map(|(units, scale)| format(units, scale));
        summary.avg = total.and_then(|(units, scale)| average(units, scale, summary.numbers));
        summary.min = low.map(|(_, text)| text.to_owned());
        summary.max = high.map(|(_, text)| text.to_owned());
    }
    summary
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid(kinds: &str, values: &[Option<&str>]) -> Grid {
        Grid {
            columns: vec!["value".into()],
            rows: values.iter().map(|v| vec![v.map(str::to_owned)]).collect(),
            kinds: kinds.chars().map(String::from).collect(),
            truncated: false,
        }
    }

    fn sorted(g: &Grid, direction: Direction) -> Vec<Option<&str>> {
        order(g, Some((0, direction)), "")
            .into_iter()
            .map(|i| g.rows[i][0].as_deref())
            .collect()
    }

    #[test]
    fn numbers_sort_by_value_including_decimals_negatives_and_exponents() {
        let g = grid(
            "nnnnnnnn",
            &[
                Some("10"),
                Some("9"),
                Some("-1.25"),
                Some("-1.5"),
                Some("123.4500"),
                Some("1E+3"),
                Some("0.000"),
                Some("99999999999999999999999999999999999999.5"),
            ],
        );
        assert_eq!(
            sorted(&g, Direction::Ascending),
            [
                Some("-1.5"),
                Some("-1.25"),
                Some("0.000"),
                Some("9"),
                Some("10"),
                Some("123.4500"),
                Some("1E+3"),
                Some("99999999999999999999999999999999999999.5"),
            ]
        );
        assert_eq!(
            sorted(&g, Direction::Descending)[..2],
            [
                Some("99999999999999999999999999999999999999.5"),
                Some("1E+3")
            ]
        );
        assert!(Decimal::parse("1.50") == Decimal::parse("1.5"));
        for bad in ["", ".", "-", "1,5", "0x1F", "NaN", "Infinity", "1e"] {
            assert!(Decimal::parse(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn booleans_sort_false_before_true() {
        let g = grid("bbb", &[Some("True"), Some("False"), Some("True")]);
        assert_eq!(order(&g, Some((0, Direction::Ascending)), ""), [1, 0, 2]);
        assert_eq!(order(&g, Some((0, Direction::Descending)), ""), [0, 2, 1]);
    }

    #[test]
    fn text_ignores_case_and_keeps_ties_in_loaded_order() {
        let g = grid(
            "sssss",
            &[
                Some("beta"),
                Some("Alpha"),
                Some("alpha"),
                Some("Ápice"),
                Some("ALPHA"),
            ],
        );
        assert_eq!(
            order(&g, Some((0, Direction::Ascending)), ""),
            [1, 2, 4, 0, 3]
        );
        // Descending reverses the values, not the order of equal ones.
        assert_eq!(
            order(&g, Some((0, Direction::Descending)), ""),
            [3, 0, 1, 2, 4]
        );
        // Text that looks numeric stays text when the driver marked it so.
        let codes = grid("ss", &[Some("10"), Some("9")]);
        assert_eq!(order(&codes, Some((0, Direction::Ascending)), ""), [0, 1]);
    }

    #[test]
    fn nulls_go_last_in_both_directions_and_kinds_do_not_mix() {
        let g = grid("nsnsn", &[Some("2"), None, Some("1"), Some("abc"), None]);
        assert_eq!(
            order(&g, Some((0, Direction::Ascending)), ""),
            [2, 0, 3, 1, 4]
        );
        assert_eq!(
            order(&g, Some((0, Direction::Descending)), ""),
            [3, 0, 2, 1, 4]
        );
        assert_eq!(order(&g, None, ""), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn filter_matches_any_column_without_case_and_skips_nulls() {
        let g = Grid {
            columns: vec!["city".into(), "note".into()],
            rows: vec![
                vec![Some("MÉXICO".into()), None],
                vec![Some("Lima".into()), Some("Straße 😀".into())],
                vec![None, Some("lima".into())],
                vec![Some("Quito".into()), None],
            ],
            kinds: vec![],
            truncated: false,
        };
        assert_eq!(order(&g, None, "méx"), [0]);
        assert_eq!(order(&g, None, "STRASSE"), Vec::<usize>::new());
        assert_eq!(order(&g, None, "straße 😀"), [1]);
        assert_eq!(order(&g, None, "LIMA"), [1, 2]);
        assert_eq!(order(&g, None, "null"), Vec::<usize>::new());
        assert_eq!(
            order(&g, Some((0, Direction::Descending)), "i"),
            [3, 0, 1, 2]
        );
    }

    #[test]
    fn summary_is_exact_for_decimals() {
        let cells = [
            (Some("0.1"), b'n'),
            (Some("0.2"), b'n'),
            (None, b's'),
            (Some("text"), b's'),
            (Some("True"), b'b'),
            (Some("-0.05"), b'n'),
        ];
        let s = summarize(cells);
        assert_eq!(s.count, 5);
        assert_eq!(s.numbers, 3);
        assert_eq!(s.sum.as_deref(), Some("0.25"));
        assert_eq!(s.avg.as_deref(), Some("0.08333333"));
        assert_eq!(s.min.as_deref(), Some("-0.05"));
        assert_eq!(s.max.as_deref(), Some("0.2"));
        let whole = summarize([(Some("1"), b'n'), (Some("2"), b'n')]);
        assert_eq!(
            (whole.sum.as_deref(), whole.avg.as_deref()),
            (Some("3"), Some("1.5"))
        );
        let money = summarize([(Some("10.10"), b'n'), (Some("1E+2"), b'n')]);
        assert_eq!(
            (money.sum.as_deref(), money.avg.as_deref()),
            (Some("110.10"), Some("55.05"))
        );
        let none = summarize([(Some("a"), b's'), (None, b'n')]);
        assert_eq!((none.count, none.numbers, none.sum), (1, 0, None));
    }

    #[test]
    fn summary_reports_overflow_without_losing_min_and_max() {
        let big = "99999999999999999999999999999999999999";
        let s = summarize([(Some(big), b'n'), (Some(big), b'n'), (Some("1"), b'n')]);
        assert_eq!(s.numbers, 3);
        assert_eq!((s.sum, s.avg), (None, None));
        assert_eq!((s.min.as_deref(), s.max.as_deref()), (Some("1"), Some(big)));
        let tiny = summarize([(Some("1E-300"), b'n')]);
        assert_eq!(tiny.sum, None);
        assert_eq!(tiny.min.as_deref(), Some("1E-300"));
    }
}
