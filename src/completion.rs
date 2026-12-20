//! Suggestions at the caret from the loaded catalog, cached column lists and
//! fixed keywords and functions. It reads the editor text only: a small
//! resolver over the editor's lexer finds the word being typed and the tables
//! and aliases of the current batch. Nothing here runs SQL.
use crate::{
    db::{DbObject, quote_name},
    editor::{Kind, Lexer},
};
use std::ops::Range;

/// Words that name a table source after them.
const SOURCES: &[&str] = &["FROM", "JOIN", "UPDATE", "INTO", "USING", "APPLY"];
const EXEC: &[&str] = &["EXEC", "EXECUTE"];

// Words that start a clause or end a table reference. Without quotes they are
// never read as a table name or an alias.
const CLAUSES: &[&str] = &[
    "ALTER",
    "AND",
    "APPLY",
    "AS",
    "BEGIN",
    "BETWEEN",
    "BY",
    "CASE",
    "COMMIT",
    "CREATE",
    "CROSS",
    "DECLARE",
    "DELETE",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "EXCEPT",
    "EXEC",
    "EXECUTE",
    "EXISTS",
    "FETCH",
    "FOR",
    "FROM",
    "FULL",
    "GO",
    "GROUP",
    "HAVING",
    "IF",
    "IN",
    "INNER",
    "INSERT",
    "INTERSECT",
    "INTO",
    "IS",
    "JOIN",
    "LEFT",
    "LIKE",
    "LIMIT",
    "MERGE",
    "NATURAL",
    "NOT",
    "OFFSET",
    "ON",
    "OPTION",
    "OR",
    "ORDER",
    "OUTER",
    "OUTPUT",
    "PIVOT",
    "PRINT",
    "RETURN",
    "RETURNING",
    "RIGHT",
    "ROLLBACK",
    "SELECT",
    "SET",
    "TABLESAMPLE",
    "THEN",
    "TOP",
    "TRUNCATE",
    "UNION",
    "UNPIVOT",
    "UPDATE",
    "USE",
    "USING",
    "VALUES",
    "WHEN",
    "WHERE",
    "WHILE",
    "WINDOW",
    "WITH",
];

// Reserved words of T-SQL, plus those SQLite adds, that a name must quote.
const RESERVED: &[&str] = &[
    "ADD",
    "ALL",
    "ALTER",
    "AND",
    "ANY",
    "AS",
    "ASC",
    "AUTHORIZATION",
    "BACKUP",
    "BEGIN",
    "BETWEEN",
    "BREAK",
    "BROWSE",
    "BULK",
    "BY",
    "CASCADE",
    "CASE",
    "CHECK",
    "CHECKPOINT",
    "CLOSE",
    "CLUSTERED",
    "COALESCE",
    "COLLATE",
    "COLUMN",
    "COMMIT",
    "COMPUTE",
    "CONSTRAINT",
    "CONTAINS",
    "CONTAINSTABLE",
    "CONTINUE",
    "CONVERT",
    "CREATE",
    "CROSS",
    "CURRENT",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "CURRENT_USER",
    "CURSOR",
    "DATABASE",
    "DBCC",
    "DEALLOCATE",
    "DECLARE",
    "DEFAULT",
    "DELETE",
    "DENY",
    "DESC",
    "DISK",
    "DISTINCT",
    "DISTRIBUTED",
    "DOUBLE",
    "DROP",
    "DUMP",
    "ELSE",
    "END",
    "ERRLVL",
    "ESCAPE",
    "EXCEPT",
    "EXEC",
    "EXECUTE",
    "EXISTS",
    "EXIT",
    "EXTERNAL",
    "FETCH",
    "FILE",
    "FILLFACTOR",
    "FOR",
    "FOREIGN",
    "FREETEXT",
    "FREETEXTTABLE",
    "FROM",
    "FULL",
    "FUNCTION",
    "GLOB",
    "GOTO",
    "GRANT",
    "GROUP",
    "HAVING",
    "HOLDLOCK",
    "IDENTITY",
    "IDENTITY_INSERT",
    "IDENTITYCOL",
    "IF",
    "IN",
    "INDEX",
    "INNER",
    "INSERT",
    "INTERSECT",
    "INTO",
    "IS",
    "ISNULL",
    "JOIN",
    "KEY",
    "KILL",
    "LEFT",
    "LIKE",
    "LIMIT",
    "LINENO",
    "LOAD",
    "MERGE",
    "NATIONAL",
    "NOCHECK",
    "NONCLUSTERED",
    "NOT",
    "NOTNULL",
    "NULL",
    "NULLIF",
    "OF",
    "OFF",
    "OFFSET",
    "OFFSETS",
    "ON",
    "OPEN",
    "OPENDATASOURCE",
    "OPENQUERY",
    "OPENROWSET",
    "OPENXML",
    "OPTION",
    "OR",
    "ORDER",
    "OUTER",
    "OVER",
    "PERCENT",
    "PIVOT",
    "PLAN",
    "PRAGMA",
    "PRECISION",
    "PRIMARY",
    "PRINT",
    "PROC",
    "PROCEDURE",
    "PUBLIC",
    "RAISERROR",
    "READ",
    "READTEXT",
    "RECONFIGURE",
    "REFERENCES",
    "REGEXP",
    "REPLICATION",
    "RESTORE",
    "RESTRICT",
    "RETURN",
    "REVERT",
    "REVOKE",
    "RIGHT",
    "ROLLBACK",
    "ROWCOUNT",
    "ROWGUIDCOL",
    "RULE",
    "SAVE",
    "SCHEMA",
    "SECURITYAUDIT",
    "SELECT",
    "SEMANTICKEYPHRASETABLE",
    "SEMANTICSIMILARITYDETAILSTABLE",
    "SEMANTICSIMILARITYTABLE",
    "SESSION_USER",
    "SET",
    "SETUSER",
    "SHUTDOWN",
    "SOME",
    "STATISTICS",
    "SYSTEM_USER",
    "TABLE",
    "TABLESAMPLE",
    "TEXTSIZE",
    "THEN",
    "TO",
    "TOP",
    "TRAN",
    "TRANSACTION",
    "TRIGGER",
    "TRUNCATE",
    "TRY_CONVERT",
    "TSEQUAL",
    "UNION",
    "UNIQUE",
    "UNPIVOT",
    "UPDATE",
    "UPDATETEXT",
    "USE",
    "USER",
    "VACUUM",
    "VALUES",
    "VARYING",
    "VIEW",
    "WAITFOR",
    "WHEN",
    "WHERE",
    "WHILE",
    "WITH",
    "WRITETEXT",
];

pub const KEYWORDS: &[&str] = &[
    "ALL",
    "AND",
    "AS",
    "ASC",
    "BEGIN",
    "BETWEEN",
    "BY",
    "CASE",
    "COMMIT",
    "CREATE",
    "CROSS",
    "DECLARE",
    "DELETE",
    "DESC",
    "DISTINCT",
    "DROP",
    "ELSE",
    "END",
    "EXCEPT",
    "EXEC",
    "EXISTS",
    "FETCH",
    "FROM",
    "FULL",
    "GROUP",
    "HAVING",
    "IF",
    "IN",
    "INNER",
    "INSERT",
    "INTERSECT",
    "INTO",
    "IS",
    "JOIN",
    "LEFT",
    "LIKE",
    "LIMIT",
    "MERGE",
    "NEXT",
    "NOT",
    "NULL",
    "OFFSET",
    "ON",
    "ONLY",
    "OR",
    "ORDER",
    "OUTER",
    "OUTPUT",
    "OVER",
    "PARTITION",
    "PRINT",
    "RETURN",
    "RIGHT",
    "ROLLBACK",
    "ROWS",
    "SELECT",
    "SET",
    "TABLE",
    "THEN",
    "TOP",
    "TRANSACTION",
    "UNION",
    "UPDATE",
    "USING",
    "VALUES",
    "VIEW",
    "WHEN",
    "WHERE",
    "WHILE",
    "WITH",
];

pub const FUNCTIONS: &[&str] = &[
    "ABS",
    "AVG",
    "CAST",
    "CEILING",
    "CHARINDEX",
    "COALESCE",
    "CONCAT",
    "CONVERT",
    "COUNT",
    "COUNT_BIG",
    "DATEADD",
    "DATEDIFF",
    "DATEPART",
    "DAY",
    "DENSE_RANK",
    "FLOOR",
    "FORMAT",
    "GETDATE",
    "GROUP_CONCAT",
    "IFNULL",
    "IIF",
    "ISNULL",
    "JSON_VALUE",
    "LAG",
    "LEAD",
    "LEN",
    "LENGTH",
    "LOWER",
    "LTRIM",
    "MAX",
    "MIN",
    "MONTH",
    "NULLIF",
    "RANK",
    "REPLACE",
    "ROUND",
    "ROW_NUMBER",
    "RTRIM",
    "STRFTIME",
    "STRING_AGG",
    "SUBSTR",
    "SUBSTRING",
    "SUM",
    "SYSDATETIME",
    "TRIM",
    "TRY_CAST",
    "TRY_CONVERT",
    "UPPER",
    "YEAR",
];

fn one_of(list: &[&str], word: &str) -> bool {
    list.iter().any(|k| k.eq_ignore_ascii_case(word))
}

// SQL Server compares names without case under the default collations.
fn same(a: &str, b: &str) -> bool {
    a == b || a.to_lowercase() == b.to_lowercase()
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || matches!(c, '_' | '@' | '#' | '$')
}

/// Bytes inside comments and string literals, by the editor's own lexer.
fn masked(text: &str) -> Vec<bool> {
    let mut mask = vec![false; text.len() + 1];
    let mut lexer = Lexer::default();
    let mut start = 0;
    for line in text.split('\n') {
        let offsets: Vec<usize> = line
            .char_indices()
            .map(|(i, _)| start + i)
            .chain([start + line.len()])
            .collect();
        lexer.scan(line, |a, b, kind| {
            if matches!(kind, Kind::Comment | Kind::String) {
                mask[offsets[a]..offsets[b]].fill(true);
            }
        });
        start += line.len() + 1;
    }
    mask
}

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Word(String),
    /// A `[bracketed]` or `"quoted"` name, and whether it was closed.
    Quoted(String, bool),
    Dot,
    Comma,
    Semi,
    Open,
    Close,
    Other,
}

struct Tok {
    token: Token,
    range: Range<usize>,
}

fn tokens(text: &str, mask: &[bool]) -> Vec<Tok> {
    let mut out = vec![];
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if mask[i] || c.is_whitespace() {
            continue;
        }
        let token = match c {
            '.' => Token::Dot,
            ',' => Token::Comma,
            ';' => Token::Semi,
            '(' => Token::Open,
            ')' => Token::Close,
            '[' | '"' => {
                let close = if c == '[' { ']' } else { '"' };
                let (mut value, mut closed) = (String::new(), false);
                while let Some((_, ch)) = chars.next() {
                    if ch != close {
                        value.push(ch);
                    } else if chars.peek().is_some_and(|(_, next)| *next == close) {
                        chars.next();
                        value.push(close);
                    } else {
                        closed = true;
                        break;
                    }
                }
                Token::Quoted(value, closed)
            }
            c if c.is_alphabetic() || matches!(c, '_' | '@' | '#') => {
                let mut word = String::from(c);
                while let Some(&(_, ch)) = chars.peek()
                    && word_char(ch)
                {
                    word.push(ch);
                    chars.next();
                }
                Token::Word(word)
            }
            c if c.is_ascii_digit() => {
                while chars.peek().is_some_and(|(_, ch)| ch.is_alphanumeric()) {
                    chars.next();
                }
                Token::Other
            }
            _ => Token::Other,
        };
        let end = chars.peek().map_or(text.len(), |(j, _)| *j);
        out.push(Tok {
            token,
            range: i..end,
        });
    }
    out
}

fn is_go(line: &str) -> bool {
    let line = line.trim_start();
    line.get(..2).is_some_and(|v| v.eq_ignore_ascii_case("GO"))
        && line[2..]
            .chars()
            .next()
            .is_none_or(|c| c.is_whitespace() || matches!(c, '-' | '/' | ';'))
}

/// Only whole lines this close to the caret are read, so typing stays quick
/// in a long script.
const WINDOW: usize = 256 * 1024;

// The batch around the caret, between GO lines outside strings and comments.
fn batch(text: &str, cursor: usize) -> Range<usize> {
    let bytes = text.as_bytes();
    let from = bytes[..cursor.saturating_sub(WINDOW)]
        .iter()
        .rposition(|b| *b == b'\n')
        .map_or(0, |i| i + 1);
    let to = (cursor + WINDOW).min(text.len());
    let to = bytes[to..]
        .iter()
        .position(|b| *b == b'\n')
        .map_or(text.len(), |i| to + i);
    let mut lexer = Lexer::default();
    let (mut start, mut offset) = (from, from);
    for line in text[from..to].split_inclusive('\n') {
        if lexer == Lexer::default() && is_go(line) {
            if cursor < offset + line.len() {
                return start..offset;
            }
            start = offset + line.len();
        } else {
            lexer.scan(line, |_, _, _| {});
        }
        offset += line.len();
    }
    start..to
}

fn token_at(toks: &[Tok], i: usize) -> Option<&Token> {
    toks.get(i).map(|t| &t.token)
}

// Inside a FROM list: walk back over names to the clause that owns the comma.
fn in_from(toks: &[Tok]) -> bool {
    let mut depth = 0usize;
    for tok in toks.iter().rev() {
        match &tok.token {
            Token::Close => depth += 1,
            Token::Open if depth == 0 => return false,
            Token::Open => depth -= 1,
            Token::Semi => return false,
            Token::Word(w) if depth == 0 && one_of(CLAUSES, w) => {
                return w.eq_ignore_ascii_case("FROM");
            }
            _ => {}
        }
    }
    false
}

// After FROM, JOIN, UPDATE, INTO, USING, APPLY or a comma of a FROM list a
// name is a table or view, and after EXEC a procedure: `Some(procs)`.
fn object_site(before: &[Tok]) -> Option<bool> {
    let n = before.len();
    match n.checked_sub(1).and_then(|i| token_at(before, i)) {
        Some(Token::Word(w)) if one_of(SOURCES, w) => Some(false),
        Some(Token::Word(w)) if one_of(EXEC, w) => Some(true),
        Some(Token::Comma) if in_from(&before[..n - 1]) => Some(false),
        _ => None,
    }
}

fn scope_of(before: &[Tok]) -> Scope {
    let n = before.len();
    if matches!(
        n.checked_sub(1).and_then(|i| token_at(before, i)),
        Some(Token::Dot)
    ) {
        let (mut parts, mut i) = (vec![], n);
        while i >= 2 && matches!(token_at(before, i - 1), Some(Token::Dot)) && parts.len() < 4 {
            match token_at(before, i - 2) {
                Some(Token::Word(w)) => parts.push(w.clone()),
                Some(Token::Quoted(v, true)) => parts.push(v.clone()),
                // `database..` leaves the schema out.
                Some(Token::Dot) => {
                    parts.push(String::new());
                    i -= 1;
                    continue;
                }
                _ => break,
            }
            i -= 2;
        }
        // The qualifier starts with a name.
        if parts.last().is_none_or(String::is_empty) {
            return Scope::Any;
        }
        parts.reverse();
        let site = object_site(&before[..i]);
        return Scope::Member {
            parts,
            procs: site == Some(true),
            object: site.is_some(),
        };
    }
    match object_site(before) {
        Some(procs) => Scope::Objects { procs },
        None => Scope::Any,
    }
}

// Where a quoted name typed at the caret ends, after its closing quote.
fn closing(rest: &str, close: char) -> usize {
    let mut chars = rest.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        if c == '\n' {
            return 0;
        }
        if c == close {
            if chars.peek().is_some_and(|(_, next)| *next == close) {
                chars.next();
            } else {
                return i + c.len_utf8();
            }
        }
    }
    0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ItemKind {
    Column,
    Table,
    View,
    Procedure,
    Schema,
    Function,
    Keyword,
    /// A snippet whose prefix matches. Accepting it inserts its text.
    Snippet,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    /// The name matched against what the user typed.
    pub name: String,
    pub insert: String,
    pub kind: ItemKind,
    pub detail: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Column {
    pub name: String,
    pub kind: String,
}

/// A table or view named after FROM, JOIN, UPDATE, INTO, USING or APPLY.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Source {
    /// The linked server of a four-part name.
    pub server: Option<String>,
    pub database: Option<String>,
    pub schema: Option<String>,
    pub name: String,
    pub alias: Option<String>,
    /// Byte offset of the name in the editor text.
    pub at: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    /// After `alias.`, `table.`, `schema.`, `schema.table.` or
    /// `database.schema.table.`. A database part may leave the schema empty,
    /// as in `database..`. `object` is set where the qualified name is a
    /// table, view or procedure, as after FROM or EXEC.
    Member {
        parts: Vec<String>,
        procs: bool,
        object: bool,
    },
    /// A name after FROM, JOIN, UPDATE, INTO, USING or APPLY, or EXEC for procedures.
    Objects { procs: bool },
    /// Anywhere else, on request.
    Any,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Site {
    /// The bytes an accepted suggestion replaces.
    pub range: Range<usize>,
    pub prefix: String,
    /// The user opened a quoted name with `[` or `"`.
    pub quote: Option<char>,
    pub scope: Scope,
}

/// The word at the caret and what may complete it. `None` inside a string or
/// a comment.
pub fn site(text: &str, cursor: usize) -> Option<Site> {
    if cursor > text.len() || !text.is_char_boundary(cursor) {
        return None;
    }
    let batch = batch(text, cursor);
    let part = &text[batch.start..cursor];
    // A character typed at the caret would land in a string or a comment.
    let mask = masked(&format!("{part}x"));
    if mask[part.len()] {
        return None;
    }
    let toks = tokens(part, &mask);
    let (prefix, quote, start) = match toks.last() {
        Some(Tok {
            token: Token::Word(w),
            range,
        }) if range.end == part.len() => (Some(w.clone()), None, range.start),
        Some(Tok {
            token: Token::Quoted(v, false),
            range,
        }) if range.end == part.len() => (
            Some(v.clone()),
            part[range.start..].chars().next(),
            range.start,
        ),
        Some(Tok {
            token: Token::Quoted(_, true),
            range,
        }) if range.end == part.len() => return None,
        _ => (None, None, part.len()),
    };
    let before = &toks[..toks.len() - usize::from(prefix.is_some())];
    let rest = &text[cursor..];
    let end = cursor
        + match quote {
            Some(q) => closing(rest, if q == '[' { ']' } else { '"' }),
            None => rest.find(|c: char| !word_char(c)).unwrap_or(rest.len()),
        };
    Some(Site {
        range: batch.start + start..end,
        prefix: prefix.unwrap_or_default(),
        quote,
        scope: scope_of(before),
    })
}

fn name_at(toks: &[Tok], j: usize, any: bool) -> Option<String> {
    match token_at(toks, j)? {
        Token::Word(w) if any || !one_of(CLAUSES, w) => Some(w.clone()),
        Token::Quoted(v, _) => Some(v.clone()),
        _ => None,
    }
}

// `[server.][database.][schema.]name[(arguments)] [AS] [alias]`
fn reference(toks: &[Tok], mut j: usize) -> Option<(Source, usize)> {
    let at = toks.get(j)?.range.start;
    let mut parts = vec![name_at(toks, j, false)?];
    j += 1;
    while matches!(token_at(toks, j), Some(Token::Dot)) && parts.len() < 4 {
        j += 1;
        if matches!(token_at(toks, j), Some(Token::Dot)) {
            parts.push(String::new());
            continue;
        }
        // An unfinished name such as `dbo.` names nothing yet.
        parts.push(name_at(toks, j, true)?);
        j += 1;
    }
    if matches!(token_at(toks, j), Some(Token::Open)) {
        let mut depth = 0;
        while let Some(token) = token_at(toks, j) {
            j += 1;
            match token {
                Token::Open => depth += 1,
                Token::Close if depth == 1 => break,
                Token::Close => depth -= 1,
                _ => {}
            }
        }
    }
    if matches!(token_at(toks, j), Some(Token::Word(w)) if w.eq_ignore_ascii_case("AS")) {
        j += 1;
    }
    let alias = name_at(toks, j, false);
    if alias.is_some() {
        j += 1;
    }
    let name = parts.pop()?;
    // `database..name` leaves the schema empty.
    let mut part = || parts.pop().filter(|p| !p.is_empty());
    let (schema, database, server) = (part(), part(), part());
    Some((
        Source {
            server,
            database,
            schema,
            name,
            alias,
            at,
        },
        j,
    ))
}

/// Tables and aliases of the batch around the caret, between `GO` lines.
pub fn sources(text: &str, cursor: usize) -> Vec<Source> {
    let range = batch(text, cursor.min(text.len()));
    let part = &text[range.clone()];
    let toks = tokens(part, &masked(part));
    let mut out = vec![];
    let mut i = 0;
    while i < toks.len() {
        let Token::Word(w) = &toks[i].token else {
            i += 1;
            continue;
        };
        if !one_of(SOURCES, w) {
            i += 1;
            continue;
        }
        let list = w.eq_ignore_ascii_case("FROM");
        let mut j = i + 1;
        while let Some((mut source, next)) = reference(&toks, j) {
            source.at += range.start;
            out.push(source);
            j = next;
            if !list || !matches!(token_at(&toks, j), Some(Token::Comma)) {
                break;
            }
            j += 1;
        }
        i = j.max(i + 1);
    }
    out
}

/// The source an `alias.` or `table.` qualifier names, nearest the caret first.
pub fn resolve<'a>(sources: &'a [Source], name: &str, cursor: usize) -> Option<&'a Source> {
    let nearest =
        |found: &mut dyn Iterator<Item = &'a Source>| found.min_by_key(|s| s.at.abs_diff(cursor));
    nearest(
        &mut sources
            .iter()
            .filter(|s| s.alias.as_deref().is_some_and(|a| same(a, name))),
    )
    .or_else(|| nearest(&mut sources.iter().filter(|s| same(&s.name, name))))
}

/// Quotes a name only when it is not a regular identifier or is reserved,
/// with the same escaping as `DbObject::qualified`.
pub fn quote(name: &str, demo: bool) -> String {
    let first = |c: char| c.is_alphabetic() || c == '_' || !demo && matches!(c, '@' | '#');
    let other = |c: char| c.is_alphanumeric() || c == '_' || !demo && matches!(c, '@' | '#' | '$');
    let mut chars = name.chars();
    if chars.next().is_some_and(first) && chars.all(other) && !one_of(RESERVED, name) {
        name.to_owned()
    } else {
        quote_name(name, demo)
    }
}

pub struct Catalog<'a> {
    pub objects: &'a [DbObject],
    pub demo: bool,
    pub database: &'a str,
}

impl Catalog<'_> {
    fn default_schema(&self) -> &'static str {
        if self.demo { "main" } else { "dbo" }
    }

    /// A source in this database. The catalog and the cached columns describe
    /// the active database only, not another one or a linked server.
    fn local(&self, source: &Source) -> bool {
        source.server.is_none()
            && source
                .database
                .as_deref()
                .is_none_or(|database| same(database, self.database))
    }

    /// The schema and name to look up for a source. Temporary tables, table
    /// variables and names in another database have no catalog entry here.
    pub fn object(&self, source: &Source) -> Option<(String, String)> {
        if !self.local(source) {
            return None;
        }
        self.locate(source.schema.as_deref(), &source.name)
    }

    fn locate(&self, schema: Option<&str>, name: &str) -> Option<(String, String)> {
        if name.is_empty() || name.starts_with(['#', '@']) {
            return None;
        }
        if let Some(schema) = schema {
            return Some((schema.into(), name.into()));
        }
        let mut known = self.objects.iter().filter(|o| {
            matches!(o.kind.as_str(), "table" | "view" | "function" | "synonym")
                && same(&o.name, name)
        });
        let first = known.next();
        let found = first
            .filter(|o| same(&o.schema, self.default_schema()))
            .or_else(|| known.find(|o| same(&o.schema, self.default_schema())))
            .or(first);
        Some(match found {
            Some(o) => (o.schema.clone(), o.name.clone()),
            None => (self.default_schema().into(), name.into()),
        })
    }

    fn objects(&self, schema: Option<&str>, procs: bool, qualified: bool) -> Vec<Item> {
        self.objects
            .iter()
            .filter(|o| schema.is_none_or(|s| same(&o.schema, s)))
            .filter_map(|o| {
                let kind = match (o.kind.as_str(), procs) {
                    ("table", false) => ItemKind::Table,
                    ("view", false) => ItemKind::View,
                    ("proc", true) => ItemKind::Procedure,
                    _ => return None,
                };
                let insert = if qualified && !self.demo {
                    format!("{}.{}", quote(&o.schema, false), quote(&o.name, false))
                } else {
                    quote(&o.name, self.demo)
                };
                Some(Item {
                    name: o.name.clone(),
                    insert,
                    kind,
                    detail: if self.demo {
                        String::new()
                    } else {
                        o.schema.clone()
                    },
                })
            })
            .collect()
    }

    fn schemas(&self) -> Vec<Item> {
        let mut names: Vec<&str> = self.objects.iter().map(|o| o.schema.as_str()).collect();
        names.sort_unstable();
        names.dedup();
        names
            .into_iter()
            .filter(|_| !self.demo)
            .map(|name| Item {
                name: name.into(),
                insert: quote(name, false),
                kind: ItemKind::Schema,
                detail: String::new(),
            })
            .collect()
    }
}

/// Suggestions for a site, and the objects whose columns are not cached yet.
pub fn suggest<'c>(
    site: &Site,
    sources: &[Source],
    catalog: &Catalog<'_>,
    cursor: usize,
    columns: &dyn Fn(&str, &str) -> Option<&'c [Column]>,
) -> (Vec<Item>, Vec<(String, String)>) {
    let mut items = vec![];
    let mut missing: Vec<(String, String)> = vec![];
    let mut add = |(schema, name): (String, String), items: &mut Vec<Item>| {
        if name.starts_with(['#', '@']) {
            return;
        }
        match columns(&schema, &name) {
            Some(list) => items.extend(list.iter().map(|c| Item {
                name: c.name.clone(),
                insert: quote(&c.name, catalog.demo),
                kind: ItemKind::Column,
                detail: c.kind.clone(),
            })),
            None if !missing.contains(&(schema.clone(), name.clone())) => {
                missing.push((schema, name))
            }
            None => {}
        }
    };
    match &site.scope {
        Scope::Member {
            parts,
            procs,
            object,
        } => match parts.as_slice() {
            [q] => {
                if let Some(source) = resolve(sources, q, cursor) {
                    if let Some(object) = catalog.object(source) {
                        add(object, &mut items);
                    }
                } else if catalog.objects.iter().any(|o| same(&o.schema, q)) {
                    items.extend(catalog.objects(Some(q), *procs, false));
                } else if let Some(o) = catalog
                    .objects
                    .iter()
                    .find(|o| matches!(o.kind.as_str(), "table" | "view") && same(&o.name, q))
                {
                    add((o.schema.clone(), o.name.clone()), &mut items);
                }
            }
            // `database.schema.` or `database..` before a table, view or procedure.
            [database, schema] if *object => {
                if same(database, catalog.database) {
                    let schema = if schema.is_empty() {
                        catalog.default_schema()
                    } else {
                        schema
                    };
                    items.extend(catalog.objects(Some(schema), *procs, false));
                }
            }
            [schema, name] => {
                // The nearest `schema.name` of the batch may be in another database.
                let nearest = sources
                    .iter()
                    .filter(|s| {
                        same(&s.name, name) && s.schema.as_deref().is_some_and(|s| same(s, schema))
                    })
                    .min_by_key(|s| s.at.abs_diff(cursor));
                if nearest.is_none_or(|s| catalog.local(s))
                    && let Some(found) = catalog.locate(Some(schema), name)
                {
                    add(found, &mut items);
                }
            }
            [database, schema, name] if !*object && same(database, catalog.database) => {
                let schema = Some(schema.as_str()).filter(|s| !s.is_empty());
                if let Some(found) = catalog.locate(schema, name) {
                    add(found, &mut items);
                }
            }
            _ => {}
        },
        Scope::Objects { procs } => {
            items.extend(catalog.objects(None, *procs, site.quote.is_none()));
            items.extend(catalog.schemas());
        }
        Scope::Any => {
            for source in sources {
                if let Some(object) = catalog.object(source) {
                    add(object, &mut items);
                }
            }
            items.extend(catalog.objects(None, false, true));
            for (list, kind) in [
                (FUNCTIONS, ItemKind::Function),
                (KEYWORDS, ItemKind::Keyword),
            ] {
                items.extend(list.iter().map(|word| Item {
                    name: word.to_string(),
                    insert: word.to_string(),
                    kind,
                    detail: String::new(),
                }));
            }
        }
    }
    // After an opening quote, insert one complete quoted name.
    if let Some(q) = site.quote {
        items.retain(|i| !matches!(i.kind, ItemKind::Function | ItemKind::Keyword));
        for item in &mut items {
            item.insert = quote_name(&item.name, q == '"');
        }
    }
    (items, missing)
}

/// Names that start with the prefix first, then names that contain it, each
/// by kind and name. Case is ignored.
pub fn rank(items: Vec<Item>, prefix: &str, limit: usize) -> Vec<Item> {
    let prefix = prefix.to_lowercase();
    let mut scored: Vec<_> = items
        .into_iter()
        .filter_map(|item| {
            let name = item.name.to_lowercase();
            let class = if name.starts_with(&prefix) {
                0
            } else if name.contains(&prefix) {
                1
            } else {
                return None;
            };
            Some((class, name, item))
        })
        .collect();
    scored.sort_by(|a, b| (a.0, a.2.kind, &a.1).cmp(&(b.0, b.2.kind, &b.1)));
    scored.dedup_by(|a, b| a.2.kind == b.2.kind && a.2.insert == b.2.insert);
    scored
        .into_iter()
        .take(limit)
        .map(|(_, _, item)| item)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str) -> (String, usize) {
        let cursor = text.find('|').expect("caret");
        (text.replace('|', ""), cursor)
    }

    fn scope(text: &str) -> Option<Scope> {
        let (text, cursor) = at(text);
        site(&text, cursor).map(|s| s.scope)
    }

    fn source(
        schema: Option<&str>,
        name: &str,
        alias: Option<&str>,
    ) -> (Option<String>, String, Option<String>) {
        (schema.map(Into::into), name.into(), alias.map(Into::into))
    }

    fn found(text: &str) -> Vec<(Option<String>, String, Option<String>)> {
        let (text, cursor) = at(text);
        sources(&text, cursor)
            .into_iter()
            .map(|s| (s.schema, s.name, s.alias))
            .collect()
    }

    #[test]
    fn aliases_resolve_from_from_and_join_in_the_current_batch() {
        assert_eq!(
            found("SELECT o.| FROM sales.Orders AS o JOIN [dbo].[Order Lines] l ON l.id = o.id"),
            [
                source(Some("sales"), "Orders", Some("o")),
                source(Some("dbo"), "Order Lines", Some("l")),
            ]
        );
        assert_eq!(
            found("SELECT * FROM \"main\".\"Sales\" s, Customers WHERE |"),
            [
                source(Some("main"), "Sales", Some("s")),
                source(None, "Customers", None),
            ]
        );
        assert_eq!(
            found("UPDATE t SET a = 1 FROM dbo.Things t WITH (NOLOCK) |"),
            [
                source(None, "t", None),
                source(Some("dbo"), "Things", Some("t"))
            ]
        );
        assert_eq!(
            found("MERGE INTO dbo.Stock AS target USING Incoming AS source ON |"),
            [
                source(Some("dbo"), "Stock", Some("target")),
                source(None, "Incoming", Some("source")),
            ]
        );
        assert_eq!(
            found(
                "SELECT 1 FROM a x\nGO\nSELECT y.| FROM b y CROSS APPLY dbo.Split(y.v) AS parts\nGO\nSELECT 1 FROM c z"
            ),
            [
                source(None, "b", Some("y")),
                source(Some("dbo"), "Split", Some("parts"))
            ]
        );
        // Names in strings and comments are not tables.
        assert_eq!(
            found("SELECT 'FROM fake f' -- FROM other x\n/* JOIN hidden h */ FROM real r |"),
            [source(None, "real", Some("r"))]
        );
        let (text, cursor) = at("SELECT o.| FROM Orders o; SELECT * FROM Customers o");
        let all = sources(&text, cursor);
        assert_eq!(resolve(&all, "O", cursor).unwrap().name, "Orders");
        assert_eq!(
            resolve(&all, "customers", cursor).unwrap().name,
            "Customers"
        );
        assert!(resolve(&all, "missing", cursor).is_none());
    }

    #[test]
    fn long_scripts_read_only_the_lines_near_the_caret() {
        let filler = "-- filler line\n".repeat(30_000);
        assert!(filler.len() > WINDOW);
        let text = format!("SELECT 1 FROM far f;\n{filler}SELECT o.| FROM Orders o\n{filler}");
        assert_eq!(found(&text), [source(None, "Orders", Some("o"))]);
        assert_eq!(
            scope(&text),
            Some(Scope::Member {
                parts: vec!["o".into()],
                procs: false,
                object: false
            })
        );
    }

    #[test]
    fn the_caret_decides_what_completes() {
        let member = |parts: &[&str]| Scope::Member {
            parts: parts.iter().map(|p| p.to_string()).collect(),
            procs: false,
            object: false,
        };
        assert_eq!(scope("SELECT o.| FROM Orders o"), Some(member(&["o"])));
        assert_eq!(scope("SELECT o.Cu| FROM Orders o"), Some(member(&["o"])));
        assert_eq!(
            scope("SELECT [dbo].[Orders].| FROM x"),
            Some(member(&["dbo", "Orders"]))
        );
        assert_eq!(
            scope("SELECT * FROM Ord|"),
            Some(Scope::Objects { procs: false })
        );
        assert_eq!(
            scope("SELECT * FROM a JOIN |"),
            Some(Scope::Objects { procs: false })
        );
        assert_eq!(
            scope("SELECT * FROM a x, b|"),
            Some(Scope::Objects { procs: false })
        );
        assert_eq!(
            scope("exec dbo.|"),
            Some(Scope::Member {
                parts: vec!["dbo".into()],
                procs: true,
                object: true
            })
        );
        // `database..` keeps its empty schema, and a qualifier starts with a name.
        assert_eq!(
            scope("SELECT * FROM a x, [Archive]..|"),
            Some(Scope::Member {
                parts: vec!["Archive".into(), String::new()],
                procs: false,
                object: true
            })
        );
        assert_eq!(
            scope("SELECT Shop..Orders.Na|"),
            Some(member(&["Shop", "", "Orders"]))
        );
        assert_eq!(scope("SELECT 1..|"), Some(Scope::Any));
        assert_eq!(scope("EXECUTE |"), Some(Scope::Objects { procs: true }));
        assert_eq!(scope("SELECT a, b|"), Some(Scope::Any));
        assert_eq!(scope("SELECT 'FROM x.|'"), None);
        assert_eq!(scope("SELECT 1 -- FROM |"), None);
        assert_eq!(scope("/* o.| */"), None);
        let (text, cursor) = at("SELECT x.Na|me FROM t x");
        let s = site(&text, cursor).unwrap();
        assert_eq!((s.prefix.as_str(), &text[s.range.clone()]), ("Na", "Name"));
        let (text, cursor) = at("SELECT * FROM [Order L|ines] x");
        let s = site(&text, cursor).unwrap();
        assert_eq!((s.prefix.as_str(), s.quote), ("Order L", Some('[')));
        assert_eq!(&text[s.range.clone()], "[Order Lines]");
    }

    fn objects() -> Vec<DbObject> {
        [
            ("dbo", "Orders", "table"),
            ("dbo", "OrderTotals", "view"),
            ("sales", "Customers", "table"),
            ("dbo", "PlaceOrder", "proc"),
            ("dbo", "Cleanup", "proc"),
        ]
        .map(|(schema, name, kind)| DbObject {
            schema: schema.into(),
            name: name.into(),
            kind: kind.into(),
        })
        .into()
    }

    fn names(items: &[Item]) -> Vec<&str> {
        items.iter().map(|i| i.insert.as_str()).collect()
    }

    #[test]
    fn suggestions_come_from_the_catalog_and_cached_columns() {
        let objects = objects();
        let catalog = Catalog {
            objects: &objects,
            demo: false,
            database: "Shop",
        };
        let cached = [
            Column {
                name: "Id".into(),
                kind: "int".into(),
            },
            Column {
                name: "Order Date".into(),
                kind: "date".into(),
            },
            Column {
                name: "Select".into(),
                kind: "bit".into(),
            },
        ];
        let columns =
            |schema: &str, name: &str| (schema == "dbo" && name == "Orders").then_some(&cached[..]);
        let run = |text: &str| {
            let (text, cursor) = at(text);
            let site = site(&text, cursor).unwrap();
            let sources = sources(&text, cursor);
            let (items, missing) = suggest(&site, &sources, &catalog, cursor, &columns);
            (rank(items, &site.prefix, 50), missing)
        };
        let (items, missing) = run("SELECT o.| FROM Orders o");
        assert_eq!(names(&items), ["Id", "[Order Date]", "[Select]"]);
        assert!(missing.is_empty());
        let (items, missing) = run("SELECT c.| FROM sales.Customers c");
        assert!(items.is_empty());
        assert_eq!(missing, [("sales".to_string(), "Customers".to_string())]);
        // Procedures only follow EXEC.
        let (items, _) = run("SELECT * FROM ord|");
        assert_eq!(names(&items), ["dbo.Orders", "dbo.OrderTotals"]);
        let (items, _) = run("SELECT * FROM sales.|");
        assert_eq!(names(&items), ["Customers"]);
        // Schemas follow, to continue with `schema.`.
        let (items, _) = run("EXEC |");
        assert_eq!(
            names(&items),
            ["dbo.Cleanup", "dbo.PlaceOrder", "dbo", "sales"]
        );
        let (items, _) = run("EXEC dbo.Pla|");
        assert_eq!(names(&items), ["PlaceOrder"]);
        // Unknown names fall back to dbo, system views keep their schema.
        let (_, missing) = run("SELECT x.| FROM sys.objects x");
        assert_eq!(missing, [("sys".to_string(), "objects".to_string())]);
        let (_, missing) = run("SELECT x.| FROM Unknown x JOIN #temp t ON 1 = 1");
        assert_eq!(missing, [("dbo".to_string(), "Unknown".to_string())]);
        // Anywhere else: columns in scope, objects, functions and keywords.
        let (items, _) = run("SELECT Ord| FROM Orders");
        let kinds: Vec<_> = items.iter().map(|i| i.kind).collect();
        assert_eq!(items[0].insert, "[Order Date]");
        assert!(kinds.contains(&ItemKind::Table) && kinds.contains(&ItemKind::Keyword));
        let (items, _) = run("SELECT * FROM x WHERE |");
        assert!(items.iter().any(|i| i.insert == "COALESCE"));
    }

    // Suggestions in the database Shop, where dbo.Orders has cached columns.
    fn in_shop(text: &str) -> (Vec<Item>, Vec<(String, String)>) {
        let objects = objects();
        let catalog = Catalog {
            objects: &objects,
            demo: false,
            database: "Shop",
        };
        let cached = [Column {
            name: "Id".into(),
            kind: "int".into(),
        }];
        let columns =
            |schema: &str, name: &str| (schema == "dbo" && name == "Orders").then_some(&cached[..]);
        let (text, cursor) = at(text);
        let site = site(&text, cursor).unwrap();
        let sources = sources(&text, cursor);
        let (items, missing) = suggest(&site, &sources, &catalog, cursor, &columns);
        (rank(items, &site.prefix, 50), missing)
    }

    #[test]
    fn names_in_another_database_get_no_suggestions_from_this_one() {
        let (text, cursor) = at("SELECT | FROM [Archive].dbo.Orders a, Remote.Shop..Orders r");
        let found: Vec<_> = sources(&text, cursor)
            .into_iter()
            .map(|s| (s.server, s.database, s.schema, s.name))
            .collect();
        let part = |p: &str| Some(p.to_string());
        assert_eq!(
            found,
            [
                (None, part("Archive"), part("dbo"), "Orders".into()),
                (part("Remote"), part("Shop"), None, "Orders".into()),
            ]
        );
        // Neither wrong columns nor a lookup in the active database.
        for text in [
            "SELECT a.| FROM Archive.dbo.Orders a",
            "SELECT a.| FROM [archive].[dbo].[Orders] AS a",
            "SELECT a.| FROM \"Archive\"..Orders a",
            "SELECT Orders.| FROM Archive.dbo.Orders",
            "SELECT dbo.Orders.| FROM Archive.dbo.Orders",
            "SELECT r.| FROM Remote.Shop.dbo.Orders r",
            "SELECT Archive.dbo.Orders.|",
            "SELECT Archive..Orders.|",
            "SELECT * FROM Archive.dbo.|",
            "SELECT * FROM Archive..|",
            "SELECT * FROM Orders o JOIN Archive.dbo.O|",
            "SELECT * FROM Orders o, [Archive].[dbo].|",
            "EXEC Archive.dbo.Pla|",
            "SELECT * FROM Remote.Shop.dbo.|",
        ] {
            assert_eq!(in_shop(text), (vec![], vec![]), "{text}");
        }
        let (items, missing) = in_shop("SELECT I| FROM Archive.dbo.Orders");
        assert!(missing.is_empty());
        assert!(
            items.iter().all(|i| i.kind != ItemKind::Column),
            "{items:?}"
        );
        // The active database, in any case or quoting, still completes.
        for text in [
            "SELECT s.| FROM shop.dbo.Orders s",
            "SELECT s.| FROM [SHOP]..Orders s",
            "SELECT Shop.dbo.Orders.|",
            "SELECT [shop]..Orders.|",
            "SELECT dbo.Orders.| FROM Orders o JOIN Archive.dbo.Lines l ON 1 = 1",
        ] {
            assert_eq!(names(&in_shop(text).0), ["Id"], "{text}");
        }
        for text in ["SELECT * FROM Shop.dbo.|", "SELECT * FROM [shop]..|"] {
            assert_eq!(names(&in_shop(text).0), ["Orders", "OrderTotals"], "{text}");
        }
        assert_eq!(names(&in_shop("EXEC SHOP.dbo.Pla|").0), ["PlaceOrder"]);
    }

    #[test]
    fn ranking_puts_prefix_matches_first_and_filters_the_rest() {
        let item = |name: &str, kind| Item {
            name: name.into(),
            insert: name.into(),
            kind,
            detail: String::new(),
        };
        let items = vec![
            item("CustomerOrders", ItemKind::Table),
            item("orders", ItemKind::Keyword),
            item("OrderDate", ItemKind::Column),
            item("Ordinal", ItemKind::Function),
            item("Customers", ItemKind::Table),
            item("ORDER", ItemKind::Keyword),
        ];
        let ranked = rank(items.clone(), "ord", 10);
        assert_eq!(
            names(&ranked),
            ["OrderDate", "Ordinal", "ORDER", "orders", "CustomerOrders"]
        );
        assert_eq!(rank(items.clone(), "ORD", 2).len(), 2);
        assert_eq!(rank(items.clone(), "", 10).len(), 6);
        assert!(rank(items, "zz", 10).is_empty());
    }

    #[test]
    fn snippets_come_after_names_and_keywords_with_the_same_start() {
        let item = |name: &str, kind| Item {
            name: name.into(),
            insert: name.into(),
            kind,
            detail: String::new(),
        };
        let items = vec![
            item("upd", ItemKind::Snippet),
            item("UPDATE", ItemKind::Keyword),
            item("UPPER", ItemKind::Function),
            item("Updates", ItemKind::Table),
        ];
        // Enter after `upd` still inserts the keyword, as before snippets.
        assert_eq!(names(&rank(items, "upd", 10)), ["Updates", "UPDATE", "upd"]);
    }

    #[test]
    fn inserted_names_are_quoted_only_when_required() {
        for (name, server, sample) in [
            ("Orders", "Orders", "Orders"),
            ("_x1", "_x1", "_x1"),
            ("Año", "Año", "Año"),
            ("Order Date", "[Order Date]", "\"Order Date\""),
            ("select", "[select]", "\"select\""),
            ("a]b", "[a]]b]", "\"a]b\""),
            ("a\"b", "[a\"b]", "\"a\"\"b\""),
            ("1st", "[1st]", "\"1st\""),
            ("#temp", "#temp", "\"#temp\""),
            ("", "[]", "\"\""),
        ] {
            assert_eq!(quote(name, false), server, "{name}");
            assert_eq!(quote(name, true), sample, "{name}");
        }
    }
}
