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
                        && !text.chars().any(|c| {
                            (c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
                                || matches!(c, '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
                        });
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
