//! Query parameters. Before an editor run, SQL Studio looks for `@variables`
//! that the script uses but never declares, and the user gives each one a
//! type and a value. The values travel to the driver beside the SQL and are
//! bound as real parameters to the command of each batch that uses them.
//! Nothing here builds SQL text from a value, and nothing here runs SQL.
use crate::preferences::Translate;
use serde::{Deserialize, Serialize};

/// The types the dialog offers, each with the size it starts with.
pub const TYPES: [&str; 9] = [
    "int",
    "bigint",
    "decimal(18,2)",
    "nvarchar(4000)",
    "varchar(8000)",
    "date",
    "datetime2",
    "bit",
    "uniqueidentifier",
];
/// When nothing in the script tells the type: the size ADO.NET itself
/// declares for text, so every value fits.
pub const DEFAULT_TYPE: &str = "nvarchar(4000)";
/// One value, at most.
pub const MAX_VALUE: usize = 64 * 1024;
/// Parameters in one run, at most.
pub const MAX_PARAMETERS: usize = 100;

/// A parameter type, as the driver binds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Int,
    BigInt,
    /// Precision and scale.
    Decimal(u8, u8),
    /// Length in UTF-16 code units, or `max`.
    NVarChar(Option<u16>),
    VarChar(Option<u16>),
    Date,
    DateTime2,
    Bit,
    UniqueIdentifier,
}

/// Why a value does not fit its type.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Invalid {
    /// A whole number in this range.
    Integer(i64, i64),
    /// Digits before and after the decimal point.
    Decimal(u8, u8),
    /// More characters than the length.
    Long(u16),
    Date,
    DateTime,
    Bit,
    Guid,
    TooLarge,
}

impl Invalid {
    pub fn message(self, t: Translate) -> String {
        match self {
            Self::Integer(min, max) => format!(
                "{} {min} {} {max}.",
                t("Enter a whole number from", "Escribe un número entero de"),
                t("to", "a")
            ),
            Self::Decimal(before, after) => format!(
                "{} {before} {} {after} {}",
                t("Enter a number with up to", "Escribe un número con hasta"),
                t(
                    "digits before the point and",
                    "dígitos antes del punto y"
                ),
                t("after it.", "después.")
            ),
            Self::Long(n) => format!(
                "{} {n} {}",
                t("Use up to", "Usa hasta"),
                t("characters.", "caracteres.")
            ),
            Self::Date => t(
                "Enter a date as YYYY-MM-DD.",
                "Escribe una fecha como AAAA-MM-DD.",
            )
            .into(),
            Self::DateTime => t(
                "Enter a date and time as YYYY-MM-DD HH:MM:SS, with up to 7 decimals for the seconds.",
                "Escribe fecha y hora como AAAA-MM-DD HH:MM:SS, con hasta 7 decimales en los segundos.",
            )
            .into(),
            Self::Bit => t("Enter 1, 0, true or false.", "Escribe 1, 0, true o false.").into(),
            Self::Guid => t(
                "Enter a uniqueidentifier such as 6F9619FF-8B86-D011-B42D-00C04FC964FF.",
                "Escribe un uniqueidentifier como 6F9619FF-8B86-D011-B42D-00C04FC964FF.",
            )
            .into(),
            Self::TooLarge => t(
                "Keep the value under 64 KiB.",
                "Limita el valor a 64 KiB.",
            )
            .into(),
        }
    }
}

/// A run of 1 to 4 ASCII digits.
fn digits(text: &str) -> Option<u16> {
    (!text.is_empty() && text.len() <= 4 && text.bytes().all(|b| b.is_ascii_digit()))
        .then(|| text.parse().ok())
        .flatten()
}

fn length(text: &str, max: u16) -> Option<Option<u16>> {
    if text == "max" {
        return Some(None);
    }
    digits(text).filter(|n| (1..=max).contains(n)).map(Some)
}

/// `YYYY-MM-DD` with a real calendar day from year 1.
fn date(text: &str) -> bool {
    let b = text.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    let number = |range: std::ops::Range<usize>| {
        let part = &text[range];
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse::<u32>().ok())
            .flatten()
    };
    match (number(0..4), number(5..7), number(8..10)) {
        (Some(y), Some(m), Some(d)) if y >= 1 => {
            chrono::NaiveDate::from_ymd_opt(y as i32, m, d).is_some()
        }
        _ => false,
    }
}

/// `HH:MM`, `HH:MM:SS` or `HH:MM:SS.fffffff`, two digits each.
fn time(text: &str) -> bool {
    let (clock, fraction) = match text.split_once('.') {
        Some((clock, fraction)) => (clock, Some(fraction)),
        None => (text, None),
    };
    let parts: Vec<&str> = clock.split(':').collect();
    let two = |p: &str| p.len() == 2 && p.bytes().all(|c| c.is_ascii_digit());
    if !(2..=3).contains(&parts.len()) || !parts.iter().all(|p| two(p)) {
        return false;
    }
    if fraction.is_some_and(|f| {
        parts.len() < 3 || f.is_empty() || f.len() > 7 || !f.bytes().all(|c| c.is_ascii_digit())
    }) {
        return false;
    }
    let n = |i: usize| parts.get(i).map_or(0, |p| p.parse::<u32>().unwrap_or(99));
    chrono::NaiveTime::from_hms_opt(n(0), n(1), n(2)).is_some()
}

fn guid(text: &str) -> bool {
    let inner = match text.strip_prefix('{') {
        Some(rest) => match rest.strip_suffix('}') {
            Some(inner) => inner,
            None => return false,
        },
        None => text,
    };
    let groups: Vec<&str> = inner.split('-').collect();
    groups.len() == 5
        && groups
            .iter()
            .zip([8, 4, 4, 4, 12])
            .all(|(g, n)| g.len() == n && g.bytes().all(|c| c.is_ascii_hexdigit()))
}

impl Kind {
    /// Parses a type such as `decimal(10, 2)` or `NVARCHAR(max)`. Only the
    /// types of [`TYPES`] are accepted.
    pub fn parse(text: &str) -> Option<Self> {
        let compact: String = text
            .chars()
            .filter(|c| !c.is_whitespace())
            .collect::<String>()
            .to_ascii_lowercase();
        let (head, args) = match compact.split_once('(') {
            Some((head, rest)) => (head, Some(rest.strip_suffix(')')?)),
            None => (compact.as_str(), None),
        };
        Some(match (head, args) {
            ("int", None) => Self::Int,
            ("bigint", None) => Self::BigInt,
            ("date", None) => Self::Date,
            ("datetime2", None) => Self::DateTime2,
            ("bit", None) => Self::Bit,
            ("uniqueidentifier", None) => Self::UniqueIdentifier,
            ("decimal" | "numeric", Some(args)) => {
                let (p, s) = args.split_once(',')?;
                let (p, s) = (digits(p)?, digits(s)?);
                if !(1..=38).contains(&p) || s > p {
                    return None;
                }
                Self::Decimal(p as u8, s as u8)
            }
            ("nvarchar", Some(n)) => Self::NVarChar(length(n, 4000)?),
            ("varchar", Some(n)) => Self::VarChar(length(n, 8000)?),
            _ => return None,
        })
    }

    /// The canonical spelling, such as `decimal(10,2)`.
    pub fn name(self) -> String {
        let size = |n: Option<u16>| n.map_or_else(|| "max".to_owned(), |n| n.to_string());
        match self {
            Self::Int => "int".into(),
            Self::BigInt => "bigint".into(),
            Self::Decimal(p, s) => format!("decimal({p},{s})"),
            Self::NVarChar(n) => format!("nvarchar({})", size(n)),
            Self::VarChar(n) => format!("varchar({})", size(n)),
            Self::Date => "date".into(),
            Self::DateTime2 => "datetime2".into(),
            Self::Bit => "bit".into(),
            Self::UniqueIdentifier => "uniqueidentifier".into(),
        }
    }

    /// Text types take a value exactly as typed. Others ignore spaces around it.
    pub fn text(self) -> bool {
        matches!(self, Self::NVarChar(_) | Self::VarChar(_))
    }

    /// Checks a value against the type before anything runs.
    pub fn check(self, value: &str) -> Result<(), Invalid> {
        if value.len() > MAX_VALUE {
            return Err(Invalid::TooLarge);
        }
        let v = if self.text() { value } else { value.trim() };
        let whole = |min: i64, max: i64| {
            let body = v.strip_prefix(['-', '+']).unwrap_or(v);
            let ok = !body.is_empty()
                && body.len() <= 19
                && body.bytes().all(|b| b.is_ascii_digit())
                && v.parse::<i64>().is_ok_and(|n| (min..=max).contains(&n));
            if ok {
                Ok(())
            } else {
                Err(Invalid::Integer(min, max))
            }
        };
        match self {
            Self::Int => whole(i32::MIN.into(), i32::MAX.into()),
            Self::BigInt => whole(i64::MIN, i64::MAX),
            Self::Decimal(p, s) => {
                let body = v.strip_prefix(['-', '+']).unwrap_or(v);
                let (int, fraction) = body.split_once('.').unwrap_or((body, ""));
                let only_digits = |t: &str| t.bytes().all(|b| b.is_ascii_digit());
                let ok = !(int.is_empty() && fraction.is_empty())
                    && only_digits(int)
                    && only_digits(fraction)
                    && int.trim_start_matches('0').len() <= usize::from(p - s)
                    && fraction.trim_end_matches('0').len() <= usize::from(s);
                if ok {
                    Ok(())
                } else {
                    Err(Invalid::Decimal(p - s, s))
                }
            }
            Self::NVarChar(n) | Self::VarChar(n) => match n {
                Some(n) if v.encode_utf16().count() > usize::from(n) => Err(Invalid::Long(n)),
                _ => Ok(()),
            },
            Self::Date if date(v) => Ok(()),
            Self::Date => Err(Invalid::Date),
            Self::DateTime2 => {
                let ok = date(v)
                    || v.len() > 11
                        && v.is_char_boundary(10)
                        && date(&v[..10])
                        && matches!(v.as_bytes()[10], b' ' | b'T')
                        && time(&v[11..]);
                if ok { Ok(()) } else { Err(Invalid::DateTime) }
            }
            Self::Bit
                if matches!(
                    v.to_ascii_lowercase().as_str(),
                    "0" | "1" | "true" | "false"
                ) =>
            {
                Ok(())
            }
            Self::Bit => Err(Invalid::Bit),
            Self::UniqueIdentifier if guid(v) => Ok(()),
            Self::UniqueIdentifier => Err(Invalid::Guid),
        }
    }
}

fn identifier(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '#' | '$' | '@')
}

/// A valid T-SQL variable name: `@`, a letter, `_` or `#`, then letters,
/// digits, `_`, `#`, `$` or `@`, up to 128 characters in all.
pub fn valid_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next() == Some('@')
        && chars
            .next()
            .is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '#'))
        && chars.all(identifier)
        && name.chars().count() <= 128
}

/// A parameter as the driver receives it. `batches` lists the batches, by
/// position, whose command gets it: only those that use it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Parameter {
    pub name: String,
    #[serde(rename = "type")]
    pub kind: String,
    /// `None` binds NULL.
    pub value: Option<String>,
    pub batches: Vec<usize>,
}

impl Parameter {
    /// A checked parameter, or why the value does not fit.
    pub fn new(
        name: &str,
        kind: Kind,
        value: Option<&str>,
        batches: Vec<usize>,
    ) -> Result<Self, Invalid> {
        let value = match value {
            Some(v) => {
                kind.check(v)?;
                Some(if kind.text() { v } else { v.trim() }.to_owned())
            }
            None => None,
        };
        Ok(Self {
            name: name.to_owned(),
            kind: kind.name(),
            value,
            batches,
        })
    }
}

/// A variable the script uses without declaring it, with what SQL Studio
/// could tell about its type. The driver reports these for T-SQL.
#[derive(Clone, Debug, Default, PartialEq, Eq, Deserialize)]
pub struct Variable {
    pub name: String,
    /// The inferred type, such as `date`, when the script tells it.
    #[serde(default, rename = "type")]
    pub kind: Option<String>,
    /// Where the type comes from, such as `o.OrderDate` or `'2026-12-01'`.
    #[serde(default)]
    pub hint: Option<String>,
    /// A column the variable is compared with, for the app to look up.
    #[serde(default)]
    pub schema: Option<String>,
    #[serde(default)]
    pub table: Option<String>,
    #[serde(default)]
    pub column: Option<String>,
    /// The alias or table written before the column, for the SQLite sample.
    #[serde(skip)]
    pub qualifier: Option<String>,
    #[serde(default)]
    pub batches: Vec<usize>,
}

/// A `@name` in the script, outside strings, comments and quoted names.
/// `@@` globals and names such as `a@b` are not variables.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Use {
    pub name: String,
    /// Byte offset of the `@`.
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Tok {
    Word(String),
    /// A `[name]`, `"name"` or `` `name` ``.
    Quoted(String),
    Var(String),
    Number(String),
    Text(String),
    Op(&'static str),
    Dot,
    Comma,
    Open,
    Other,
}

struct Token {
    tok: Tok,
    at: usize,
}

/// Splits SQL into the tokens that matter here. Comments vanish, and string
/// literals and quoted names become single tokens, so nothing inside them
/// is ever taken for a variable.
fn tokens(sql: &str) -> Vec<Token> {
    let chars: Vec<(usize, char)> = sql.char_indices().collect();
    let n = chars.len();
    let at = |i: usize| chars.get(i).map(|(_, c)| *c);
    let byte = |i: usize| chars.get(i).map_or(sql.len(), |(p, _)| *p);
    let mut out = vec![];
    let mut i = 0;
    while i < n {
        let (pos, c) = chars[i];
        let next = at(i + 1);
        let tok = match c {
            c if c.is_whitespace() => {
                i += 1;
                continue;
            }
            '-' if next == Some('-') => {
                while i < n && chars[i].1 != '\n' {
                    i += 1;
                }
                continue;
            }
            '/' if next == Some('*') => {
                let mut depth = 0;
                while i < n {
                    match (chars[i].1, at(i + 1)) {
                        ('/', Some('*')) => {
                            depth += 1;
                            i += 2;
                        }
                        ('*', Some('/')) => {
                            depth -= 1;
                            i += 2;
                            if depth == 0 {
                                break;
                            }
                        }
                        _ => i += 1,
                    }
                }
                continue;
            }
            '\'' | '"' | '[' | '`' => {
                let close = if c == '[' { ']' } else { c };
                let mut value = String::new();
                i += 1;
                while let Some(ch) = at(i) {
                    i += 1;
                    if ch != close {
                        value.push(ch);
                    } else if at(i) == Some(close) {
                        value.push(close);
                        i += 1;
                    } else {
                        break;
                    }
                }
                out.push(Token {
                    tok: if c == '\'' {
                        Tok::Text(value)
                    } else {
                        Tok::Quoted(value)
                    },
                    at: pos,
                });
                continue;
            }
            '@' if next == Some('@') => {
                i += 2;
                while at(i).is_some_and(identifier) {
                    i += 1;
                }
                Tok::Other
            }
            '@' if next.is_some_and(|c| c.is_alphabetic() || matches!(c, '_' | '#')) => {
                i += 1;
                while at(i).is_some_and(identifier) {
                    i += 1;
                }
                Tok::Var(sql[pos..byte(i)].to_owned())
            }
            c if c.is_ascii_digit() || c == '.' && next.is_some_and(|d| d.is_ascii_digit()) => {
                while at(i).is_some_and(|d| d.is_ascii_alphanumeric() || d == '.') {
                    i += 1;
                }
                Tok::Number(sql[pos..byte(i)].to_owned())
            }
            c if c.is_alphabetic() || matches!(c, '_' | '#') => {
                while at(i).is_some_and(identifier) {
                    i += 1;
                }
                Tok::Word(sql[pos..byte(i)].to_owned())
            }
            _ => {
                i += 1;
                match (c, next) {
                    ('<', Some('=')) | ('>', Some('=')) | ('!', Some('=')) | ('<', Some('>')) => {
                        i += 1;
                        Tok::Op(match (c, next) {
                            ('<', Some('=')) => "<=",
                            ('>', Some('=')) => ">=",
                            ('!', _) => "!=",
                            _ => "<>",
                        })
                    }
                    ('=', _) => Tok::Op("="),
                    ('<', _) => Tok::Op("<"),
                    ('>', _) => Tok::Op(">"),
                    ('.', _) => Tok::Dot,
                    (',', _) => Tok::Comma,
                    ('(', _) => Tok::Open,
                    _ => Tok::Other,
                }
            }
        };
        out.push(Token { tok, at: pos });
    }
    out
}

/// Every variable use, in order.
pub fn uses(sql: &str) -> Vec<Use> {
    tokens(sql)
        .into_iter()
        .filter_map(|t| match t.tok {
            Tok::Var(name) => Some(Use { name, at: t.at }),
            _ => None,
        })
        .collect()
}

/// The type of a number literal, such as `int` for `5` or `decimal(18,2)`
/// for `1.5`. Exponents tell nothing reliable.
fn number_kind(text: &str) -> Option<String> {
    if !text.bytes().all(|b| b.is_ascii_digit() || b == b'.') || text.matches('.').count() > 1 {
        return None;
    }
    let Some((int, fraction)) = text.split_once('.') else {
        return Some(match text.parse::<i64>() {
            Ok(n) if i32::try_from(n).is_ok() => "int".into(),
            Ok(_) => "bigint".into(),
            Err(_) => "decimal(38,0)".into(),
        });
    };
    let scale = fraction.len().clamp(2, 38);
    let precision = (int.trim_start_matches('0').len() + scale).clamp(18, 38);
    Some(format!("decimal({precision},{})", scale.min(precision)))
}

/// The type of a string literal: a date, a date and time or a
/// uniqueidentifier when it reads as one, otherwise text.
pub fn text_kind(value: &str, national: bool) -> String {
    if date(value) {
        "date".into()
    } else if Kind::DateTime2.check(value).is_ok() {
        "datetime2".into()
    } else if guid(value) {
        "uniqueidentifier".into()
    } else if national {
        DEFAULT_TYPE.into()
    } else {
        "varchar(8000)".into()
    }
}

const NOT_COLUMNS: [&str; 22] = [
    "AND",
    "BETWEEN",
    "BY",
    "CASE",
    "CURRENT_DATE",
    "CURRENT_TIMESTAMP",
    "ELSE",
    "END",
    "FALSE",
    "FROM",
    "HAVING",
    "IN",
    "IS",
    "LIKE",
    "NOT",
    "NULL",
    "ON",
    "OR",
    "SELECT",
    "THEN",
    "TRUE",
    "WHERE",
];

#[derive(Default)]
struct Inference {
    kind: Option<String>,
    hint: Option<String>,
    qualifier: Option<String>,
    column: Option<String>,
}

fn word(t: Option<&Token>, keyword: &str) -> bool {
    matches!(t.map(|t| &t.tok), Some(Tok::Word(w)) if w.eq_ignore_ascii_case(keyword))
}

fn name_of(t: Option<&Token>) -> Option<&str> {
    match t.map(|t| &t.tok)? {
        Tok::Word(w) if !NOT_COLUMNS.iter().any(|k| k.eq_ignore_ascii_case(w)) => Some(w),
        Tok::Quoted(w) => Some(w),
        _ => None,
    }
}

fn literal(t: &Token) -> Option<Inference> {
    let (kind, hint) = match &t.tok {
        Tok::Number(n) => (number_kind(n)?, n.clone()),
        Tok::Text(v) => {
            let shown: String = v.chars().take(40).collect();
            (text_kind(v, true), format!("'{shown}'"))
        }
        _ => return None,
    };
    Some(Inference {
        kind: Some(kind),
        hint: Some(hint),
        ..Default::default()
    })
}

fn column(qualifier: Option<&str>, name: &str) -> Inference {
    Inference {
        hint: Some(match qualifier {
            Some(q) => format!("{q}.{name}"),
            None => name.to_owned(),
        }),
        qualifier: qualifier.map(str::to_owned),
        column: Some(name.to_owned()),
        ..Default::default()
    }
}

/// The operand that ends at `e`: a literal or a possibly qualified column.
fn before(toks: &[Token], e: usize) -> Option<Inference> {
    let t = toks.get(e)?;
    literal(t).or_else(|| {
        let name = name_of(Some(t))?;
        let qualifier = e
            .checked_sub(2)
            .filter(|_| matches!(toks[e - 1].tok, Tok::Dot))
            .and_then(|q| name_of(toks.get(q)));
        Some(column(qualifier, name))
    })
}

/// The operand that starts at `b`. A function call tells nothing.
fn after(toks: &[Token], b: usize) -> Option<Inference> {
    let t = toks.get(b)?;
    literal(t).or_else(|| {
        let first = name_of(Some(t))?;
        let qualified = matches!(toks.get(b + 1).map(|t| &t.tok), Some(Tok::Dot));
        let (qualifier, name, end) = if qualified {
            (Some(first), name_of(toks.get(b + 2))?, b + 3)
        } else {
            (None, first, b + 1)
        };
        if matches!(toks.get(end).map(|t| &t.tok), Some(Tok::Open)) {
            return None;
        }
        Some(column(qualifier, name))
    })
}

/// What the tokens around the variable at `j` tell about its type.
fn infer(toks: &[Token], j: usize) -> Inference {
    let prev = |k: usize| j.checked_sub(k).and_then(|i| toks.get(i));
    let paging = |w: &str| {
        Some(Inference {
            kind: Some("int".into()),
            hint: Some(w.to_owned()),
            ..Default::default()
        })
    };
    let found = if let Some(Tok::Word(w)) = prev(1).map(|t| &t.tok)
        && ["LIMIT", "OFFSET", "TOP"]
            .iter()
            .any(|k| w.eq_ignore_ascii_case(k))
    {
        paging(&w.to_ascii_uppercase())
    } else if matches!(prev(1).map(|t| &t.tok), Some(Tok::Open)) && word(prev(2), "TOP") {
        paging("TOP")
    } else if word(prev(1), "LIKE") {
        let mut i = j
            .checked_sub(2)
            .and_then(|e| before(toks, e))
            .unwrap_or_default();
        i.kind = Some(DEFAULT_TYPE.into());
        i.hint.get_or_insert_with(|| "LIKE".into());
        Some(i)
    } else if matches!(prev(1).map(|t| &t.tok), Some(Tok::Op(_))) {
        j.checked_sub(2).and_then(|e| before(toks, e))
    } else if matches!(toks.get(j + 1).map(|t| &t.tok), Some(Tok::Op(_))) {
        after(toks, j + 2)
    } else if word(prev(1), "BETWEEN") {
        j.checked_sub(2).and_then(|e| before(toks, e))
    } else if word(prev(1), "AND") && word(prev(3), "BETWEEN") {
        j.checked_sub(4).and_then(|e| before(toks, e))
    } else {
        // `column IN (@a, 'b', @c)`
        let mut k = j;
        while k > 0
            && matches!(
                toks[k - 1].tok,
                Tok::Comma | Tok::Var(_) | Tok::Number(_) | Tok::Text(_)
            )
        {
            k -= 1;
        }
        (k >= 2 && matches!(toks[k - 1].tok, Tok::Open) && word(toks.get(k - 2), "IN"))
            .then(|| k.checked_sub(3).and_then(|e| before(toks, e)))
            .flatten()
    };
    found.unwrap_or_default()
}

/// The SQLite sample has no DECLARE, procedures or batches: every `@name` is
/// a parameter. Names compare exactly, as SQLite binds them. The type comes
/// from a literal or a column the variable is compared with, or LIMIT and
/// OFFSET.
pub fn sqlite_variables(sql: &str) -> Vec<Variable> {
    let toks = tokens(sql);
    let mut out: Vec<Variable> = vec![];
    for (j, t) in toks.iter().enumerate() {
        let Tok::Var(name) = &t.tok else {
            continue;
        };
        let found = infer(&toks, j);
        if let Some(v) = out.iter_mut().find(|v| v.name == *name) {
            if v.kind.is_none() && v.column.is_none() {
                (v.kind, v.hint, v.qualifier, v.column) =
                    (found.kind, found.hint, found.qualifier, found.column);
            }
            continue;
        }
        out.push(Variable {
            name: name.clone(),
            kind: found.kind,
            hint: found.hint,
            qualifier: found.qualifier,
            column: found.column,
            batches: vec![0],
            ..Default::default()
        });
    }
    out
}

/// The parameter type for a column type that the catalog reports, such as
/// `varchar` on SQL Server or `TEXT` on SQLite.
pub fn template(column_type: &str) -> Option<&'static str> {
    let base = column_type
        .split('(')
        .next()
        .unwrap_or_default()
        .trim()
        .to_ascii_lowercase();
    Some(match base.as_str() {
        "int" | "smallint" | "tinyint" => "int",
        "integer" | "bigint" => "bigint",
        "decimal" | "numeric" => "decimal(18,2)",
        "money" | "smallmoney" => "decimal(19,4)",
        "real" | "float" | "double" => "decimal(18,4)",
        "nvarchar" | "nchar" | "ntext" | "text" | "sysname" => DEFAULT_TYPE,
        "varchar" | "char" => "varchar(8000)",
        "date" => "date",
        "datetime" | "datetime2" | "smalldatetime" => "datetime2",
        "bit" | "boolean" => "bit",
        "uniqueidentifier" => "uniqueidentifier",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Language;

    fn names(sql: &str) -> Vec<String> {
        uses(sql).into_iter().map(|u| u.name).collect()
    }

    #[test]
    fn variables_outside_strings_comments_and_quoted_names() {
        let sql = "SELECT @a, @@ROWCOUNT, '@b', N'@c', [@d], \"@e\", x@f, @g_1#$\n\
                   -- @h\n/* @i /* @j */ @k */ @l FROM t WHERE c = @A;";
        assert_eq!(names(sql), ["@a", "@g_1#$", "@l", "@A"]);
        assert_eq!(uses("SELECT @x")[0].at, 7);
        assert!(uses("SELECT 'it''s @not', @@SERVERNAME;").is_empty());
        assert_eq!(names("SELECT `@q`, @r"), ["@r"]);
        assert!(uses("SELECT 1 -- @tail").is_empty());
        assert!(uses("SELECT '@open").is_empty());
        assert!(uses("SELECT @1, @ x").is_empty());
    }

    #[test]
    fn types_parse_to_their_canonical_names() {
        for (text, name) in [
            ("int", "int"),
            ("  BIGINT ", "bigint"),
            ("Decimal( 10 , 2 )", "decimal(10,2)"),
            ("numeric(38,0)", "decimal(38,0)"),
            ("nvarchar(max)", "nvarchar(max)"),
            ("NVARCHAR(4000)", "nvarchar(4000)"),
            ("varchar(8000)", "varchar(8000)"),
            ("date", "date"),
            ("datetime2", "datetime2"),
            ("bit", "bit"),
            ("uniqueidentifier", "uniqueidentifier"),
        ] {
            assert_eq!(
                Kind::parse(text).map(Kind::name).as_deref(),
                Some(name),
                "{text}"
            );
        }
        for bad in [
            "",
            "float",
            "int(3)",
            "decimal",
            "decimal(39,2)",
            "decimal(5,6)",
            "decimal(0,0)",
            "decimal(+5,2)",
            "nvarchar",
            "nvarchar(0)",
            "nvarchar(4001)",
            "varchar(8001)",
            "nvarchar(10",
            "date; DROP TABLE x",
        ] {
            assert_eq!(Kind::parse(bad), None, "{bad}");
        }
        for name in TYPES {
            assert_eq!(Kind::parse(name).map(Kind::name).as_deref(), Some(name));
        }
        assert_eq!(Kind::parse(DEFAULT_TYPE), Some(Kind::NVarChar(Some(4000))));
    }

    fn check(kind: &str, value: &str) -> Result<(), Invalid> {
        Kind::parse(kind).unwrap().check(value)
    }

    #[test]
    fn numbers_are_checked_against_their_range() {
        assert_eq!(check("int", "2147483647"), Ok(()));
        assert_eq!(check("int", " -2147483648 "), Ok(()));
        let int = Err(Invalid::Integer(i32::MIN.into(), i32::MAX.into()));
        for bad in [
            "2147483648",
            "-2147483649",
            "1.5",
            "",
            "1e3",
            "12a",
            "--1",
            "99999999999999999999",
        ] {
            assert_eq!(check("int", bad), int, "{bad}");
        }
        assert_eq!(check("bigint", "9223372036854775807"), Ok(()));
        assert!(check("bigint", "9223372036854775808").is_err());
        assert_eq!(check("decimal(5,2)", "123.45"), Ok(()));
        assert_eq!(check("decimal(5,2)", "-0.5"), Ok(()));
        assert_eq!(check("decimal(5,2)", "123.450"), Ok(()));
        assert_eq!(check("decimal(5,2)", "007.1"), Ok(()));
        assert_eq!(check("decimal(5,2)", ".5"), Ok(()));
        for bad in [
            "1234.5", "1.234", ".", "", "1,5", "1.2.3", "+-1", "1e2", "NaN",
        ] {
            assert_eq!(
                check("decimal(5,2)", bad),
                Err(Invalid::Decimal(3, 2)),
                "{bad}"
            );
        }
        assert_eq!(check("decimal(38,0)", &"9".repeat(38)), Ok(()));
        assert!(check("decimal(38,0)", &"9".repeat(39)).is_err());
    }

    #[test]
    fn text_dates_bits_and_identifiers_are_checked() {
        assert_eq!(check("nvarchar(3)", "año"), Ok(()));
        assert_eq!(check("nvarchar(3)", "años"), Err(Invalid::Long(3)));
        assert_eq!(check("nvarchar(2)", "😀"), Ok(()));
        assert_eq!(check("nvarchar(1)", "😀"), Err(Invalid::Long(1)));
        assert_eq!(check("varchar(max)", &"x".repeat(9000)), Ok(()));
        assert_eq!(
            check("nvarchar(max)", &"x".repeat(MAX_VALUE + 1)),
            Err(Invalid::TooLarge)
        );
        assert_eq!(
            check("nvarchar(10)", "'; DROP TABLE x; --"),
            Err(Invalid::Long(10))
        );
        assert_eq!(check("nvarchar(100)", "'; DROP TABLE x; --"), Ok(()));
        assert_eq!(check("date", "2024-02-29"), Ok(()));
        for bad in [
            "2026-02-29",
            "2026-13-01",
            "26-12-01",
            "2026-1-01",
            "2026/12/01",
            "0000-01-01",
            "",
        ] {
            assert_eq!(check("date", bad), Err(Invalid::Date), "{bad}");
        }
        for good in [
            "2026-12-01",
            "2026-12-01 08:30",
            "2026-12-01T08:30:15",
            "2026-12-01 23:59:59.1234567",
        ] {
            assert_eq!(check("datetime2", good), Ok(()), "{good}");
        }
        for bad in [
            "2026-12-01 24:00",
            "2026-12-01 08:60",
            "2026-12-01 08:30:15.12345678",
            "2026-12-01 8:30",
            "2026-12-01x08:30",
        ] {
            assert_eq!(check("datetime2", bad), Err(Invalid::DateTime), "{bad}");
        }
        for good in ["1", "0", "TRUE", " false "] {
            assert_eq!(check("bit", good), Ok(()));
        }
        assert_eq!(check("bit", "yes"), Err(Invalid::Bit));
        for good in [
            "6F9619FF-8B86-D011-B42D-00C04FC964FF",
            "{6f9619ff-8b86-d011-b42d-00c04fc964ff}",
        ] {
            assert_eq!(check("uniqueidentifier", good), Ok(()));
        }
        for bad in [
            "6F9619FF8B86D011B42D00C04FC964FF",
            "6F9619FF-8B86-D011-B42D-00C04FC964FG",
            "{6F9619FF-8B86-D011-B42D-00C04FC964FF",
        ] {
            assert_eq!(check("uniqueidentifier", bad), Err(Invalid::Guid), "{bad}");
        }
    }

    #[test]
    fn messages_explain_the_expected_format_in_both_languages() {
        let en = Language::En.translator();
        let es = Language::Es.translator();
        assert_eq!(
            Invalid::Integer(i32::MIN.into(), i32::MAX.into()).message(en),
            "Enter a whole number from -2147483648 to 2147483647."
        );
        assert_eq!(
            Invalid::Decimal(3, 2).message(es),
            "Escribe un número con hasta 3 dígitos antes del punto y 2 después."
        );
        assert!(Invalid::Date.message(en).contains("YYYY-MM-DD"));
        assert!(
            Invalid::Guid
                .message(es)
                .contains("6F9619FF-8B86-D011-B42D-00C04FC964FF")
        );
    }

    #[test]
    fn parameters_carry_values_as_data_and_null_as_none() {
        let p = Parameter::new(
            "@status",
            Kind::VarChar(Some(12)),
            Some(" Shipped"),
            vec![1],
        )
        .unwrap();
        assert_eq!(p.kind, "varchar(12)");
        assert_eq!(
            p.value.as_deref(),
            Some(" Shipped"),
            "text keeps its spaces"
        );
        let n = Parameter::new("@n", Kind::Int, Some(" 42 "), vec![0, 2]).unwrap();
        assert_eq!(n.value.as_deref(), Some("42"));
        let null = Parameter::new("@born", Kind::Date, None, vec![0]).unwrap();
        assert_eq!(null.value, None);
        assert_eq!(
            Parameter::new("@n", Kind::Int, Some("x"), vec![0]),
            Err(Invalid::Integer(i32::MIN.into(), i32::MAX.into()))
        );
        let json = serde_json::to_string(&p).unwrap();
        assert_eq!(
            json,
            r#"{"name":"@status","type":"varchar(12)","value":" Shipped","batches":[1]}"#
        );
        for good in ["@a", "@_x", "@#t", "@año", "@a1$#@"] {
            assert!(valid_name(good), "{good}");
        }
        for bad in [
            "a",
            "@",
            "@1",
            "@@x",
            "@a b",
            "@a;",
            &format!("@{}", "x".repeat(128)),
        ] {
            assert!(!valid_name(bad), "{bad}");
        }
    }

    fn found(sql: &str) -> Vec<(String, Option<String>, Option<String>)> {
        sqlite_variables(sql)
            .into_iter()
            .map(|v| (v.name, v.kind, v.column))
            .collect()
    }

    #[test]
    fn sqlite_variables_take_types_from_literals_columns_and_paging() {
        let sql = "SELECT * FROM Sales s\n\
                   WHERE s.Total >= @min AND Status = @status AND @since <= OrderDate\n\
                   AND City IN (@a, @b) AND OrderDate BETWEEN @from AND @to\n\
                   AND Customer LIKE @pattern AND @n = 5 AND '2026-12-01' < @day AND @Min > 1.5\n\
                   LIMIT @page OFFSET @skip;";
        let all = sqlite_variables(sql);
        assert_eq!(
            found(sql),
            [
                ("@min".into(), None, Some("Total".into())),
                ("@status".into(), None, Some("Status".into())),
                ("@since".into(), None, Some("OrderDate".into())),
                ("@a".into(), None, Some("City".into())),
                ("@b".into(), None, Some("City".into())),
                ("@from".into(), None, Some("OrderDate".into())),
                ("@to".into(), None, Some("OrderDate".into())),
                (
                    "@pattern".into(),
                    Some("nvarchar(4000)".into()),
                    Some("Customer".into())
                ),
                ("@n".into(), Some("int".into()), None),
                ("@day".into(), Some("date".into()), None),
                ("@Min".into(), Some("decimal(18,2)".into()), None),
                ("@page".into(), Some("int".into()), None),
                ("@skip".into(), Some("int".into()), None),
            ]
        );
        assert_eq!(all[0].qualifier.as_deref(), Some("s"));
        assert_eq!(all[0].hint.as_deref(), Some("s.Total"));
        assert_eq!(all[8].hint.as_deref(), Some("5"));
        assert!(all.iter().all(|v| v.batches == [0]));
        // One entry per name, in order of first use. A string is never a use.
        assert_eq!(
            found("SELECT @x, @x, '@y', @y;"),
            [("@x".into(), None, None), ("@y".into(), None, None)]
        );
    }

    #[test]
    fn catalog_types_map_to_parameter_types() {
        for (column, kind) in [
            ("int", Some("int")),
            ("smallint", Some("int")),
            ("INTEGER", Some("bigint")),
            ("bigint", Some("bigint")),
            ("decimal", Some("decimal(18,2)")),
            ("money", Some("decimal(19,4)")),
            ("REAL", Some("decimal(18,4)")),
            ("nvarchar", Some("nvarchar(4000)")),
            ("nchar", Some("nvarchar(4000)")),
            ("TEXT", Some("nvarchar(4000)")),
            ("varchar", Some("varchar(8000)")),
            ("char", Some("varchar(8000)")),
            ("date", Some("date")),
            ("datetime", Some("datetime2")),
            ("datetime2", Some("datetime2")),
            ("bit", Some("bit")),
            ("uniqueidentifier", Some("uniqueidentifier")),
            ("xml", None),
            ("varbinary", None),
            ("", None),
        ] {
            assert_eq!(template(column), kind, "{column}");
        }
    }
}
