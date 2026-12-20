use std::ops::Range;

pub const DEMO_QUERY: &str = "-- Recent sales by customer\nSELECT OrderID, Customer, City, Product,\n       OrderDate, Status, Total\nFROM Sales\nORDER BY OrderID DESC;";
pub const FIRST_QUERY: &str =
    "SELECT @@SERVERNAME AS ServerName,\n       DB_NAME() AS DatabaseName;";

#[derive(Default)]
pub struct Editor {
    pub text: String,
    pub cursor: usize,
    anchor: usize,
    pub top: usize,
    pub left: usize,
    undo: Vec<Change>,
    redo: Vec<Change>,
    /// Changes with every edit and is unique among all editors, so a result
    /// computed for one text never applies to another.
    revision: u64,
}

struct Change {
    start: usize,
    before: String,
    after: String,
}

fn next_revision() -> u64 {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
    NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
}

impl Editor {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.replace("\r\n", "\n").replace('\r', "\n"),
            revision: next_revision(),
            ..Self::default()
        }
    }

    /// The text's version. An empty default editor has revision 0.
    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn selection(&self) -> Range<usize> {
        self.anchor.min(self.cursor)..self.anchor.max(self.cursor)
    }

    pub fn selected(&self) -> &str {
        &self.text[self.selection()]
    }

    pub fn script(&self) -> &str {
        if self.anchor == self.cursor {
            &self.text
        } else {
            self.selected()
        }
    }

    pub fn location(&self) -> (usize, usize) {
        let prefix = &self.text[..self.cursor];
        (
            prefix.matches('\n').count(),
            prefix.rsplit('\n').next().unwrap_or("").chars().count(),
        )
    }

    pub fn place(&mut self, byte: usize, extend: bool) {
        self.cursor = byte;
        if !extend {
            self.anchor = byte;
        }
    }

    pub fn click(&mut self, line: usize, col: usize, extend: bool) {
        let start = if line == 0 {
            0
        } else {
            self.text
                .match_indices('\n')
                .nth(line - 1)
                .map_or(self.text.len(), |(i, _)| i + 1)
        };
        let text = self.text[start..].split('\n').next().unwrap_or("");
        let x = text.char_indices().nth(col).map_or(text.len(), |(i, _)| i);
        self.place(start + x, extend);
    }

    pub fn word(&mut self) {
        let is_word = |c: char| c.is_alphanumeric() || c == '_';
        self.anchor = self.text[..self.cursor]
            .char_indices()
            .rev()
            .find(|(_, c)| !is_word(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        self.cursor += self.text[self.cursor..]
            .find(|c| !is_word(c))
            .unwrap_or(self.text.len() - self.cursor);
    }

    pub fn reveal(&mut self, rows: usize, cols: usize) {
        let (line, col) = self.location();
        self.top = self
            .top
            .min(line)
            .max((line + 1).saturating_sub(rows.max(1)));
        self.left = self
            .left
            .min(col)
            .max((col + 1).saturating_sub(cols.max(1)));
    }

    pub fn replace(&mut self, text: &str, remember: bool) {
        let range = self.selection();
        if remember {
            if self.undo.len() >= 200 {
                self.undo.remove(0);
            }
            self.undo.push(Change {
                start: range.start,
                before: self.selected().into(),
                after: text.into(),
            });
            self.redo.clear();
        }
        self.text.replace_range(range.clone(), text);
        self.revision = next_revision();
        self.place(range.start + text.len(), false);
    }

    pub fn history(&mut self, redo: bool) {
        let item = if redo {
            self.redo.pop()
        } else {
            self.undo.pop()
        };
        if let Some(edit) = item {
            let (from, to) = if redo {
                (&edit.before, &edit.after)
            } else {
                (&edit.after, &edit.before)
            };
            self.text
                .replace_range(edit.start..edit.start + from.len(), to);
            self.revision = next_revision();
            self.place(edit.start + to.len(), false);
            if redo {
                self.undo.push(edit)
            } else {
                self.redo.push(edit)
            }
        }
    }

    pub fn key(&mut self, key: &str, control: bool, shift: bool, multiline: bool) {
        let i = self.cursor;
        let previous = self.text[..i]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i);
        let next = i + self.text[i..].chars().next().map_or(0, char::len_utf8);
        match key {
            "a" if control => {
                self.anchor = 0;
                self.cursor = self.text.len();
            }
            "z" if control && multiline => self.history(shift),
            "y" if control && multiline => self.history(true),
            "/" if control && multiline => self.toggle_comment(),
            "left" if control => self.place(self.word_start(i), shift),
            "right" if control => self.place(self.word_end(i), shift),
            "backspace" | "delete" if control => {
                if self.anchor == i {
                    self.anchor = if key == "delete" {
                        self.word_end(i)
                    } else {
                        self.word_start(i)
                    };
                }
                self.replace("", multiline);
            }
            "left" | "right" => {
                let pos = if !shift && !self.selection().is_empty() {
                    if key == "left" {
                        self.selection().start
                    } else {
                        self.selection().end
                    }
                } else if key == "left" {
                    previous
                } else {
                    next
                };
                self.place(pos, shift);
            }
            "home" => self.place(
                if control {
                    0
                } else {
                    self.text[..i].rfind('\n').map_or(0, |i| i + 1)
                },
                shift,
            ),
            "end" => self.place(
                if control {
                    self.text.len()
                } else {
                    i + self.text[i..].find('\n').unwrap_or(self.text.len() - i)
                },
                shift,
            ),
            "up" | "down" if multiline => {
                let (line, col) = self.location();
                let next = if key == "up" {
                    line.saturating_sub(1)
                } else {
                    line + 1
                };
                self.click(next, col, shift);
            }
            "delete" | "backspace" => {
                if self.anchor == i {
                    self.anchor = if key == "delete" { next } else { previous };
                }
                self.replace("", multiline);
            }
            "enter" if multiline => {
                let start = self.selection().start;
                let line = self.text[..start].rfind('\n').map_or(0, |i| i + 1);
                let indent = self.text[line..start].len()
                    - self.text[line..start].trim_start_matches([' ', '\t']).len();
                let text = format!("\n{}", &self.text[line..line + indent]);
                self.replace(&text, true);
            }
            "tab" if multiline && (shift || self.selected().contains('\n')) => self.indent(shift),
            "tab" if multiline => self.replace("    ", true),
            _ => {}
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Byte offset where the 0-based `line` starts, or the end of the text.
pub fn line_start(text: &str, line: usize) -> usize {
    if line == 0 {
        return 0;
    }
    text.match_indices('\n')
        .nth(line - 1)
        .map_or(text.len(), |(i, _)| i + 1)
}

/// Editor line of a 1-based line reported for a run that started on `origin`.
pub fn source_line(origin: usize, error_line: usize) -> usize {
    origin + error_line.saturating_sub(1)
}

/// The 0-based line typed into Go to line, clamped to the text.
pub fn parse_line(input: &str, lines: usize) -> Option<usize> {
    let digits = input.trim();
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let line = digits.parse::<usize>().unwrap_or(usize::MAX);
    Some(line.clamp(1, lines.max(1)) - 1)
}

/// Non-overlapping matches, leftmost first, as byte ranges of `text`.
/// Without `case`, each character is compared by its Unicode lowercase form
/// and a match always starts and ends on a character boundary.
pub fn find_all(text: &str, needle: &str, case: bool, word: bool) -> Vec<Range<usize>> {
    let mut found = vec![];
    if needle.is_empty() {
        return found;
    }
    let folded: Vec<char> = needle.chars().flat_map(char::to_lowercase).collect();
    let matched_at = |start: usize| -> Option<usize> {
        if case {
            return text[start..]
                .starts_with(needle)
                .then(|| start + needle.len());
        }
        let mut k = 0;
        for (i, c) in text[start..].char_indices() {
            for f in c.to_lowercase() {
                if folded.get(k) != Some(&f) {
                    return None;
                }
                k += 1;
            }
            if k == folded.len() {
                return Some(start + i + c.len_utf8());
            }
        }
        None
    };
    let mut from = 0;
    for (start, _) in text.char_indices() {
        if start < from {
            continue;
        }
        let Some(end) = matched_at(start) else {
            continue;
        };
        if word
            && (text[..start].chars().next_back().is_some_and(is_word)
                || text[end..].chars().next().is_some_and(is_word))
        {
            continue;
        }
        found.push(start..end);
        from = end;
    }
    found
}

impl Editor {
    pub fn select(&mut self, range: Range<usize>) {
        self.anchor = range.start;
        self.cursor = range.end;
    }

    /// Replaces `range` as one undo step.
    pub fn edit(&mut self, range: Range<usize>, text: &str) {
        self.select(range);
        self.replace(text, true);
    }

    /// Replaces every match as one undo step and returns how many it replaced.
    pub fn replace_all(&mut self, matches: &[Range<usize>], with: &str) -> usize {
        let (Some(first), Some(last)) = (matches.first(), matches.last()) else {
            return 0;
        };
        let span = first.start..last.end;
        let mut text = String::with_capacity(span.len());
        let mut at = span.start;
        for m in matches {
            text.push_str(&self.text[at..m.start]);
            text.push_str(with);
            at = m.end;
        }
        text.push_str(&self.text[at..span.end]);
        self.edit(span, &text);
        matches.len()
    }

    pub fn lines(&self) -> usize {
        self.text.matches('\n').count() + 1
    }

    pub fn goto_line(&mut self, line: usize) {
        let start = line_start(&self.text, line.min(self.lines() - 1));
        self.place(start, false);
    }

    /// The 0-based line where `script` starts.
    pub fn script_line(&self) -> usize {
        if self.anchor == self.cursor {
            0
        } else {
            self.text[..self.selection().start].matches('\n').count()
        }
    }

    /// The lines that a selection covers, without a final line it only touches at column 0.
    fn block(&self) -> Range<usize> {
        let range = self.selection();
        let start = self.text[..range.start].rfind('\n').map_or(0, |i| i + 1);
        let end = if range.end > range.start && self.text[..range.end].ends_with('\n') {
            range.end - 1
        } else {
            range.end
                + self.text[range.end..]
                    .find('\n')
                    .unwrap_or(self.text.len() - range.end)
        };
        start..end.max(start)
    }

    /// Rewrites each line of the block as one undo step. Keeps a single-line
    /// caret in place and selects the block when the selection had lines.
    fn rewrite_lines(&mut self, change: impl Fn(&str) -> (String, usize, isize)) {
        let block = self.block();
        let lines: Vec<(String, usize, isize)> =
            self.text[block.clone()].split('\n').map(change).collect();
        let text = lines
            .iter()
            .map(|(l, _, _)| l.as_str())
            .collect::<Vec<_>>()
            .join("\n");
        if text == self.text[block.clone()] {
            return;
        }
        let spans_lines = self.selected().contains('\n');
        let (cursor, anchor) = (self.cursor, self.anchor);
        self.edit(block.clone(), &text);
        if spans_lines || lines.len() > 1 {
            self.select(block.start..block.start + text.len());
        } else {
            let (_, at, delta) = lines[0];
            let shift = |p: usize| {
                if p >= block.start + at {
                    p.saturating_add_signed(delta).max(block.start + at)
                } else {
                    p
                }
            };
            self.cursor = shift(cursor);
            self.anchor = shift(anchor);
        }
    }

    /// Adds `-- ` to every non-blank line, or removes it when all of them have it.
    pub fn toggle_comment(&mut self) {
        let block = self.text[self.block()].to_owned();
        let code: Vec<&str> = block.split('\n').filter(|l| !l.trim().is_empty()).collect();
        if code.is_empty() {
            return;
        }
        let indent = |l: &str| l.len() - l.trim_start_matches([' ', '\t']).len();
        if code.iter().all(|l| l.trim_start().starts_with("--")) {
            self.rewrite_lines(|line| {
                let at = indent(line);
                let rest = &line[at..];
                let Some(body) = rest.strip_prefix("--") else {
                    return (line.to_owned(), 0, 0);
                };
                let body = body.strip_prefix(' ').unwrap_or(body);
                let removed = rest.len() - body.len();
                (format!("{}{body}", &line[..at]), at, -(removed as isize))
            });
        } else {
            let column = code.iter().map(|l| indent(l)).min().unwrap_or(0);
            self.rewrite_lines(|line| {
                if line.trim().is_empty() {
                    return (line.to_owned(), 0, 0);
                }
                (
                    format!("{}-- {}", &line[..column], &line[column..]),
                    column,
                    3,
                )
            });
        }
    }

    /// Indents or outdents every line of the block by four spaces or one tab.
    fn indent(&mut self, outdent: bool) {
        self.rewrite_lines(|line| {
            if outdent {
                let n = if line.starts_with('\t') {
                    1
                } else {
                    line.len() - line.trim_start_matches(' ').len()
                }
                .min(4);
                (line[n..].to_owned(), 0, -(n as isize))
            } else if line.is_empty() {
                (String::new(), 0, 0)
            } else {
                (format!("    {line}"), 0, 4)
            }
        });
    }

    fn word_end(&self, from: usize) -> usize {
        let rest = &self.text[from..];
        let start = rest
            .find(|c: char| !c.is_whitespace())
            .unwrap_or(rest.len());
        let tail = &rest[start..];
        let len = match tail.chars().next() {
            Some(c) if is_word(c) => tail.find(|c| !is_word(c)),
            Some(_) => tail.find(|c: char| is_word(c) || c.is_whitespace()),
            None => Some(0),
        }
        .unwrap_or(tail.len());
        from + start + len
    }

    fn word_start(&self, from: usize) -> usize {
        let head = self.text[..from].trim_end();
        let rest = match head.chars().next_back() {
            Some(c) if is_word(c) => head.trim_end_matches(is_word),
            Some(_) => head.trim_end_matches(|c: char| !is_word(c) && !c.is_whitespace()),
            None => head,
        };
        rest.len()
    }
}

#[derive(Default, PartialEq, Eq)]
pub struct Lexer {
    quote: Option<char>,
    depth: usize,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Text,
    Keyword,
    Number,
    Comment,
    String,
    Function,
}

// Classification is purely visual. Never reject or rewrite a server statement here.
fn classify(word: &str) -> Kind {
    match word {
        "ABORT"
        | "ABSOLUTE"
        | "ACTION"
        | "ADD"
        | "ALL"
        | "ALTER"
        | "ANALYZE"
        | "AND"
        | "ANY"
        | "APPLY"
        | "AS"
        | "ASC"
        | "ASSEMBLY"
        | "ATTACH"
        | "AUDIT"
        | "AUTHORIZATION"
        | "AUTO"
        | "BACKUP"
        | "BEGIN"
        | "BETWEEN"
        | "BIGINT"
        | "BINARY"
        | "BIT"
        | "BOOL"
        | "BREAK"
        | "BROWSE"
        | "BULK"
        | "BY"
        | "CASCADE"
        | "CASCADED"
        | "CASE"
        | "CATCH"
        | "CERTIFICATE"
        | "CHAR"
        | "CHECK"
        | "CHECKPOINT"
        | "CLOSE"
        | "CLUSTERED"
        | "COLLATE"
        | "COLUMN"
        | "COMMIT"
        | "COMMITTED"
        | "COMPUTE"
        | "CONFLICT"
        | "CONSTRAINT"
        | "CONTAINS"
        | "CONTAINSTABLE"
        | "CONTINUE"
        | "CONVERSATION"
        | "CREATE"
        | "CREDENTIAL"
        | "CROSS"
        | "CUBE"
        | "CURRENT"
        | "CURRENT_DATE"
        | "CURRENT_TIME"
        | "CURRENT_TIMESTAMP"
        | "CURRENT_USER"
        | "CURSOR"
        | "DATABASE"
        | "DATE"
        | "DATETIME"
        | "DATETIME2"
        | "DATETIMEOFFSET"
        | "DBCC"
        | "DEALLOCATE"
        | "DECIMAL"
        | "DECLARE"
        | "DEFAULT"
        | "DELETE"
        | "DENY"
        | "DESC"
        | "DETACH"
        | "DIAGNOSTICS"
        | "DIALOG"
        | "DISABLE"
        | "DISK"
        | "DISTINCT"
        | "DISTRIBUTED"
        | "DOUBLE"
        | "DROP"
        | "DUMP"
        | "DYNAMIC"
        | "ELSE"
        | "ENABLE"
        | "ENCRYPTION"
        | "END"
        | "ERRLVL"
        | "ESCAPE"
        | "EVENT"
        | "EXCEPT"
        | "EXCLUSIVE"
        | "EXEC"
        | "EXECUTE"
        | "EXISTS"
        | "EXIT"
        | "EXPLAIN"
        | "EXTERNAL"
        | "FAST_FORWARD"
        | "FETCH"
        | "FILE"
        | "FILEGROUP"
        | "FILLFACTOR"
        | "FILTER"
        | "FIRST"
        | "FLOAT"
        | "FOLLOWING"
        | "FOR"
        | "FOREIGN"
        | "FORWARD_ONLY"
        | "FREETEXT"
        | "FREETEXTTABLE"
        | "FROM"
        | "FULL"
        | "FUNCTION"
        | "GEOGRAPHY"
        | "GEOMETRY"
        | "GLOBAL"
        | "GO"
        | "GOTO"
        | "GRANT"
        | "GROUP"
        | "GROUPING"
        | "HAVING"
        | "HIERARCHYID"
        | "HOLDLOCK"
        | "IDENTITY"
        | "IDENTITYCOL"
        | "IDENTITY_INSERT"
        | "IF"
        | "IGNORE"
        | "IMAGE"
        | "IMMEDIATE"
        | "IN"
        | "INCLUDE_NULL_VALUES"
        | "INDEX"
        | "INNER"
        | "INSERT"
        | "INT"
        | "INTEGER"
        | "INTERSECT"
        | "INTO"
        | "IS"
        | "ISOLATION"
        | "JOIN"
        | "JSON"
        | "KEY"
        | "KILL"
        | "LAST"
        | "LEFT"
        | "LEVEL"
        | "LIKE"
        | "LIMIT"
        | "LINENO"
        | "LOAD"
        | "LOCAL"
        | "LOGIN"
        | "MASKED"
        | "MATCH"
        | "MATCHED"
        | "MATERIALIZED"
        | "MERGE"
        | "MESSAGE"
        | "MONEY"
        | "NATIONAL"
        | "NCHAR"
        | "NEXT"
        | "NO"
        | "NOCHECK"
        | "NOCOUNT"
        | "NOLOCK"
        | "NONCLUSTERED"
        | "NOT"
        | "NTEXT"
        | "NULL"
        | "NULLS"
        | "NUMERIC"
        | "NVARCHAR"
        | "OF"
        | "OFF"
        | "OFFSET"
        | "OFFSETS"
        | "ON"
        | "ONLY"
        | "OPEN"
        | "OPENDATASOURCE"
        | "OPENJSON"
        | "OPENQUERY"
        | "OPENROWSET"
        | "OPENXML"
        | "OPTION"
        | "OR"
        | "ORDER"
        | "OUT"
        | "OUTER"
        | "OUTPUT"
        | "OVER"
        | "PARTITION"
        | "PATH"
        | "PERCENT"
        | "PERMISSION"
        | "PIVOT"
        | "PLAN"
        | "POLICY"
        | "PRAGMA"
        | "PRECEDING"
        | "PRECISION"
        | "PRIMARY"
        | "PRINT"
        | "PRIOR"
        | "PROC"
        | "PROCEDURE"
        | "PUBLIC"
        | "QUEUE"
        | "RAISERROR"
        | "RANGE"
        | "READ"
        | "READONLY"
        | "READTEXT"
        | "REAL"
        | "REBUILD"
        | "RECEIVE"
        | "RECONFIGURE"
        | "RECURSIVE"
        | "REFERENCES"
        | "REINDEX"
        | "RELATIVE"
        | "REPLACE"
        | "REPLICATION"
        | "RESTORE"
        | "RESTRICT"
        | "RETURN"
        | "RETURNING"
        | "RETURNS"
        | "REVERT"
        | "REVOKE"
        | "RIGHT"
        | "ROLE"
        | "ROLLBACK"
        | "ROLLUP"
        | "ROOT"
        | "ROW"
        | "ROWCOUNT"
        | "ROWGUIDCOL"
        | "ROWS"
        | "ROWVERSION"
        | "RULE"
        | "SAVE"
        | "SAVEPOINT"
        | "SCHEMA"
        | "SCROLL"
        | "SECURITYAUDIT"
        | "SELECT"
        | "SEMANTICKEYPHRASETABLE"
        | "SEMANTICSIMILARITYDETAILSTABLE"
        | "SEMANTICSIMILARITYTABLE"
        | "SEND"
        | "SEQUENCE"
        | "SERIALIZABLE"
        | "SERVER"
        | "SERVICE"
        | "SESSION_USER"
        | "SET"
        | "SETS"
        | "SETUSER"
        | "SHUTDOWN"
        | "SMALLDATETIME"
        | "SMALLINT"
        | "SMALLMONEY"
        | "SNAPSHOT"
        | "SOME"
        | "SOURCE"
        | "SQL_VARIANT"
        | "STATEMENT"
        | "STATIC"
        | "STATISTICS"
        | "SYNONYM"
        | "SYSTEM_USER"
        | "TABLE"
        | "TABLESAMPLE"
        | "TARGET"
        | "TEMP"
        | "TEMPORARY"
        | "TEXT"
        | "TEXTSIZE"
        | "THEN"
        | "THROW"
        | "TIES"
        | "TIME"
        | "TIMESTAMP"
        | "TINYINT"
        | "TO"
        | "TOP"
        | "TRAN"
        | "TRANSACTION"
        | "TRIGGER"
        | "TRUNCATE"
        | "TRY"
        | "TSEQUAL"
        | "TYPE"
        | "UNBOUNDED"
        | "UNCOMMITTED"
        | "UNION"
        | "UNIQUE"
        | "UNIQUEIDENTIFIER"
        | "UNPIVOT"
        | "UPDATE"
        | "UPDATETEXT"
        | "UPSERT"
        | "USE"
        | "USER"
        | "VACUUM"
        | "VALUES"
        | "VARBINARY"
        | "VARCHAR"
        | "VARYING"
        | "VECTOR"
        | "VIEW"
        | "WAITFOR"
        | "WHEN"
        | "WHERE"
        | "WHILE"
        | "WINDOW"
        | "WITH"
        | "WITHIN"
        | "WITHOUT"
        | "WRITETEXT"
        | "XML" => Kind::Keyword,
        "@@ERROR" | "@@IDENTITY" | "@@ROWCOUNT" | "@@SERVERNAME" | "@@SPID" | "@@TRANCOUNT"
        | "@@VERSION" | "ABS" | "APP_NAME" | "ATN2" | "AVG" | "CAST" | "CEILING" | "CHARINDEX"
        | "CHECKSUM" | "CHOOSE" | "COALESCE" | "COL_NAME" | "CONCAT" | "CONCAT_WS" | "CONVERT"
        | "COUNT" | "COUNT_BIG" | "CUME_DIST" | "CURRENT_SETTING" | "DATABASEPROPERTYEX"
        | "DATALENGTH" | "DATEADD" | "DATEDIFF" | "DATEDIFF_BIG" | "DATEFROMPARTS" | "DATENAME"
        | "DATEPART" | "DATETRUNC" | "DAY" | "DB_ID" | "DB_NAME" | "DENSE_RANK" | "EOMONTH"
        | "ERROR_LINE" | "ERROR_MESSAGE" | "ERROR_NUMBER" | "FIRST_VALUE" | "FLOOR" | "FORMAT"
        | "GETDATE" | "GETUTCDATE" | "GROUPING_ID" | "GROUP_CONCAT" | "HASHBYTES" | "HOST_NAME"
        | "IDENT_CURRENT" | "IFNULL" | "IIF" | "ISJSON" | "ISNULL" | "JSON_ARRAY"
        | "JSON_MODIFY" | "JSON_OBJECT" | "JSON_PATH_EXISTS" | "JSON_QUERY" | "JSON_VALUE"
        | "LAG" | "LAST_VALUE" | "LEAD" | "LEN" | "LENGTH" | "LOG" | "LOG10" | "LOWER"
        | "LTRIM" | "MAX" | "MIN" | "MONTH" | "NEWID" | "NEWSEQUENTIALID" | "NTILE" | "NULLIF"
        | "OBJECT_ID" | "OBJECT_NAME" | "ORIGINAL_LOGIN" | "PARSE" | "PATINDEX"
        | "PERCENTILE_CONT" | "PERCENT_RANK" | "POWER" | "PRINTF" | "QUOTENAME" | "RAND"
        | "RANK" | "REPLICATE" | "REVERSE" | "ROUND" | "ROW_NUMBER" | "RTRIM" | "SCHEMA_NAME"
        | "SCOPE_IDENTITY" | "SERVERPROPERTY" | "SIGN" | "SPACE" | "SQRT" | "STDEV" | "STDEVP"
        | "STRFTIME" | "STRING_AGG" | "STRING_ESCAPE" | "STRING_SPLIT" | "STUFF" | "SUBSTRING"
        | "SUM" | "SUSER_SNAME" | "SYSDATETIME" | "SYSDATETIMEOFFSET" | "SYSUTCDATETIME"
        | "TRANSLATE" | "TRIM" | "TRY_CAST" | "TRY_CONVERT" | "TRY_PARSE" | "TYPEOF"
        | "UNICODE" | "UPPER" | "VAR" | "VARP" | "XACT_STATE" | "YEAR" => Kind::Function,
        _ => Kind::Text,
    }
}

impl Lexer {
    /// El mismo estado léxico permite pintar SQL y distinguir GO de una cadena o comentario.
    pub fn scan(&mut self, line: &str, mut emit: impl FnMut(usize, usize, Kind)) {
        let mut chars = line.chars().peekable();
        let mut i = 0;
        while let Some(c) = chars.next() {
            let start = i;
            i += 1;
            let mut kind = Kind::Text;
            if self.depth == 0 && self.quote.is_none() {
                match c {
                    '-' if chars.peek() == Some(&'-') => {
                        emit(start, i + chars.count(), Kind::Comment);
                        break;
                    }
                    '/' if chars.peek() == Some(&'*') => {
                        self.depth = 1;
                        chars.next();
                        i += 1;
                        kind = Kind::Comment;
                    }
                    '\'' | '"' | '[' => {
                        self.quote = Some(if c == '[' { ']' } else { c });
                        if c == '\'' {
                            kind = Kind::String;
                        }
                    }
                    c if c.is_ascii_digit() => kind = Kind::Number,
                    c if c.is_alphabetic() || c == '@' || c == '_' => {
                        let mut word = String::from(c);
                        while let Some(&ch) = chars.peek() {
                            if !ch.is_alphanumeric() && !matches!(ch, '_' | '@') {
                                break;
                            }
                            word.push(ch);
                            chars.next();
                            i += 1;
                        }
                        word.make_ascii_uppercase();
                        kind = classify(&word);
                    }
                    _ => {}
                }
            } else if let Some(end) = self.quote {
                if end == '\'' {
                    kind = Kind::String;
                }
                if c == end {
                    if chars.peek() == Some(&end) {
                        chars.next();
                        i += 1;
                    } else {
                        self.quote = None;
                    }
                }
            } else {
                kind = Kind::Comment;
                if matches!((c, chars.peek()), ('/', Some('*')) | ('*', Some('/'))) {
                    if c == '/' {
                        self.depth += 1;
                    } else {
                        self.depth -= 1;
                    }
                    chars.next();
                    i += 1;
                }
            }
            emit(start, i, kind);
        }
    }
}

#[derive(serde::Serialize, Debug, PartialEq, Eq)]
pub struct Batch {
    pub text: String,
    pub count: i32,
    pub line: usize,
}

impl From<&str> for Batch {
    fn from(text: &str) -> Self {
        Self {
            text: text.to_owned(),
            count: 1,
            line: 1,
        }
    }
}

// GO is an editor directive. Keep all server syntax and whitespace intact.
// The repeat count travels with the batch so a script cannot expand in memory.
pub fn batches(script: &str) -> Result<Vec<Batch>, usize> {
    let mut lexer = Lexer::default();
    let mut start = 0;
    let mut first = 1;
    let mut offset = 0;
    let mut parts = vec![];
    for (i, line) in script.split_inclusive('\n').enumerate() {
        let candidate = line.trim_start();
        if lexer == Lexer::default()
            && candidate
                .get(..2)
                .is_some_and(|v| v.eq_ignore_ascii_case("GO"))
            && candidate[2..]
                .chars()
                .next()
                .is_none_or(|c| c.is_whitespace() || matches!(c, '-' | '/' | ';'))
        {
            let mut rest = candidate[2..].trim();
            let mut count = None;
            while !rest.is_empty() && !rest.starts_with("--") {
                if let Some(comment) = rest.strip_prefix("/*") {
                    let end = comment.find("*/").ok_or(i + 1)?;
                    rest = comment[end + 2..].trim_start();
                } else {
                    let n = rest.bytes().take_while(u8::is_ascii_digit).count();
                    if n == 0 || count.is_some() {
                        return Err(i + 1);
                    }
                    count = Some(
                        rest[..n]
                            .parse::<i32>()
                            .ok()
                            .filter(|v| *v > 0)
                            .ok_or(i + 1)?,
                    );
                    rest = rest[n..].trim_start();
                }
            }
            let text = &script[start..offset];
            if !text.trim().is_empty() {
                parts.push(Batch {
                    text: text.to_owned(),
                    count: count.unwrap_or(1),
                    line: first,
                });
            }
            start = offset + line.len();
            first = i + 2;
        } else {
            lexer.scan(line, |_, _, _| {});
        }
        offset += line.len();
    }
    if !script[start..].trim().is_empty() {
        parts.push(Batch {
            text: script[start..].to_owned(),
            count: 1,
            line: first,
        });
    }
    Ok(parts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unicode_selection_undo_and_redo() {
        let mut text = Editor::new("áñ\r\n😀dos");
        text.click(1, 1, false);
        text.key("left", false, true, true);
        assert_eq!(text.script(), "😀");
        text.replace("tres", true);
        assert_eq!(text.text, "áñ\ntresdos");
        text.history(false);
        assert_eq!(text.text, "áñ\n😀dos");
        text.history(true);
        assert_eq!(text.location(), (1, 4));
    }

    #[test]
    fn handles_repeat_counts_and_preserves_unrecognized_statements() {
        let sql =
            "EXEC dbo.test;\r\ngo 3 /* repeat */ -- more\r\nGOTO finish;\nfinish: SELECT [GO];";
        let parts = batches(sql).unwrap();
        assert_eq!(parts.len(), 2);
        assert_eq!(parts[0].count, 3);
        assert_eq!(parts[1].line, 3);
        assert_eq!(parts[1].text, "GOTO finish;\nfinish: SELECT [GO];");
        for suffix in ["0", "-2", "2 3", "4294967295", "abc", ";"] {
            assert_eq!(batches(&format!("PRINT 'test';\nGO {suffix}")), Err(2));
        }
        let future = "NEW_SERVER_FEATURE(@test);\nSELECT 'GO';";
        assert_eq!(batches(future).unwrap()[0].text, future);
    }

    #[test]
    fn find_matches_case_words_and_unicode_without_breaking_offsets() {
        let text = "Año año AÑO añoso x_año";
        let words =
            |found: Vec<Range<usize>>| found.into_iter().map(|r| &text[r]).collect::<Vec<_>>();
        assert_eq!(
            find_all(text, "año", false, false),
            [0..4, 5..9, 10..14, 15..19, 24..28]
        );
        assert_eq!(
            words(find_all(text, "año", true, false)),
            ["año", "año", "año"]
        );
        assert_eq!(
            words(find_all(text, "AÑO", false, true)),
            ["Año", "año", "AÑO"]
        );
        assert_eq!(
            words(find_all("Café CAFÉ cafe", "café", false, false)).len(),
            2
        );
        // A fold that expands to two characters never ends a match mid-character.
        assert_eq!(
            find_all("İx", "x", false, false),
            [Range { start: 2, end: 3 }]
        );
        assert!(find_all("İ", "i", false, false).is_empty());
        assert!(find_all(text, "", false, false).is_empty());
    }

    #[test]
    fn find_returns_adjacent_matches_without_overlap() {
        assert_eq!(find_all("aaaa", "aa", true, false), [0..2, 2..4]);
        assert_eq!(
            find_all("aaa", "aa", true, false),
            [Range { start: 0, end: 2 }]
        );
        assert_eq!(
            find_all("abab", "ab", false, true),
            Vec::<Range<usize>>::new()
        );
        assert_eq!(find_all("ab ab", "AB", false, true), [0..2, 3..5]);
        assert_eq!(find_all("a.a", "a", true, true), [0..1, 2..3]);
    }

    #[test]
    fn replace_all_is_one_undo_step() {
        let mut e = Editor::new("SELECT a, a FROM a; -- área");
        let found = find_all(&e.text, "a", true, true);
        assert_eq!(found.len(), 3);
        assert_eq!(e.replace_all(&found, "ñame"), 3);
        assert_eq!(e.text, "SELECT ñame, ñame FROM ñame; -- área");
        e.history(false);
        assert_eq!(e.text, "SELECT a, a FROM a; -- área");
        e.history(true);
        assert_eq!(e.text, "SELECT ñame, ñame FROM ñame; -- área");
        assert_eq!(e.replace_all(&[], "x"), 0);
    }

    #[test]
    fn go_to_line_is_clamped_and_maps_selection_errors() {
        assert_eq!(parse_line(" 3 ", 5), Some(2));
        assert_eq!(parse_line("0", 5), Some(0));
        assert_eq!(parse_line("99999999999999999999999", 5), Some(4));
        assert_eq!(parse_line("", 5), None);
        assert_eq!(parse_line("2a", 5), None);
        let mut e = Editor::new("one\ntwo\nthree");
        assert_eq!(e.lines(), 3);
        e.goto_line(99);
        assert_eq!(e.location(), (2, 0));
        e.goto_line(1);
        assert_eq!((e.location(), e.selection().is_empty()), ((1, 0), true));
        // Line 2 of a run that started at the selection is the editor's line 3.
        let mut e = Editor::new("SELECT 1;\nGO\nSELECT 2;\nSELECT x;");
        assert_eq!(e.script_line(), 0);
        e.click(2, 0, false);
        e.click(3, 9, true);
        assert_eq!(e.script(), "SELECT 2;\nSELECT x;");
        assert_eq!(e.script_line(), 2);
        assert_eq!(source_line(e.script_line(), 2), 3);
        assert_eq!(source_line(0, 0), 0);
        assert_eq!(line_start("a\nbc\n", 2), 5);
        assert_eq!(line_start("a\nbc", 9), 4);
    }

    #[test]
    fn toggle_line_comments_as_one_undo_step() {
        let mut e = Editor::new("SELECT 1");
        e.key("/", true, false, true);
        assert_eq!(e.text, "-- SELECT 1");
        assert_eq!(e.location(), (0, 3));
        e.key("/", true, false, true);
        assert_eq!(e.text, "SELECT 1");
        let source = "  a\n    b\n\n  c\nd";
        let mut e = Editor::new(source);
        e.click(0, 1, false);
        e.click(4, 0, true);
        e.key("/", true, false, true);
        assert_eq!(e.text, "  -- a\n  --   b\n\n  -- c\nd");
        assert_eq!(e.selected(), "  -- a\n  --   b\n\n  -- c");
        e.key("/", true, false, true);
        assert_eq!(e.text, source);
        e.key("/", true, false, true);
        e.history(false);
        assert_eq!(e.text, source);
        // A partly commented block gets comments on every line first.
        let mut e = Editor::new("--a\nb");
        e.key("a", true, false, true);
        e.key("/", true, false, true);
        assert_eq!(e.text, "-- --a\n-- b");
        let mut field = Editor::new("x");
        field.key("/", true, false, false);
        assert_eq!(field.text, "x");
    }

    #[test]
    fn tab_indents_selected_lines_and_shift_tab_outdents() {
        let mut e = Editor::new("a\n  b\n\tc");
        e.key("a", true, false, true);
        e.key("tab", false, false, true);
        assert_eq!(e.text, "    a\n      b\n    \tc");
        e.key("tab", false, true, true);
        assert_eq!(e.text, "a\n  b\n\tc");
        e.key("tab", false, true, true);
        assert_eq!(e.text, "a\nb\nc");
        e.history(false);
        assert_eq!(e.text, "a\n  b\n\tc");
        let mut e = Editor::new("ab");
        e.click(0, 1, false);
        e.key("tab", false, false, true);
        assert_eq!(e.text, "a    b");
        e.key("tab", false, true, true);
        assert_eq!(e.text, "a    b");
        let mut e = Editor::new("      x");
        e.key("tab", false, true, true);
        assert_eq!(e.text, "  x");
    }

    #[test]
    fn enter_keeps_the_current_indentation() {
        let mut e = Editor::new("    SELECT a,");
        e.key("end", false, false, true);
        e.key("enter", false, false, true);
        assert_eq!(e.text, "    SELECT a,\n    ");
        assert_eq!(e.location(), (1, 4));
        let mut e = Editor::new("\t  x");
        e.click(0, 2, false);
        e.key("enter", false, false, true);
        assert_eq!(e.text, "\t \n\t  x");
        e.history(false);
        assert_eq!(e.text, "\t  x");
        let mut field = Editor::new("  a");
        field.key("enter", false, false, false);
        assert_eq!(field.text, "  a");
    }

    #[test]
    fn control_arrows_move_and_delete_by_word() {
        let mut e = Editor::new("SELECT a.b_c, 42\n  FROM ñandú");
        let mut stops = vec![];
        for _ in 0..8 {
            e.key("right", true, false, true);
            stops.push(e.cursor);
        }
        assert_eq!(stops, [6, 8, 9, 12, 13, 16, 23, 31]);
        e.key("left", true, false, true);
        assert_eq!(e.cursor, 24);
        e.key("left", true, true, true);
        assert_eq!((e.cursor, e.selected()), (19, "FROM "));
        e.key("end", true, false, true);
        e.key("backspace", true, false, true);
        assert_eq!(e.text, "SELECT a.b_c, 42\n  FROM ");
        e.key("home", true, false, true);
        e.key("delete", true, false, true);
        assert_eq!(e.text, " a.b_c, 42\n  FROM ");
        e.history(false);
        assert_eq!(e.text, "SELECT a.b_c, 42\n  FROM ");
        let mut field = Editor::new("user name");
        field.key("end", false, false, false);
        field.key("backspace", true, false, false);
        assert_eq!(field.text, "user ");
        field.key("left", true, false, false);
        assert_eq!(field.cursor, 0);
    }

    #[test]
    fn go_does_not_split_literals_or_nested_comments() {
        let script = "SELECT 'it''s\nGO\nok';\n GO -- next\n/* /* */\nGO\n*/ SELECT 1;\ngo";
        assert_eq!(
            batches(script)
                .unwrap()
                .into_iter()
                .map(|batch| batch.text)
                .collect::<Vec<_>>(),
            vec!["SELECT 'it''s\nGO\nok';\n", "/* /* */\nGO\n*/ SELECT 1;\n"]
        );
        assert!(batches("GO\n").unwrap().is_empty());
    }
}
