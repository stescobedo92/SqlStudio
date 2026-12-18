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
}

struct Change {
    start: usize,
    before: String,
    after: String,
}

impl Editor {
    pub fn new(text: &str) -> Self {
        Self {
            text: text.replace("\r\n", "\n").replace('\r', "\n"),
            ..Self::default()
        }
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
            "enter" if multiline => self.replace("\n", true),
            "tab" if multiline => self.replace("    ", true),
            _ => {}
        }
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
