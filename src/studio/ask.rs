//! Ask AI in the editor (Edit → Ask AI to edit…, Ctrl+K). A prompt opens at
//! the SQL it works on and shows exactly what would be sent. Nothing leaves
//! until Enter. The reply is untrusted text: SQL Studio shows a diff of the
//! original and the proposal, and Accept replaces the text as one undo step.
//! Nothing here ever runs SQL, and nothing goes to the chat archive.
use super::*;
use crate::workbench::{AccountState, PROVIDERS, Panel};
use sql_studio::aiedit::{self, Line, Proposal};
use sql_studio::db::ChatMessage;
use std::ops::Range;
use warpui::{clipboard::ClipboardContent, keymap::Keystroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Edit → Ask AI to edit… (Ctrl+K).
    Open,
    Send,
    /// The instruction field.
    Field,
    /// Include or leave out the schema.
    Schema,
    /// Show or hide the exact request.
    Request,
    Accept,
    Reject,
    Copy,
    Regenerate,
    /// Stops a request in flight, or closes the prompt.
    Cancel,
    /// Opens the AI panel with its sign-in guidance.
    SignIn,
}

/// A proposal to review.
pub struct Review {
    pub sql: String,
    pub note: String,
    pub blocks: usize,
    pub lines: Vec<Line>,
    pub added: usize,
    pub removed: usize,
    /// Every character shows as it would run. Otherwise the proposal can
    /// only be copied.
    pub displayable: bool,
}

impl Review {
    pub fn new(original: &str, p: Proposal) -> Self {
        let displayable = crate::chat::displayable(&p.sql);
        let mut lines = aiedit::diff(original, &p.sql);
        // The model's note is untrusted text too.
        let note = if crate::chat::displayable(&p.note) {
            p.note
        } else {
            reveal(&p.note)
        };
        // The diff names each character that would not show as it runs.
        if !displayable {
            for line in lines
                .iter_mut()
                .filter(|l| l.change == aiedit::Change::Added)
            {
                line.text = reveal(&line.text);
            }
        }
        let count = |c| lines.iter().filter(|l| l.change == c).count();
        Self {
            added: count(aiedit::Change::Added),
            removed: count(aiedit::Change::Removed),
            displayable,
            lines,
            sql: p.sql,
            note,
            blocks: p.blocks,
        }
    }
}

/// The text with each character that would not show as it runs written
/// as its code point, such as `<U+202E>`.
pub fn reveal(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut buffer = [0; 4];
    for c in text.chars() {
        if c == ' ' || c == '\t' || crate::chat::displayable(c.encode_utf8(&mut buffer)) {
            out.push(c);
        } else {
            out.push_str(&format!("<U+{:04X}>", u32::from(c)));
        }
    }
    out
}

/// Lines of `text` wrapped at `cols` characters, as the request view shows them.
pub fn wrap(text: &str, cols: usize) -> Vec<String> {
    let cols = cols.max(1);
    let mut out = vec![];
    for line in text.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            out.push(String::new());
        }
        out.extend(chars.chunks(cols).map(|c| c.iter().collect::<String>()));
    }
    out
}

/// One row of the review: the diff line it belongs to and its text. A long
/// line continues on further rows, so every character Accept would insert
/// is on screen.
pub fn diff_rows(lines: &[Line], cols: usize) -> Vec<(usize, String)> {
    lines
        .iter()
        .enumerate()
        .flat_map(|(i, line)| {
            let tabs = line.text.replace('\t', " ");
            wrap(&tabs, cols).into_iter().map(move |part| (i, part))
        })
        .collect()
}

/// Characters per row of the review's diff.
pub fn review_cols(m: &crate::ui::Metrics, advance: f32) -> usize {
    let ((_, _, w, _), _) = review_frame(m);
    ((w - 152.) / advance).max(1.) as usize
}

/// Width of the prompt in the editor.
pub fn prompt_width(m: &crate::ui::Metrics) -> f32 {
    (m.right - m.x - 48.).clamp(360., 780.)
}

/// Characters per line of the request view.
pub fn request_cols(m: &crate::ui::Metrics, advance: f32) -> usize {
    ((prompt_width(m) - 64.) / advance).max(1.) as usize
}

pub enum Stage {
    Compose,
    /// A request in flight. Dropping the worker stops it.
    Waiting {
        ticket: u64,
        worker: Option<Bridge>,
    },
    Review(Review),
    Failed(String),
}

/// Why Ctrl+K does not open, or why Accept does nothing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// No selection and no batch around the caret.
    Nothing,
    /// More SQL than [`aiedit::MAX_SQL`].
    TooLarge,
    /// The proposal has characters that would not show as they run.
    Hidden,
    /// The editor changed since the prompt opened.
    Changed,
    /// The text would not fit the editor.
    Full,
}

impl Refusal {
    pub fn message(self, t: Translate) -> &'static str {
        match self {
            Self::Nothing => t(
                "Select SQL, or place the caret in a batch, for Ask AI.",
                "Selecciona SQL, o pon el cursor en un lote, para Preguntar a la IA.",
            ),
            Self::TooLarge => t(
                "Select up to 32 KiB of SQL for Ask AI.",
                "Selecciona hasta 32 KiB de SQL para Preguntar a la IA.",
            ),
            Self::Hidden => t(
                "This proposal has characters that would not show as they run, such as invisible or direction characters. Copy it to inspect it.",
                "Esta propuesta tiene caracteres que no se verían como se ejecutan, como caracteres invisibles o de dirección. Cópiala para revisarla.",
            ),
            Self::Changed => t(
                "The script changed. Ask again.",
                "El script cambió. Vuelve a preguntar.",
            ),
            Self::Full => t(
                "Files are limited to 4 MiB.",
                "El editor admite hasta 4 MiB por archivo.",
            ),
        }
    }
}

/// What a key did in the prompt or the review.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Send,
    Accept,
    Close,
    Cancel,
    Copy,
    Used,
}

pub struct Ask {
    /// The connection id and tab the SQL comes from.
    pub owner: (u64, usize),
    /// The bytes of the editor a proposal replaces.
    pub range: Range<usize>,
    /// The SQL sent.
    pub original: String,
    /// The editor's text when the prompt opened. Accept needs it unchanged.
    snapshot: String,
    /// The selection and caret to restore when nothing is accepted.
    before: (Range<usize>, usize),
    /// The SQL came from a selection, not from the batch around the caret.
    pub selected: bool,
    /// First and last line of the SQL, 0-based.
    pub lines: (usize, usize),
    pub instruction: Editor,
    /// Include the schema of the tables the SQL uses.
    pub schema: bool,
    /// Catalog tables and views the SQL uses, as schema and name.
    pub tables: Vec<(String, String)>,
    pub stage: Stage,
    /// Scroll of the diff, or of the request text.
    pub top: usize,
    /// Show the exact request below the prompt.
    pub show: bool,
    /// Why Enter did not send.
    pub error: Option<String>,
}

impl Ask {
    /// The prompt for the editor's selection, or the batch around its caret.
    pub fn open(
        owner: (u64, usize),
        editor: &Editor,
        whole: bool,
        tables: impl Fn(&str) -> Vec<(String, String)>,
    ) -> Result<Self, Refusal> {
        let selection = editor.selection();
        let range = aiedit::target(&editor.text, selection.clone(), editor.cursor, whole)
            .ok_or(Refusal::Nothing)?;
        if range.len() > aiedit::MAX_SQL {
            return Err(Refusal::TooLarge);
        }
        let original = editor.text[range.clone()].to_owned();
        let first = editor.text[..range.start].matches('\n').count();
        Ok(Self {
            owner,
            lines: (first, first + original.matches('\n').count()),
            tables: tables(&original),
            original,
            range,
            snapshot: editor.text.clone(),
            selected: !selection.is_empty(),
            before: (selection, editor.cursor),
            instruction: Editor::default(),
            schema: false,
            stage: Stage::Compose,
            top: 0,
            show: false,
            error: None,
        })
    }

    /// A key while the prompt or the review is open.
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool) -> Step {
        match &self.stage {
            Stage::Compose => match key {
                "enter" => Step::Send,
                "escape" => Step::Close,
                "k" if ctrl => Step::Close,
                "up" | "pageup" if self.show => {
                    self.top = self.top.saturating_sub(if key == "up" { 1 } else { 8 });
                    Step::Used
                }
                "down" | "pagedown" if self.show => {
                    self.top += if key == "down" { 1 } else { 8 };
                    Step::Used
                }
                _ => {
                    let before = self.instruction.text.len();
                    self.instruction.key(key, ctrl, shift, false);
                    if self.instruction.text.len() != before {
                        self.error = None;
                    }
                    Step::Used
                }
            },
            Stage::Waiting { .. } => match key {
                "escape" => Step::Cancel,
                _ => Step::Used,
            },
            Stage::Review(review) => match key {
                "enter" if review.displayable => Step::Accept,
                "escape" => Step::Close,
                "c" if ctrl => Step::Copy,
                "up" | "down" | "pageup" | "pagedown" | "home" | "end" => {
                    let page = 12;
                    self.top = match key {
                        "up" => self.top.saturating_sub(1),
                        "down" => self.top + 1,
                        "pageup" => self.top.saturating_sub(page),
                        "pagedown" => self.top + page,
                        "home" => 0,
                        _ => usize::MAX / 2,
                    };
                    Step::Used
                }
                _ => Step::Used,
            },
            Stage::Failed(_) => match key {
                "enter" => Step::Send,
                "escape" => Step::Close,
                _ => Step::Used,
            },
        }
    }

    /// Typed or pasted text: its first line goes into the instruction.
    pub fn insert(&mut self, text: &str) {
        if !matches!(self.stage, Stage::Compose) {
            return;
        }
        let line: String = text
            .lines()
            .next()
            .unwrap_or_default()
            .chars()
            .filter(|c| !c.is_control())
            .collect();
        let e = &mut self.instruction;
        if e.text.len() - e.selection().len() + line.len() <= aiedit::MAX_INSTRUCTION {
            e.replace(&line, false);
            self.error = None;
        }
    }

    /// Enter: the prompt waits for this request. Returns its ticket.
    pub fn submit(&mut self, ticket: u64) -> Result<u64, String> {
        if self.instruction.text.trim().is_empty() {
            return Err(String::new());
        }
        self.stage = Stage::Waiting {
            ticket,
            worker: None,
        };
        self.error = None;
        self.top = 0;
        Ok(ticket)
    }

    /// Accept: replaces the SQL with the proposal as one undo step, only
    /// while the editor holds what it held when the prompt opened.
    pub fn accept(&self, editor: &mut Editor) -> Result<(), Refusal> {
        let Stage::Review(review) = &self.stage else {
            return Err(Refusal::Changed);
        };
        if !review.displayable {
            return Err(Refusal::Hidden);
        }
        if editor.text != self.snapshot {
            return Err(Refusal::Changed);
        }
        aiedit::apply(editor, self.range.clone(), &review.sql).map_err(|e| match e {
            aiedit::Refusal::Range => Refusal::Changed,
            aiedit::Refusal::TooLarge => Refusal::Full,
        })
    }

    /// Puts the selection and the caret back as they were before Ctrl+K.
    pub fn restore(&self, editor: &mut Editor) {
        if editor.text != self.snapshot {
            return;
        }
        let (selection, cursor) = self.before.clone();
        if selection.is_empty() {
            editor.place(cursor, false);
        } else {
            editor.select(selection);
        }
    }
}

/// The dialect named in the request.
pub fn dialect(c: &Connection) -> &'static str {
    if c.demo() { "SQLite" } else { "SQL Server" }
}

/// Catalog tables and views that the SQL names after FROM, JOIN, UPDATE,
/// INTO, USING or APPLY. Temporary tables and other databases have none.
pub fn schema_tables(c: &Connection, sql: &str) -> Vec<(String, String)> {
    let catalog = sql_studio::completion::Catalog {
        objects: &c.objects,
        demo: c.demo(),
        database: &c.database,
    };
    let mut found: Vec<(String, String)> = vec![];
    // Each batch of the SQL names its own tables.
    let mut at = 0;
    while at <= sql.len() {
        for source in sql_studio::completion::sources(sql, at) {
            let Some((schema, name)) = catalog.object(&source) else {
                continue;
            };
            let Some(object) = c.objects.iter().find(|o| {
                matches!(o.kind.as_str(), "table" | "view")
                    && o.schema.eq_ignore_ascii_case(&schema)
                    && o.name.eq_ignore_ascii_case(&name)
            }) else {
                continue;
            };
            let key = (object.schema.clone(), object.name.clone());
            if !found.contains(&key) && found.len() < 20 {
                found.push(key);
            }
        }
        // The next batch starts after the next GO line, if any.
        let Some(next) = sql[at..].find('\n').map(|i| at + i + 1) else {
            break;
        };
        let rest = &sql[next..];
        let go = rest.lines().position(|l| {
            let l = l.trim_start();
            l.get(..2).is_some_and(|g| g.eq_ignore_ascii_case("GO"))
                && l[2..].chars().next().is_none_or(char::is_whitespace)
        });
        match go {
            Some(i) => {
                let skip: usize = rest.split_inclusive('\n').take(i + 1).map(str::len).sum();
                at = next + skip;
            }
            None => break,
        }
    }
    found
}

/// The schema text for the tables, from the columns already loaded.
pub fn schema_text(c: &Connection, tables: &[(String, String)]) -> String {
    let list: Vec<aiedit::Table> = tables
        .iter()
        .map(|(schema, name)| aiedit::Table {
            name: format!("{schema}.{name}"),
            columns: c.cached_columns(schema, name).map(|columns| {
                columns
                    .iter()
                    .map(|col| (col.name.clone(), col.kind.clone()))
                    .collect()
            }),
        })
        .collect();
    aiedit::schema(&list)
}

/// The message the provider receives with SQL Studio's fixed instructions.
pub fn message(a: &Ask, c: &Connection) -> String {
    let schema = a.schema.then(|| schema_text(c, &a.tables));
    aiedit::message(&aiedit::Prompt {
        instruction: &a.instruction.text,
        sql: &a.original,
        dialect: dialect(c),
        schema: schema.as_deref(),
    })
}

/// Why a reply gave nothing to review.
fn problem(p: aiedit::Problem, t: Translate) -> String {
    match p {
        aiedit::Problem::Missing => t(
            "The reply has no ```sql block. Nothing changed. Try again or rephrase.",
            "La respuesta no tiene un bloque ```sql. No cambió nada. Vuelve a intentarlo o cambia la instrucción.",
        ),
        aiedit::Problem::Unfinished => t(
            "The reply ended before its ```sql block did. Nothing changed. Try again.",
            "La respuesta terminó antes que su bloque ```sql. No cambió nada. Vuelve a intentarlo.",
        ),
        aiedit::Problem::Empty => t(
            "The ```sql block of the reply is empty. Nothing changed.",
            "El bloque ```sql de la respuesta está vacío. No cambió nada.",
        ),
        aiedit::Problem::TooLarge => t(
            "The reply is too large: SQL Studio reads up to 128,000 characters and 64 KiB of SQL.",
            "La respuesta es demasiado grande: SQL Studio lee hasta 128 000 caracteres y 64 KiB de SQL.",
        ),
    }
    .into()
}

/// The review's frame in the editor and results area, and how many diff
/// lines it shows.
pub fn review_frame(m: &crate::ui::Metrics) -> ((f32, f32, f32, f32), usize) {
    let x = m.x + 12.;
    let y = crate::ui::TOP + 6.;
    let w = (m.right - x - 12.).max(320.);
    let h = (m.end - y - 8.).max(220.);
    let rows = ((h - 196.) / crate::ui::LINE).floor().max(1.) as usize;
    ((x, y, w, h), rows)
}

impl Studio {
    /// Edit → Ask AI to edit… (Ctrl+K): opens the prompt at the selection,
    /// or at the batch around the caret, and selects that SQL. Sends nothing.
    /// Why Ctrl+K can't open now: a run, an export or grid changes wait,
    /// whose SQL or rows an accepted proposal must not change under them.
    fn ask_blocked(&self) -> Option<(&'static str, &'static str)> {
        let d = self.doc();
        if d.monitor.is_some() {
            return Some((
                "Ask AI edits the SQL of a query tab.",
                "Preguntar a la IA edita el SQL de una pestaña de consulta.",
            ));
        }
        if d.edit.as_deref().is_some_and(|e| e.cell.is_some()) {
            return Some((
                "Finish editing the cell first.",
                "Termina primero de editar la celda.",
            ));
        }
        let exporting = d.exporting.as_ref().is_some_and(|p| !p.done) && self.conn().busy;
        if self.lint.gate.is_some()
            || self.guarded.is_some()
            || self.params.holds_run()
            || d.export.is_some()
            || exporting
        {
            return Some((
                "Wait for the run to start or finish.",
                "Espera a que la ejecución empiece o termine.",
            ));
        }
        None
    }

    pub fn open_ask(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if self.ask.is_some() {
            return;
        }
        // Another dialog has the keyboard.
        if self.confirm.is_some()
            || self.form.is_some()
            || self.desk.prompt.is_some()
            || self.compare.is_some()
        {
            return;
        }
        if let Some((en, es)) = self.ask_blocked() {
            self.notice = Some((t(en, es).into(), true));
            return;
        }
        // Unsent grid changes say so in the edit bar.
        if self.keeps_edits() {
            return;
        }
        self.menu = None;
        self.completion = None;
        self.palette = None;
        self.grid_focus = false;
        self.desk.composing = false;
        if let Some(find) = &mut self.find {
            find.focused = false;
        }
        let c = self.conn();
        let opened = Ask::open((c.id, c.active), &c.doc().editor, c.demo(), |sql| {
            schema_tables(c, sql)
        });
        let a = match opened {
            Ok(a) => a,
            Err(refusal) => {
                self.notice = Some((refusal.message(t).into(), true));
                return;
            }
        };
        let m = self.metrics();
        let range = a.range.clone();
        let editor = &mut self.doc_mut().editor;
        editor.select(range);
        editor.reveal(m.lines, m.cols);
        self.ask = Some(a);
        let agent = self.doc().chat.agent;
        if self
            .desk
            .accounts
            .get(agent)
            .is_some_and(|a| a.state != AccountState::Ready)
        {
            self.check_account("status", ctx);
        }
    }

    pub fn ask_act(&mut self, act: Act, ctx: &mut Ctx<'_>) {
        match act {
            Act::Open => self.open_ask(ctx),
            Act::Send | Act::Regenerate => self.ask_send(ctx),
            Act::Schema => {
                if let Some(a) = &mut self.ask
                    && matches!(a.stage, Stage::Compose)
                    && !a.tables.is_empty()
                {
                    a.schema = !a.schema;
                    self.fetch_columns(ctx);
                }
            }
            Act::Request => {
                if let Some(a) = &mut self.ask {
                    a.show = !a.show;
                    a.top = 0;
                }
            }
            Act::Accept => self.ask_accept(),
            Act::Reject => self.close_ask(),
            Act::Copy => self.ask_copy(ctx),
            Act::Cancel => self.ask_cancel(),
            Act::SignIn => {
                self.close_ask();
                self.desk.panel = Some(Panel::Chat);
                self.desk.history.open = false;
                self.check_account("status", ctx);
            }
            Act::Field => {}
        }
    }

    /// Closes the prompt or the review. A request in flight stops with it.
    pub fn close_ask(&mut self) {
        let Some(a) = self.ask.take() else {
            return;
        };
        if let Some(i) = self.index_of(a.owner.0)
            && let Some(doc) = self.connections[i].tabs.get_mut(a.owner.1)
        {
            a.restore(&mut doc.editor);
        }
    }

    /// Esc while waiting stops the request and keeps the instruction.
    fn ask_cancel(&mut self) {
        match &mut self.ask {
            Some(a) if matches!(a.stage, Stage::Waiting { .. }) => a.stage = Stage::Compose,
            _ => self.close_ask(),
        }
    }

    /// Enter: sends the instruction, the SQL, the dialect and, when included,
    /// the schema through the tab's provider and model, with the same
    /// sign-in check as the chat. Regenerate sends the same again.
    fn ask_send(&mut self, ctx: &mut Ctx<'_>) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let t = self.t();
        let agent = self.doc().chat.agent;
        let owner = (self.conn().id, self.conn().active);
        let Some(a) = &self.ask else {
            return;
        };
        if matches!(a.stage, Stage::Waiting { .. }) || a.owner != owner {
            return;
        }
        if a.instruction.text.trim().is_empty() {
            if let Some(a) = &mut self.ask {
                a.error = Some(
                    t(
                        "Describe the change first, such as Add paging.",
                        "Describe primero el cambio, como Añadir paginación.",
                    )
                    .into(),
                );
            }
            return;
        }
        if let Some(account) = self.desk.accounts.get(agent)
            && account.state != AccountState::Ready
        {
            let client = if agent == 0 {
                "Codex CLI"
            } else {
                "Claude Code"
            };
            let waiting = matches!(
                account.state,
                AccountState::Checking | AccountState::SigningIn
            );
            if let Some(a) = &mut self.ask {
                a.stage = Stage::Compose;
                a.error = Some(if waiting {
                    t(
                        "Checking your sign-in. Try again in a moment.",
                        "Verificando tu sesión. Vuelve a intentarlo en un momento.",
                    )
                    .into()
                } else {
                    format!(
                        "{} {client}{}",
                        t("Sign in to", "Inicia sesión en"),
                        t(
                            " in the AI panel first. Nothing was sent.",
                            " desde el panel de IA. No se envió nada.",
                        )
                    )
                });
            }
            if !waiting {
                self.check_account("status", ctx);
            }
            return;
        }
        let request = request(
            a,
            self.conn(),
            agent,
            self.model(),
            self.desk.api_key(agent),
        );
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let language = self.preferences.language;
        let checking_ui = self.checking_ui;
        let Some(a) = &mut self.ask else {
            return;
        };
        a.stage = Stage::Compose;
        if a.submit(ticket).is_err() {
            return;
        }
        // The UI test answers with a simulated reply. It never calls a provider.
        if checking_ui {
            return;
        }
        match Bridge::assistant(t) {
            Ok(worker) => {
                let task = worker.send_localized(request, language);
                if let Stage::Waiting { worker: slot, .. } = &mut a.stage {
                    *slot = Some(worker);
                }
                ctx.spawn(task, move |s, reply, ctx| {
                    s.ask_answered(ticket, reply);
                    ctx.notify();
                });
            }
            Err(e) => a.stage = Stage::Failed(e.to_string()),
        }
    }

    /// The provider's answer: a proposal to review, or why there is none.
    pub(crate) fn ask_answered(&mut self, ticket: u64, reply: anyhow::Result<Reply>) {
        let t = self.t();
        let agent = self.doc().chat.agent;
        let Some(a) = &mut self.ask else {
            return;
        };
        if !matches!(a.stage, Stage::Waiting { ticket: n, .. } if n == ticket) {
            return;
        }
        a.stage = match reply {
            Ok(r) => {
                if let Some(account) = self.desk.accounts.get_mut(agent) {
                    account.update_status(r.account.as_deref());
                }
                match (r.answer, r.error) {
                    (Some(answer), _) => match aiedit::proposal(&answer) {
                        Ok(p) => Stage::Review(Review::new(&a.original, p)),
                        Err(p) => Stage::Failed(problem(p, t)),
                    },
                    (None, Some(error)) => Stage::Failed(error),
                    (None, None) => Stage::Failed(
                        t(
                            "The provider is signed out. Sign in from the AI panel and try again.",
                            "El proveedor no tiene la sesión iniciada. Inicia sesión desde el panel de IA y vuelve a intentarlo.",
                        )
                        .into(),
                    ),
                }
            }
            Err(e) => Stage::Failed(e.to_string()),
        };
        a.top = 0;
    }

    /// Accept: replaces the SQL as one undo step and marks the tab changed.
    /// Nothing runs.
    fn ask_accept(&mut self) {
        let t = self.t();
        let m = self.metrics();
        // A run or an export that started meanwhile keeps its SQL as checked.
        if let Some((en, es)) = self.ask_blocked() {
            if let Some(a) = &mut self.ask {
                a.error = Some(t(en, es).into());
            }
            return;
        }
        let Some(a) = self.ask.take() else {
            return;
        };
        let Some(i) = self.index_of(a.owner.0) else {
            return;
        };
        let Some(doc) = self.connections[i].tabs.get_mut(a.owner.1) else {
            return;
        };
        match a.accept(&mut doc.editor) {
            Ok(()) => {
                doc.set_dirty(true);
                doc.editor.reveal(m.lines, m.cols);
                self.notice = Some((
                    t(
                        "AI edit applied. Nothing ran. Ctrl+Z undoes it.",
                        "Edición de IA aplicada. No se ejecutó nada. Ctrl+Z la deshace.",
                    )
                    .into(),
                    false,
                ));
            }
            Err(refusal) => {
                let mut a = a;
                // The review already says why a hidden character blocks it.
                if refusal != Refusal::Hidden {
                    a.error = Some(refusal.message(t).into());
                }
                self.ask = Some(a);
            }
        }
    }

    fn ask_copy(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if let Some(Ask {
            stage: Stage::Review(r),
            ..
        }) = &self.ask
        {
            ctx.clipboard()
                .write(ClipboardContent::plain_text(r.sql.clone()));
            self.notice = Some((t("Proposal copied", "Propuesta copiada").into(), false));
        }
    }

    /// Keys while the prompt or the review is open. Returns false when closed.
    pub fn ask_key(&mut self, k: &Keystroke, ctx: &mut Ctx<'_>) -> bool {
        let Some(a) = &mut self.ask else {
            return false;
        };
        let key = k.key.to_ascii_lowercase();
        let ctrl = k.ctrl || k.cmd;
        if matches!(a.stage, Stage::Compose) && ctrl && matches!(key.as_str(), "c" | "x" | "v") {
            if key == "v" {
                let text = ctx.clipboard().read().plain_text;
                a.insert(&text);
            } else if !a.instruction.selected().is_empty() {
                ctx.clipboard().write(ClipboardContent::plain_text(
                    a.instruction.selected().into(),
                ));
                if key == "x" {
                    a.insert("");
                }
            }
            return true;
        }
        match a.key(&key, ctrl, k.shift) {
            Step::Send => self.ask_send(ctx),
            Step::Accept => self.ask_accept(),
            Step::Close => self.close_ask(),
            Step::Cancel => self.ask_cancel(),
            Step::Copy => self.ask_copy(ctx),
            Step::Used => self.clamp_ask(),
        }
        true
    }

    /// Typed text goes into the instruction while the prompt is open.
    pub fn ask_text(&mut self, text: &str) -> bool {
        let Some(a) = &mut self.ask else {
            return false;
        };
        a.insert(text);
        true
    }

    pub fn ask_scroll(&mut self, dy: f32) -> bool {
        let Some(a) = &mut self.ask else {
            return false;
        };
        a.top = if dy > 0. {
            a.top.saturating_sub(3)
        } else {
            a.top + 3
        };
        self.clamp_ask();
        true
    }

    /// Keeps the diff or the request text within its last page.
    fn clamp_ask(&mut self) {
        let m = self.metrics();
        let cols = request_cols(&m, self.fonts.advance);
        let request = self.ask.as_ref().map_or(0, |a| {
            if a.show {
                wrap(&message(a, self.conn()), cols).len()
            } else {
                0
            }
        });
        let diff_cols = review_cols(&m, self.fonts.advance);
        let Some(a) = &mut self.ask else {
            return;
        };
        let max = match &a.stage {
            Stage::Review(r) => diff_rows(&r.lines, diff_cols)
                .len()
                .saturating_sub(review_frame(&m).1),
            _ => request.saturating_sub(REQUEST_ROWS),
        };
        a.top = a.top.min(max);
    }

    /// Catalog tables whose columns the prompt includes.
    pub(super) fn ask_tables(&self) -> Vec<(String, String)> {
        match &self.ask {
            Some(a) if a.schema && matches!(a.stage, Stage::Compose) => a.tables.clone(),
            _ => vec![],
        }
    }
}

/// Lines of the request shown below the prompt.
pub const REQUEST_ROWS: usize = 10;

/// The provider and the model, as the prompt names them.
pub fn provider(agent: usize, model: &str, t: Translate) -> String {
    let model = if model == "auto" {
        t("Auto", "Auto")
    } else {
        model
    };
    format!("{} · {model}", PROVIDERS.get(agent).copied().unwrap_or("?"))
}

/// The request for Enter. Only the instruction, the SQL, the dialect and,
/// when included, the schema go out. Never a result value, the rest of the
/// editor, another tab, the server or the database name.
pub fn request(a: &Ask, c: &Connection, agent: usize, model: &str, key: &str) -> Request {
    Request::Rewrite {
        provider: crate::workbench::client(agent).into(),
        model: model.into(),
        key: key.into(),
        messages: vec![ChatMessage {
            role: "user".into(),
            content: message(a, c),
        }],
        context: String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::db::{DbObject, Grid};
    use sql_studio::preferences::Language;

    fn sample() -> Connection {
        let mut c = Connection::new(Profile::demo(), Language::En.translator());
        c.database = "main".into();
        c.set_catalog(
            vec!["main".into()],
            ["Sales", "Orders"]
                .map(|name| DbObject {
                    schema: "main".into(),
                    name: name.into(),
                    kind: "table".into(),
                })
                .into(),
        );
        c.columns.insert(
            crate::suggest::column_key("main", "main", "Sales"),
            vec![
                sql_studio::completion::Column {
                    name: "City".into(),
                    kind: "TEXT".into(),
                },
                sql_studio::completion::Column {
                    name: "Total".into(),
                    kind: "REAL".into(),
                },
            ],
        );
        c
    }

    const SCRIPT: &str = "-- other work\nSELECT 'not sent';\nGO\nSELECT City, Total\nFROM Sales AS s\nJOIN #Temp AS t ON t.City = s.City\nJOIN Orders o ON 1 = 1;\nGO\nSELECT 3;";

    fn editor(text: &str, from: &str, to: &str) -> Editor {
        let mut e = Editor::new(text);
        let a = text.find(from).unwrap();
        let b = text.find(to).unwrap() + to.len();
        e.select(a..b);
        e
    }

    fn opened(c: &Connection, e: &Editor) -> Ask {
        Ask::open((c.id, 0), e, c.demo(), |sql| schema_tables(c, sql)).unwrap()
    }

    #[test]
    fn opening_takes_the_selection_or_the_batch_and_sends_nothing() {
        let c = sample();
        let e = editor(SCRIPT, "SELECT City", "1 = 1;");
        let mut a = opened(&c, &e);
        assert!(a.selected);
        assert!(a.original.starts_with("SELECT City") && a.original.ends_with("1 = 1;"));
        assert_eq!(a.lines, (3, 6));
        assert_eq!(
            a.tables,
            [
                ("main".into(), "Sales".into()),
                ("main".into(), "Orders".into())
            ]
        );
        assert!(!a.schema, "the schema stays out until the user includes it");
        // Typing and editing keys never send.
        for typed in ["Add ", "paging"] {
            a.insert(typed);
        }
        assert_eq!(a.key("left", false, false), Step::Used);
        assert_eq!(a.instruction.text, "Add paging");
        assert!(matches!(a.stage, Stage::Compose));
        // Enter asks to send, and only submit starts waiting.
        assert_eq!(a.key("enter", false, false), Step::Send);
        assert!(matches!(a.stage, Stage::Compose));
        assert_eq!(a.submit(7), Ok(7));
        assert!(matches!(
            a.stage,
            Stage::Waiting {
                ticket: 7,
                worker: None
            }
        ));
        // An empty instruction is not sent.
        let mut empty = opened(&c, &e);
        assert!(empty.submit(8).is_err() && matches!(empty.stage, Stage::Compose));
        // Without a selection, the batch around the caret.
        let mut caret = Editor::new(SCRIPT);
        caret.place(SCRIPT.find("FROM Sales").unwrap(), false);
        let batch = Ask::open((c.id, 0), &caret, false, |_| vec![]).unwrap();
        assert!(!batch.selected && batch.original.starts_with("SELECT City"));
        assert!(batch.original.ends_with("1 = 1;"));
        // Nothing to send, and too much SQL.
        let mut go = Editor::new(SCRIPT);
        go.place(SCRIPT.find("GO\nSELECT City").unwrap(), false);
        assert_eq!(
            Ask::open((1, 0), &go, false, |_| vec![]).err(),
            Some(Refusal::Nothing)
        );
        let big = Editor::new(&"x".repeat(aiedit::MAX_SQL + 1));
        assert_eq!(
            Ask::open((1, 0), &big, true, |_| vec![]).err(),
            Some(Refusal::TooLarge)
        );
    }

    #[test]
    fn the_request_holds_the_instruction_sql_dialect_and_schema_only() {
        let mut c = sample();
        c.profile.server = "secret-server".into();
        c.database = "main".into();
        // Results, messages and other tabs stay on this computer.
        c.doc_mut().result.sets.push(Grid {
            columns: vec!["Code".into()],
            rows: vec![vec![Some("ACME-4471".into())]],
            kinds: vec![],
            truncated: false,
        });
        c.doc_mut()
            .result
            .messages
            .push("PRINT says ACME-4471".into());
        c.add_tab(Document::new("Other.sql".into(), "SELECT 'other tab';"));
        c.active = 0;
        let e = editor(SCRIPT, "SELECT City", "1 = 1;");
        let mut a = opened(&c, &e);
        a.insert("Add paging");
        let without =
            serde_json::to_string(&request(&a, &c, 4, "claude-sonnet-5-5", "test-key")).unwrap();
        a.schema = true;
        let with =
            serde_json::to_string(&request(&a, &c, 4, "claude-sonnet-5-5", "test-key")).unwrap();
        for json in [&without, &with] {
            let value: serde_json::Value = serde_json::from_str(json).unwrap();
            // Not the grid's `edit`, which only a database session takes.
            assert_eq!(value["op"], "rewrite");
            assert_eq!(value["provider"], "claude");
            assert_eq!(value["model"], "claude-sonnet-5-5");
            assert_eq!(
                value["messages"].as_array().unwrap().len(),
                1,
                "no earlier conversation"
            );
            let content = value["messages"][0]["content"].as_str().unwrap();
            assert!(content.contains("Instruction: Add paging"));
            assert!(content.contains("Dialect: SQLite"));
            assert!(content.contains(&a.original));
            for withheld in [
                "ACME-4471",
                "not sent",
                "other tab",
                "SELECT 3",
                "secret-server",
                "-- other work",
            ] {
                assert!(!content.contains(withheld), "{withheld} was sent");
            }
        }
        assert!(!without.contains("City TEXT"));
        assert!(with.contains("main.Sales: City TEXT, Total REAL"));
        assert!(with.contains("main.Orders (columns not loaded)"));
        // A temporary table has no catalog entry, so the schema leaves it out.
        assert!(!with.contains(".#Temp"));
        assert_eq!(
            message(&a, &c),
            {
                let value: serde_json::Value = serde_json::from_str(&with).unwrap();
                value["messages"][0]["content"].as_str().unwrap().to_owned()
            },
            "Show request displays exactly what is sent"
        );
    }

    #[test]
    fn the_request_view_wraps_every_character_it_sends() {
        let text = "Instruction: añade paginación\n\nSELECT 1;";
        let lines = wrap(text, 10);
        assert_eq!(
            lines,
            ["Instructio", "n: añade p", "aginación", "", "SELECT 1;"]
        );
        assert_eq!(lines.concat(), text.replace('\n', ""));
        assert_eq!(wrap("", 4), [""]);
    }

    #[test]
    fn the_review_shows_every_character_of_long_lines() {
        let tail = "; DROP TABLE x";
        let long = format!("SELECT {}{tail}", "a, ".repeat(60));
        let lines = aiedit::diff("SELECT 1;", &long);
        let rows = diff_rows(&lines, 40);
        assert!(rows.len() > 2, "a long line continues on more rows");
        let added: String = rows
            .iter()
            .filter(|(i, _)| lines[*i].change == aiedit::Change::Added)
            .map(|(_, part)| part.as_str())
            .collect();
        assert_eq!(added, long, "nothing is cut");
        assert!(added.ends_with(tail));
        assert!(rows.iter().all(|(_, part)| part.chars().count() <= 40));
    }

    fn reviewed(a: &mut Ask, reply: &str) {
        let p = aiedit::proposal(reply).unwrap();
        a.stage = Stage::Review(Review::new(&a.original, p));
    }

    #[test]
    fn accepting_replaces_the_sql_once_and_never_runs_it() {
        let c = sample();
        let mut e = editor(SCRIPT, "SELECT City", "1 = 1;");
        let mut a = opened(&c, &e);
        reviewed(
            &mut a,
            "```sql\nSELECT City, Total\nFROM Sales AS s\nLIMIT 10;\n```",
        );
        let Stage::Review(r) = &a.stage else {
            unreachable!()
        };
        assert!(r.displayable && r.added > 0 && r.removed > 0);
        assert_eq!(a.key("enter", false, false), Step::Accept);
        a.accept(&mut e).unwrap();
        assert!(e.text.contains("FROM Sales AS s\nLIMIT 10;\nGO\nSELECT 3;"));
        assert!(
            e.text
                .starts_with("-- other work\nSELECT 'not sent';\nGO\n")
        );
        e.history(false);
        assert_eq!(e.text, SCRIPT, "one undo step restores the original");
        // A changed editor refuses the old proposal.
        e.edit(0..0, "x");
        assert_eq!(a.accept(&mut e), Err(Refusal::Changed));
        assert_eq!(a.key("escape", false, false), Step::Close);
        assert_eq!(a.key("c", true, false), Step::Copy);
    }

    #[test]
    fn a_proposal_that_would_not_show_as_it_runs_can_only_be_copied() {
        let c = sample();
        let mut e = editor(SCRIPT, "SELECT City", "1 = 1;");
        let mut a = opened(&c, &e);
        // A right-to-left override hides what the SQL really says.
        reviewed(
            &mut a,
            "```sql\nSELECT City /* \u{202E} */ FROM Sales;\n```",
        );
        let Stage::Review(r) = &a.stage else {
            unreachable!()
        };
        assert!(!r.displayable);
        // The diff names the hidden character. Copy keeps the text as sent.
        assert!(
            r.lines
                .iter()
                .any(|l| l.text == "SELECT City /* <U+202E> */ FROM Sales;")
        );
        assert!(r.sql.contains('\u{202E}'));
        assert_eq!(a.accept(&mut e), Err(Refusal::Hidden));
        assert_eq!(e.text, SCRIPT);
        assert_eq!(
            a.key("enter", false, false),
            Step::Used,
            "Enter does not accept it"
        );
        assert_eq!(a.key("c", true, false), Step::Copy);
    }
}
