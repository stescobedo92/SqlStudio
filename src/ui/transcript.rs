use super::*;
use crate::chat::{Block, BlockId, Preview, Style};
use crate::workbench::PROVIDERS;
use sql_studio::editor::{Kind, Lexer};
use warpui::elements::Highlight;

pub(crate) enum Row {
    Author(String),
    Activity(u64, bool, usize),
    Step(&'static str, bool),
    Prose(String, Vec<Style>, bool),
    Space,
    Rule,
    Header(BlockId, String, bool),
    Code(String, Vec<Kind>),
    Result(String, bool),
    Value(String, bool),
}

fn prose(rows: &mut Vec<Row>, spans: &[(String, Style)], heading: bool, width: f32, fonts: Fonts) {
    let mut chars = Vec::new();
    for (span, style) in spans {
        for ch in span.chars() {
            let c = if ch.is_whitespace() && ch != '\n' {
                ' '
            } else {
                ch
            };
            let size = fonts.prose_widths.get(c as usize).copied().unwrap_or(14.);
            let factor = if heading {
                1.25
            } else if *style == Style::Strong {
                1.12
            } else {
                1.04
            };
            chars.push((c, *style, size * factor));
        }
    }
    let mut start = 0;
    while start < chars.len() {
        let (mut end, mut last, mut px) = (start, start, 0.);
        while end < chars.len() {
            let (c, _, w) = chars[end];
            if c == '\n' {
                break;
            }
            if c == ' ' {
                last = end
            }
            if px + w > width && end > start {
                if last > start {
                    end = last
                }
                break;
            }
            px += w;
            end += 1;
        }
        if end > start {
            let slice = &chars[start..end];
            rows.push(Row::Prose(
                slice.iter().map(|v| v.0).collect(),
                slice.iter().map(|v| v.1).collect(),
                heading,
            ));
        }
        start = end;
        if start < chars.len() && chars[start].0 == '\n' {
            start += 1;
        }
        while start < chars.len() && chars[start].0 == ' ' {
            start += 1;
        }
    }
}

// Columns a character takes in a code row. The monospace font covers ASCII,
// Latin-1, Latin Extended-A, modern Greek and basic Cyrillic. Other glyphs
// come from a fallback font, so they get two columns, or three outside the
// Basic Multilingual Plane, and a row never runs past its clip edge.
// chat::displayable keeps wider glyphs out of SQL that can run.
fn cells(c: char) -> usize {
    match c {
        ' '..='~' | '\u{a0}'..='\u{17f}' | '\u{386}'..='\u{3ce}' | '\u{400}'..='\u{45f}' => 1,
        '\u{0}'..='\u{ffff}' => 2,
        _ => 3,
    }
}

// Keeps a row in the order SQL Server reads it. Each row is its own bidi
// paragraph, so it starts with a left-to-right mark, and another one ends
// every right-to-left run. No neutral character or digit then sits between
// two right-to-left characters, where the bidi algorithm would reverse it.
fn in_order(chars: &[char], kinds: &[Kind]) -> (String, Vec<Kind>) {
    use unicode_bidi::{BidiClass, bidi_class};
    const MARK: char = '\u{200e}';
    let rtl = |c| matches!(bidi_class(c), BidiClass::R | BidiClass::AL | BidiClass::AN);
    if !chars.iter().copied().any(rtl) {
        return (chars.iter().collect(), kinds.to_vec());
    }
    let (mut text, mut tints) = (String::from(MARK), vec![Kind::Text]);
    let mut run = false;
    for (&c, &kind) in chars.iter().zip(kinds) {
        let class = bidi_class(c);
        let letter =
            matches!(class, BidiClass::R | BidiClass::AL) || (run && class == BidiClass::NSM);
        if run && !letter {
            text.push(MARK);
            tints.push(Kind::Text);
        }
        text.push(c);
        tints.push(kind);
        run = letter;
        // An Arabic digit acts as right-to-left on its neighbours. It stands alone.
        if class == BidiClass::AN {
            text.push(MARK);
            tints.push(Kind::Text);
        }
    }
    if run {
        text.push(MARK);
        tints.push(Kind::Text);
    }
    (text, tints)
}

fn code_rows(rows: &mut Vec<Row>, code: &str, sql: bool, cols: usize) {
    let mut lexer = Lexer::default();
    for line in code.lines() {
        let line = line.replace('\t', "    ");
        let chars: Vec<_> = line.chars().collect();
        let mut colors = vec![Kind::Text; chars.len()];
        if sql {
            lexer.scan(&line, |a, b, kind| colors[a..b].fill(kind));
        }
        if chars.is_empty() {
            rows.push(Row::Code(String::new(), vec![]));
        }
        let mut start = 0;
        while start < chars.len() {
            let (mut end, mut used) = (start, 0);
            while end < chars.len() && (end == start || used + cells(chars[end]) <= cols) {
                used += cells(chars[end]);
                end += 1;
            }
            let (text, tints) = in_order(&chars[start..end], &colors[start..end]);
            rows.push(Row::Code(text, tints));
            start = end;
        }
    }
}

fn result_rows(rows: &mut Vec<Row>, p: &Preview, db: &str, t: Translate, cols: usize) {
    let state = if p.error.is_some() {
        t("Failed", "Error")
    } else {
        t("Result", "Resultado")
    };
    rows.push(Row::Result(
        format!("{state}  ·  {db}  ·  {} ms", p.elapsed),
        p.error.is_some(),
    ));
    let mut line = |s: &str, emphasized: bool| {
        let s = s.replace(['\n', '\r', '\t'], " ");
        let chars: Vec<_> = s.chars().collect();
        for part in chars.chunks(cols) {
            rows.push(Row::Value(part.iter().collect(), emphasized));
        }
    };
    if let Some(error) = &p.error {
        line(error, false);
    } else if p.columns.is_empty() {
        line(
            &format!("{}  {}", t("Rows affected", "Filas afectadas"), p.affected),
            true,
        );
    } else if p.columns.len() == 1 && p.rows.len() == 1 && !p.truncated {
        line(
            &format!(
                "{}   {}",
                p.columns[0],
                p.rows[0][0].as_deref().unwrap_or("NULL")
            ),
            true,
        );
    } else {
        line(&p.columns.join("  ·  "), true);
        if p.rows.is_empty() {
            line(t("No rows", "Sin filas"), false);
        }
        for row in &p.rows {
            line(
                &row.iter()
                    .map(|v| v.as_deref().unwrap_or("NULL"))
                    .collect::<Vec<_>>()
                    .join("  ·  "),
                false,
            );
        }
        if p.truncated {
            line(
                t("Preview · See Results", "Vista previa · Ver resultados"),
                false,
            );
        }
    }
}

#[derive(Default)]
pub(crate) struct Transcript(std::cell::RefCell<Option<Layout>>);
struct Layout {
    width: u32,
    language: Language,
    rows: Vec<Row>,
    stable_len: usize,
    live_dirty: bool,
}
impl Transcript {
    pub(crate) fn clear_live(&mut self) {
        if let Some(layout) = self.0.get_mut() {
            layout.live_dirty = true;
        }
    }
    pub(crate) fn clear(&mut self) {
        *self.0.get_mut() = None;
    }
}

pub(crate) fn chat_lines(s: &Studio) -> std::cell::Ref<'_, [Row]> {
    let layout = &s.doc().chat.layout.0;
    let m = s.metrics();
    let width = (m.w - m.right).to_bits();
    let language = s.preferences.language;
    if !layout
        .borrow()
        .as_ref()
        .is_some_and(|l| l.width == width && l.language == language)
    {
        let mut rows = Vec::new();
        layout_rows(s, &mut rows, &s.doc().chat.turns);
        layout.replace(Some(Layout {
            width,
            language,
            stable_len: rows.len(),
            rows,
            live_dirty: true,
        }));
    }
    if layout.borrow().as_ref().is_some_and(|l| l.live_dirty) {
        let mut cache = layout.borrow_mut();
        let l = cache.as_mut().unwrap();
        l.rows.truncate(l.stable_len);
        if let Some(live) = &s.doc().chat.live {
            if !l.rows.is_empty() {
                l.rows.push(Row::Space);
            }
            layout_rows(s, &mut l.rows, std::slice::from_ref(&live.turn));
        }
        l.live_dirty = false;
    }
    std::cell::Ref::map(layout.borrow(), |l| l.as_ref().unwrap().rows.as_slice())
}

fn layout_rows(s: &Studio, rows: &mut Vec<Row>, turns: &[crate::chat::Turn]) {
    let chat = &s.doc().chat;
    let m = s.metrics();
    let w = (m.w - m.right - 42.).max(120.);
    let cols = ((w - 20.) / (s.fonts.advance * 13.5 / CODE_SIZE)).max(10.) as usize;
    let t = s.t();
    for turn in turns {
        if !turn.followup {
            rows.push(Row::Author(t("You", "Tú").into()));
            prose(
                rows,
                &[(turn.question.content.clone(), Style::Body)],
                false,
                w,
                s.fonts,
            );
            rows.push(Row::Space);
        }
        let provider = PROVIDERS[chat.agent];
        rows.push(Row::Author(if turn.model.is_empty() {
            provider.into()
        } else {
            format!("{} · {}", provider, turn.model)
        }));
        if turn.id == 0
            && let Some(live) = &chat.live
        {
            rows.push(Row::Activity(0, live.show_steps(), turn.steps.len()));
            if live.show_steps() {
                if turn.steps.is_empty() {
                    rows.extend(live.steps(t).map(|name| Row::Step(name, true)));
                } else {
                    task_steps(rows, turn, s, w, cols);
                }
                rows.push(Row::Step(live.label(t), false));
            }
        } else if !turn.steps.is_empty() {
            rows.push(Row::Activity(turn.id, turn.expanded, turn.steps.len()));
            if turn.expanded {
                task_steps(rows, turn, s, w, cols);
            }
        }
        for (index, block) in turn.blocks.iter().enumerate() {
            match block {
                Block::Prose(spans, head) => prose(rows, spans, *head, w, s.fonts),
                Block::Rule => rows.push(Row::Rule),
                Block::Code {
                    language,
                    text,
                    sql,
                    ..
                } => {
                    let id = BlockId {
                        turn: turn.id,
                        index,
                    };
                    rows.push(Row::Header(
                        id,
                        if language.is_empty() {
                            t("Code", "Código").into()
                        } else {
                            language
                                .chars()
                                .take(15)
                                .collect::<String>()
                                .to_ascii_uppercase()
                        },
                        *sql,
                    ));
                    code_rows(rows, text, *sql, cols);
                }
            }
            if !matches!(block, Block::Prose(_, true)) {
                rows.push(Row::Space);
            }
        }
        for (index, preview) in turn.results.iter().enumerate() {
            let label = if turn.results.len() > 1 {
                format!("{} · #{}", turn.database, index + 1)
            } else {
                turn.database.clone()
            };
            result_rows(rows, preview, &label, t, cols);
            rows.push(Row::Space);
        }
        if let Some(exec) = &chat.execution
            && exec.id.turn == turn.id
            && let Some(p) = &exec.result
        {
            result_rows(rows, p, &exec.database, t, cols);
            rows.push(Row::Space);
        }
    }
    if matches!(rows.last(), Some(Row::Space)) {
        rows.pop();
    }
}

fn task_steps(rows: &mut Vec<Row>, turn: &crate::chat::Turn, s: &Studio, w: f32, cols: usize) {
    for step in &turn.steps {
        let title = crate::workbench::Live::stage(&step.phase, s.t());
        let detail = step.text.as_deref().unwrap_or_default();
        if step.phase == "query" {
            rows.push(Row::Step(title, true));
            code_rows(rows, detail, true, cols);
        } else {
            let style = if matches!(
                step.phase.as_str(),
                "retry" | "blocked" | "resume" | "incomplete"
            ) {
                Style::Emphasis
            } else {
                Style::Body
            };
            prose(
                rows,
                &[
                    (format!("› {title}  "), Style::Strong),
                    (detail.replace(['\n', '\r', '\t'], " "), style),
                ],
                false,
                w,
                s.fonts,
            );
        }
    }
}

fn review_layout(s: &Studio, id: BlockId) -> (Area, usize, Vec<Row>) {
    let m = s.metrics();
    let w = (m.w - 40.).min(700.);
    let cols = ((w - 80.) / (s.fonts.advance * 13.5 / CODE_SIZE)).max(8.) as usize;
    let mut rows = vec![];
    if let Some((text, true)) = s.doc().chat.code(id) {
        code_rows(&mut rows, text, true, cols);
    }
    let count = rows
        .len()
        .clamp(3, ((m.h - 282.) / 22.).clamp(3., 17.) as usize);
    let h = 242. + count as f32 * 22.;
    let a = r(((m.w - w) * 0.5).round(), ((m.h - h) * 0.5).round(), w, h);
    (a, count, rows)
}
pub(crate) fn approval_scroll(s: &Studio, id: BlockId) -> usize {
    let (_, page, rows) = review_layout(s, id);
    rows.len().saturating_sub(page)
}

impl Canvas<'_> {
    fn transcript_line(&mut self, a: Area, row: &Row, s: &Studio) {
        let t = s.t();
        let chat = &s.doc().chat;
        let Area { x, y, w, .. } = a;
        match row {
            Row::Space => (),
            Row::Rule => self.rect(r(x, y + 9., w, 1.), EDGE),
            Row::Author(name) => self.text(a, name, BLUE, 13., true),
            Row::Activity(id, expanded, count) => {
                let toggle = Cmd::Tool(if *id == 0 {
                    Tool::Steps
                } else {
                    Tool::Trace(*id)
                });
                let heading = t("Activity", "Actividad");
                if self.hot(toggle) {
                    self.round(a, FAINT, 4.);
                }
                self.icon(
                    x + 1.,
                    y + 4.,
                    if *expanded {
                        "chevron-down.svg"
                    } else {
                        "chevron-right.svg"
                    },
                    DIM,
                    14.,
                );
                self.text(
                    r(x + 21., y + 1., w - 24., 20.),
                    if *count > 0 {
                        format!("{heading} · {count}")
                    } else {
                        heading.to_owned()
                    },
                    DIM,
                    13.,
                    true,
                );
                self.hit(a, toggle);
            }
            Row::Step(label, completed) => {
                self.icon(
                    x + 20.,
                    y + 4.,
                    if *completed {
                        "check.svg"
                    } else {
                        "activity.svg"
                    },
                    if *completed { GREEN } else { BLUE },
                    14.,
                );
                self.text(
                    r(x + 42., y + 1., w - 45., 20.),
                    *label,
                    if *completed { DIM } else { BLUE },
                    13.,
                    !completed,
                );
            }
            Row::Prose(text, styles, head) => {
                let mut view =
                    Text::new(text.clone(), self.fonts.ui, if *head { 16. } else { 14. })
                        .soft_wrap(false)
                        .with_color(INK.color(self.theme));
                if *head {
                    view = view.with_style(Properties::default().weight(Weight::Semibold));
                }
                for style in [Style::Inline, Style::Strong, Style::Link, Style::Emphasis] {
                    let indices = styles
                        .iter()
                        .enumerate()
                        .filter_map(|(i, v)| (*v == style).then_some(i))
                        .collect::<Vec<_>>();
                    if indices.is_empty() {
                        continue;
                    }
                    let highlight = match style {
                        Style::Strong => Highlight::new()
                            .with_properties(Properties::default().weight(Weight::Bold))
                            .with_foreground_color(INK.color(self.theme)),
                        Style::Inline => {
                            Highlight::new().with_foreground_color(FUNCTION.color(self.theme))
                        }
                        Style::Emphasis => Highlight::new()
                            .with_foreground_color(DIM.color(self.theme))
                            .with_properties(Properties::default().weight(Weight::Semibold)),
                        _ => Highlight::new().with_foreground_color(BLUE.color(self.theme)),
                    };
                    view = view.with_single_highlight(highlight, indices);
                }
                self.part(a, view.finish());
            }
            Row::Header(id, lang, sql) => {
                self.rect(a, GRID_HEADER);
                self.text(r(x + 9., y + 1., w - 155., 20.), lang, DIM, 12., true);
                if id.turn == 0 {
                    return;
                }
                self.tool(
                    r(x + w - 30., y, 28., 22.),
                    "copy.svg",
                    "",
                    Cmd::Tool(Tool::CopyBlock(*id)),
                    DIM,
                );
                if *sql {
                    self.tool(
                        r(x + w - 61., y, 28., 22.),
                        "file-plus.svg",
                        "",
                        Cmd::Tool(Tool::InsertBlock(*id)),
                        BLUE,
                    );
                    let enabled = !s.conn().busy && chat.pending.is_none();
                    self.tool(
                        r(x + w - 157., y, 96., 22.),
                        "play.svg",
                        t("Run", "Ejecutar"),
                        if enabled {
                            Cmd::Tool(Tool::RunBlock(*id))
                        } else {
                            Cmd::Nothing
                        },
                        if enabled { GREEN } else { GRAY },
                    );
                }
            }
            Row::Code(text, colors) => {
                self.rect(a, GUTTER);
                let mut view = Text::new(text.clone(), self.fonts.mono, 13.5)
                    .soft_wrap(false)
                    .with_color(INK.color(self.theme));
                for (kind, tone) in [
                    (Kind::Keyword, KEYWORD),
                    (Kind::Number, NUMBER),
                    (Kind::Function, FUNCTION),
                    (Kind::Comment, COMMENT),
                    (Kind::String, LITERAL),
                ] {
                    let indices = colors
                        .iter()
                        .enumerate()
                        .filter_map(|(i, v)| (*v == kind).then_some(i))
                        .collect::<Vec<_>>();
                    if !indices.is_empty() {
                        view = view.with_single_highlight(
                            Highlight::new().with_foreground_color(tone.color(self.theme)),
                            indices,
                        );
                    }
                }
                self.part(r(x + 10., y + 1., w - 14., 21.), view.finish());
            }
            Row::Result(label, error) => {
                self.rect(a, GRID_HEADER);
                self.text(
                    r(x + 9., y + 1., w - 15., 20.),
                    label,
                    if *error { RED } else { GREEN },
                    13.,
                    true,
                );
            }
            Row::Value(text, bold) => {
                self.rect(a, SURFACE);
                let mut value = Text::new(text.clone(), self.fonts.mono, 13.5)
                    .soft_wrap(false)
                    .with_color(INK.color(self.theme));
                if *bold {
                    value = value.with_style(Properties::default().weight(Weight::Semibold));
                }
                self.part(r(x + 9., y + 1., w - 12., 21.), value.finish());
            }
        }
    }

    pub(super) fn chat_body(&mut self, s: &Studio, x: f32, w: f32) {
        let t = s.t();
        let m = self.m;
        let chat = &s.doc().chat;
        let y = TOP + 115.;
        let connected = s.conn().driver.is_some();
        for (ask, left, width, title) in [
            (true, 0., 74., t("Ask", "Preguntar")),
            (false, 76., 66., t("Agent", "Agente")),
        ] {
            let a = r(x + left, y, width, 26.);
            let active = chat.ask_only == ask;
            self.round(a, if active { PALE } else { FAINT }, 4.);
            self.text(
                r(a.x + 7., y + 3., width - 10., 20.),
                title,
                if active { BLUE } else { DIM },
                13.,
                active,
            );
            self.hit(a, Cmd::Tool(Tool::Mode(ask)));
        }
        let db = r(x + 148., y, w - 148., 26.);
        if connected {
            self.icon(db.x + 2., y + 5., "database.svg", GREEN, 15.);
            self.text(
                r(db.x + 22., y + 3., db.w - 22., 20.),
                &s.conn().database,
                DIM,
                13.,
                false,
            );
        } else {
            self.tool(
                db,
                "plug.svg",
                t("Connect", "Conectar"),
                Cmd::Tool(Tool::ConnectDatabase),
                BLUE,
            );
        }
        self.rect(r(x, y + 34., w, 1.), EDGE);
        let rows = chat_lines(s);
        let count = m.chat_rows();
        if rows.is_empty() {
            let y = TOP + 164. + ((m.end - TOP - 460.) / 2.).max(0.);
            self.icon(x, y, "sparkles.svg", BLUE, 25.);
            self.text(
                r(x, y + 35., w, 26.),
                if chat.ask_only {
                    t("Ask about your SQL", "Pregunta sobre tu SQL")
                } else {
                    t("Query with your agent", "Consulta con tu agente")
                },
                INK,
                18.,
                true,
            );
            self.label(
                x,
                y + 70.,
                w,
                t(
                    "Attach a tab or name a table.",
                    "Adjunta la pestaña o indica una tabla.",
                ),
                DIM,
            );
            self.label(
                x,
                y + 94.,
                w,
                if chat.ask_only {
                    t(
                        "Check the schema before writing SQL.",
                        "Consulta el esquema antes del SQL.",
                    )
                } else {
                    t(
                        "Approve reads once per task.",
                        "Autoriza lecturas por tarea.",
                    )
                },
                DIM,
            );
        } else {
            let start = rows.len().saturating_sub(count + chat.scroll);
            for (i, row) in rows.iter().skip(start).take(count).enumerate() {
                self.transcript_line(r(x, TOP + 157. + i as f32 * 22., w - 6., 22.), row, s);
            }
            self.scroller(
                m.w - 7.,
                TOP + 157.,
                count as f32 * 22.,
                start,
                count,
                rows.len(),
            );
        }
    }

    pub(super) fn task_permission(&mut self, s: &Studio) {
        let t = s.t();
        let a = &s.desk.approval;
        let width = 556_f32.min(self.m.w - 30.);
        let x = (self.m.w - width) / 2.;
        let y = (self.m.h - 376.) / 2.;
        let left = x + 22.;
        let inner = width - 44.;
        self.panel(r(x, y, width, 376.));
        self.icon(left, y + 20., "sparkles.svg", BLUE, 20.);
        self.text(
            r(left + 32., y + 16., inner - 32., 28.),
            t("Allow this task?", "¿Autorizar esta tarea?"),
            INK,
            18.,
            true,
        );
        let server = if s.conn().demo() {
            "SQLite"
        } else {
            &s.conn().profile.server
        };
        self.text(
            r(left, y + 52., inner, 20.),
            format!("{}  ·  {server}", a.database),
            INK,
            14.,
            true,
        );
        self.text(
            r(left, y + 77., inner, 20.),
            format!(
                "{}  ·  {}  ·  {}",
                PROVIDERS[s.doc().chat.agent],
                s.model(),
                s.doc().tab_label()
            ),
            DIM,
            13.,
            false,
        );
        for (offset, reads, title, description) in [
            (
                111.,
                false,
                t("Ask · inspect schema", "Preguntar · consultar esquema"),
                t(
                    "Find tables and keys. Check SQL without retrieving rows.",
                    "Busca tablas y claves. Valida SQL sin consultar filas.",
                ),
            ),
            (
                174.,
                true,
                t(
                    "Agent · allow read-only queries",
                    "Agente · permitir consultas de solo lectura",
                ),
                t(
                    "Inspect schema and run up to eight verified SELECTs.",
                    "Consulta el esquema y ejecuta hasta ocho SELECT verificados.",
                ),
            ),
        ] {
            let area = r(left, y + offset, inner, 55.);
            let selected = a.reads == reads;
            self.round(area, if selected { PALE } else { FAINT }, 5.);
            self.round(
                r(left + 12., area.y + 13., 14., 14.),
                if selected { PRIMARY } else { INPUT_BORDER },
                7.,
            );
            self.round(r(left + 14., area.y + 15., 10., 10.), SURFACE, 5.);
            if selected {
                self.round(r(left + 16., area.y + 17., 6., 6.), PRIMARY, 3.);
            }
            self.text(
                r(left + 36., area.y + 6., inner - 43., 20.),
                title,
                if selected { BLUE } else { INK },
                14.,
                true,
            );
            self.text(
                r(left + 36., area.y + 28., inner - 43., 20.),
                description,
                DIM,
                13.,
                false,
            );
            self.hit(area, Cmd::Tool(Tool::TaskMode(reads)));
        }
        let cy = y + 241.;
        if a.reads {
            self.round(
                r(left, cy + 2., 15., 15.),
                if a.share { PRIMARY } else { BORDER },
                3.,
            );
            if a.share {
                self.icon(left + 1., cy + 3., "check.svg", WHITE, 13.);
            } else {
                self.round(r(left + 1., cy + 3., 13., 13.), SURFACE, 2.);
            }
            self.text(
                r(left + 23., cy, inner - 23., 20.),
                if s.doc().chat.plan.is_some() {
                    t(
                        "Share 5 rows × 6 columns per result, plan row counts and parameters",
                        "Enviar 5 filas × 6 columnas por resultado, conteos y parámetros del plan",
                    )
                } else {
                    t(
                        "Share up to 5 rows × 6 columns per result for analysis",
                        "Enviar hasta 5 filas × 6 columnas por resultado para análisis",
                    )
                },
                INK,
                13.,
                false,
            );
            self.hit(r(left, cy - 2., inner, 25.), Cmd::Tool(Tool::SharePreview));
        }
        self.text(
            r(left, y + 269., inner, 20.),
            t(
                "Without sharing, the model sees schema, diagnostics and rough counts.",
                "Sin compartir, el modelo ve esquema, diagnósticos y conteos aproximados.",
            ),
            DIM,
            13.,
            false,
        );
        self.text(
            r(left, y + 291., inner, 20.),
            t(
                "Up to 12 model calls in 10 min. Changes need separate approval.",
                "Hasta 12 llamadas en 10 min. Los cambios requieren otro permiso.",
            ),
            DIM,
            13.,
            false,
        );
        self.button(
            r(x + width - 312., y + 325., 106., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.button(
            r(x + width - 194., y + 325., 172., 34.),
            if a.reads {
                t("Allow reads", "Permitir lecturas")
            } else {
                t("Use schema", "Usar esquema")
            },
            Cmd::Confirm,
            true,
        );
    }

    pub(super) fn review_sql(&mut self, s: &Studio, id: BlockId) {
        let t = s.t();
        let (a, count, lines) = review_layout(s, id);
        let Area { x, y, w, h } = a;
        let approval = &s.desk.approval;
        let chat = &s.doc().chat;
        let provider = PROVIDERS[chat.agent];
        self.panel(a);
        self.icon(x + 20., y + 18., "database.svg", BLUE, 21.);
        self.text(
            r(x + 51., y + 14., w - 70., 27.),
            t("Allow this query?", "¿Autorizar esta consulta?"),
            INK,
            18.,
            true,
        );
        let target = format!(
            "{}  ·  {}",
            approval.database,
            if s.conn().demo() {
                "SQLite"
            } else {
                &s.conn().profile.server
            }
        );
        self.label(x + 20., y + 50., w - 40., target, DIM);
        let left = x + 20.;
        let top = y + 82.;
        let first = approval.top.min(lines.len().saturating_sub(count));
        self.rect(r(left, top, w - 40., count as f32 * 22.), GUTTER);
        for (i, row) in lines.iter().skip(first).take(count).enumerate() {
            self.transcript_line(r(left, top + i as f32 * 22., w - 50., 22.), row, s);
        }
        self.scroller(
            x + w - 27.,
            top,
            count as f32 * 22.,
            first,
            count,
            lines.len(),
        );
        let bottom = y + h;
        let mode = if approval.write {
            t("Read and write", "Lectura y escritura")
        } else {
            t("Read only", "Solo lectura")
        };
        self.text(
            r(left, bottom - 145., w - 40., 20.),
            format!("{provider}  ·  {mode}"),
            if approval.write { RED } else { BLUE },
            14.,
            true,
        );
        if !chat.ask_only {
            for (dy, on, tool, label) in [
                (
                    117.,
                    approval.write,
                    Tool::AllowWrite,
                    t(
                        "Allow changes for this block only",
                        "Permitir cambios solo en este bloque",
                    )
                    .to_string(),
                ),
                (
                    89.,
                    approval.share,
                    Tool::SharePreview,
                    format!(
                        "{} {provider} {}",
                        t("Send", "Enviar a"),
                        t(
                            "up to 5 rows and 6 columns for an answer",
                            "hasta 5 filas y 6 columnas para responder"
                        )
                    ),
                ),
            ] {
                let cy = bottom - dy;
                self.round(
                    r(left, cy + 3., 15., 15.),
                    if on { PRIMARY } else { BORDER },
                    3.,
                );
                if on {
                    self.icon(left + 1., cy + 4., "check.svg", WHITE, 13.);
                } else {
                    self.round(r(left + 1., cy + 4., 13., 13.), SURFACE, 2.);
                }
                self.label(left + 24., cy, w - 65., label, INK);
                self.hit(r(left, cy - 2., w - 40., 24.), Cmd::Tool(tool));
            }
        } else {
            self.label(
                left,
                bottom - 113.,
                w - 40.,
                t(
                    "Results stay in SQL Studio in Ask mode.",
                    "En modo Preguntar los resultados se quedan en SQL Studio.",
                ),
                DIM,
            );
        }
        self.button(
            r(x + w - 282., bottom - 51., 112., 34.),
            t("Dismiss", "Descartar"),
            Cmd::Dismiss,
            false,
        );
        // The query runs only after its last row has been on screen.
        let reviewed = approval.reviewed(lines.len().saturating_sub(count));
        if !reviewed {
            self.label(
                left,
                bottom - 44.,
                w - 322.,
                t("Scroll to the end to allow.", "Desplázate hasta el final."),
                DIM,
            );
        }
        self.button(
            r(x + w - 157., bottom - 51., 137., 34.),
            t("Allow once", "Permitir una vez"),
            if reviewed { Cmd::Confirm } else { Cmd::Nothing },
            reviewed,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use unicode_bidi::{BidiClass, BidiInfo, bidi_class};

    fn code(text: &str, cols: usize) -> Vec<String> {
        let mut rows = vec![];
        code_rows(&mut rows, text, true, cols);
        rows.into_iter()
            .filter_map(|row| match row {
                Row::Code(text, tints) => {
                    assert_eq!(text.chars().count(), tints.len());
                    Some(text)
                }
                _ => None,
            })
            .collect()
    }

    #[test]
    fn a_code_row_never_holds_more_columns_than_it_has() {
        // A CJK glyph takes two monospace columns.
        let line = "SELECT N'東京東京東京東京東京東京東京東京' AS x; DELETE FROM t;";
        let width = |c: char| if c.is_ascii() { 1 } else { 2 };
        let rows = code(line, 20);
        for row in &rows {
            let used: usize = row.chars().filter(|&c| c != '\u{200e}').map(width).sum();
            assert!(used <= 20, "{row:?} takes {used} columns");
        }
        assert_eq!(rows.concat().replace('\u{200e}', ""), line);
    }

    #[test]
    fn right_to_left_text_keeps_the_order_it_runs() {
        // Left alone, the characters between two Hebrew letters render
        // reversed, and ", שכר = 0" seems to sit inside the string.
        let line = "UPDATE t SET x = N'א', שכר = 0, y = ١א + 2 --'ב";
        for cols in [80, 12] {
            let rows = code(line, cols);
            assert_eq!(rows.concat().replace('\u{200e}', ""), line);
            for row in rows {
                let info = BidiInfo::new(&row, None);
                let para = &info.paragraphs[0];
                let shown = info.reorder_line(para, para.range.clone());
                // On screen, only a run of right-to-left letters reads backwards.
                let (mut expected, mut letters) = (String::new(), String::new());
                for c in row.chars() {
                    let class = bidi_class(c);
                    if matches!(class, BidiClass::R | BidiClass::AL)
                        || (!letters.is_empty() && class == BidiClass::NSM)
                    {
                        letters.push(c);
                    } else {
                        expected.extend(letters.chars().rev());
                        letters.clear();
                        expected.push(c);
                    }
                }
                expected.extend(letters.chars().rev());
                assert_eq!(shown, expected, "{row:?}");
            }
        }
    }
}
