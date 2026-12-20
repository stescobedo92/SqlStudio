//! Snippets: SQL templates with placeholders such as `${1:name}`. Inserting
//! a snippet only adds text to the editor. Nothing here runs SQL.
//!
//! The built-in library is T-SQL, with a SQLite body where SQLite differs.
//! User snippets are plain JSON in the app's local configuration folder.
use crate::preferences::{Preferences, Translate};
use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use std::{fs, io, ops::Range, path::Path};

/// User snippets kept at most.
pub const MAX_SNIPPETS: usize = 200;
/// Bytes of SQL in one snippet.
pub const MAX_BODY: usize = 64 * 1024;
/// Characters in a title.
pub const MAX_TITLE: usize = 80;
/// Characters in a prefix.
pub const MAX_PREFIX: usize = 32;
/// Placeholders that become stops. Later ones keep their text only.
pub const MAX_STOPS: usize = 64;
const FILE: &str = "snippets.json";
/// Every snippet at its largest, with room for JSON escapes.
const MAX_FILE: u64 = 32 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dialect {
    TSql,
    Sqlite,
}

pub struct Builtin {
    pub prefix: &'static str,
    /// English and Spanish.
    pub title: [&'static str; 2],
    pub description: [&'static str; 2],
    pub tsql: &'static str,
    /// The SQLite body, or `None` when SQLite has no such statement.
    pub sqlite: Option<&'static str>,
}

pub const BUILTIN: &[Builtin] = &[
    Builtin {
        prefix: "sel",
        title: ["Select the first rows", "Seleccionar las primeras filas"],
        description: [
            "A SELECT with a row limit, a filter and an order",
            "Un SELECT con límite de filas, un filtro y un orden",
        ],
        tsql: "SELECT TOP (${1:100}) ${2:*}\nFROM ${3:dbo.TableName}\nWHERE ${4:1 = 1}\nORDER BY ${5:1};$0",
        sqlite: Some(
            "SELECT ${1:*}\nFROM ${2:table_name}\nWHERE ${3:1 = 1}\nORDER BY ${4:1}\nLIMIT ${5:100};$0",
        ),
    },
    Builtin {
        prefix: "ins",
        title: ["Insert a row", "Insertar una fila"],
        description: [
            "INSERT INTO with a column list and VALUES",
            "INSERT INTO con lista de columnas y VALUES",
        ],
        tsql: "INSERT INTO ${1:dbo.TableName} (${2:Column1}, ${3:Column2})\nVALUES (${4:N'Value'}, ${5:0});$0",
        sqlite: Some(
            "INSERT INTO ${1:table_name} (${2:column1}, ${3:column2})\nVALUES (${4:'value'}, ${5:0});$0",
        ),
    },
    Builtin {
        prefix: "upd",
        title: [
            "Update rows in a transaction",
            "Actualizar filas en una transacción",
        ],
        description: [
            "An UPDATE that keeps its change only when the row count is right",
            "Un UPDATE que conserva el cambio solo si el número de filas es correcto",
        ],
        tsql: "BEGIN TRANSACTION;\n\nUPDATE ${1:dbo.TableName}\nSET ${2:ColumnName} = ${3:NewValue}\nWHERE ${4:Id = 0};\n\nIF @@ROWCOUNT = ${5:1}\n    COMMIT TRANSACTION;\nELSE\nBEGIN\n    ROLLBACK TRANSACTION;\n    THROW 50000, N'Unexpected number of rows. Nothing was changed.', 1;\nEND;$0",
        sqlite: Some(
            "BEGIN TRANSACTION;\n\nUPDATE ${1:table_name}\nSET ${2:column_name} = ${3:new_value}\nWHERE ${4:id = 0};\n\nSELECT changes() AS RowsChanged;\n-- Run COMMIT; when RowsChanged is right, or ROLLBACK; when it is not.$0",
        ),
    },
    Builtin {
        prefix: "del",
        title: [
            "Delete rows in a transaction",
            "Eliminar filas en una transacción",
        ],
        description: [
            "A DELETE that keeps its change only when the row count is right",
            "Un DELETE que conserva el cambio solo si el número de filas es correcto",
        ],
        tsql: "BEGIN TRANSACTION;\n\nDELETE FROM ${1:dbo.TableName}\nWHERE ${2:Id = 0};\n\nIF @@ROWCOUNT = ${3:1}\n    COMMIT TRANSACTION;\nELSE\nBEGIN\n    ROLLBACK TRANSACTION;\n    THROW 50000, N'Unexpected number of rows. Nothing was deleted.', 1;\nEND;$0",
        sqlite: Some(
            "BEGIN TRANSACTION;\n\nDELETE FROM ${1:table_name}\nWHERE ${2:id = 0};\n\nSELECT changes() AS RowsDeleted;\n-- Run COMMIT; when RowsDeleted is right, or ROLLBACK; when it is not.$0",
        ),
    },
    Builtin {
        prefix: "merge",
        title: ["Merge rows from a source", "Combinar filas de un origen"],
        description: [
            "Update the rows that match and insert the others",
            "Actualiza las filas que coinciden e inserta las demás",
        ],
        tsql: "MERGE ${1:dbo.Target} AS t\nUSING ${2:dbo.Source} AS s\n    ON ${3:t.Id = s.Id}\nWHEN MATCHED THEN\n    UPDATE SET ${4:t.Name = s.Name}\nWHEN NOT MATCHED BY TARGET THEN\n    INSERT (${5:Id, Name})\n    VALUES (${6:s.Id, s.Name});$0",
        sqlite: Some(
            "INSERT INTO ${1:table_name} (${2:id, name})\nVALUES (${3:1, 'name'})\nON CONFLICT (${4:id}) DO UPDATE\nSET ${5:name = excluded.name};$0",
        ),
    },
    Builtin {
        prefix: "try",
        title: [
            "Run statements with TRY/CATCH",
            "Ejecutar sentencias con TRY/CATCH",
        ],
        description: [
            "A transaction that rolls back and rethrows on any error",
            "Una transacción que se revierte y relanza cualquier error",
        ],
        tsql: "BEGIN TRY\n    BEGIN TRANSACTION;\n\n    ${1:-- Statements}\n\n    COMMIT TRANSACTION;\nEND TRY\nBEGIN CATCH\n    IF @@TRANCOUNT > 0\n        ROLLBACK TRANSACTION;\n    THROW;\nEND CATCH;$0",
        sqlite: None,
    },
    Builtin {
        prefix: "cte",
        title: ["Common table expression", "Expresión de tabla común"],
        description: [
            "WITH … AS, then a query that reads it",
            "WITH … AS y una consulta que la lee",
        ],
        tsql: "WITH ${1:Recent} AS (\n    SELECT ${2:*}\n    FROM ${3:dbo.TableName}\n    WHERE ${4:1 = 1}\n)\nSELECT *\nFROM ${5:Recent};$0",
        sqlite: Some(
            "WITH ${1:recent} AS (\n    SELECT ${2:*}\n    FROM ${3:table_name}\n    WHERE ${4:1 = 1}\n)\nSELECT *\nFROM ${5:recent};$0",
        ),
    },
    Builtin {
        prefix: "page",
        title: ["Page through rows", "Paginar filas"],
        description: [
            "One page of rows in a fixed order",
            "Una página de filas en un orden fijo",
        ],
        tsql: "SELECT ${1:*}\nFROM ${2:dbo.TableName}\nORDER BY ${3:Id}\nOFFSET ${4:0} ROWS\nFETCH NEXT ${5:50} ROWS ONLY;$0",
        sqlite: Some(
            "SELECT ${1:*}\nFROM ${2:table_name}\nORDER BY ${3:id}\nLIMIT ${4:50} OFFSET ${5:0};$0",
        ),
    },
    Builtin {
        prefix: "table",
        title: ["Create a table", "Crear una tabla"],
        description: [
            "CREATE TABLE with a primary key",
            "CREATE TABLE con clave principal",
        ],
        tsql: "CREATE TABLE ${1:dbo.TableName} (\n    ${2:Id} int IDENTITY(1, 1) NOT NULL,\n    ${3:Name} nvarchar(${4:100}) NOT NULL,\n    CONSTRAINT ${5:PK_TableName} PRIMARY KEY CLUSTERED (${6:Id})\n);$0",
        sqlite: Some(
            "CREATE TABLE ${1:table_name} (\n    ${2:id} INTEGER PRIMARY KEY,\n    ${3:name} TEXT NOT NULL\n);$0",
        ),
    },
    Builtin {
        prefix: "index",
        title: ["Create an index", "Crear un índice"],
        description: [
            "CREATE INDEX on one or more columns",
            "CREATE INDEX sobre una o más columnas",
        ],
        tsql: "CREATE NONCLUSTERED INDEX ${1:IX_TableName_Column}\n    ON ${2:dbo.TableName} (${3:ColumnName})\n    INCLUDE (${4:OtherColumn});$0",
        sqlite: Some(
            "CREATE INDEX ${1:ix_table_column}\n    ON ${2:table_name} (${3:column_name});$0",
        ),
    },
    Builtin {
        prefix: "temp",
        title: ["Create a temporary table", "Crear una tabla temporal"],
        description: [
            "A table that disappears when the session ends",
            "Una tabla que desaparece al terminar la sesión",
        ],
        tsql: "CREATE TABLE #${1:Work} (\n    ${2:Id} int NOT NULL PRIMARY KEY,\n    ${3:Name} nvarchar(${4:100}) NULL\n);$0",
        sqlite: Some(
            "CREATE TEMP TABLE ${1:work} (\n    ${2:id} INTEGER PRIMARY KEY,\n    ${3:name} TEXT\n);$0",
        ),
    },
    Builtin {
        prefix: "drop",
        title: ["Drop a table if it exists", "Eliminar una tabla si existe"],
        description: [
            "DROP TABLE IF EXISTS, which never fails on a missing table",
            "DROP TABLE IF EXISTS, que no falla si la tabla no existe",
        ],
        tsql: "DROP TABLE IF EXISTS ${1:dbo.TableName};$0",
        sqlite: Some("DROP TABLE IF EXISTS ${1:table_name};$0"),
    },
];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UserSnippet {
    pub title: String,
    pub prefix: String,
    pub body: String,
}

/// A snippet as the lists show it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Snippet {
    pub prefix: String,
    pub title: String,
    pub description: String,
    pub body: String,
    /// Its index among the user's snippets, `None` for a built-in one.
    pub user: Option<usize>,
}

/// The user's snippets first, then the built-in ones for the dialect.
pub fn available(user: &[UserSnippet], dialect: Dialect, t: Translate) -> Vec<Snippet> {
    let mut list: Vec<Snippet> = user
        .iter()
        .enumerate()
        .map(|(i, s)| Snippet {
            prefix: s.prefix.clone(),
            title: s.title.clone(),
            // The first line of SQL describes a snippet of the user's.
            description: s
                .body
                .lines()
                .map(str::trim)
                .find(|line| !line.is_empty())
                .unwrap_or_default()
                .chars()
                .take(120)
                .collect(),
            body: s.body.clone(),
            user: Some(i),
        })
        .collect();
    list.extend(BUILTIN.iter().filter_map(|b| {
        let body = match dialect {
            Dialect::TSql => b.tsql,
            Dialect::Sqlite => b.sqlite?,
        };
        Some(Snippet {
            prefix: b.prefix.into(),
            title: t(b.title[0], b.title[1]).into(),
            description: t(b.description[0], b.description[1]).into(),
            body: body.into(),
            user: None,
        })
    }));
    list
}

/// A body with its placeholders resolved.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Expansion {
    pub text: String,
    /// Placeholders in the order Tab visits them: `$1`, then `$2` and so on.
    pub stops: Vec<Range<usize>>,
    /// Where the caret ends: after `$0`, or at the end of the text.
    pub exit: usize,
}

/// `$N`, `${N}` or `${N:default}` at the start of `s`, which starts with `$`:
/// its number, its default text and its length in `s`.
fn placeholder(s: &str) -> Option<(usize, String, usize)> {
    let rest = &s[1..];
    let digits = rest.bytes().take_while(u8::is_ascii_digit).count();
    if digits > 0 {
        return Some((rest[..digits].parse().ok()?, String::new(), 1 + digits));
    }
    let inner = rest.strip_prefix('{')?;
    let digits = inner.bytes().take_while(u8::is_ascii_digit).count();
    let number = inner[..digits].parse().ok()?;
    let after = &inner[digits..];
    if after.starts_with('}') {
        return Some((number, String::new(), 3 + digits));
    }
    let text = after.strip_prefix(':')?;
    let mut default = String::new();
    let mut chars = text.char_indices().peekable();
    while let Some((i, c)) = chars.next() {
        match c {
            '}' => return Some((number, default, 3 + digits + i + 1)),
            '\\' if chars
                .peek()
                .is_some_and(|(_, next)| matches!(next, '}' | '$')) =>
            {
                if let Some((_, next)) = chars.next() {
                    default.push(next);
                }
            }
            _ => default.push(c),
        }
    }
    None
}

/// Resolves `$1`, `${1}` and `${1:default}`, and `\$` for a literal `$`.
/// Every line after the first starts with `indent`.
pub fn expand(body: &str, indent: &str) -> Expansion {
    let body = body.replace("\r\n", "\n").replace('\r', "\n");
    let mut text = String::with_capacity(body.len());
    let push = |text: &mut String, part: &str| {
        for (i, line) in part.split('\n').enumerate() {
            if i > 0 {
                text.push('\n');
                text.push_str(indent);
            }
            text.push_str(line);
        }
    };
    // (number, position in the body, range in the text)
    let mut found: Vec<(usize, usize, Range<usize>)> = vec![];
    let mut exit = None;
    let mut rest = body.as_str();
    while let Some(c) = rest.chars().next() {
        if c == '\\' && rest[1..].starts_with('$') {
            text.push('$');
            rest = &rest[2..];
            continue;
        }
        if c == '$'
            && let Some((number, default, length)) = placeholder(rest)
        {
            let start = text.len();
            push(&mut text, &default);
            if number == 0 {
                exit.get_or_insert(text.len());
            } else if found.len() < MAX_STOPS {
                found.push((number, found.len(), start..text.len()));
            }
            rest = &rest[length..];
            continue;
        }
        push(&mut text, &rest[..c.len_utf8()]);
        rest = &rest[c.len_utf8()..];
    }
    found.sort_by_key(|(number, order, _)| (*number, *order));
    Expansion {
        exit: exit.unwrap_or(text.len()),
        stops: found.into_iter().map(|(_, _, range)| range).collect(),
        text,
    }
}

/// The placeholders of an inserted snippet, in editor bytes. They follow the
/// edits of the text until the snippet ends.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Tabstops {
    stops: Vec<Range<usize>>,
    exit: usize,
    current: usize,
    text: String,
}

impl Tabstops {
    /// For `expansion` inserted at `start` of `text`. `None` without placeholders.
    pub fn new(expansion: &Expansion, start: usize, text: &str) -> Option<Self> {
        if expansion.stops.is_empty() {
            return None;
        }
        Some(Self {
            stops: expansion
                .stops
                .iter()
                .map(|r| r.start + start..r.end + start)
                .collect(),
            exit: expansion.exit + start,
            current: 0,
            text: text.to_owned(),
        })
    }

    pub fn current(&self) -> Range<usize> {
        self.stops[self.current].clone()
    }

    pub fn exit(&self) -> usize {
        self.exit
    }

    pub fn is_last(&self) -> bool {
        self.current + 1 == self.stops.len()
    }

    /// The current placeholder's number, from 1, and how many there are.
    pub fn position(&self) -> (usize, usize) {
        (self.current + 1, self.stops.len())
    }

    /// The next placeholder, or `None` after the last one: the snippet ends.
    pub fn forward(&mut self) -> Option<Range<usize>> {
        if self.is_last() {
            return None;
        }
        self.current += 1;
        Some(self.current())
    }

    /// The previous placeholder. The first one stays.
    pub fn back(&mut self) -> Range<usize> {
        self.current = self.current.saturating_sub(1);
        self.current()
    }

    /// Follows an edit. False when the snippet ends: the edit reached another
    /// placeholder, or the selection left the current one.
    pub fn follow(&mut self, text: &str, selection: Range<usize>) -> bool {
        if text != self.text {
            let (old, new) = (self.text.as_bytes(), text.as_bytes());
            // Where possible the edit ends at the caret, so a letter typed
            // beside an equal letter stays where it was typed.
            let tail = new.len().saturating_sub(selection.end).min(old.len());
            let mut suffix = old
                .iter()
                .rev()
                .zip(new.iter().rev())
                .take(tail)
                .take_while(|(a, b)| a == b)
                .count();
            let head = (old.len() - suffix).min(new.len() - suffix);
            let mut start = old
                .iter()
                .zip(new)
                .take(head)
                .take_while(|(a, b)| a == b)
                .count();
            while !self.text.is_char_boundary(start) {
                start -= 1;
            }
            while !self.text.is_char_boundary(old.len() - suffix) {
                suffix -= 1;
            }
            let (old_end, new_end) = (old.len() - suffix, new.len() - suffix);
            let moved = |p: usize| p - old_end + new_end;
            let current = self.current();
            let insertion = start == old_end;
            for (i, r) in self.stops.iter_mut().enumerate() {
                // An empty placeholder where text is inserted: it moves only
                // when it comes after the one being typed.
                let after = if r.start == current.start {
                    i > self.current
                } else {
                    r.start > current.start
                };
                if i == self.current && r.start <= start && old_end <= r.end {
                    r.end = moved(r.end);
                } else if insertion && r.start == start && r.end == start {
                    if after {
                        *r = new_end..new_end;
                    }
                } else if r.end <= start {
                } else if r.start >= old_end {
                    *r = moved(r.start)..moved(r.end);
                } else {
                    return false;
                }
            }
            self.exit = if self.exit < start
                || self.exit == start && (!insertion || self.exit < current.start)
            {
                self.exit
            } else if self.exit >= old_end {
                moved(self.exit)
            } else {
                new_end
            };
            self.text = text.to_owned();
        }
        let current = self.current();
        current.start <= selection.start && selection.end <= current.end
    }
}

/// Why a snippet cannot be saved.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Title,
    Prefix,
    Body,
    Taken,
    Full,
}

impl Problem {
    pub fn message(self, t: Translate) -> &'static str {
        match self {
            Self::Title => t(
                "Enter a title of up to 80 characters.",
                "Escribe un título de hasta 80 caracteres.",
            ),
            Self::Prefix => t(
                "Use 1 to 32 letters, digits or underscores.",
                "Usa de 1 a 32 letras, dígitos o guiones bajos.",
            ),
            Self::Body => t(
                "A snippet holds 1 byte to 64 KiB of SQL.",
                "Un fragmento admite de 1 byte a 64 KiB de SQL.",
            ),
            Self::Taken => t(
                "Another snippet uses this prefix.",
                "Otro fragmento usa este prefijo.",
            ),
            Self::Full => t(
                "Keep up to 200 snippets. Delete one first.",
                "Puedes guardar hasta 200 fragmentos. Elimina uno antes.",
            ),
        }
    }
}

/// The checks a snippet passes before it is kept.
pub fn check(snippet: &UserSnippet) -> Result<(), Problem> {
    let title = snippet.title.trim();
    if title.is_empty() || title.chars().count() > MAX_TITLE || title.chars().any(char::is_control)
    {
        return Err(Problem::Title);
    }
    let prefix = snippet.prefix.chars().count();
    if prefix == 0
        || prefix > MAX_PREFIX
        || !snippet
            .prefix
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_')
    {
        return Err(Problem::Prefix);
    }
    if snippet.body.trim().is_empty() || snippet.body.len() > MAX_BODY {
        return Err(Problem::Body);
    }
    Ok(())
}

/// Prefixes compare without case, as autocompletion matches them.
fn same_prefix(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// Saves a snippet into the list. `editing` names the snippet being renamed.
/// A new snippet with the prefix of an existing one replaces it.
pub fn upsert(
    list: &mut Vec<UserSnippet>,
    editing: Option<usize>,
    snippet: UserSnippet,
) -> Result<usize, Problem> {
    check(&snippet)?;
    if let Some(i) = editing.filter(|i| *i < list.len()) {
        if list
            .iter()
            .enumerate()
            .any(|(j, s)| j != i && same_prefix(&s.prefix, &snippet.prefix))
        {
            return Err(Problem::Taken);
        }
        list[i] = snippet;
        return Ok(i);
    }
    if let Some(i) = list
        .iter()
        .position(|s| same_prefix(&s.prefix, &snippet.prefix))
    {
        list[i] = snippet;
        return Ok(i);
    }
    if list.len() >= MAX_SNIPPETS {
        return Err(Problem::Full);
    }
    list.push(snippet);
    Ok(list.len() - 1)
}

fn valid(list: &[UserSnippet]) -> Result<()> {
    ensure!(
        list.len() <= MAX_SNIPPETS,
        "{FILE} holds more than {MAX_SNIPPETS} snippets"
    );
    for (i, s) in list.iter().enumerate() {
        ensure!(check(s).is_ok(), "Snippet {} in {FILE} is not valid", i + 1);
        ensure!(
            !list[..i].iter().any(|o| same_prefix(&o.prefix, &s.prefix)),
            "Two snippets in {FILE} use the prefix {}",
            s.prefix
        );
    }
    Ok(())
}

/// The user's snippets in `dir`. A missing file holds none. A file over the
/// limits, or with any invalid snippet, is refused as a whole.
pub fn read(dir: &Path) -> Result<Vec<UserSnippet>> {
    let file = match fs::File::open(dir.join(FILE)) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };
    ensure!(file.metadata()?.len() <= MAX_FILE, "{FILE} is too large");
    let list: Vec<UserSnippet> =
        serde_json::from_reader(io::BufReader::new(io::Read::take(file, MAX_FILE)))?;
    valid(&list)?;
    Ok(list)
}

/// Replaces the file with `list`. A file that cannot be read is never replaced.
pub fn write(dir: &Path, list: &[UserSnippet]) -> Result<()> {
    valid(list)?;
    read(dir)?;
    fs::create_dir_all(dir)?;
    let mut file = tempfile::NamedTempFile::new_in(dir)?;
    serde_json::to_writer_pretty(&mut file, list)?;
    file.as_file().sync_all()?;
    file.persist(dir.join(FILE))?;
    Ok(())
}

fn folder() -> Result<std::path::PathBuf> {
    Ok(Preferences::directories()
        .context("No configuration directory")?
        .config_local_dir()
        .to_owned())
}

/// The user's snippets on this computer.
pub fn load() -> Result<Vec<UserSnippet>> {
    read(&folder()?)
}

pub fn save(list: &[UserSnippet]) -> Result<()> {
    write(&folder()?, list)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Language;

    fn user(prefix: &str, body: &str) -> UserSnippet {
        UserSnippet {
            title: format!("Title {prefix}"),
            prefix: prefix.into(),
            body: body.into(),
        }
    }

    #[test]
    fn placeholders_become_stops_in_number_order() {
        let e = expand("SELECT ${2:*} FROM ${1:dbo.T} WHERE $3;$0 -- \\$5 ${x}", "");
        assert_eq!(e.text, "SELECT * FROM dbo.T WHERE ; -- $5 ${x}");
        let words: Vec<_> = e.stops.iter().map(|r| &e.text[r.clone()]).collect();
        assert_eq!(words, ["dbo.T", "*", ""]);
        assert_eq!(e.stops[2], 26..26);
        assert_eq!(e.exit, 27);
        // Without $0 the caret ends after the text. A brace inside a default
        // is escaped, and an unclosed placeholder stays as typed.
        let e = expand("a ${1:{x\\}} b ${2:open", "");
        assert_eq!(e.text, "a {x} b ${2:open");
        assert_eq!(
            (e.stops.clone(), e.exit),
            (vec![Range { start: 2, end: 5 }], e.text.len())
        );
        // A repeated number is visited once per occurrence, in text order.
        let e = expand("$1 + $1", "");
        assert_eq!(e.stops, [0..0, 3..3]);
        let many = "$1 ".repeat(MAX_STOPS + 10);
        assert_eq!(expand(&many, "").stops.len(), MAX_STOPS);
    }

    #[test]
    fn later_lines_take_the_indentation_of_the_caret_line() {
        let e = expand("BEGIN\r\n    ${1:x}\nEND;", "\t  ");
        assert_eq!(e.text, "BEGIN\n\t      x\n\t  END;");
        assert_eq!(&e.text[e.stops[0].clone()], "x");
        let e = expand("${1:a\nb}", "  ");
        assert_eq!(e.text, "a\n  b");
        assert_eq!(e.stops, [Range { start: 0, end: 5 }]);
    }

    #[test]
    fn tab_moves_through_the_placeholders_and_ends_at_the_exit() {
        let e = expand("UPDATE ${1:t} SET ${2:c} = ${3:v};$0\n", "");
        let text = format!("-- x\n{}", e.text);
        let mut stops = Tabstops::new(&e, 5, &text).unwrap();
        let word = |r: Range<usize>| text[r].to_owned();
        assert_eq!(word(stops.current()), "t");
        assert_eq!(stops.position(), (1, 3));
        assert_eq!(word(stops.forward().unwrap()), "c");
        assert_eq!(word(stops.back()), "t");
        assert_eq!(word(stops.back()), "t");
        stops.forward();
        assert_eq!(word(stops.forward().unwrap()), "v");
        assert!(stops.is_last());
        assert!(stops.forward().is_none());
        assert_eq!(stops.exit(), text.find(";\n").unwrap() + 1);
        assert!(Tabstops::new(&expand("SELECT 1;", ""), 0, "SELECT 1;").is_none());
    }

    #[test]
    fn typing_replaces_and_grows_the_current_placeholder() {
        let e = expand("SET ${1:c} = ${2:v};$0", "");
        let mut text = e.text.clone();
        let mut stops = Tabstops::new(&e, 0, &text).unwrap();
        // Typing over the selected placeholder, then more letters after it.
        text.replace_range(4..5, "Na");
        assert!(stops.follow(&text, 6..6));
        text.insert_str(6, "me");
        assert!(stops.follow(&text, 8..8));
        assert_eq!(&text[stops.current()], "Name");
        // The next placeholder and the exit moved with the edit.
        let next = stops.forward().unwrap();
        assert_eq!(&text[next.clone()], "v");
        text.replace_range(next, "");
        assert!(stops.follow(&text, 11..11));
        text.insert(11, 'ñ');
        assert!(stops.follow(&text, 13..13));
        assert_eq!(&text[stops.current()], "ñ");
        assert_eq!(stops.exit(), text.len());
        // Backspace just before the placeholder only moves it.
        text.remove(10);
        assert!(stops.follow(&text, 10..10));
        assert_eq!(&text[stops.current()], "ñ");
        // Leaving the placeholder or editing another one ends the snippet.
        assert!(!stops.clone().follow(&text, 0..0));
        let mut other = stops.clone();
        stops.back();
        let mut edited = text.clone();
        edited.replace_range(9..12, "");
        assert!(!other.follow(&edited, 9..9));
        assert!(stops.follow(&text, 4..8));
    }

    #[test]
    fn repeated_letters_stay_with_the_placeholder_being_typed() {
        // "a" typed at the end of the first of two "a" placeholders.
        let e = expand("${1:a}${2:a}", "");
        let mut stops = Tabstops::new(&e, 0, &e.text).unwrap();
        assert!(stops.follow("aa", 1..1));
        assert!(stops.follow("aaa", 2..2));
        assert_eq!(stops.current(), 0..2);
        assert_eq!(stops.forward(), Some(2..3));
    }

    #[test]
    fn the_library_covers_tsql_with_sqlite_variants() {
        let t = Language::En.translator();
        let tsql = available(&[], Dialect::TSql, t);
        let sqlite = available(&[], Dialect::Sqlite, t);
        assert_eq!(tsql.len(), BUILTIN.len());
        for prefix in [
            "sel", "ins", "upd", "del", "merge", "try", "cte", "page", "table", "index", "temp",
            "drop",
        ] {
            let found = tsql.iter().find(|s| s.prefix == prefix);
            assert!(found.is_some_and(|s| s.user.is_none()), "{prefix}");
        }
        for (prefix, needle) in [
            ("upd", "@@ROWCOUNT"),
            ("del", "@@ROWCOUNT"),
            ("try", "THROW;"),
            ("page", "FETCH NEXT"),
        ] {
            let body = &tsql.iter().find(|s| s.prefix == prefix).unwrap().body;
            assert!(body.contains(needle), "{prefix}");
            assert!(body.contains("ROLLBACK") || prefix == "page", "{prefix}");
        }
        let body = |prefix: &str| {
            sqlite
                .iter()
                .find(|s| s.prefix == prefix)
                .map(|s| s.body.as_str())
        };
        assert!(body("sel").unwrap().contains("LIMIT"));
        assert!(body("upd").unwrap().contains("changes()"));
        assert!(body("merge").unwrap().contains("ON CONFLICT"));
        assert!(body("try").is_none(), "SQLite has no TRY/CATCH");
        for b in BUILTIN {
            for text in [Some(b.tsql), b.sqlite].into_iter().flatten() {
                let e = expand(text, "");
                assert!(
                    !e.stops.is_empty() && !e.text.contains("${"),
                    "{}",
                    b.prefix
                );
            }
            assert!(b.title.iter().chain(&b.description).all(|s| !s.is_empty()));
        }
        let es = available(
            &[user("mine", "SELECT 1;")],
            Dialect::TSql,
            Language::Es.translator(),
        );
        assert_eq!((es[0].prefix.as_str(), es[0].user), ("mine", Some(0)));
        assert_eq!(es[0].description, "SELECT 1;");
        assert!(es[1..].iter().all(|s| s.user.is_none()));
        assert_ne!(
            es[1].title, tsql[0].title,
            "built-in titles follow the language"
        );
    }

    #[test]
    fn saving_checks_titles_prefixes_bodies_and_the_count() {
        let mut list = vec![];
        assert_eq!(upsert(&mut list, None, user("top", "SELECT 1;")), Ok(0));
        assert_eq!(upsert(&mut list, None, user("x", "SELECT 2;")), Ok(1));
        // The same prefix replaces the snippet: that is how a body is edited.
        assert_eq!(upsert(&mut list, None, user("top", "SELECT 3;")), Ok(0));
        assert_eq!((list.len(), list[0].body.as_str()), (2, "SELECT 3;"));
        // Renaming to another snippet's prefix is refused.
        let mut renamed = list[1].clone();
        renamed.prefix = "top".into();
        assert_eq!(upsert(&mut list, Some(1), renamed), Err(Problem::Taken));
        renamed = UserSnippet {
            title: "Renamed".into(),
            ..list[1].clone()
        };
        assert_eq!(upsert(&mut list, Some(1), renamed), Ok(1));
        assert_eq!(list[1].title, "Renamed");
        for (snippet, problem) in [
            (
                UserSnippet {
                    title: " ".into(),
                    ..user("a", "x")
                },
                Problem::Title,
            ),
            (
                UserSnippet {
                    title: "t".repeat(MAX_TITLE + 1),
                    ..user("a", "x")
                },
                Problem::Title,
            ),
            (user("has space", "x"), Problem::Prefix),
            (user("", "x"), Problem::Prefix),
            (user(&"p".repeat(MAX_PREFIX + 1), "x"), Problem::Prefix),
            (user("a", " \n "), Problem::Body),
            (user("a", &"x".repeat(MAX_BODY + 1)), Problem::Body),
        ] {
            assert_eq!(upsert(&mut list, None, snippet), Err(problem));
        }
        assert!(check(&user("ñandú_2", &"x".repeat(MAX_BODY))).is_ok());
        while list.len() < MAX_SNIPPETS {
            let prefix = format!("p{}", list.len());
            upsert(&mut list, None, user(&prefix, "SELECT 1;")).unwrap();
        }
        assert_eq!(
            upsert(&mut list, None, user("one_more", "x")),
            Err(Problem::Full)
        );
        assert_eq!(upsert(&mut list, None, user("top", "SELECT 4;")), Ok(0));
    }

    #[test]
    fn user_snippets_round_trip_and_bad_files_are_refused() -> Result<()> {
        let temp = tempfile::tempdir()?;
        let dir = temp.path();
        assert!(read(dir)?.is_empty(), "no file yet");
        let list = vec![
            user("top", "SELECT TOP (${1:10}) *\nFROM ${2:t};"),
            user("é", "x"),
        ];
        write(dir, &list)?;
        assert_eq!(read(dir)?, list);
        let path = dir.join(FILE);
        let json: serde_json::Value = serde_json::from_slice(&fs::read(&path)?)?;
        assert_eq!(json[0]["prefix"], "top");
        for bad in [
            "{".to_string(),
            r#"[{"title":"a","prefix":"a","body":"x","run":true}]"#.into(),
            format!(
                r#"[{{"title":"a","prefix":"a","body":"{}"}}]"#,
                "x".repeat(MAX_BODY + 1)
            ),
            serde_json::to_string(&vec![user("a", "x"); MAX_SNIPPETS + 1])?,
            serde_json::to_string(&vec![user("a", "x"), user("a", "y")])?,
        ] {
            fs::write(&path, bad)?;
            assert!(read(dir).is_err());
        }
        // A damaged file is never replaced.
        assert!(write(dir, &list).is_err());
        assert!(fs::read_to_string(&path)?.contains("\"a\""));
        Ok(())
    }
}
