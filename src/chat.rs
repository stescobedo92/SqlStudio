//! Parse a reply once. Only closed SQL fences in assistant messages are actionable.
//! Query results stay outside the conversation until explicitly shared.
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use sql_studio::db::{ChatMessage, Reply};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BlockId {
    pub turn: u64,
    pub index: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Body,
    Strong,
    Emphasis,
    Inline,
    Link,
}

#[derive(Debug)]
pub enum Block {
    Prose(Vec<(String, Style)>, bool),
    Code {
        language: String,
        text: String,
        sql: bool,
        request: bool,
    },
    Rule,
}

pub struct Turn {
    pub id: u64,
    pub database: String,
    pub question: ChatMessage,
    pub answer: ChatMessage,
    pub blocks: Vec<Block>,
    pub model: String,
    pub steps: Vec<sql_studio::db::Activity>,
    pub expanded: bool,
    pub results: Vec<Preview>,
    pub followup: bool,
}

impl Turn {
    pub fn requested_query(&self) -> Option<BlockId> {
        let mut queries = self
            .blocks
            .iter()
            .enumerate()
            .filter_map(|(index, b)| match b {
                Block::Code {
                    sql: true,
                    request: true,
                    ..
                } => Some(BlockId {
                    turn: self.id,
                    index,
                }),
                _ => None,
            });
        let first = queries.next()?;
        queries.next().is_none().then_some(first)
    }

    pub fn new(
        id: u64,
        database: String,
        question: ChatMessage,
        answer: String,
        followup: bool,
    ) -> Self {
        Self {
            id,
            database,
            question,
            blocks: parse(&answer),
            model: String::new(),
            steps: Vec::new(),
            expanded: false,
            results: Vec::new(),
            answer: ChatMessage {
                role: "assistant".into(),
                content: answer,
            },
            followup,
        }
    }
}

fn closed(source: &str) -> bool {
    let Some((open, rest)) = source.trim_start().split_once('\n') else {
        return false;
    };
    let Some(ch @ ('`' | '~')) = open.chars().next() else {
        return false;
    };
    let len = open.chars().take_while(|c| *c == ch).count();
    let last = rest.trim_end().lines().next_back().unwrap_or("").trim();
    len >= 3 && last.len() >= len && last.chars().all(|c| c == ch)
}

/// SQL runs from the conversation only when the review dialog can show every
/// character as SQL Server reads it. The dialog keeps right-to-left text in
/// order and wraps each glyph within two columns, or three outside the Basic
/// Multilingual Plane (see `ui::transcript`).
pub fn displayable(text: &str) -> bool {
    use unicode_properties::{GeneralCategory as G, UnicodeGeneralCategory};
    let mut chars = text.chars().peekable();
    let mut marks = 0;
    while let Some(c) = chars.next() {
        let category = c.general_category();
        let mark = matches!(category, G::NonspacingMark | G::SpacingMark);
        marks = if mark { marks + 1 } else { 0 };
        let shown = match c {
            ' ' | '\n' | '\t' => true,
            // A lexer ends a -- comment at a lone CR. The screen shows none.
            '\r' => chars.peek() == Some(&'\n'),
            _ if blank(c) || unbounded(c) => false,
            // A few marks on one letter, as in Vietnamese or pointed Hebrew.
            // More stack over the rows around them.
            _ if mark => marks <= 3,
            // Letters, digits, punctuation and symbols draw a glyph. Every
            // other kind is refused: enclosing marks, spaces other than U+0020,
            // separators, controls, format characters, private use and
            // unassigned code points.
            _ => matches!(
                category,
                G::UppercaseLetter
                    | G::LowercaseLetter
                    | G::TitlecaseLetter
                    | G::ModifierLetter
                    | G::OtherLetter
                    | G::DecimalNumber
                    | G::LetterNumber
                    | G::OtherNumber
                    | G::ConnectorPunctuation
                    | G::DashPunctuation
                    | G::OpenPunctuation
                    | G::ClosePunctuation
                    | G::InitialPunctuation
                    | G::FinalPunctuation
                    | G::OtherPunctuation
                    | G::MathSymbol
                    | G::CurrencySymbol
                    | G::ModifierSymbol
                    | G::OtherSymbol
            ),
        };
        if !shown {
            return false;
        }
    }
    true
}

// Letters and marks that draw nothing: the Hangul fillers, the blank braille
// pattern, the combining grapheme joiner, the Khmer inherent vowels and the
// variation selectors.
fn blank(c: char) -> bool {
    matches!(
        c,
        '\u{115f}'
            | '\u{1160}'
            | '\u{3164}'
            | '\u{ffa0}'
            | '\u{2800}'
            | '\u{34f}'
            | '\u{17b4}'..='\u{17b5}'
            | '\u{180b}'..='\u{180f}'
            | '\u{fe00}'..='\u{fe0f}'
            | '\u{e0100}'..='\u{e01ef}'
    )
}

// Glyphs that can draw wider than the columns the dialog gives them: Arabic
// ligature forms, the two- and three-em dashes, and the supplementary planes
// apart from emoji and CJK ideographs.
fn unbounded(c: char) -> bool {
    matches!(
        c,
        '\u{fb50}'..='\u{fdff}' | '\u{fe70}'..='\u{fefe}' | '\u{2e3a}'..='\u{2e3b}'
    ) || (c > '\u{ffff}' && !matches!(c, '\u{1f000}'..='\u{1faff}' | '\u{20000}'..='\u{3ffff}'))
}

pub fn parse(markdown: &str) -> Vec<Block> {
    let mut blocks = Vec::new();
    let mut spans = Vec::new();
    let mut heading = false;
    let mut styles = vec![Style::Body];
    let mut lists = vec![];
    let mut code: Option<(usize, String, String, bool)> = None;
    let mut quote = 0usize;
    let flush = |blocks: &mut Vec<Block>, spans: &mut Vec<(String, Style)>, heading| {
        if !spans.is_empty() {
            blocks.push(Block::Prose(std::mem::take(spans), heading));
        }
    };
    let options = Options::ENABLE_TABLES | Options::ENABLE_TASKLISTS;
    for (event, range) in Parser::new_ext(markdown, options).into_offset_iter() {
        match event {
            Event::Start(Tag::CodeBlock(kind)) => {
                flush(&mut blocks, &mut spans, heading);
                let request = matches!(&kind, CodeBlockKind::Fenced(info) if info.trim().eq_ignore_ascii_case("sql run"));
                let language = match kind {
                    CodeBlockKind::Fenced(info) => info
                        .split_whitespace()
                        .next()
                        .unwrap_or("")
                        .to_ascii_lowercase(),
                    CodeBlockKind::Indented => String::new(),
                };
                code = Some((range.start, language, String::new(), request));
            }
            Event::End(TagEnd::CodeBlock) => {
                if let Some((start, language, text, request)) = code.take() {
                    let text = text.trim_end_matches(['\n', '\r']).to_owned();
                    let sql = matches!(
                        language.as_str(),
                        "sql" | "t-sql" | "tsql" | "mssql" | "sqlite" | "sqlserver"
                    ) && !text.trim().is_empty()
                        && closed(&markdown[start..range.end])
                        && displayable(&text);
                    blocks.push(Block::Code {
                        language,
                        text,
                        sql,
                        request,
                    });
                }
            }
            Event::Text(text) => {
                if let Some((_, _, src, _)) = &mut code {
                    src.push_str(&text);
                } else {
                    if spans.is_empty() && quote > 0 {
                        spans.push(("▏ ".into(), Style::Link));
                    }
                    spans.push((text.into_string(), *styles.last().unwrap()));
                }
            }
            Event::Code(text) => spans.push((text.into_string(), Style::Inline)),
            Event::Start(Tag::Heading { .. } | Tag::TableHead) => heading = true,
            Event::Start(Tag::Strong) => styles.push(Style::Strong),
            Event::Start(Tag::Emphasis) => styles.push(Style::Emphasis),
            Event::Start(Tag::Link { .. }) => styles.push(Style::Link),
            Event::End(TagEnd::Strong | TagEnd::Emphasis | TagEnd::Link) => {
                styles.pop();
            }
            Event::Start(Tag::List(number)) => lists.push(number),
            Event::End(TagEnd::List(_)) => {
                lists.pop();
            }
            Event::Start(Tag::Item) => {
                flush(&mut blocks, &mut spans, heading);
                let marker = if let Some(Some(n)) = lists.last_mut() {
                    let value = format!("{n}. ");
                    *n = n.saturating_add(1);
                    value
                } else {
                    "• ".into()
                };
                spans.push((marker, Style::Link));
            }
            Event::TaskListMarker(checked) => {
                spans.push((if checked { "✓ " } else { "□ " }.into(), Style::Link))
            }
            Event::Start(Tag::BlockQuote(_)) => quote += 1,
            Event::End(TagEnd::BlockQuote(_)) => quote = quote.saturating_sub(1),
            Event::SoftBreak => spans.push((" ".into(), Style::Body)),
            Event::Start(Tag::TableCell) if !spans.is_empty() => {
                spans.push(("   │   ".into(), Style::Link))
            }
            Event::HardBreak
            | Event::End(
                TagEnd::Item
                | TagEnd::Paragraph
                | TagEnd::TableRow
                | TagEnd::TableHead
                | TagEnd::Heading(_),
            ) => {
                flush(&mut blocks, &mut spans, heading);
                heading = false;
            }
            Event::Rule => {
                flush(&mut blocks, &mut spans, heading);
                blocks.push(Block::Rule);
            }
            _ => {} // Do not load images, navigate links or render HTML.
        }
    }
    flush(&mut blocks, &mut spans, heading);
    blocks
}

pub struct Execution {
    pub id: BlockId,
    pub database: String,
    pub share: bool,
    pub result: Option<Preview>,
}

#[derive(serde::Serialize)]
pub struct Preview {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    pub truncated: bool,
    pub affected: u64,
    #[serde(skip)]
    pub elapsed: u64,
    #[serde(skip)]
    pub error: Option<String>,
}

impl Preview {
    pub fn new(reply: &Reply) -> Self {
        let mut view = Self::from_grid(
            reply.sets.first().filter(|_| reply.error.is_none()),
            reply.elapsed,
        );
        view.affected = reply.affected;
        view.error = reply.error.as_ref().map(|e| e.chars().take(240).collect());
        view.truncated |= reply.sets.len() > 1;
        view
    }

    pub fn from_grid(grid: Option<&sql_studio::db::Grid>, elapsed: u64) -> Self {
        let mut view = Self {
            columns: vec![],
            rows: vec![],
            truncated: false,
            affected: 0,
            elapsed,
            error: None,
        };
        if let Some(grid) = grid {
            view.truncated = grid.truncated || grid.columns.len() > 6 || grid.rows.len() > 5;
            let mut clip = |s: &str| {
                if s.chars().nth(96).is_some() {
                    view.truncated = true;
                    format!("{}…", s.chars().take(96).collect::<String>())
                } else {
                    s.to_string()
                }
            };
            view.columns = grid.columns.iter().take(6).map(|s| clip(s)).collect();
            view.rows = grid
                .rows
                .iter()
                .take(5)
                .map(|row| {
                    row.iter()
                        .take(6)
                        .map(|cell| cell.as_deref().map(&mut clip))
                        .collect()
                })
                .collect();
        }
        view
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn render_markdown_and_identify_each_complete_sql_block() {
        let blocks = parse(
            "# Report\n\n**Total** for `orders`\n\n- Item\n\n```SQL\nSELECT 1;\n```\n\n~~~tsql\nSELECT 2;\n~~~\n\n```sh\nrm\n```\n\n```sql\nDELETE FROM t",
        );
        assert!(matches!(&blocks[0], Block::Prose(_, true)));
        assert!(
            matches!(&blocks[1],Block::Prose(v,false) if v[0].1==Style::Strong && v.last().unwrap().1==Style::Inline)
        );
        assert!(matches!(&blocks[2],Block::Prose(v,false) if v[0].0=="• "));
        let sql: Vec<_> = blocks
            .iter()
            .filter_map(|b| match b {
                Block::Code {
                    sql: true, text, ..
                } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(sql, ["SELECT 1;", "SELECT 2;"]);
        assert!(
            !parse("```sql\nSELECT 1;\u{202e}\n```")
                .iter()
                .any(|b| matches!(b, Block::Code { sql: true, .. }))
        );
    }

    #[test]
    fn sql_runs_from_the_chat_only_when_every_character_shows_as_it_runs() {
        for text in [
            "SELECT N'Año' AS año, N'é' AS e;",
            "SELECT N'東京' AS city;",
            "SELECT N'שלום' AS greeting, N'مرحبا' AS other;",
            "SELECT N'✅ 😀' AS mark;",
            "SELECT 1;\r\nSELECT 2;",
            "SELECT\t1;",
            // Up to three marks on a letter: Vietnamese, pointed Hebrew, Devanagari.
            "SELECT N'Vie\u{302}\u{323}t' AS v, N'שָׁלוֹם' AS h, N'क्षि' AS d;",
        ] {
            assert!(displayable(text), "{text:?}");
        }
        for text in [
            // Invisible marks that change the layout around them.
            "SELECT N'x' \u{200e}AS y;",
            "SELECT N'x' \u{200f}AS y;",
            "SELECT N'x' \u{61c}AS y;",
            "SELECT N'Us\u{200b}ers' AS y;",
            "SELECT 1 \u{2066}AS y\u{2069};",
            "SELECT 1 AS\u{feff} y;",
            // A SQL lexer ends a -- comment where the screen shows no new line.
            "SELECT 1 -- note\rDELETE FROM t;",
            "SELECT 1 -- note\u{2028}DELETE FROM t;",
            "SELECT 1 -- note\u{2029}DELETE FROM t;",
            // Glyphs whose width the dialog cannot bound.
            "SELECT N'\u{fdfd}' AS y;",
            "SELECT N'\u{2e3b}' AS y;",
            "SELECT N'\u{12000}' AS y;",
            "SELECT N'\u{e000}' AS y;",
            // Stacked or enclosing marks draw over the rows around them.
            "SELECT N'e\u{301}\u{302}\u{303}\u{304}' AS y;",
            "SELECT N'1\u{20dd}' AS y;",
            // Letters and spaces that draw nothing, or a space SQL Server
            // does not read as one.
            "SELECT 1 AS [a\u{3164}b];",
            "SELECT 1 AS [a\u{2800}b];",
            "SELECT 1 AS [a\u{34f}b];",
            "SELECT N'\u{2714}\u{fe0f}' AS y;",
            "SELECT 1\u{a0}AS y;",
            "SELECT 1\u{3000}AS y;",
            // Unassigned.
            "SELECT N'\u{378}' AS y;",
        ] {
            assert!(!displayable(text), "{text:?}");
        }
    }

    #[test]
    fn only_one_explicit_tool_request_can_open_review() {
        let requested = |s: &str| {
            Turn::new(
                3,
                "main".into(),
                ChatMessage {
                    role: "user".into(),
                    content: "How many?".into(),
                },
                s.into(),
                false,
            )
            .requested_query()
        };
        let fence = "```sql run\nSELECT COUNT(*) FROM Sales;\n```";
        assert_eq!(requested(fence), Some(BlockId { turn: 3, index: 0 }));
        assert_eq!(requested(&format!("{fence}\n{fence}")), None);
        assert_eq!(requested("```sql\nSELECT 1;\n```"), None);
        assert_eq!(requested("```sql run\nSELECT 1;"), None);
    }

    #[test]
    fn preview_is_bounded_and_excludes_errors_and_connection_metadata() {
        let mut r = Reply {
            database: "private".into(),
            sets: vec![sql_studio::db::Grid {
                columns: vec!["total".into(); 7],
                rows: vec![vec![Some("ñ".repeat(300)); 7]; 8],
                kinds: vec![],
                truncated: false,
            }],
            ..Default::default()
        };
        let p = Preview::new(&r);
        assert!(p.truncated);
        assert_eq!((p.columns.len(), p.rows.len(), p.rows[0].len()), (6, 5, 6));
        assert!(!serde_json::to_string(&p).unwrap().contains("private"));
        r.error = Some("private".into());
        let p = Preview::new(&r);
        assert!(p.rows.is_empty() && !serde_json::to_string(&p).unwrap().contains("private"));
    }
}
