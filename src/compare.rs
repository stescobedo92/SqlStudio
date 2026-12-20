//! Schema compare. Two schema models, read with fixed catalog SQL, their
//! differences, and a sync script that would make the target match the
//! source. Nothing here runs SQL: the script is text for a new editor tab,
//! where the user reviews it and runs it through the T-SQL analysis gate and
//! the Production guard like any other script. Destructive statements stay
//! commented out unless the user asks for drops.
use crate::db::quote_name;
use crate::preferences::Translate;
use serde::Deserialize;

/// One database, or one schema of it, as the driver reads it.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Model {
    /// User schemas other than `dbo`.
    pub schemas: Vec<String>,
    pub tables: Vec<Table>,
    pub modules: Vec<Module>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Table {
    pub schema: String,
    pub name: String,
    pub columns: Vec<Column>,
    pub keys: Vec<Key>,
    pub indexes: Vec<Index>,
    pub foreign_keys: Vec<ForeignKey>,
    pub checks: Vec<Check>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Column {
    pub name: String,
    /// The type's name, such as `nvarchar`, or an alias type's name.
    pub type_name: String,
    /// The schema of a user-defined type. System types have none.
    pub type_schema: Option<String>,
    /// Characters for character types, bytes for binary ones, -1 for max.
    pub length: i32,
    pub precision: u8,
    pub scale: u8,
    pub nullable: bool,
    pub identity: Option<Identity>,
    pub computed: Option<Computed>,
    pub default: Option<Constraint>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Identity {
    pub seed: String,
    pub increment: String,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Computed {
    pub definition: String,
    pub persisted: bool,
}

/// A default or check constraint: its name and its expression as stored.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Constraint {
    pub name: String,
    /// SQL Server chose the name, so another database has another one.
    pub system_named: bool,
    pub definition: String,
}

pub type Check = Constraint;

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct IndexColumn {
    pub name: String,
    pub descending: bool,
}

/// A primary key or a unique constraint.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Key {
    pub name: String,
    pub system_named: bool,
    pub primary: bool,
    pub clustered: bool,
    pub columns: Vec<IndexColumn>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Index {
    pub name: String,
    /// `CLUSTERED` or `NONCLUSTERED`. Other kinds are compared, not scripted.
    pub kind: String,
    pub unique: bool,
    pub columns: Vec<IndexColumn>,
    pub included: Vec<String>,
    pub filter: Option<String>,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct ForeignKey {
    pub name: String,
    pub system_named: bool,
    pub columns: Vec<String>,
    pub references_schema: String,
    pub references_table: String,
    pub references: Vec<String>,
    /// `NO_ACTION`, `CASCADE`, `SET_NULL` or `SET_DEFAULT`.
    pub on_delete: String,
    pub on_update: String,
}

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[serde(rename_all = "lowercase")]
pub enum ModuleKind {
    #[default]
    View,
    Function,
    Procedure,
    Trigger,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Reference {
    pub schema: String,
    pub name: String,
}

/// A view, function, procedure or DML trigger.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase", default)]
pub struct Module {
    pub schema: String,
    pub name: String,
    pub kind: ModuleKind,
    /// `None` when the definition is encrypted or not visible.
    pub definition: Option<String>,
    /// The table of a trigger.
    pub parent: Option<String>,
    /// Objects the definition uses, from `sys.sql_expression_dependencies`.
    pub references: Vec<Reference>,
}

/// Which schema of the source stands for which schema of the target. Without
/// one, every schema compares with the schema of the same name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Mapping {
    pub source: Option<String>,
    pub target: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ObjectKind {
    Schema,
    Table,
    View,
    Function,
    Procedure,
    Trigger,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    OnlyInSource,
    OnlyInTarget,
    Different,
    Identical,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    Column,
    PrimaryKey,
    Unique,
    Index,
    ForeignKey,
    Check,
    Definition,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Edit {
    Added,
    Removed,
    Changed,
}

/// One difference inside a table or module, as the target would change.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Change {
    pub part: Part,
    pub name: String,
    pub edit: Edit,
    /// What changes, such as `nvarchar(100) NULL → nvarchar(200) NOT NULL`.
    pub detail: String,
    /// Applying it can lose data: a dropped column or a narrower type.
    pub data_loss: bool,
}

/// One object of either side and how it compares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Difference {
    pub kind: ObjectKind,
    /// The schema on the target side.
    pub schema: String,
    pub name: String,
    pub status: Status,
    pub changes: Vec<Change>,
    /// The object's script on each side, for a diff. The source's uses the
    /// target's schema names, so only real differences show.
    pub source: Option<String>,
    pub target: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Comparison {
    /// Every object of both sides, by kind, schema and name.
    pub items: Vec<Difference>,
}

/// What the sync script includes.
#[derive(Clone, Debug, Default)]
pub struct Options {
    /// Drops of objects only in the target, and statements that can lose
    /// data, are written out instead of commented out.
    pub include_drops: bool,
    /// Where the script applies, for its header: target server and database.
    pub target: String,
    /// What it compares with, for its header.
    pub source: String,
    /// The database the script switches to first, if any.
    pub database: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Script {
    pub text: String,
    /// Statements written, commented ones included.
    pub statements: usize,
    /// Statements that can lose data.
    pub data_loss: usize,
    /// Statements left commented out.
    pub commented: usize,
}

/// The tokens of a definition, as (start, end) byte spans with their kind.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Token {
    Word,
    /// `[name]` or `"name"`.
    Quoted,
    /// `'text'` or `N'text'`.
    Text,
    Comment,
    Symbol,
}

/// One line of a diff: `-` only in the target, `+` only in the source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tag {
    Same,
    Removed,
    Added,
}

fn is_word(b: u8) -> bool {
    b.is_ascii_alphanumeric() || matches!(b, b'_' | b'@' | b'#' | b'$') || b >= 0x80
}

/// Splits SQL into tokens with their byte spans. Whitespace is left out.
pub fn tokens(sql: &str) -> Vec<(Token, usize, usize)> {
    let bytes = sql.as_bytes();
    let n = bytes.len();
    // A quoted run ends at `close`, where a doubled `close` stays inside.
    let quoted = |mut j: usize, close: u8| -> usize {
        while j < n {
            if bytes[j] == close {
                if bytes.get(j + 1) == Some(&close) {
                    j += 2;
                    continue;
                }
                return j + 1;
            }
            j += 1;
        }
        n
    };
    let mut out = Vec::new();
    let mut i = 0;
    while i < n {
        let c = bytes[i];
        if c.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        let next = bytes.get(i + 1).copied();
        let (kind, end) = if c == b'-' && next == Some(b'-') {
            (Token::Comment, sql[i..].find('\n').map_or(n, |k| i + k))
        } else if c == b'/' && next == Some(b'*') {
            // T-SQL block comments nest.
            let (mut depth, mut j) = (0, i);
            let end = loop {
                if j >= n {
                    break n;
                }
                if bytes[j] == b'/' && bytes.get(j + 1) == Some(&b'*') {
                    depth += 1;
                    j += 2;
                } else if bytes[j] == b'*' && bytes.get(j + 1) == Some(&b'/') {
                    depth -= 1;
                    j += 2;
                    if depth == 0 {
                        break j;
                    }
                } else {
                    j += 1;
                }
            };
            (Token::Comment, end)
        } else if c == b'\'' {
            (Token::Text, quoted(i + 1, b'\''))
        } else if matches!(c, b'N' | b'n') && next == Some(b'\'') {
            (Token::Text, quoted(i + 2, b'\''))
        } else if c == b'[' {
            (Token::Quoted, quoted(i + 1, b']'))
        } else if c == b'"' {
            (Token::Quoted, quoted(i + 1, b'"'))
        } else if is_word(c) {
            let mut j = i;
            while j < n && is_word(bytes[j]) {
                j += 1;
            }
            (Token::Word, j)
        } else {
            (Token::Symbol, i + 1)
        };
        out.push((kind, i, end));
        i = end;
    }
    out
}

/// Words SQL Server reads the same in any case: reserved keywords, common
/// statement words and the built-in data types.
const KEYWORDS: &[&str] = &[
    "ADD",
    "AFTER",
    "ALL",
    "ALTER",
    "AND",
    "ANY",
    "AS",
    "ASC",
    "AUTHORIZATION",
    "AVG",
    "BACKUP",
    "BEGIN",
    "BETWEEN",
    "BIGINT",
    "BINARY",
    "BIT",
    "BREAK",
    "BROWSE",
    "BULK",
    "BY",
    "CALLER",
    "CASCADE",
    "CASE",
    "CAST",
    "CATCH",
    "CHAR",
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
    "COUNT",
    "COUNT_BIG",
    "CREATE",
    "CROSS",
    "CURRENT",
    "CURRENT_DATE",
    "CURRENT_TIME",
    "CURRENT_TIMESTAMP",
    "CURRENT_USER",
    "CURSOR",
    "DATABASE",
    "DATE",
    "DATETIME",
    "DATETIME2",
    "DATETIMEOFFSET",
    "DBCC",
    "DEALLOCATE",
    "DECIMAL",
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
    "ENCRYPTION",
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
    "FLOAT",
    "FOR",
    "FOREIGN",
    "FREETEXT",
    "FREETEXTTABLE",
    "FROM",
    "FULL",
    "FUNCTION",
    "GEOGRAPHY",
    "GEOMETRY",
    "GOTO",
    "GRANT",
    "GROUP",
    "HAVING",
    "HIERARCHYID",
    "HOLDLOCK",
    "IDENTITY",
    "IDENTITYCOL",
    "IDENTITY_INSERT",
    "IF",
    "IIF",
    "IMAGE",
    "IN",
    "INDEX",
    "INNER",
    "INSERT",
    "INSTEAD",
    "INT",
    "INTERSECT",
    "INTO",
    "IS",
    "ISNULL",
    "JOIN",
    "KEY",
    "KILL",
    "LEFT",
    "LIKE",
    "LINENO",
    "LOAD",
    "MATCHED",
    "MAX",
    "MERGE",
    "MIN",
    "MONEY",
    "NATIONAL",
    "NCHAR",
    "NEXT",
    "NOCHECK",
    "NOCOUNT",
    "NOLOCK",
    "NONCLUSTERED",
    "NOT",
    "NTEXT",
    "NULL",
    "NULLIF",
    "NUMERIC",
    "NVARCHAR",
    "OF",
    "OFF",
    "OFFSET",
    "OFFSETS",
    "ON",
    "ONLY",
    "OPEN",
    "OPENDATASOURCE",
    "OPENQUERY",
    "OPENROWSET",
    "OPENXML",
    "OPTION",
    "OR",
    "ORDER",
    "OUT",
    "OUTER",
    "OUTPUT",
    "OVER",
    "PARTITION",
    "PERCENT",
    "PERSISTED",
    "PIVOT",
    "PLAN",
    "PRECISION",
    "PRIMARY",
    "PRINT",
    "PROC",
    "PROCEDURE",
    "PUBLIC",
    "RAISERROR",
    "READ",
    "READTEXT",
    "REAL",
    "RECOMPILE",
    "RECONFIGURE",
    "REFERENCES",
    "REPLICATION",
    "RESTORE",
    "RESTRICT",
    "RETURN",
    "RETURNS",
    "REVERT",
    "REVOKE",
    "RIGHT",
    "ROLLBACK",
    "ROW",
    "ROWCOUNT",
    "ROWGUIDCOL",
    "ROWS",
    "ROWVERSION",
    "ROW_NUMBER",
    "RULE",
    "SAVE",
    "SCHEMA",
    "SCHEMABINDING",
    "SECURITYAUDIT",
    "SELECT",
    "SEMANTICKEYPHRASETABLE",
    "SEMANTICSIMILARITYDETAILSTABLE",
    "SEMANTICSIMILARITYTABLE",
    "SESSION_USER",
    "SET",
    "SETUSER",
    "SHUTDOWN",
    "SMALLDATETIME",
    "SMALLINT",
    "SMALLMONEY",
    "SOME",
    "SQL_VARIANT",
    "STATISTICS",
    "SUM",
    "SYSNAME",
    "SYSTEM_USER",
    "TABLE",
    "TABLESAMPLE",
    "TEXT",
    "TEXTSIZE",
    "THEN",
    "THROW",
    "TIES",
    "TIME",
    "TIMESTAMP",
    "TINYINT",
    "TO",
    "TOP",
    "TRAN",
    "TRANSACTION",
    "TRIGGER",
    "TRUNCATE",
    "TRY",
    "TRY_CAST",
    "TRY_CONVERT",
    "TSEQUAL",
    "UNION",
    "UNIQUE",
    "UNIQUEIDENTIFIER",
    "UNPIVOT",
    "UPDATE",
    "UPDATETEXT",
    "USE",
    "USER",
    "USING",
    "VALUES",
    "VARBINARY",
    "VARCHAR",
    "VARYING",
    "VIEW",
    "WAITFOR",
    "WHEN",
    "WHERE",
    "WHILE",
    "WITH",
    "WITHIN",
    "WRITETEXT",
    "XACT_ABORT",
    "XML",
];

fn keyword(word: &str) -> bool {
    static SET: std::sync::OnceLock<std::collections::HashSet<&'static str>> =
        std::sync::OnceLock::new();
    SET.get_or_init(|| KEYWORDS.iter().copied().collect())
        .contains(word.to_ascii_uppercase().as_str())
}

/// A definition for comparison: tokens joined by single spaces, keywords in
/// upper case, and the leading `CREATE`, `ALTER` or `CREATE OR ALTER` as
/// `CREATE`. Identifiers, strings and comments keep their exact text.
pub fn normalize(definition: &str) -> String {
    let found = tokens(definition);
    let mut parts: Vec<String> = found
        .iter()
        .map(|&(kind, s, e)| {
            let text = &definition[s..e];
            match kind {
                Token::Word if keyword(text) => text.to_ascii_uppercase(),
                Token::Comment => text.split_whitespace().collect::<Vec<_>>().join(" "),
                _ => text.to_owned(),
            }
        })
        .collect();
    if let Some(first) = found.iter().position(|t| t.0 != Token::Comment)
        && found[first].0 == Token::Word
    {
        let word = |parts: &[String], i: usize| parts.get(i).cloned().unwrap_or_default();
        match word(&parts, first).as_str() {
            "ALTER" => parts[first] = "CREATE".into(),
            "CREATE" if word(&parts, first + 1) == "OR" && word(&parts, first + 2) == "ALTER" => {
                parts.drain(first + 1..first + 3);
            }
            _ => {}
        }
        if word(&parts, first + 1) == "PROC" {
            parts[first + 1] = "PROCEDURE".into();
        }
    }
    parts.join(" ")
}

/// The name inside `[...]` or `"..."`, or the word itself.
fn unquote(text: &str) -> String {
    if let Some(inner) = text.strip_prefix('[') {
        inner.strip_suffix(']').unwrap_or(inner).replace("]]", "]")
    } else if let Some(inner) = text.strip_prefix('"') {
        inner
            .strip_suffix('"')
            .unwrap_or(inner)
            .replace("\"\"", "\"")
    } else {
        text.to_owned()
    }
}

fn same_name(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// A name that needs no brackets: a letter or `_`, then letters, digits or
/// `_`, and no keyword.
fn regular(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
        && !keyword(name)
}

/// Rewrites `from.` qualifiers to `to.`, as a schema mapping needs. A bare
/// name stays bare when `to` allows it, otherwise it is bracket-quoted.
/// Strings, comments and other names stay as they are.
pub fn remap(sql: &str, from: &str, to: &str) -> String {
    let found = tokens(sql);
    let dot = |i: usize| {
        found
            .get(i)
            .is_some_and(|&(kind, s, e)| kind == Token::Symbol && &sql[s..e] == ".")
    };
    let mut out = String::with_capacity(sql.len());
    let mut last = 0;
    for (i, &(kind, s, e)) in found.iter().enumerate() {
        if matches!(kind, Token::Word | Token::Quoted)
            && dot(i + 1)
            && !(i > 0 && dot(i - 1))
            && same_name(&unquote(&sql[s..e]), from)
        {
            out.push_str(&sql[last..s]);
            if kind == Token::Word && regular(to) {
                out.push_str(to);
            } else {
                out.push_str(&quote_name(to, false));
            }
            last = e;
        }
    }
    out.push_str(&sql[last..]);
    out
}

/// A module definition as `CREATE OR ALTER`, so running it twice is safe.
pub fn create_or_alter(definition: &str) -> String {
    let found = tokens(definition);
    let mut words = found
        .iter()
        .filter(|t| t.0 != Token::Comment)
        .map(|&(kind, s, e)| (kind, s, e, &definition[s..e]));
    let Some((Token::Word, s, e, verb)) = words.next() else {
        return definition.to_owned();
    };
    if verb.eq_ignore_ascii_case("CREATE") {
        let or = words.next().is_some_and(|w| w.3.eq_ignore_ascii_case("OR"));
        if or
            && words
                .next()
                .is_some_and(|w| w.3.eq_ignore_ascii_case("ALTER"))
        {
            return definition.to_owned();
        }
        return format!("{} OR ALTER{}", &definition[..e], &definition[e..]);
    }
    if verb.eq_ignore_ascii_case("ALTER") {
        return format!("{}CREATE OR ALTER{}", &definition[..s], &definition[e..]);
    }
    definition.to_owned()
}

fn q(name: &str) -> String {
    quote_name(name, false)
}

fn qualified(schema: &str, name: &str) -> String {
    format!("{}.{}", q(schema), q(name))
}

/// A column's type as T-SQL writes it, such as `decimal(10, 2)`.
pub fn type_sql(column: &Column) -> String {
    if let Some(schema) = &column.type_schema {
        return qualified(schema, &column.type_name);
    }
    let name = column.type_name.to_lowercase();
    match name.as_str() {
        "char" | "varchar" | "nchar" | "nvarchar" | "binary" | "varbinary" => {
            if column.length < 0 {
                format!("{name}(max)")
            } else {
                format!("{name}({})", column.length)
            }
        }
        "decimal" | "numeric" => format!("{name}({}, {})", column.precision, column.scale),
        "datetime2" | "datetimeoffset" | "time" => format!("{name}({})", column.scale),
        _ => name,
    }
}

/// A change of type from `from` to `to` keeps every value.
pub fn widening(from: &Column, to: &Column) -> bool {
    if type_sql(from) == type_sql(to) {
        return true;
    }
    if from.type_schema.is_some() || to.type_schema.is_some() {
        return false;
    }
    let (a, b) = (from.type_name.to_lowercase(), to.type_name.to_lowercase());
    let length = |c: &Column| {
        if c.length < 0 {
            i64::MAX
        } else {
            i64::from(c.length)
        }
    };
    let longer = length(to) >= length(from);
    let integer = |t: &str| match t {
        "tinyint" => Some((1, 3)),
        "smallint" => Some((2, 5)),
        "int" => Some((3, 10)),
        "bigint" => Some((4, 19)),
        _ => None,
    };
    let exact = |t: &str| matches!(t, "decimal" | "numeric");
    let digits = |c: &Column| i32::from(c.precision) - i32::from(c.scale);
    match (a.as_str(), b.as_str()) {
        ("char" | "varchar", "varchar" | "nvarchar") | ("char", "char" | "nchar") => longer,
        ("nchar", "nchar" | "nvarchar") | ("nvarchar", "nvarchar") => longer,
        ("binary", "binary" | "varbinary") | ("varbinary", "varbinary") => longer,
        (x, y) if integer(x).is_some() && integer(y).is_some() => integer(x) <= integer(y),
        (x, y) if integer(x).is_some() && exact(y) => {
            to.scale == 0 && i32::from(to.precision) >= integer(x).map_or(0, |i| i.1)
        }
        (x, y) if exact(x) && exact(y) => to.scale >= from.scale && digits(to) >= digits(from),
        ("real", "float") | ("smallmoney", "money") => true,
        ("date", "datetime2" | "datetimeoffset") => true,
        ("smalldatetime", "datetime") => true,
        ("smalldatetime", "datetime2") => true,
        ("datetime", "datetime2") => to.scale >= 3,
        ("datetime2", "datetime2") | ("time", "time") | ("datetimeoffset", "datetimeoffset") => {
            to.scale >= from.scale
        }
        _ => false,
    }
}

impl Mapping {
    /// The target's name for a source schema.
    fn schema(&self, name: &str) -> String {
        match (&self.source, &self.target) {
            (Some(from), Some(to)) if same_name(name, from) => to.clone(),
            _ => name.to_owned(),
        }
    }

    /// Compares one schema of each side, so schemas themselves are not compared.
    fn scoped(&self) -> bool {
        self.source.is_some() || self.target.is_some()
    }

    fn text(&self, sql: &str) -> String {
        match (&self.source, &self.target) {
            (Some(from), Some(to)) if !same_name(from, to) => remap(sql, from, to),
            _ => sql.to_owned(),
        }
    }
}

/// The source as the target would name it.
fn mapped(model: &Model, m: &Mapping) -> Model {
    let constraint = |c: &Constraint| Constraint {
        definition: m.text(&c.definition),
        ..c.clone()
    };
    Model {
        schemas: model.schemas.iter().map(|s| m.schema(s)).collect(),
        tables: model
            .tables
            .iter()
            .map(|t| Table {
                schema: m.schema(&t.schema),
                columns: t
                    .columns
                    .iter()
                    .map(|c| Column {
                        computed: c.computed.as_ref().map(|x| Computed {
                            definition: m.text(&x.definition),
                            persisted: x.persisted,
                        }),
                        default: c.default.as_ref().map(constraint),
                        ..c.clone()
                    })
                    .collect(),
                foreign_keys: t
                    .foreign_keys
                    .iter()
                    .map(|f| ForeignKey {
                        references_schema: m.schema(&f.references_schema),
                        ..f.clone()
                    })
                    .collect(),
                checks: t.checks.iter().map(constraint).collect(),
                indexes: t
                    .indexes
                    .iter()
                    .map(|i| Index {
                        filter: i.filter.as_deref().map(|f| m.text(f)),
                        ..i.clone()
                    })
                    .collect(),
                ..t.clone()
            })
            .collect(),
        modules: model
            .modules
            .iter()
            .map(|x| Module {
                schema: m.schema(&x.schema),
                definition: x.definition.as_deref().map(|d| m.text(d)),
                references: x
                    .references
                    .iter()
                    .map(|r| Reference {
                        schema: m.schema(&r.schema),
                        name: r.name.clone(),
                    })
                    .collect(),
                ..x.clone()
            })
            .collect(),
    }
}

/// Source items matched with target items of the same identity: matches and
/// source-only items in source order, then target-only items.
fn pairs<'a, T>(
    source: &'a [T],
    target: &'a [T],
    id: impl Fn(&T) -> String,
) -> Vec<(Option<&'a T>, Option<&'a T>)> {
    let mut index: std::collections::HashMap<String, Vec<usize>> = Default::default();
    for (i, item) in target.iter().enumerate().rev() {
        index.entry(id(item)).or_default().push(i);
    }
    let mut used = vec![false; target.len()];
    let mut out = Vec::with_capacity(source.len() + target.len());
    for item in source {
        let found = index.get_mut(&id(item)).and_then(Vec::pop);
        if let Some(i) = found {
            used[i] = true;
        }
        out.push((Some(item), found.map(|i| &target[i])));
    }
    out.extend(
        target
            .iter()
            .zip(used)
            .filter(|(_, used)| !used)
            .map(|(item, _)| (None, Some(item))),
    );
    out
}

fn lower_list<'a>(names: impl IntoIterator<Item = &'a str>) -> String {
    names
        .into_iter()
        .map(str::to_lowercase)
        .collect::<Vec<_>>()
        .join(",")
}

fn index_columns(columns: &[IndexColumn]) -> String {
    columns
        .iter()
        .map(|c| {
            format!(
                "{}{}",
                c.name.to_lowercase(),
                if c.descending { "-" } else { "" }
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}

fn table_id(t: &Table) -> String {
    format!("{}.{}", t.schema.to_lowercase(), t.name.to_lowercase())
}

fn module_id(m: &Module) -> String {
    format!(
        "{:?}:{}.{}",
        m.kind,
        m.schema.to_lowercase(),
        m.name.to_lowercase()
    )
}

fn key_id(k: &Key) -> String {
    match (k.primary, k.system_named) {
        (true, _) => "pk".into(),
        (false, true) => format!("uq({})", index_columns(&k.columns)),
        (false, false) => format!("uq:{}", k.name.to_lowercase()),
    }
}

fn foreign_key_id(f: &ForeignKey) -> String {
    if f.system_named {
        format!(
            "fk({})>{}.{}({})",
            lower_list(f.columns.iter().map(String::as_str)),
            f.references_schema.to_lowercase(),
            f.references_table.to_lowercase(),
            lower_list(f.references.iter().map(String::as_str))
        )
    } else {
        f.name.to_lowercase()
    }
}

fn check_id(c: &Constraint) -> String {
    if c.system_named {
        format!("ck:{}", normalize(&c.definition))
    } else {
        c.name.to_lowercase()
    }
}

/// Names count only when people chose them on both sides.
fn same_given_name(a: (&str, bool), b: (&str, bool)) -> bool {
    a.1 || b.1 || same_name(a.0, b.0)
}

fn same_key(a: &Key, b: &Key) -> bool {
    a.primary == b.primary
        && a.clustered == b.clustered
        && index_columns(&a.columns) == index_columns(&b.columns)
        && same_given_name((&a.name, a.system_named), (&b.name, b.system_named))
}

fn same_index(a: &Index, b: &Index) -> bool {
    let included = |i: &Index| {
        let mut names: Vec<String> = i.included.iter().map(|n| n.to_lowercase()).collect();
        names.sort();
        names
    };
    a.kind.eq_ignore_ascii_case(&b.kind)
        && a.unique == b.unique
        && index_columns(&a.columns) == index_columns(&b.columns)
        && included(a) == included(b)
        && a.filter.as_deref().map(normalize) == b.filter.as_deref().map(normalize)
}

fn same_foreign_key(a: &ForeignKey, b: &ForeignKey) -> bool {
    foreign_key_id(&ForeignKey {
        system_named: true,
        ..a.clone()
    }) == foreign_key_id(&ForeignKey {
        system_named: true,
        ..b.clone()
    }) && a.on_delete == b.on_delete
        && a.on_update == b.on_update
        && same_given_name((&a.name, a.system_named), (&b.name, b.system_named))
}

fn same_check(a: &Constraint, b: &Constraint) -> bool {
    normalize(&a.definition) == normalize(&b.definition)
        && same_given_name((&a.name, a.system_named), (&b.name, b.system_named))
}

/// A column without its default: `nvarchar(40) NOT NULL` or `AS (...) PERSISTED`.
fn shape(c: &Column) -> String {
    if let Some(x) = &c.computed {
        return format!(
            "AS {}{}",
            x.definition,
            if x.persisted { " PERSISTED" } else { "" }
        );
    }
    let mut text = type_sql(c);
    if let Some(id) = &c.identity {
        text.push_str(&format!(" IDENTITY({}, {})", id.seed, id.increment));
    }
    text.push_str(if c.nullable { " NULL" } else { " NOT NULL" });
    text
}

fn default_text(c: &Column) -> String {
    c.default
        .as_ref()
        .map_or_else(|| "—".to_owned(), |d| format!("DEFAULT {}", d.definition))
}

fn same_shape(a: &Column, b: &Column) -> bool {
    normalize(&shape(a)) == normalize(&shape(b))
}

fn same_default(a: &Column, b: &Column) -> bool {
    a.default.as_ref().map(|d| normalize(&d.definition))
        == b.default.as_ref().map(|d| normalize(&d.definition))
}

/// Turning `from` into `to` can lose values.
fn loses_data(from: &Column, to: &Column) -> bool {
    match (&from.computed, &to.computed) {
        (None, Some(_)) => true,
        (Some(_), _) => false,
        (None, None) => !widening(from, to),
    }
}

fn identity_differs(a: &Column, b: &Column) -> bool {
    a.computed.is_none() && b.computed.is_none() && a.identity != b.identity
}

fn constraint_name(name: &str, system_named: bool) -> String {
    if system_named {
        String::new()
    } else {
        format!("CONSTRAINT {} ", q(name))
    }
}

fn key_sql(k: &Key) -> String {
    let columns: Vec<String> = k
        .columns
        .iter()
        .map(|c| {
            format!(
                "{} {}",
                q(&c.name),
                if c.descending { "DESC" } else { "ASC" }
            )
        })
        .collect();
    format!(
        "{}{} {} ({})",
        constraint_name(&k.name, k.system_named),
        if k.primary { "PRIMARY KEY" } else { "UNIQUE" },
        if k.clustered {
            "CLUSTERED"
        } else {
            "NONCLUSTERED"
        },
        columns.join(", ")
    )
}

fn check_sql(c: &Constraint) -> String {
    format!(
        "{}CHECK {}",
        constraint_name(&c.name, c.system_named),
        c.definition
    )
}

/// `CREATE INDEX` for rowstore indexes. Other kinds are named, not scripted.
fn index_sql(table: &str, i: &Index) -> Option<String> {
    let kind = i.kind.to_ascii_uppercase();
    if !matches!(kind.as_str(), "CLUSTERED" | "NONCLUSTERED") {
        return None;
    }
    let columns: Vec<String> = i
        .columns
        .iter()
        .map(|c| {
            format!(
                "{} {}",
                q(&c.name),
                if c.descending { "DESC" } else { "ASC" }
            )
        })
        .collect();
    let mut sql = format!(
        "CREATE {}{kind} INDEX {} ON {table} ({})",
        if i.unique { "UNIQUE " } else { "" },
        q(&i.name),
        columns.join(", ")
    );
    if !i.included.is_empty() {
        let included: Vec<String> = i.included.iter().map(|c| q(c)).collect();
        sql.push_str(&format!(" INCLUDE ({})", included.join(", ")));
    }
    if let Some(filter) = &i.filter {
        sql.push_str(&format!(" WHERE {filter}"));
    }
    sql.push(';');
    Some(sql)
}

fn action(text: &str) -> String {
    text.replace('_', " ")
}

fn foreign_key_sql(f: &ForeignKey) -> String {
    let list = |names: &[String]| names.iter().map(|n| q(n)).collect::<Vec<_>>().join(", ");
    let mut sql = format!(
        "{}FOREIGN KEY ({}) REFERENCES {} ({})",
        constraint_name(&f.name, f.system_named),
        list(&f.columns),
        qualified(&f.references_schema, &f.references_table),
        list(&f.references)
    );
    for (on, value) in [("DELETE", &f.on_delete), ("UPDATE", &f.on_update)] {
        if !value.is_empty() && value != "NO_ACTION" {
            sql.push_str(&format!(" ON {on} {}", action(value)));
        }
    }
    sql
}

/// A column as `CREATE TABLE` or `ADD` writes it, with its default.
fn column_sql(c: &Column) -> String {
    let mut sql = format!("{} {}", q(&c.name), shape(c));
    if let Some(d) = &c.default {
        sql.push_str(&format!(
            " {}DEFAULT {}",
            constraint_name(&d.name, d.system_named),
            d.definition
        ));
    }
    sql
}

fn create_table_sql(t: &Table) -> String {
    let mut lines: Vec<String> = t.columns.iter().map(column_sql).collect();
    lines.extend(t.keys.iter().map(key_sql));
    lines.extend(t.checks.iter().map(check_sql));
    format!(
        "CREATE TABLE {} (\n    {}\n);",
        qualified(&t.schema, &t.name),
        lines.join(",\n    ")
    )
}

fn add_foreign_key_sql(t: &Table, f: &ForeignKey) -> String {
    format!(
        "ALTER TABLE {} ADD {};",
        qualified(&t.schema, &t.name),
        foreign_key_sql(f)
    )
}

/// `text` as `--` comment lines. Names, notes and connection labels can hold
/// line breaks, and any of them would end a `--` comment early and leave the
/// rest of the line as live SQL. So every line gets its own `--`, whichever
/// break it uses: CR, LF, CR LF, NEL or a Unicode line or paragraph separator.
pub(crate) fn comment(text: &str) -> String {
    text.replace("\r\n", "\n")
        .split(['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'])
        .map(|line| format!("-- {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// A table's whole script, for the diff of one object.
fn table_script(t: &Table) -> String {
    let name = qualified(&t.schema, &t.name);
    let mut parts = vec![create_table_sql(t)];
    for index in &t.indexes {
        parts.push(
            index_sql(&name, index)
                .unwrap_or_else(|| comment(&format!("{} INDEX {}", index.kind, q(&index.name)))),
        );
    }
    parts.extend(t.foreign_keys.iter().map(|f| add_foreign_key_sql(t, f)));
    parts.join("\nGO\n")
}

fn object_kind(kind: ModuleKind) -> ObjectKind {
    match kind {
        ModuleKind::View => ObjectKind::View,
        ModuleKind::Function => ObjectKind::Function,
        ModuleKind::Procedure => ObjectKind::Procedure,
        ModuleKind::Trigger => ObjectKind::Trigger,
    }
}

fn change(part: Part, name: &str, edit: Edit, detail: String, data_loss: bool) -> Change {
    Change {
        part,
        name: name.to_owned(),
        edit,
        detail,
        data_loss,
    }
}

/// The differences of one table, as the target would change.
fn table_changes(s: &Table, d: &Table) -> Vec<Change> {
    let mut out = Vec::new();
    for pair in pairs(&s.columns, &d.columns, |c| c.name.to_lowercase()) {
        match pair {
            (Some(a), None) => {
                out.push(change(Part::Column, &a.name, Edit::Added, shape(a), false))
            }
            (None, Some(b)) => {
                out.push(change(Part::Column, &b.name, Edit::Removed, shape(b), true))
            }
            (Some(a), Some(b)) => {
                let mut details = Vec::new();
                if !same_shape(a, b) {
                    details.push(format!("{} → {}", shape(b), shape(a)));
                }
                if !same_default(a, b) {
                    details.push(format!("{} → {}", default_text(b), default_text(a)));
                }
                if !details.is_empty() {
                    let loss = !same_shape(a, b) && loses_data(b, a);
                    out.push(change(
                        Part::Column,
                        &a.name,
                        Edit::Changed,
                        details.join("; "),
                        loss,
                    ));
                }
            }
            (None, None) => {}
        }
    }
    // A side of a constraint pair: its name and its SQL.
    type Named = Option<(String, String)>;
    let mut sub = |part: Part, pair: (Named, Named), same: bool| match pair {
        (Some((name, sql)), None) => out.push(change(part, &name, Edit::Added, sql, false)),
        (None, Some((name, sql))) => out.push(change(part, &name, Edit::Removed, sql, false)),
        (Some((name, a)), Some((_, b))) if !same => out.push(change(
            part,
            &name,
            Edit::Changed,
            format!("{b} → {a}"),
            false,
        )),
        _ => {}
    };
    let key_part = |k: &Key| {
        if k.primary {
            Part::PrimaryKey
        } else {
            Part::Unique
        }
    };
    for (a, b) in pairs(&s.keys, &d.keys, key_id) {
        let part = key_part(a.or(b).expect("one side"));
        let same = a.zip(b).is_some_and(|(a, b)| same_key(a, b));
        sub(
            part,
            (
                a.map(|k| (k.name.clone(), key_sql(k))),
                b.map(|k| (k.name.clone(), key_sql(k))),
            ),
            same,
        );
    }
    let name = qualified(&d.schema, &d.name);
    let index_text = |i: &Index| index_sql(&name, i).unwrap_or_else(|| format!("{} INDEX", i.kind));
    for (a, b) in pairs(&s.indexes, &d.indexes, |i| i.name.to_lowercase()) {
        let same = a.zip(b).is_some_and(|(a, b)| same_index(a, b));
        sub(
            Part::Index,
            (
                a.map(|i| (i.name.clone(), index_text(i))),
                b.map(|i| (i.name.clone(), index_text(i))),
            ),
            same,
        );
    }
    for (a, b) in pairs(&s.foreign_keys, &d.foreign_keys, foreign_key_id) {
        let same = a.zip(b).is_some_and(|(a, b)| same_foreign_key(a, b));
        sub(
            Part::ForeignKey,
            (
                a.map(|f| (f.name.clone(), foreign_key_sql(f))),
                b.map(|f| (f.name.clone(), foreign_key_sql(f))),
            ),
            same,
        );
    }
    for (a, b) in pairs(&s.checks, &d.checks, check_id) {
        let same = a.zip(b).is_some_and(|(a, b)| same_check(a, b));
        sub(
            Part::Check,
            (
                a.map(|c| (c.name.clone(), check_sql(c))),
                b.map(|c| (c.name.clone(), check_sql(c))),
            ),
            same,
        );
    }
    out
}

impl Comparison {
    /// Objects only in the source, only in the target, different and identical.
    pub fn counts(&self) -> [usize; 4] {
        let mut counts = [0; 4];
        for item in &self.items {
            counts[match item.status {
                Status::OnlyInSource => 0,
                Status::OnlyInTarget => 1,
                Status::Different => 2,
                Status::Identical => 3,
            }] += 1;
        }
        counts
    }
}

fn status(source: bool, target: bool, same: bool) -> Status {
    match (source, target) {
        (true, false) => Status::OnlyInSource,
        (false, true) => Status::OnlyInTarget,
        _ if same => Status::Identical,
        _ => Status::Different,
    }
}

/// Compares two models. The source's schemas map to the target's names.
pub fn compare(source: &Model, target: &Model, mapping: &Mapping) -> Comparison {
    let src = mapped(source, mapping);
    let mut items = Vec::new();
    if !mapping.scoped() {
        for (a, b) in pairs(&src.schemas, &target.schemas, |s| s.to_lowercase()) {
            let name = a.or(b).cloned().unwrap_or_default();
            let script = |s: &String| format!("CREATE SCHEMA {};", q(s));
            items.push(Difference {
                kind: ObjectKind::Schema,
                schema: name.clone(),
                name,
                status: status(a.is_some(), b.is_some(), true),
                changes: Vec::new(),
                source: a.map(script),
                target: b.map(script),
            });
        }
    }
    for (a, b) in pairs(&src.tables, &target.tables, table_id) {
        let either = a.or(b).expect("one side");
        let changes = match (a, b) {
            (Some(a), Some(b)) => table_changes(a, b),
            _ => Vec::new(),
        };
        items.push(Difference {
            kind: ObjectKind::Table,
            schema: either.schema.clone(),
            name: either.name.clone(),
            status: status(a.is_some(), b.is_some(), changes.is_empty()),
            changes,
            source: a.map(table_script),
            target: b.map(table_script),
        });
    }
    for (a, b) in pairs(&src.modules, &target.modules, module_id) {
        let either = a.or(b).expect("one side");
        let mut changes = Vec::new();
        if let (Some(a), Some(b)) = (a, b) {
            let same = match (&a.definition, &b.definition) {
                (Some(x), Some(y)) => normalize(x) == normalize(y),
                (None, None) => true,
                _ => false,
            };
            if !same {
                changes.push(change(
                    Part::Definition,
                    &a.name,
                    Edit::Changed,
                    String::new(),
                    false,
                ));
            }
        }
        items.push(Difference {
            kind: object_kind(either.kind),
            schema: either.schema.clone(),
            name: either.name.clone(),
            status: status(a.is_some(), b.is_some(), changes.is_empty()),
            changes,
            source: a.and_then(|m| m.definition.clone()),
            target: b.and_then(|m| m.definition.clone()),
        });
    }
    items.sort_by(|x, y| {
        (x.kind, x.schema.to_lowercase(), x.name.to_lowercase()).cmp(&(
            y.kind,
            y.schema.to_lowercase(),
            y.name.to_lowercase(),
        ))
    });
    Comparison { items }
}

/// Collects statements, commenting out drops and data loss unless included.
struct Writer {
    body: String,
    statements: usize,
    data_loss: usize,
    commented: usize,
    include: bool,
    t: Translate,
}

impl Writer {
    fn statement(&mut self, sql: &str) {
        self.emit(sql, false, None, None);
    }

    /// `drop` removes something only the target has. `loss` says what data
    /// the statement can lose. Either one keeps it commented out by default.
    fn emit(&mut self, sql: &str, drop: bool, loss: Option<String>, note: Option<String>) {
        let t = self.t;
        self.statements += 1;
        if let Some(reason) = &loss {
            self.data_loss += 1;
            self.body.push_str(&comment(&format!(
                "{} {reason}",
                t("WARNING: data loss.", "ADVERTENCIA: pérdida de datos.")
            )));
            self.body.push('\n');
        }
        if let Some(note) = note {
            self.body.push_str(&comment(&note));
            self.body.push('\n');
        }
        if (drop || loss.is_some()) && !self.include {
            self.commented += 1;
            self.body.push_str(&format!(
                "-- {}\n",
                t(
                    "Commented out. Tick Include drops to generate it.",
                    "Comentado. Marca Incluir eliminaciones para generarlo.",
                )
            ));
            self.body.push_str(&comment(sql));
            self.body.push('\n');
            self.body.push_str("-- GO\n\n");
        } else {
            self.body.push_str(sql);
            self.body.push_str("\nGO\n\n");
        }
    }

    /// A comment about something the script leaves to the user.
    fn note(&mut self, text: &str) {
        self.body.push_str(&comment(text));
        self.body.push_str("\n\n");
    }
}

/// What happens to one key, index, check or foreign key of a table both sides have.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Step {
    Keep,
    Create,
    /// Only in the target: a drop.
    Remove,
    /// Different, or in the way of a column change: drop it, then create the source's.
    Replace,
}

fn step<T>(a: Option<&T>, b: Option<&T>, same: impl Fn(&T, &T) -> bool, rebuild: bool) -> Step {
    match (a, b) {
        (Some(_), None) => Step::Create,
        (None, Some(_)) => Step::Remove,
        (Some(a), Some(b)) if !same(a, b) || rebuild => Step::Replace,
        _ => Step::Keep,
    }
}

/// The plan for one table both sides have.
struct Plan<'a> {
    s: &'a Table,
    d: &'a Table,
    name: String,
    /// Lower-case names of target columns an uncommented statement changes.
    altered: std::collections::HashSet<String>,
    keys: Vec<(Option<&'a Key>, Option<&'a Key>, Step)>,
    indexes: Vec<(Option<&'a Index>, Option<&'a Index>, Step)>,
    checks: Vec<(Option<&'a Constraint>, Option<&'a Constraint>, Step)>,
    foreign_keys: Vec<(Option<&'a ForeignKey>, Option<&'a ForeignKey>, Step)>,
}

fn touches<'a>(
    names: impl IntoIterator<Item = &'a str>,
    altered: &std::collections::HashSet<String>,
) -> bool {
    names
        .into_iter()
        .any(|n| altered.contains(&n.to_lowercase()))
}

fn mentions(definition: &str, altered: &std::collections::HashSet<String>) -> bool {
    let text = definition.to_lowercase();
    altered
        .iter()
        .any(|c| text.contains(&format!("[{}]", c.replace(']', "]]"))))
}

/// Modules in an order where each comes after the modules it uses.
fn dependency_order<'a>(modules: &[&'a Module]) -> Vec<&'a Module> {
    let mut sorted: Vec<&Module> = modules.to_vec();
    let rank = |m: &Module| match m.kind {
        ModuleKind::View | ModuleKind::Function => 0,
        ModuleKind::Procedure => 1,
        ModuleKind::Trigger => 2,
    };
    sorted.sort_by_key(|m| (rank(m), m.schema.to_lowercase(), m.name.to_lowercase()));
    let index: std::collections::HashMap<(String, String), usize> = sorted
        .iter()
        .enumerate()
        .map(|(i, m)| ((m.schema.to_lowercase(), m.name.to_lowercase()), i))
        .collect();
    let mut done = vec![false; sorted.len()];
    let mut out = Vec::with_capacity(sorted.len());
    fn visit<'a>(
        i: usize,
        sorted: &[&'a Module],
        index: &std::collections::HashMap<(String, String), usize>,
        done: &mut [bool],
        out: &mut Vec<&'a Module>,
        depth: usize,
    ) {
        if done[i] || depth > 64 {
            return;
        }
        done[i] = true;
        for r in &sorted[i].references {
            if let Some(&j) = index.get(&(r.schema.to_lowercase(), r.name.to_lowercase())) {
                visit(j, sorted, index, done, out, depth + 1);
            }
        }
        out.push(sorted[i]);
    }
    for i in 0..sorted.len() {
        visit(i, &sorted, &index, &mut done, &mut out, 0);
    }
    out
}

fn module_word(kind: ModuleKind) -> &'static str {
    match kind {
        ModuleKind::View => "VIEW",
        ModuleKind::Function => "FUNCTION",
        ModuleKind::Procedure => "PROCEDURE",
        ModuleKind::Trigger => "TRIGGER",
    }
}

/// The script that would make the target match the source, in dependency
/// order. It is never run here.
pub fn sync_script(
    source: &Model,
    target: &Model,
    mapping: &Mapping,
    options: &Options,
    t: Translate,
) -> Script {
    use std::collections::HashSet;
    let src = mapped(source, mapping);
    let mut w = Writer {
        body: String::new(),
        statements: 0,
        data_loss: 0,
        commented: 0,
        include: options.include_drops,
        t,
    };
    let tables = pairs(&src.tables, &target.tables, table_id);
    let modules = pairs(&src.modules, &target.modules, module_id);
    let schemas = if mapping.scoped() {
        Vec::new()
    } else {
        pairs(&src.schemas, &target.schemas, |s| s.to_lowercase())
    };
    // Columns each table changes, so the constraints that use them make way.
    let mut plans: Vec<Plan> = Vec::new();
    for &(a, b) in &tables {
        let (Some(s), Some(d)) = (a, b) else {
            continue;
        };
        let mut altered = HashSet::new();
        for (x, y) in pairs(&s.columns, &d.columns, |c| c.name.to_lowercase()) {
            if let (Some(x), Some(y)) = (x, y)
                && !same_shape(x, y)
                && !identity_differs(x, y)
                && (!loses_data(y, x) || options.include_drops)
            {
                altered.insert(y.name.to_lowercase());
            }
        }
        let keys = pairs(&s.keys, &d.keys, key_id)
            .into_iter()
            .map(|(x, y)| {
                let rebuild =
                    y.is_some_and(|k| touches(k.columns.iter().map(|c| c.name.as_str()), &altered));
                (x, y, step(x, y, same_key, rebuild))
            })
            .collect();
        let indexes = pairs(&s.indexes, &d.indexes, |i| i.name.to_lowercase())
            .into_iter()
            .map(|(x, y)| {
                let rebuild = y.is_some_and(|i| {
                    touches(i.columns.iter().map(|c| c.name.as_str()), &altered)
                        || touches(i.included.iter().map(String::as_str), &altered)
                });
                (x, y, step(x, y, same_index, rebuild))
            })
            .collect();
        let checks = pairs(&s.checks, &d.checks, check_id)
            .into_iter()
            .map(|(x, y)| {
                let rebuild = y.is_some_and(|c| mentions(&c.definition, &altered));
                (x, y, step(x, y, same_check, rebuild))
            })
            .collect();
        plans.push(Plan {
            s,
            d,
            name: qualified(&d.schema, &d.name),
            altered,
            keys,
            indexes,
            checks,
            foreign_keys: Vec::new(),
        });
    }
    // Foreign keys make way for changed columns on either end, and for the
    // keys they reference when those are dropped.
    let dropped_keys: Vec<(String, String)> = plans
        .iter()
        .flat_map(|p| {
            p.keys
                .iter()
                .filter(|(_, _, s)| matches!(s, Step::Remove | Step::Replace))
                .filter_map(move |(_, y, _)| {
                    y.map(|k| {
                        (
                            table_id(p.d),
                            lower_list(k.columns.iter().map(|c| c.name.as_str())),
                        )
                    })
                })
        })
        .collect();
    let altered_by_table: std::collections::HashMap<String, HashSet<String>> = plans
        .iter()
        .map(|p| (table_id(p.d), p.altered.clone()))
        .collect();
    for plan in &mut plans {
        plan.foreign_keys = pairs(&plan.s.foreign_keys, &plan.d.foreign_keys, foreign_key_id)
            .into_iter()
            .map(|(x, y)| {
                let rebuild = y.is_some_and(|f| {
                    let referenced = format!(
                        "{}.{}",
                        f.references_schema.to_lowercase(),
                        f.references_table.to_lowercase()
                    );
                    touches(f.columns.iter().map(String::as_str), &plan.altered)
                        || altered_by_table
                            .get(&referenced)
                            .is_some_and(|a| touches(f.references.iter().map(String::as_str), a))
                        || dropped_keys.contains(&(
                            referenced,
                            lower_list(f.references.iter().map(String::as_str)),
                        ))
                });
                (x, y, step(x, y, same_foreign_key, rebuild))
            })
            .collect();
    }
    let drop_constraint =
        |table: &str, name: &str| format!("ALTER TABLE {table} DROP CONSTRAINT {};", q(name));

    // 1. Modules only in the target, users first.
    let old: Vec<&Module> = modules
        .iter()
        .filter_map(|&(a, b)| b.filter(|_| a.is_none()))
        .collect();
    for m in dependency_order(&old).into_iter().rev() {
        w.emit(
            &format!(
                "DROP {} {};",
                module_word(m.kind),
                qualified(&m.schema, &m.name)
            ),
            true,
            None,
            None,
        );
    }
    // 2. Foreign keys, then indexes, checks, defaults and keys that change or go.
    for plan in &plans {
        for &(_, y, s) in &plan.foreign_keys {
            if let (Some(f), Step::Remove | Step::Replace) = (y, s) {
                w.emit(
                    &drop_constraint(&plan.name, &f.name),
                    s == Step::Remove,
                    None,
                    None,
                );
            }
        }
    }
    for plan in &plans {
        for &(_, y, s) in &plan.indexes {
            if let (Some(i), Step::Remove | Step::Replace) = (y, s) {
                let sql = format!("DROP INDEX {} ON {};", q(&i.name), plan.name);
                w.emit(&sql, s == Step::Remove, None, None);
            }
        }
        for &(_, y, s) in &plan.checks {
            if let (Some(c), Step::Remove | Step::Replace) = (y, s) {
                w.emit(
                    &drop_constraint(&plan.name, &c.name),
                    s == Step::Remove,
                    None,
                    None,
                );
            }
        }
        for (x, y) in pairs(&plan.s.columns, &plan.d.columns, |c| c.name.to_lowercase()) {
            if let (Some(x), Some(y)) = (x, y)
                && let Some(d) = &y.default
                && (!same_default(x, y) || plan.altered.contains(&y.name.to_lowercase()))
            {
                w.statement(&drop_constraint(&plan.name, &d.name));
            }
        }
        for &(_, y, s) in &plan.keys {
            if let (Some(k), Step::Remove | Step::Replace) = (y, s) {
                w.emit(
                    &drop_constraint(&plan.name, &k.name),
                    s == Step::Remove,
                    None,
                    None,
                );
            }
        }
    }
    // 3. Tables only in the target, those that reference others first.
    let old_tables: Vec<&Table> = tables
        .iter()
        .filter_map(|&(a, b)| b.filter(|_| a.is_none()))
        .collect();
    let mut order: Vec<&Table> = Vec::new();
    let mut left = old_tables.clone();
    while !left.is_empty() {
        let before = left.len();
        let ids: HashSet<String> = left.iter().map(|t| table_id(t)).collect();
        // A table no other remaining table references can go now.
        let (free, rest): (Vec<&Table>, Vec<&Table>) = left.into_iter().partition(|t| {
            !ids.iter().any(|other| {
                *other != table_id(t)
                    && old_tables.iter().any(|o| {
                        table_id(o) == *other
                            && o.foreign_keys.iter().any(|f| {
                                format!(
                                    "{}.{}",
                                    f.references_schema.to_lowercase(),
                                    f.references_table.to_lowercase()
                                ) == table_id(t)
                            })
                    })
            })
        });
        order.extend(free);
        left = rest;
        if left.len() == before {
            order.append(&mut left);
        }
    }
    for table in order {
        w.emit(
            &format!("DROP TABLE {};", qualified(&table.schema, &table.name)),
            true,
            Some(
                t(
                    "Dropping the table deletes its rows.",
                    "Eliminar la tabla borra sus filas.",
                )
                .into(),
            ),
            None,
        );
    }
    // 4. Columns of tables both sides have.
    for plan in &plans {
        for (x, y) in pairs(&plan.s.columns, &plan.d.columns, |c| c.name.to_lowercase()) {
            match (x, y) {
                (Some(x), None) => {
                    let note = (!x.nullable && x.default.is_none() && x.computed.is_none() && x.identity.is_none())
                        .then(|| t(
                            "Fails if the table has rows: the new column is NOT NULL without a default.",
                            "Falla si la tabla tiene filas: la columna nueva es NOT NULL sin valor predeterminado.",
                        ).to_owned());
                    w.emit(
                        &format!("ALTER TABLE {} ADD {};", plan.name, column_sql(x)),
                        false,
                        None,
                        note,
                    );
                }
                (None, Some(y)) => w.emit(
                    &format!("ALTER TABLE {} DROP COLUMN {};", plan.name, q(&y.name)),
                    true,
                    Some(
                        t(
                            "Dropping the column deletes its values.",
                            "Eliminar la columna borra sus valores.",
                        )
                        .into(),
                    ),
                    None,
                ),
                (Some(x), Some(y)) if !same_shape(x, y) => {
                    if identity_differs(x, y) {
                        w.note(&format!(
                            "{} {} {}",
                            t(
                                "Not scripted: the IDENTITY of",
                                "Sin script: la propiedad IDENTITY de"
                            ),
                            q(&y.name),
                            t(
                                "differs. Rebuild the table to change it.",
                                "es distinta. Reconstruye la tabla para cambiarla."
                            )
                        ));
                        continue;
                    }
                    let loss = loses_data(y, x).then(|| {
                        format!(
                            "{} → {} {}",
                            shape(y),
                            shape(x),
                            t(
                                "can truncate values or fail.",
                                "puede truncar valores o fallar."
                            )
                        )
                    });
                    if x.computed.is_some() || y.computed.is_some() {
                        w.emit(
                            &format!("ALTER TABLE {} DROP COLUMN {};", plan.name, q(&y.name)),
                            false,
                            loss,
                            None,
                        );
                        let mut added = x.clone();
                        added.default = None;
                        w.statement(&format!(
                            "ALTER TABLE {} ADD {};",
                            plan.name,
                            column_sql(&added)
                        ));
                        continue;
                    }
                    let note = (y.nullable && !x.nullable).then(|| {
                        t(
                            "Fails while the column holds NULLs.",
                            "Falla mientras la columna tenga NULL.",
                        )
                        .to_owned()
                    });
                    w.emit(
                        &format!(
                            "ALTER TABLE {} ALTER COLUMN {} {} {};",
                            plan.name,
                            q(&x.name),
                            type_sql(x),
                            if x.nullable { "NULL" } else { "NOT NULL" }
                        ),
                        false,
                        loss,
                        note,
                    );
                }
                _ => {}
            }
        }
    }
    // 5. Schemas and tables only in the source, without their foreign keys.
    for &(a, b) in &schemas {
        if let (Some(name), None) = (a, b) {
            w.statement(&format!("CREATE SCHEMA {};", q(name)));
        }
    }
    let new_tables: Vec<&Table> = tables
        .iter()
        .filter_map(|&(a, b)| a.filter(|_| b.is_none()))
        .collect();
    for table in &new_tables {
        w.statement(&create_table_sql(table));
        let name = qualified(&table.schema, &table.name);
        for index in &table.indexes {
            match index_sql(&name, index) {
                Some(sql) => w.statement(&sql),
                None => w.note(&format!(
                    "{} {} INDEX {}",
                    t("Not scripted:", "Sin script:"),
                    index.kind,
                    q(&index.name)
                )),
            }
        }
    }
    // 6. Keys, indexes, checks and defaults that are new or changed.
    for plan in &plans {
        for &(x, _, s) in &plan.keys {
            if let (Some(k), Step::Create | Step::Replace) = (x, s) {
                w.statement(&format!("ALTER TABLE {} ADD {};", plan.name, key_sql(k)));
            }
        }
        for &(x, _, s) in &plan.indexes {
            if let (Some(i), Step::Create | Step::Replace) = (x, s) {
                match index_sql(&plan.name, i) {
                    Some(sql) => w.statement(&sql),
                    None => w.note(&format!(
                        "{} {} INDEX {}",
                        t("Not scripted:", "Sin script:"),
                        i.kind,
                        q(&i.name)
                    )),
                }
            }
        }
        for &(x, _, s) in &plan.checks {
            if let (Some(c), Step::Create | Step::Replace) = (x, s) {
                w.statement(&format!("ALTER TABLE {} ADD {};", plan.name, check_sql(c)));
            }
        }
        for (x, y) in pairs(&plan.s.columns, &plan.d.columns, |c| c.name.to_lowercase()) {
            if let (Some(x), Some(y)) = (x, y)
                && x.computed.is_none()
                && let Some(d) = &x.default
                && (!same_default(x, y) || plan.altered.contains(&y.name.to_lowercase()))
            {
                w.statement(&format!(
                    "ALTER TABLE {} ADD {}DEFAULT {} FOR {};",
                    plan.name,
                    constraint_name(&d.name, d.system_named),
                    d.definition,
                    q(&x.name)
                ));
            }
        }
    }
    // 7. Foreign keys, once every table and key exists.
    for table in &new_tables {
        for f in &table.foreign_keys {
            w.statement(&add_foreign_key_sql(table, f));
        }
    }
    for plan in &plans {
        for &(x, _, s) in &plan.foreign_keys {
            if let (Some(f), Step::Create | Step::Replace) = (x, s) {
                w.statement(&add_foreign_key_sql(plan.s, f));
            }
        }
    }
    // 8. Views, functions, procedures and triggers, each after what it uses.
    let changed: Vec<&Module> = modules
        .iter()
        .filter_map(|&(a, b)| {
            let a = a?;
            let same = b.is_some_and(|b| match (&a.definition, &b.definition) {
                (Some(x), Some(y)) => normalize(x) == normalize(y),
                (None, None) => true,
                _ => false,
            });
            (!same).then_some(a)
        })
        .collect();
    for m in dependency_order(&changed) {
        match &m.definition {
            Some(definition) => w.statement(create_or_alter(definition).trim_end()),
            None => w.note(&format!(
                "{} {} {}",
                t(
                    "Not scripted: the definition of",
                    "Sin script: la definición de"
                ),
                qualified(&m.schema, &m.name),
                t(
                    "is encrypted or not visible.",
                    "está cifrada o no es visible."
                )
            )),
        }
    }
    // 9. Schemas only in the target, once nothing is left in them.
    for &(a, b) in &schemas {
        if let (None, Some(name)) = (a, b) {
            w.emit(&format!("DROP SCHEMA {};", q(name)), true, None, None);
        }
    }

    let mut header = vec![
        t(
            "-- Schema sync script from SQL Studio. It has not been run.",
            "-- Script de sincronización de esquemas de SQL Studio. No se ha ejecutado.",
        )
        .to_owned(),
    ];
    if !options.source.is_empty() {
        header.push(comment(&format!(
            "{} {}",
            t("Source:", "Origen:"),
            options.source
        )));
    }
    if !options.target.is_empty() {
        header.push(comment(&format!(
            "{} {}",
            t("Target:", "Destino:"),
            options.target
        )));
    }
    header.push(
        t(
            "-- Review every statement. Back up the target database first,",
            "-- Revisa cada instrucción. Haz antes una copia de seguridad de la base de destino",
        )
        .to_owned(),
    );
    header.push(if options.target.is_empty() {
        t(
            "-- then run it on the target connection.",
            "-- y ejecútalo en la conexión de destino.",
        )
        .to_owned()
    } else {
        comment(&format!(
            "{} {}.",
            t(
                "then run it on the target connection:",
                "y ejecútalo en la conexión de destino:"
            ),
            options.target
        ))
    });
    header.push(
        t(
            "-- Running it still goes through the T-SQL analysis and the Production guard.",
            "-- Al ejecutarlo pasa igualmente por el análisis de T-SQL y la protección de Producción.",
        )
        .to_owned(),
    );
    if w.data_loss > 0 {
        header.push(format!(
            "-- {} {}",
            w.data_loss,
            t(
                "statements can lose data. Each one has a WARNING.",
                "instrucciones pueden perder datos. Cada una lleva una ADVERTENCIA.",
            )
        ));
    }
    if w.commented > 0 {
        header.push(format!(
            "-- {} {}",
            w.commented,
            t(
                "drops and changes that lose data are commented out. Tick Include drops to generate them.",
                "eliminaciones y cambios con pérdida de datos están comentados. Marca Incluir eliminaciones para generarlos.",
            )
        ));
    }
    let mut text = header.join("\n");
    text.push_str("\n\n");
    if let Some(database) = options.database.as_deref().filter(|d| !d.is_empty()) {
        text.push_str(&format!("USE {};\nGO\n\n", q(database)));
    }
    text.push_str(&w.body);
    Script {
        text: text.trim_end().to_owned() + "\n",
        statements: w.statements,
        data_loss: w.data_loss,
        commented: w.commented,
    }
}

/// The lines of `target` and `source` as a unified diff, longest common
/// subsequence first. Very long scripts fall back to a plain before/after.
pub fn diff_lines(target: &str, source: &str) -> Vec<(Tag, String)> {
    let a: Vec<&str> = target.lines().collect();
    let b: Vec<&str> = source.lines().collect();
    // Lines both ends share stay out of the table.
    let head = a.iter().zip(&b).take_while(|(x, y)| x == y).count();
    let tail = a[head..]
        .iter()
        .rev()
        .zip(b[head..].iter().rev())
        .take_while(|(x, y)| x == y)
        .count();
    let (am, bm) = (&a[head..a.len() - tail], &b[head..b.len() - tail]);
    let mut out: Vec<(Tag, String)> = a[..head]
        .iter()
        .map(|l| (Tag::Same, l.to_string()))
        .collect();
    if am.len().saturating_mul(bm.len()) > 4_000_000 {
        out.extend(am.iter().map(|l| (Tag::Removed, l.to_string())));
        out.extend(bm.iter().map(|l| (Tag::Added, l.to_string())));
    } else {
        let (n, m) = (am.len(), bm.len());
        // lcs[i][j]: the longest common subsequence of am[i..] and bm[j..].
        let mut lcs = vec![0u32; (n + 1) * (m + 1)];
        for i in (0..n).rev() {
            for j in (0..m).rev() {
                lcs[i * (m + 1) + j] = if am[i] == bm[j] {
                    lcs[(i + 1) * (m + 1) + j + 1] + 1
                } else {
                    lcs[(i + 1) * (m + 1) + j].max(lcs[i * (m + 1) + j + 1])
                };
            }
        }
        let (mut i, mut j) = (0, 0);
        while i < n || j < m {
            if i < n && j < m && am[i] == bm[j] {
                out.push((Tag::Same, am[i].to_string()));
                i += 1;
                j += 1;
            } else if i < n && (j == m || lcs[(i + 1) * (m + 1) + j] >= lcs[i * (m + 1) + j + 1]) {
                out.push((Tag::Removed, am[i].to_string()));
                i += 1;
            } else {
                out.push((Tag::Added, bm[j].to_string()));
                j += 1;
            }
        }
    }
    out.extend(
        a[a.len() - tail..]
            .iter()
            .map(|l| (Tag::Same, l.to_string())),
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Language;

    fn column(name: &str, type_name: &str, length: i32, nullable: bool) -> Column {
        Column {
            name: name.into(),
            type_name: type_name.into(),
            length,
            nullable,
            ..Default::default()
        }
    }

    fn decimal(name: &str, precision: u8, scale: u8) -> Column {
        Column {
            name: name.into(),
            type_name: "decimal".into(),
            precision,
            scale,
            nullable: false,
            ..Default::default()
        }
    }

    fn key(name: &str, columns: &[&str]) -> Key {
        Key {
            name: name.into(),
            primary: true,
            clustered: true,
            columns: columns
                .iter()
                .map(|c| IndexColumn {
                    name: c.to_string(),
                    descending: false,
                })
                .collect(),
            ..Default::default()
        }
    }

    fn customers(schema: &str) -> Table {
        Table {
            schema: schema.into(),
            name: "Customers".into(),
            columns: vec![
                Column {
                    identity: Some(Identity {
                        seed: "1".into(),
                        increment: "1".into(),
                    }),
                    ..column("Id", "int", 0, false)
                },
                column("Name", "nvarchar", 100, false),
                Column {
                    default: Some(Constraint {
                        name: "DF__Customers__City__1234".into(),
                        system_named: true,
                        definition: "(N'Monterrey')".into(),
                    }),
                    ..column("City", "nvarchar", 40, true)
                },
            ],
            keys: vec![key("PK_Customers", &["Id"])],
            ..Default::default()
        }
    }

    fn orders(schema: &str) -> Table {
        Table {
            schema: schema.into(),
            name: "Orders".into(),
            columns: vec![
                column("Id", "int", 0, false),
                column("CustomerId", "int", 0, false),
                decimal("Total", 10, 2),
            ],
            keys: vec![key("PK_Orders", &["Id"])],
            foreign_keys: vec![ForeignKey {
                name: "FK_Orders_Customers".into(),
                columns: vec!["CustomerId".into()],
                references_schema: schema.into(),
                references_table: "Customers".into(),
                references: vec!["Id".into()],
                on_delete: "NO_ACTION".into(),
                on_update: "NO_ACTION".into(),
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    fn view(schema: &str, name: &str, body: &str, uses: &[&str]) -> Module {
        Module {
            schema: schema.into(),
            name: name.into(),
            kind: ModuleKind::View,
            definition: Some(format!("CREATE VIEW {schema}.{name} AS {body}")),
            parent: None,
            references: uses
                .iter()
                .map(|n| Reference {
                    schema: schema.into(),
                    name: n.to_string(),
                })
                .collect(),
        }
    }

    fn model(schema: &str, tables: Vec<Table>, modules: Vec<Module>) -> Model {
        Model {
            schemas: if schema == "dbo" {
                vec![]
            } else {
                vec![schema.into()]
            },
            tables,
            modules,
        }
    }

    fn find<'a>(c: &'a Comparison, kind: ObjectKind, name: &str) -> &'a Difference {
        c.items
            .iter()
            .find(|d| d.kind == kind && d.name == name)
            .unwrap_or_else(|| panic!("{name} is missing"))
    }

    fn map(from: &str, to: &str) -> Mapping {
        Mapping {
            source: Some(from.into()),
            target: Some(to.into()),
        }
    }

    fn t() -> Translate {
        Language::En.translator()
    }

    #[test]
    fn normalizing_ignores_whitespace_and_keyword_case_only() {
        let a = "create   view dbo.Active as\n\tselect Id,Name\n  from dbo.Customers where City = N'Monterrey'";
        let b =
            "CREATE VIEW dbo.Active AS SELECT Id , Name FROM dbo.Customers WHERE City=N'Monterrey'";
        assert_eq!(normalize(a), normalize(b));
        // Strings and identifiers keep their exact text.
        assert_ne!(normalize("SELECT 'a  b'"), normalize("SELECT 'a b'"));
        assert_ne!(
            normalize("SELECT Name FROM t"),
            normalize("SELECT name FROM t")
        );
        assert_ne!(
            normalize("SELECT [Order]] Id] FROM t"),
            normalize("SELECT [Order] Id] FROM t")
        );
        // Data types and functions written in any case are the same keyword.
        assert_eq!(normalize("DECLARE @a INT"), normalize("declare @a int"));
        // The leading verb does not matter: the script always uses CREATE OR ALTER.
        assert_eq!(
            normalize("CREATE OR ALTER PROCEDURE p AS SELECT 1"),
            normalize("create procedure p as select 1")
        );
        assert_eq!(
            normalize("ALTER VIEW v AS SELECT 1"),
            normalize("CREATE VIEW v AS SELECT 1")
        );
        // Comments count, but not how they are spaced.
        assert_eq!(
            normalize("SELECT 1 -- one\n"),
            normalize("SELECT 1 --  one")
        );
        assert_ne!(normalize("SELECT 1 /* a */"), normalize("SELECT 1 /* b */"));
        assert_eq!(
            tokens("N'it''s' [a]]b] \"q\"\"x\" -- c\n/* d */ x.y"),
            [
                (Token::Text, 0, 8),
                (Token::Quoted, 9, 15),
                (Token::Quoted, 16, 22),
                (Token::Comment, 23, 27),
                (Token::Comment, 28, 35),
                (Token::Word, 36, 37),
                (Token::Symbol, 37, 38),
                (Token::Word, 38, 39),
            ]
        );
    }

    #[test]
    fn remapping_rewrites_only_schema_qualifiers() {
        let sql = "CREATE VIEW dev.V AS SELECT 'dev.x' AS s, d.Id -- dev.note\nFROM [dev].Customers AS d JOIN devx.T ON 1 = 1 JOIN DEV . Orders o ON 1 = 1";
        assert_eq!(
            remap(sql, "dev", "test"),
            "CREATE VIEW test.V AS SELECT 'dev.x' AS s, d.Id -- dev.note\nFROM [test].Customers AS d JOIN devx.T ON 1 = 1 JOIN test . Orders o ON 1 = 1"
        );
        assert_eq!(remap("SELECT 1", "a]b", "c"), "SELECT 1");
        assert_eq!(
            remap("SELECT * FROM [a]]b].t", "a]b", "c]d"),
            "SELECT * FROM [c]]d].t"
        );
        // A name that needs brackets gets them, even where the old one had none.
        assert_eq!(
            remap("SELECT * FROM dev.t", "dev", "my test"),
            "SELECT * FROM [my test].t"
        );
        assert_eq!(
            remap("SELECT * FROM dev.t", "dev", "select"),
            "SELECT * FROM [select].t"
        );
        assert_eq!(
            create_or_alter("/* note */\ncreate  PROC dbo.p AS SELECT 1"),
            "/* note */\ncreate OR ALTER  PROC dbo.p AS SELECT 1"
        );
        assert_eq!(
            create_or_alter("CREATE OR ALTER VIEW v AS SELECT 1"),
            "CREATE OR ALTER VIEW v AS SELECT 1"
        );
        assert_eq!(
            create_or_alter("ALTER VIEW v AS SELECT 1"),
            "CREATE OR ALTER VIEW v AS SELECT 1"
        );
    }

    #[test]
    fn types_render_with_length_precision_and_scale() {
        assert_eq!(
            type_sql(&column("a", "nvarchar", 100, true)),
            "nvarchar(100)"
        );
        assert_eq!(
            type_sql(&column("a", "varbinary", -1, true)),
            "varbinary(max)"
        );
        assert_eq!(type_sql(&decimal("a", 10, 2)), "decimal(10, 2)");
        let mut time = column("a", "datetime2", 0, true);
        time.scale = 3;
        assert_eq!(type_sql(&time), "datetime2(3)");
        assert_eq!(type_sql(&column("a", "int", 0, true)), "int");
        let alias = Column {
            type_schema: Some("dbo".into()),
            ..column("a", "Phone]x", 0, true)
        };
        assert_eq!(type_sql(&alias), "[dbo].[Phone]]x]");
    }

    #[test]
    fn widening_keeps_values_and_everything_else_may_lose_them() {
        let wide = [
            (
                column("a", "varchar", 50, true),
                column("a", "varchar", 100, true),
            ),
            (
                column("a", "varchar", 50, true),
                column("a", "varchar", -1, true),
            ),
            (
                column("a", "varchar", 50, true),
                column("a", "nvarchar", 50, true),
            ),
            (column("a", "int", 0, true), column("a", "bigint", 0, true)),
            (
                column("a", "tinyint", 0, true),
                column("a", "smallint", 0, true),
            ),
            (decimal("a", 10, 2), decimal("a", 12, 2)),
            (decimal("a", 10, 2), decimal("a", 12, 4)),
            (column("a", "real", 0, true), column("a", "float", 0, true)),
            (
                column("a", "date", 0, true),
                column("a", "datetime2", 0, true),
            ),
        ];
        for (from, to) in &wide {
            assert!(widening(from, to), "{} → {}", type_sql(from), type_sql(to));
        }
        let narrow = [
            (
                column("a", "varchar", 50, true),
                column("a", "varchar", 20, true),
            ),
            (
                column("a", "nvarchar", 50, true),
                column("a", "varchar", 50, true),
            ),
            (
                column("a", "varchar", -1, true),
                column("a", "varchar", 8000, true),
            ),
            (column("a", "bigint", 0, true), column("a", "int", 0, true)),
            (decimal("a", 10, 2), decimal("a", 10, 4)),
            (
                column("a", "varchar", 10, true),
                column("a", "int", 0, true),
            ),
            (
                column("a", "datetime2", 0, true),
                column("a", "date", 0, true),
            ),
        ];
        for (from, to) in &narrow {
            assert!(!widening(from, to), "{} → {}", type_sql(from), type_sql(to));
        }
    }

    #[test]
    fn identical_models_have_no_differences() {
        let source = model("dbo", vec![customers("dbo"), orders("dbo")], vec![]);
        let c = compare(&source, &source.clone(), &Mapping::default());
        assert!(c.items.iter().all(|d| d.status == Status::Identical));
        assert_eq!(c.counts(), [0, 0, 0, 2]);
        let script = sync_script(
            &source,
            &source,
            &Mapping::default(),
            &Options::default(),
            t(),
        );
        assert_eq!(script.statements, 0);
    }

    #[test]
    fn columns_added_removed_and_changed_are_reported() {
        let source = model("dbo", vec![customers("dbo")], vec![]);
        let mut changed = customers("dbo");
        // Name is wider here than in the source, City has another default and is NOT NULL.
        changed.columns[1] = column("Name", "nvarchar", 200, false);
        changed.columns[2].nullable = false;
        changed.columns[2].default = Some(Constraint {
            name: "DF_City".into(),
            system_named: false,
            definition: "(N'Lima')".into(),
        });
        changed.columns.push(column("Phone", "varchar", 20, true));
        let mut source_table = source.tables[0].clone();
        source_table
            .columns
            .push(column("Email", "nvarchar", 256, true));
        let source = model("dbo", vec![source_table], vec![]);
        let target = model("dbo", vec![changed], vec![]);
        let c = compare(&source, &target, &Mapping::default());
        let table = find(&c, ObjectKind::Table, "Customers");
        assert_eq!(table.status, Status::Different);
        let change = |name: &str| table.changes.iter().find(|c| c.name == name).unwrap();
        assert_eq!(change("Email").edit, Edit::Added);
        let phone = change("Phone");
        assert!(phone.edit == Edit::Removed && phone.data_loss);
        let name = change("Name");
        // The source's narrower type can truncate the target's values.
        assert!(name.edit == Edit::Changed && name.data_loss);
        assert_eq!(
            name.detail,
            "nvarchar(200) NOT NULL → nvarchar(100) NOT NULL"
        );
        let city = change("City");
        assert!(
            city.detail.contains("NOT NULL → nvarchar(40) NULL"),
            "{}",
            city.detail
        );
        assert!(
            city.detail
                .contains("DEFAULT (N'Lima') → DEFAULT (N'Monterrey')"),
            "{}",
            city.detail
        );
        assert!(!city.data_loss);
        assert_eq!(c.counts(), [0, 0, 1, 0]);
    }

    #[test]
    fn keys_indexes_foreign_keys_and_checks_are_compared() {
        let mut source_orders = orders("dbo");
        source_orders.indexes.push(Index {
            name: "IX_Orders_Customer".into(),
            kind: "NONCLUSTERED".into(),
            columns: vec![IndexColumn {
                name: "CustomerId".into(),
                descending: false,
            }],
            included: vec!["Total".into()],
            ..Default::default()
        });
        source_orders.checks.push(Constraint {
            name: "CK__Orders__Total__77".into(),
            system_named: true,
            definition: "([Total]>=(0))".into(),
        });
        let mut target_orders = orders("dbo");
        target_orders.keys = vec![key("PK_Orders", &["Id", "CustomerId"])];
        target_orders.indexes.push(Index {
            name: "IX_Orders_Customer".into(),
            kind: "NONCLUSTERED".into(),
            columns: vec![IndexColumn {
                name: "CustomerId".into(),
                descending: true,
            }],
            ..Default::default()
        });
        // The same check under another system name is the same check.
        target_orders.checks.push(Constraint {
            name: "CK__Orders__Total__99".into(),
            system_named: true,
            definition: "([Total] >= (0))".into(),
        });
        target_orders.foreign_keys[0].on_delete = "CASCADE".into();
        let source = model("dbo", vec![customers("dbo"), source_orders], vec![]);
        let target = model("dbo", vec![customers("dbo"), target_orders], vec![]);
        let c = compare(&source, &target, &Mapping::default());
        let table = find(&c, ObjectKind::Table, "Orders");
        let parts: Vec<_> = table.changes.iter().map(|c| (c.part, c.edit)).collect();
        assert_eq!(
            parts,
            [
                (Part::PrimaryKey, Edit::Changed),
                (Part::Index, Edit::Changed),
                (Part::ForeignKey, Edit::Changed),
            ]
        );
        assert_eq!(
            find(&c, ObjectKind::Table, "Customers").status,
            Status::Identical
        );
    }

    #[test]
    fn modules_compare_by_normalized_definition_under_a_schema_mapping() {
        let source = model(
            "dev",
            vec![customers("dev")],
            vec![
                view(
                    "dev",
                    "Active",
                    "SELECT Id FROM dev.Customers",
                    &["Customers"],
                ),
                view("dev", "Late", "SELECT 1 AS x", &[]),
            ],
        );
        let target = model(
            "test",
            vec![customers("test")],
            vec![
                Module {
                    definition: Some(
                        "create view test.Active as\n  select Id from test.Customers".into(),
                    ),
                    ..view("test", "Active", "", &["Customers"])
                },
                view("test", "Old", "SELECT 2 AS y", &[]),
            ],
        );
        let c = compare(&source, &target, &map("dev", "test"));
        assert_eq!(
            find(&c, ObjectKind::Table, "Customers").status,
            Status::Identical
        );
        assert_eq!(
            find(&c, ObjectKind::View, "Active").status,
            Status::Identical
        );
        let late = find(&c, ObjectKind::View, "Late");
        assert_eq!(
            (late.status, late.schema.as_str()),
            (Status::OnlyInSource, "test")
        );
        // The source's script already uses the target's schema.
        assert!(late.source.as_deref().unwrap().contains("VIEW test.Late"));
        assert_eq!(
            find(&c, ObjectKind::View, "Old").status,
            Status::OnlyInTarget
        );
        // Schemas of different names are mapped, not added and dropped.
        assert!(c.items.iter().all(|d| d.kind != ObjectKind::Schema));
        assert_eq!(c.counts(), [1, 1, 0, 2]);
    }

    #[test]
    fn the_sync_script_creates_in_dependency_order_and_never_runs() {
        let source = model(
            "sales",
            vec![orders("sales"), customers("sales")],
            vec![
                view("sales", "Top", "SELECT * FROM sales.Big", &["Big"]),
                view("sales", "Big", "SELECT * FROM sales.Orders", &["Orders"]),
                Module {
                    schema: "sales".into(),
                    name: "Add".into(),
                    kind: ModuleKind::Procedure,
                    definition: Some("CREATE PROCEDURE sales.[Add] AS SELECT 1".into()),
                    ..Default::default()
                },
            ],
        );
        let target = Model::default();
        let options = Options {
            target: "(localdb)\\MSSQLLocalDB · Test".into(),
            source: "(localdb)\\MSSQLLocalDB · Dev".into(),
            database: Some("Test".into()),
            ..Default::default()
        };
        let script = sync_script(&source, &target, &Mapping::default(), &options, t());
        let text = &script.text;
        let at = |needle: &str| {
            text.find(needle)
                .unwrap_or_else(|| panic!("{needle} is missing from\n{text}"))
        };
        // The header says what to do before anything runs.
        let header = &text[..at("USE [Test];")];
        assert!(header.contains("has not been run"), "{header}");
        assert!(header.contains("Back up the target database"), "{header}");
        assert!(header.contains("run it on the target connection: (localdb)\\MSSQLLocalDB · Test"));
        assert!(header.lines().all(|l| l.is_empty() || l.starts_with("--")));
        // Schema, then tables, then the foreign key between them, then modules.
        assert!(at("CREATE SCHEMA [sales];") < at("CREATE TABLE [sales].[Customers]"));
        assert!(at("CREATE TABLE [sales].[Orders]") < at("ADD CONSTRAINT [FK_Orders_Customers]"));
        assert!(
            at("CREATE TABLE [sales].[Customers]") < at("ADD CONSTRAINT [FK_Orders_Customers]")
        );
        assert!(at("ADD CONSTRAINT [FK_Orders_Customers]") < at("CREATE OR ALTER VIEW sales.Big"));
        assert!(at("CREATE OR ALTER VIEW sales.Big") < at("CREATE OR ALTER VIEW sales.Top"));
        assert!(at("CREATE OR ALTER PROCEDURE sales.[Add]") > at("CREATE TABLE [sales].[Orders]"));
        assert!(text.contains("[Id] int IDENTITY(1, 1) NOT NULL"));
        assert!(text.contains("[City] nvarchar(40) NULL DEFAULT (N'Monterrey')"));
        assert!(text.contains("CONSTRAINT [PK_Customers] PRIMARY KEY CLUSTERED ([Id] ASC)"));
        assert!(text.contains("REFERENCES [sales].[Customers] ([Id])"));
        // Each statement is its own batch, as CREATE VIEW requires.
        assert!(text.contains("\nGO\n"));
        assert_eq!((script.data_loss, script.commented), (0, 0));
    }

    #[test]
    fn hostile_names_are_bracket_quoted_with_doubled_brackets() {
        let mut table = customers("a]b");
        table.name = "x]; DROP TABLE y; --".into();
        table.columns[1].name = "c]d".into();
        let source = model("a]b", vec![table], vec![]);
        let script = sync_script(
            &source,
            &Model::default(),
            &Mapping::default(),
            &Options::default(),
            t(),
        );
        assert!(
            script.text.contains("CREATE SCHEMA [a]]b];"),
            "{}",
            script.text
        );
        assert!(
            script
                .text
                .contains("CREATE TABLE [a]]b].[x]]; DROP TABLE y; --]"),
            "{}",
            script.text
        );
        assert!(script.text.contains("[c]]d] nvarchar(100) NOT NULL"));
        assert!(!script.text.contains("[x];"));
    }

    /// A name or note inside a `--` comment can't end the comment early: every
    /// line of commented text gets its own `--`, whatever line break it uses.
    #[test]
    fn line_breaks_in_names_never_escape_a_comment() {
        for brk in ["\n", "\r", "\r\n", "\u{85}", "\u{2028}", "\u{2029}"] {
            let payload = format!("x]{brk}DROP DATABASE prod --");
            let mut gone = orders("dbo");
            gone.name = payload.clone();
            gone.foreign_keys.clear();
            let source_table = customers("dbo");
            let mut target_table = customers("dbo");
            target_table
                .columns
                .push(column(&payload, "varchar", 10, true));
            let source = model("dbo", vec![source_table], vec![]);
            let target = model("dbo", vec![target_table, gone], vec![]);
            let options = Options {
                source: format!("dev{brk}DROP DATABASE prod --"),
                target: format!("prod{brk}DROP DATABASE prod --"),
                ..Options::default()
            };
            let script = sync_script(&source, &target, &Mapping::default(), &options, t());
            let breaks = ['\n', '\r', '\u{85}', '\u{2028}', '\u{2029}'];
            for line in script.text.split(breaks) {
                if line.contains("DROP DATABASE prod") {
                    assert!(
                        line.trim_start().starts_with("--"),
                        "break {brk:?} let a line out of its comment: {line:?}\n{}",
                        script.text
                    );
                }
            }
        }
    }

    #[test]
    fn drops_and_data_loss_stay_commented_out_unless_included() {
        let mut source_table = customers("dbo");
        source_table.columns[1] = column("Name", "nvarchar", 50, false);
        let mut target_table = customers("dbo");
        target_table
            .columns
            .push(column("Legacy", "varchar", 10, true));
        let mut gone = orders("dbo");
        gone.name = "Archive".into();
        gone.foreign_keys.clear();
        let source = model("dbo", vec![source_table], vec![]);
        let target = model(
            "dbo",
            vec![target_table, gone],
            vec![view("dbo", "Old", "SELECT 1 AS x", &[])],
        );
        let script = sync_script(
            &source,
            &target,
            &Mapping::default(),
            &Options::default(),
            t(),
        );
        let text = &script.text;
        let line = |needle: &str| {
            text.lines()
                .find(|l| l.contains(needle))
                .unwrap_or_else(|| panic!("{needle} is missing from\n{text}"))
        };
        assert!(line("DROP TABLE [dbo].[Archive];").starts_with("-- "));
        assert!(line("DROP COLUMN [Legacy]").starts_with("-- "));
        assert!(line("ALTER COLUMN [Name] nvarchar(50) NOT NULL").starts_with("-- "));
        assert!(line("DROP VIEW [dbo].[Old];").starts_with("-- "));
        assert!(text.contains("-- WARNING: data loss"));
        assert_eq!((script.data_loss, script.commented), (3, 4));
        assert!(
            script
                .text
                .lines()
                .filter(|l| !l.starts_with("--"))
                .all(|l| !l.contains("DROP"))
        );
        let included = Options {
            include_drops: true,
            ..Default::default()
        };
        let script = sync_script(&source, &target, &Mapping::default(), &included, t());
        assert!(
            script
                .text
                .lines()
                .any(|l| l == "DROP TABLE [dbo].[Archive];")
        );
        assert!(
            script
                .text
                .lines()
                .any(|l| l == "ALTER TABLE [dbo].[Customers] DROP COLUMN [Legacy];")
        );
        assert_eq!((script.data_loss, script.commented), (3, 0));
        // Data loss stays flagged even when included.
        assert!(script.text.contains("-- WARNING: data loss"));
    }

    #[test]
    fn changed_columns_rebuild_the_constraints_that_use_them() {
        let mut source_table = customers("dbo");
        source_table.columns[2].default.as_mut().unwrap().definition = "(N'Lima')".into();
        source_table.columns[0] = Column {
            identity: Some(Identity {
                seed: "1".into(),
                increment: "1".into(),
            }),
            ..column("Id", "bigint", 0, false)
        };
        let source = model("dbo", vec![source_table, orders("dbo")], vec![]);
        let target = model("dbo", vec![customers("dbo"), orders("dbo")], vec![]);
        let script = sync_script(
            &source,
            &target,
            &Mapping::default(),
            &Options::default(),
            t(),
        );
        let text = &script.text;
        let at = |needle: &str| {
            text.find(needle)
                .unwrap_or_else(|| panic!("{needle} is missing from\n{text}"))
        };
        // The key on Id and the foreign key that references it make way for the
        // wider type, then come back. The system-named default is dropped by name.
        assert!(at("DROP CONSTRAINT [FK_Orders_Customers]") < at("DROP CONSTRAINT [PK_Customers]"));
        assert!(at("DROP CONSTRAINT [PK_Customers]") < at("ALTER COLUMN [Id] bigint NOT NULL"));
        assert!(at("ALTER COLUMN [Id] bigint NOT NULL") < at("ADD CONSTRAINT [PK_Customers]"));
        assert!(at("ADD CONSTRAINT [PK_Customers]") < at("ADD CONSTRAINT [FK_Orders_Customers]"));
        assert!(
            at("DROP CONSTRAINT [DF__Customers__City__1234]") < at("DEFAULT (N'Lima') FOR [City]")
        );
        // A widening change loses nothing, so nothing is commented out.
        assert_eq!((script.data_loss, script.commented), (0, 0));
    }

    /// Drops the test's schemas and objects when the test ends, also when it fails.
    struct Cleanup<'a> {
        session: &'a crate::db::Bridge,
        sql: String,
    }

    impl Drop for Cleanup<'_> {
        fn drop(&mut self) {
            let batches = vec![self.sql.as_str().into()];
            let _ = futures::executor::block_on(
                self.session.send(crate::db::Request::Query { batches }),
            );
        }
    }

    fn read(
        session: &crate::db::Bridge,
        schema: &str,
    ) -> anyhow::Result<(Option<Model>, Option<String>)> {
        let reply = futures::executor::block_on(session.send(crate::db::Request::SchemaModel {
            database: "tempdb".into(),
            schema: Some(schema.into()),
        }))?;
        Ok((reply.model, reply.error))
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_schemas_compare_and_the_script_makes_them_match() -> anyhow::Result<()> {
        use crate::db::{Auth, Bridge, Request};
        use futures::executor::block_on;
        let session = Bridge::open(Language::En.translator())?;
        let server = std::env::var("SQLSTUDIO_TEST_SERVER")?;
        let reply = block_on(session.send(Request::Connect {
            auth: Auth::Windows,
            trust: server.to_lowercase().starts_with("(localdb)\\"),
            server,
            database: "tempdb".into(),
            user: String::new(),
            password: String::new(),
        }))?;
        anyhow::ensure!(reply.connected && reply.error.is_none(), "{reply:?}");
        let stamp = format!(
            "{}_{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)?
                .as_millis()
        );
        let (dev, test) = (format!("sc_dev_{stamp}"), format!("sc_test_{stamp}"));
        let mut drop = String::new();
        for (schema, objects) in [
            (
                &dev,
                [
                    "VIEW ActiveCustomers",
                    "PROCEDURE AddOrder",
                    "TABLE Orders",
                    "TABLE Products",
                    "TABLE Customers",
                ],
            ),
            (
                &test,
                [
                    "VIEW ActiveCustomers",
                    "PROCEDURE AddOrder",
                    "TABLE Orders",
                    "TABLE Products",
                    "TABLE Legacy",
                ],
            ),
        ] {
            for object in objects {
                let (kind, name) = object.split_once(' ').unwrap();
                drop.push_str(&format!("DROP {kind} IF EXISTS [{schema}].[{name}];\n"));
            }
            drop.push_str(&format!("DROP TABLE IF EXISTS [{schema}].[Customers];\n"));
        }
        drop.push_str(&format!(
            "DROP SCHEMA IF EXISTS [{dev}];\nDROP SCHEMA IF EXISTS [{test}];"
        ));
        let _cleanup = Cleanup {
            session: &session,
            sql: drop,
        };
        let setup = format!(
            "CREATE SCHEMA [{dev}];
GO
CREATE SCHEMA [{test}];
GO
CREATE TABLE [{dev}].Customers (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY CLUSTERED,
    Name nvarchar(100) NOT NULL, City nvarchar(40) NULL DEFAULT (N'Monterrey'), Email nvarchar(256) NULL);
CREATE TABLE [{dev}].Orders (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES [{dev}].Customers (Id),
    OrderDate date NOT NULL, Total decimal(10, 2) NOT NULL CONSTRAINT CK_Orders_Total CHECK (Total >= 0),
    Status varchar(12) NOT NULL);
CREATE INDEX IX_Orders_Customer ON [{dev}].Orders (CustomerId) INCLUDE (Total) WHERE Status <> 'Cancelled';
CREATE TABLE [{dev}].Products (Id int NOT NULL PRIMARY KEY, Name nvarchar(80) NOT NULL);
GO
CREATE VIEW [{dev}].ActiveCustomers AS SELECT c.Id, c.Name FROM [{dev}].Customers AS c
WHERE EXISTS (SELECT 1 FROM [{dev}].Orders AS o WHERE o.CustomerId = c.Id);
GO
CREATE PROCEDURE [{dev}].AddOrder @customer int, @total decimal(10, 2) AS
INSERT INTO [{dev}].Orders (CustomerId, OrderDate, Total, Status) VALUES (@customer, CAST(GETDATE() AS date), @total, 'New');
GO
CREATE TABLE [{test}].Customers (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY CLUSTERED,
    Name nvarchar(200) NOT NULL, City nvarchar(40) NULL DEFAULT (N'Lima'), Phone varchar(20) NULL);
CREATE TABLE [{test}].Orders (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES [{test}].Customers (Id),
    OrderDate date NOT NULL, Total decimal(10, 2) NOT NULL, Status varchar(12) NOT NULL);
CREATE TABLE [{test}].Legacy (Id int NOT NULL);
GO
CREATE VIEW [{test}].ActiveCustomers AS SELECT c.Id, c.Name FROM [{test}].Customers AS c;"
        );
        let run = |sql: &str| -> anyhow::Result<crate::db::Reply> {
            let batches =
                crate::editor::batches(sql).map_err(|line| anyhow::anyhow!("GO on line {line}"))?;
            block_on(session.send(Request::Query { batches }))
        };
        let created = run(&setup)?;
        anyhow::ensure!(created.error.is_none(), "{:?}", created.error);

        let (Some(source), None) = read(&session, &dev)? else {
            anyhow::bail!("the dev schema did not read");
        };
        let (Some(target), None) = read(&session, &test)? else {
            anyhow::bail!("the test schema did not read");
        };
        assert_eq!(source.tables.len(), 3);
        assert_eq!(source.modules.len(), 2);
        let customers = &source
            .tables
            .iter()
            .find(|t| t.name == "Customers")
            .unwrap();
        let name = customers.columns.iter().find(|c| c.name == "Name").unwrap();
        assert_eq!(
            (type_sql(name), name.nullable),
            ("nvarchar(100)".into(), false)
        );
        assert!(customers.columns[0].identity.is_some());
        assert!(
            customers.columns[2]
                .default
                .as_ref()
                .is_some_and(|d| d.system_named)
        );
        let view = source
            .modules
            .iter()
            .find(|m| m.name == "ActiveCustomers")
            .unwrap();
        assert!(
            view.references.iter().any(|r| r.name == "Orders"),
            "{view:?}"
        );

        let mapping = map(&dev, &test);
        let c = compare(&source, &target, &mapping);
        let status = |kind, name: &str| find(&c, kind, name).status;
        assert_eq!(status(ObjectKind::Table, "Customers"), Status::Different);
        assert_eq!(status(ObjectKind::Table, "Orders"), Status::Different);
        assert_eq!(status(ObjectKind::Table, "Products"), Status::OnlyInSource);
        assert_eq!(status(ObjectKind::Table, "Legacy"), Status::OnlyInTarget);
        assert_eq!(
            status(ObjectKind::View, "ActiveCustomers"),
            Status::Different
        );
        assert_eq!(
            status(ObjectKind::Procedure, "AddOrder"),
            Status::OnlyInSource
        );
        assert_eq!(c.counts(), [2, 1, 3, 0]);
        let orders = find(&c, ObjectKind::Table, "Orders");
        let parts: Vec<_> = orders.changes.iter().map(|c| (c.part, c.edit)).collect();
        assert_eq!(
            parts,
            [(Part::Index, Edit::Added), (Part::Check, Edit::Added)]
        );

        // The script is only text: running it is the user's choice, as here on the test schema.
        let options = Options {
            include_drops: true,
            database: Some("tempdb".into()),
            ..Default::default()
        };
        let script = sync_script(&source, &target, &mapping, &options, t());
        assert_eq!(script.data_loss, 3, "{}", script.text);
        let (Some(unchanged), None) = read(&session, &test)? else {
            anyhow::bail!("the test schema did not read again");
        };
        assert_eq!(
            unchanged, target,
            "generating the script changed the target"
        );
        let applied = run(&script.text)?;
        assert!(
            applied.error.is_none(),
            "{:?}\n{}",
            applied.error,
            script.text
        );
        let (Some(synced), None) = read(&session, &test)? else {
            anyhow::bail!("the synced schema did not read");
        };
        let again = compare(&source, &synced, &mapping);
        let left: Vec<_> = again
            .items
            .iter()
            .filter(|d| d.status != Status::Identical)
            .map(|d| (d.name.clone(), d.status, d.changes.clone()))
            .collect();
        assert!(left.is_empty(), "{left:#?}\n{}", script.text);

        // Hostile names are parameters: an unknown schema reads as empty and
        // an unknown database fails, and neither runs anything.
        let (empty, error) = read(&session, "x]; DROP TABLE y; --")?;
        assert!(error.is_none() && empty.is_some_and(|m| m.tables.is_empty()));
        let wrong = block_on(session.send(Request::SchemaModel {
            database: "tempdb]; SELECT 1; --".into(),
            schema: None,
        }))?;
        assert!(wrong.error.is_some() && wrong.model.is_none() && wrong.connected);
        Ok(())
    }

    #[test]
    fn the_sample_has_no_schema_model() -> anyhow::Result<()> {
        use crate::db::{Bridge, Request};
        use futures::executor::block_on;
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let reply = block_on(session.send(Request::SchemaModel {
            database: "main".into(),
            schema: None,
        }))?;
        assert!(reply.model.is_none() && reply.connected);
        assert!(reply.error.unwrap().contains("needs SQL Server"));
        Ok(())
    }

    #[test]
    fn diffs_mark_lines_only_in_one_side() {
        let lines = diff_lines("a\nb\nc\n", "a\nB\nc\nd\n");
        assert_eq!(
            lines,
            [
                (Tag::Same, "a".into()),
                (Tag::Removed, "b".into()),
                (Tag::Added, "B".into()),
                (Tag::Same, "c".into()),
                (Tag::Added, "d".into()),
            ]
        );
        assert_eq!(diff_lines("", "x"), [(Tag::Added, "x".into())]);
        let long: String = (0..5000).map(|i| format!("{i}\n")).collect();
        let other: String = (0..5000).map(|i| format!("{}\n", i + 1)).collect();
        assert!(!diff_lines(&long, &other).is_empty());
    }
}
