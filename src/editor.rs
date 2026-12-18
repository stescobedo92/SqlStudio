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
                        kind = match word.to_ascii_uppercase().as_str() {
                            "SELECT" | "FROM" | "AS" | "WHERE" | "ORDER" | "BY" | "DESC"
                            | "ASC" | "WITH" | "DISTINCT" | "TOP" | "GROUP" | "HAVING" | "JOIN"
                            | "INNER" | "LEFT" | "RIGHT" | "ON" | "INSERT" | "UPDATE"
                            | "DELETE" | "SET" | "INTO" | "VALUES" | "CREATE" | "TABLE"
                            | "VIEW" | "ALTER" | "DROP" | "AND" | "OR" | "NOT" | "NULL" | "IS"
                            | "IN" | "LIKE" | "BETWEEN" | "GO" | "BEGIN" | "END" | "CASE"
                            | "WHEN" | "THEN" | "ELSE" | "EXEC" | "DECLARE" | "USE" | "UNION"
                            | "ALL" | "LIMIT" => Kind::Keyword,
                            "COUNT" | "AVG" | "SUM" | "MIN" | "MAX" | "GETDATE" | "DB_NAME"
                            | "@@SERVERNAME" | "CAST" | "COALESCE" | "CONVERT" => Kind::Function,
                            _ => Kind::Text,
                        };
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

pub fn batches(script: &str) -> Vec<String> {
    let mut lexer = Lexer::default();
    let mut start = 0;
    let mut offset = 0;
    let mut parts = vec![];
    for line in script.split_inclusive('\n') {
        if lexer == Lexer::default()
            && line
                .split("--")
                .next()
                .unwrap_or("")
                .trim()
                .eq_ignore_ascii_case("go")
        {
            let batch = &script[start..offset];
            if !batch.trim().is_empty() {
                parts.push(batch.to_string());
            }
            start = offset + line.len();
        } else {
            lexer.scan(line, |_, _, _| {});
        }
        offset += line.len();
    }
    if !script[start..].trim().is_empty() {
        parts.push(script[start..].to_string());
    }
    parts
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
    fn go_does_not_split_literals_or_nested_comments() {
        let script = "SELECT 'it''s\nGO\nok';\n GO -- next\n/* /* */\nGO\n*/ SELECT 1;\ngo";
        assert_eq!(
            batches(script),
            vec!["SELECT 'it''s\nGO\nok';\n", "/* /* */\nGO\n*/ SELECT 1;\n"]
        );
        assert!(batches("GO\n").is_empty());
    }
}
