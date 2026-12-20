//! The query parameters dialog. Before an editor run, the `@variables` that
//! the script uses but never declares get a type and a value here. **Run**
//! continues on the normal path, with the Production guard, the query history
//! and the transaction probe, and the values travel beside the SQL as real
//! parameters of the batches that use them. **Cancel** runs nothing. Values
//! are remembered for the tab until SQL Studio closes, never saved.
use super::*;
use sql_studio::editor::Batch;
use sql_studio::history::queries::Entry;
use sql_studio::params::{self, Invalid, Kind, Parameter, Variable};
use std::collections::HashMap;
use warpui::{clipboard::ClipboardContent, keymap::Keystroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    /// Focuses a field of a row: 0 the type, 1 the value.
    Field(usize, usize),
    /// Turns NULL on or off for a row.
    Null(usize),
    /// Opens or closes the type list of a row.
    Types(usize),
    /// Chooses an entry of the open type list.
    Pick(usize),
    Run,
    Cancel,
}

/// A type and a value given in a tab, until SQL Studio closes.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Remembered {
    pub kind: String,
    pub value: String,
    pub null: bool,
}

/// Where a remembered value is kept: SQL Server compares variable names
/// without case, SQLite binds them exactly.
pub fn key(name: &str, demo: bool) -> String {
    if demo {
        name.to_owned()
    } else {
        name.to_lowercase()
    }
}

pub struct Row {
    pub name: String,
    pub kind: Editor,
    pub value: Editor,
    pub null: bool,
    /// Where the suggested type comes from, such as `o.OrderDate`.
    pub hint: Option<String>,
    pub batches: Vec<usize>,
    /// The type came from the user, so a late column lookup leaves it alone.
    pub chosen: bool,
    /// A column the variable is compared with, to look up: schema, table, column.
    pub column: Option<(Option<String>, String, String)>,
}

/// The values of one run. They go with exactly these batches of this tab.
pub struct Bound {
    tab: usize,
    texts: Vec<String>,
    parameters: Vec<Parameter>,
}

impl Bound {
    pub fn new(tab: usize, batches: &[Batch], parameters: Vec<Parameter>) -> Self {
        Self {
            tab,
            texts: batches.iter().map(|b| b.text.clone()).collect(),
            parameters,
        }
    }
}

impl Connection {
    /// The parameters for a request. Only the editor run that the dialog
    /// confirmed gets them: the same tab and exactly the same batches, which
    /// the run gate and the Production guard hand over unchanged. Any other
    /// query drops them.
    pub(crate) fn bound_for(&mut self, tab: usize, request: &Request) -> Vec<Parameter> {
        let Request::Query { batches } = request else {
            return vec![];
        };
        match self.bound.take() {
            Some(b)
                if b.tab == tab
                    && b.texts.len() == batches.len()
                    && b.texts.iter().zip(batches).all(|(t, b)| *t == b.text) =>
            {
                b.parameters
            }
            _ => vec![],
        }
    }

    /// The parameter type of a column that autocompletion already loaded.
    pub(crate) fn column_type(
        &self,
        schema: &str,
        table: &str,
        column: &str,
    ) -> Option<&'static str> {
        self.cached_columns(schema, table)?
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(column))
            .and_then(|c| params::template(&c.kind))
    }

    /// The catalog table or view a variable's column belongs to.
    pub(crate) fn column_source(
        &self,
        v: &Variable,
        sql: &str,
    ) -> Option<(Option<String>, String, String)> {
        let column = v.column.clone()?;
        if let Some(table) = &v.table {
            if table.starts_with(['#', '@']) {
                return None;
            }
            return Some((v.schema.clone(), table.clone(), column));
        }
        // The SQLite sample: resolve the alias as autocompletion does.
        let sources = sql_studio::completion::sources(sql, 0);
        let source = match &v.qualifier {
            Some(q) => sql_studio::completion::resolve(&sources, q, 0),
            None if sources.len() == 1 => sources.first(),
            None => None,
        }?;
        let catalog = sql_studio::completion::Catalog {
            objects: &self.objects,
            demo: self.demo(),
            database: &self.database,
        };
        let (schema, name) = catalog.object(source)?;
        Some((Some(schema), name, column))
    }

    /// The schema to look a table up in, when the script did not name one.
    pub(crate) fn schema_of(&self, schema: Option<&str>, table: &str) -> String {
        if let Some(schema) = schema {
            return schema.to_owned();
        }
        let default = if self.demo() { "main" } else { "dbo" };
        self.objects
            .iter()
            .filter(|o| o.name.eq_ignore_ascii_case(table))
            .map(|o| o.schema.clone())
            .find(|s| s.eq_ignore_ascii_case(default))
            .or_else(|| {
                self.objects
                    .iter()
                    .find(|o| o.name.eq_ignore_ascii_case(table))
                    .map(|o| o.schema.clone())
            })
            .unwrap_or_else(|| default.to_owned())
    }
}

/// Why Run did not start.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Type,
    Value(Invalid),
}

impl Problem {
    pub fn message(self, name: &str, t: Translate) -> String {
        match self {
            Self::Type => format!(
                "{name}: {}",
                t(
                    "choose a type from the list, such as int, decimal(10,2) or nvarchar(100).",
                    "elige un tipo de la lista, como int, decimal(10,2) o nvarchar(100).",
                )
            ),
            Self::Value(invalid) => format!("{name}: {}", invalid.message(t)),
        }
    }
}

/// The checked parameters of every row, or the first row that does not fit.
pub fn collect(rows: &[Row]) -> Result<Vec<Parameter>, (usize, Problem)> {
    rows.iter()
        .enumerate()
        .map(|(i, row)| {
            let kind = Kind::parse(&row.kind.text).ok_or((i, Problem::Type))?;
            let value = (!row.null).then_some(row.value.text.as_str());
            Parameter::new(&row.name, kind, value, row.batches.clone())
                .map_err(|e| (i, Problem::Value(e)))
        })
        .collect()
}

/// One row per variable. A value given earlier in the tab comes back with
/// its type. Otherwise the type comes from the script, then from a column
/// that autocompletion already loaded, then [`params::DEFAULT_TYPE`].
pub fn rows(
    variables: Vec<Variable>,
    remembered: &HashMap<String, Remembered>,
    demo: bool,
    column: impl Fn(&Variable) -> Option<(Option<String>, String, String)>,
    lookup: impl Fn(&(Option<String>, String, String)) -> Option<&'static str>,
) -> Vec<Row> {
    variables
        .into_iter()
        .map(|v| {
            let source = column(&v);
            let known = v
                .kind
                .clone()
                .or_else(|| source.as_ref().and_then(&lookup).map(str::to_owned));
            let saved = remembered.get(&key(&v.name, demo));
            let mut kind = Editor::new(
                saved
                    .map(|r| r.kind.as_str())
                    .or(known.as_deref())
                    .unwrap_or(params::DEFAULT_TYPE),
            );
            kind.key("end", false, false, false);
            let mut value = Editor::new(saved.map_or("", |r| r.value.as_str()));
            value.key("end", false, false, false);
            Row {
                chosen: saved.is_some(),
                null: saved.is_some_and(|r| r.null),
                // The source shows only beside the type it suggested.
                hint: v
                    .hint
                    .clone()
                    .filter(|_| saved.is_none() && known.is_some()),
                name: v.name,
                kind,
                value,
                batches: v.batches,
                column: source,
            }
        })
        .collect()
}

/// Height of a row of the dialog.
pub const ROW: f32 = 50.;
/// Width of the type field.
pub const TYPE_W: f32 = 176.;
/// Rows of the type list.
pub const LIST_ROW: f32 = 28.;

/// The dialog in a window: its frame and how many rows a page shows.
pub fn frame(w: f32, h: f32, rows: usize) -> ((f32, f32, f32, f32), usize) {
    let width = (w - 40.).min(720.);
    let page = (((h - 300.) / ROW).floor().max(1.) as usize)
        .min(8)
        .min(rows.max(1));
    let height = 236. + page as f32 * ROW;
    (
        (
            ((w - width) / 2.).round(),
            ((h - height) / 2.).round().max(10.),
            width,
            height,
        ),
        page,
    )
}

/// What a key did in the dialog.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Run,
    Cancel,
    Used,
}

pub struct Dialog {
    pub owner: (u64, usize),
    origin: usize,
    batches: Vec<Batch>,
    entry: Option<Entry>,
    pub rows: Vec<Row>,
    /// The row and the field with the keyboard: 0 type, 1 value, 2 NULL.
    pub focus: (usize, usize),
    pub error: Option<(usize, String)>,
    pub top: usize,
    /// The row whose type list is open, and the highlighted entry.
    pub list: Option<(usize, usize)>,
    /// The connection is tagged Production: the guard still checks the SQL.
    pub production: bool,
}

impl Dialog {
    fn reveal(&mut self, page: usize) {
        let row = self.focus.0;
        self.top = self.top.min(row).max((row + 1).saturating_sub(page));
    }

    pub fn field(&mut self, row: usize, part: usize) -> Option<&mut Editor> {
        let r = self.rows.get_mut(row)?;
        match part {
            0 => Some(&mut r.kind),
            1 => Some(&mut r.value),
            _ => None,
        }
    }

    /// Moves the keyboard over type, value and NULL of each row.
    fn advance(&mut self, back: bool) {
        let count = self.rows.len() * 3;
        let at = self.focus.0 * 3 + self.focus.1;
        let next = if back {
            (at + count - 1) % count
        } else {
            (at + 1) % count
        };
        self.focus = (next / 3, next % 3);
    }

    fn choose(&mut self, row: usize, index: usize) {
        if let Some(r) = self.rows.get_mut(row)
            && let Some(name) = params::TYPES.get(index)
        {
            r.kind = Editor::new(name);
            r.kind.key("end", false, false, false);
            r.chosen = true;
        }
        self.list = None;
    }

    /// A key while the dialog is open. Text keys edit the focused field.
    pub fn key(&mut self, key: &str, ctrl: bool, shift: bool, page: usize) -> Step {
        let (row, part) = self.focus;
        if let Some((list_row, at)) = self.list {
            let n = params::TYPES.len();
            match key {
                "escape" => self.list = None,
                "up" => self.list = Some((list_row, (at + n - 1) % n)),
                "down" => self.list = Some((list_row, (at + 1) % n)),
                "enter" | "tab" => self.choose(list_row, at),
                _ => {}
            }
            return Step::Used;
        }
        match key {
            "escape" => return Step::Cancel,
            "enter" => return Step::Run,
            "tab" => self.advance(shift),
            " " if part == 2 => {
                if let Some(r) = self.rows.get_mut(row) {
                    r.null = !r.null;
                }
            }
            // Up and Down on a type step through the list.
            "up" | "down" if part == 0 => {
                let n = params::TYPES.len();
                let current = self.rows.get(row).and_then(|r| {
                    params::TYPES
                        .iter()
                        .position(|t| Kind::parse(t) == Kind::parse(&r.kind.text))
                });
                let index = match (current, key) {
                    (Some(i), "up") => (i + n - 1) % n,
                    (Some(i), _) => (i + 1) % n,
                    (None, _) => 0,
                };
                self.choose(row, index);
            }
            "up" | "down" => {
                self.focus.0 = if key == "up" {
                    row.saturating_sub(1)
                } else {
                    (row + 1).min(self.rows.len().saturating_sub(1))
                };
            }
            _ => {
                let Some(r) = self.rows.get_mut(row) else {
                    return Step::Used;
                };
                let before = (r.kind.text.len(), r.value.text.len());
                match part {
                    0 => r.kind.key(key, ctrl, shift, false),
                    1 => r.value.key(key, ctrl, shift, false),
                    _ => {}
                }
                if part == 0 && r.kind.text.len() != before.0 {
                    r.chosen = true;
                }
                if part == 1 && r.value.text.len() != before.1 {
                    r.null = false;
                }
            }
        }
        self.reveal(page);
        Step::Used
    }

    /// Typed or pasted text: its first line goes into the focused field.
    pub fn insert(&mut self, text: &str) {
        let (row, part) = self.focus;
        let line = text.lines().next().unwrap_or_default();
        let Some(r) = self.rows.get_mut(row) else {
            return;
        };
        match part {
            0 if r.kind.text.len() - r.kind.selection().len() + line.len() <= 40 => {
                r.kind.replace(line, false);
                r.chosen = true;
            }
            1 if r.value.text.len() - r.value.selection().len() + line.len()
                <= params::MAX_VALUE =>
            {
                r.value.replace(line, false);
                r.null = false;
            }
            _ => {}
        }
        self.error = None;
    }
}

#[derive(Default)]
pub struct Parameters {
    pub dialog: Option<Dialog>,
    /// A parser check in flight, by ticket, with the run that waits for it.
    detecting: Option<(u64, Pending)>,
}

impl Parameters {
    /// The parser is still looking for variables before a run.
    pub fn checking(&self) -> bool {
        self.detecting.is_some()
    }

    /// A run waits for the parser or for the dialog.
    pub fn holds_run(&self) -> bool {
        self.detecting.is_some() || self.dialog.is_some()
    }
}

/// A run that waits for the parser.
struct Pending {
    owner: (u64, usize),
    origin: usize,
    batches: Vec<Batch>,
    entry: Option<Entry>,
}

impl Studio {
    fn page_rows(&self) -> usize {
        let (w, h) = self.size.get();
        let rows = self.params.dialog.as_ref().map_or(1, |d| d.rows.len());
        frame(w, h, rows).1
    }

    /// Before a run whose script names `@variables`: on SQL Server the parser
    /// worker lists those it never declares, without running anything. On
    /// the SQLite sample every `@name` is a parameter.
    pub(super) fn check_parameters(
        &mut self,
        origin: usize,
        batches: Vec<Batch>,
        entry: Option<Entry>,
        ctx: &mut Ctx<'_>,
    ) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let t = self.t();
        let owner = (self.conn().id, self.conn().active);
        let pending = Pending {
            owner,
            origin,
            batches,
            entry,
        };
        if self.conn().demo() {
            let variables = pending
                .batches
                .first()
                .map(|b| params::sqlite_variables(&b.text))
                .unwrap_or_default();
            return self.open_parameters(pending, variables, ctx);
        }
        if self.parsing {
            self.drop_parameter_run(owner);
            self.notice = Some((
                t(
                    "Checking the script. Try again in a moment.",
                    "Revisando el script. Vuelve a intentarlo en un momento.",
                )
                .into(),
                true,
            ));
            return;
        }
        let copy = pending
            .batches
            .iter()
            .map(|b| Batch {
                text: b.text.clone(),
                count: b.count,
                line: b.line,
            })
            .collect();
        let language = self.preferences.language;
        let Some(task) = self
            .parser()
            .map(|p| p.send_localized(Request::Variables { batches: copy }, language))
        else {
            // Without the parser the script runs as typed. SQL Server names
            // any variable that still needs a value.
            let Pending {
                origin,
                batches,
                entry,
                ..
            } = pending;
            return self.run_checked(origin, batches, entry, None, ctx);
        };
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        self.parsing = true;
        self.params.detecting = Some((ticket, pending));
        ctx.spawn(task, move |s, reply, ctx| {
            s.parsing = false;
            if reply.is_err() {
                s.parser = None;
            }
            if !s.params.detecting.as_ref().is_some_and(|(n, _)| *n == ticket) {
                return;
            }
            let Some((_, pending)) = s.params.detecting.take() else {
                return;
            };
            // The run continues only on the tab it started from.
            if (s.conn().id, s.conn().active) != pending.owner || s.covered() {
                s.drop_parameter_run(pending.owner);
                s.notice = Some((
                    t(
                        "Nothing ran: the tab changed or a dialog opened. Run again.",
                        "No se ejecutó nada: cambió la pestaña o se abrió un diálogo. Vuelve a ejecutar.",
                    )
                    .into(),
                    true,
                ));
                ctx.notify();
                return;
            }
            match reply {
                Ok(r) if r.error.is_none() && !r.variables.is_empty() => {
                    s.open_parameters(pending, r.variables, ctx)
                }
                // Nothing to ask for, or a script the parser cannot read:
                // SQL Server reports what it finds.
                _ => s.run_checked(pending.origin, pending.batches, pending.entry, None, ctx),
            }
            ctx.notify();
        });
    }

    /// Another dialog has the keyboard.
    fn covered(&self) -> bool {
        self.confirm.is_some()
            || self.form.is_some()
            || self.desk.prompt.is_some()
            || self.about
            || self.palette.is_some()
            || self.queries.open
            || self.compare.is_some()
            || self.ask.is_some()
    }

    /// A run that waited for the parameters ends without running: an export
    /// chosen for it ends too.
    fn drop_parameter_run(&mut self, (id, tab): (u64, usize)) {
        if let Some(d) = self
            .connections
            .iter_mut()
            .find(|c| c.id == id)
            .and_then(|c| c.tabs.get_mut(tab))
        {
            d.export = None;
        }
    }

    /// A run the user declined at the run gate or the Production check
    /// keeps no values.
    pub(crate) fn forget_values(&mut self, id: Option<u64>) {
        if let Some(c) = self.connections.iter_mut().find(|c| Some(c.id) == id) {
            c.bound = None;
        }
    }

    fn open_parameters(&mut self, pending: Pending, variables: Vec<Variable>, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if variables.len() > params::MAX_PARAMETERS {
            self.drop_parameter_run(pending.owner);
            return self.error(t(
                "This script uses more than 100 variables it never declares. Declare them in the script.",
                "Este script usa más de 100 variables sin declararlas. Decláralas en el script.",
            ));
        }
        let c = self.conn();
        let sql = pending
            .batches
            .first()
            .map(|b| b.text.clone())
            .unwrap_or_default();
        let rows = rows(
            variables,
            &c.doc().parameters,
            c.demo(),
            |v| c.column_source(v, &sql),
            |(schema, table, column)| {
                c.column_type(&c.schema_of(schema.as_deref(), table), table, column)
            },
        );
        let production = c.production();
        self.menu = None;
        self.completion = None;
        self.grid_focus = false;
        self.desk.composing = false;
        self.params.dialog = Some(Dialog {
            owner: pending.owner,
            origin: pending.origin,
            batches: pending.batches,
            entry: pending.entry,
            rows,
            focus: (0, 1),
            error: None,
            top: 0,
            list: None,
            production,
        });
        self.fetch_columns(ctx);
    }

    /// Types for rows whose column type arrived after the dialog opened.
    pub(super) fn refresh_parameter_types(&mut self) {
        let Some(d) = self.params.dialog.take() else {
            return;
        };
        let mut d = d;
        let c = self.conn();
        for row in d.rows.iter_mut().filter(|r| !r.chosen) {
            if let Some((schema, table, column)) = &row.column
                && let Some(kind) =
                    c.column_type(&c.schema_of(schema.as_deref(), table), table, column)
                && Kind::parse(&row.kind.text).map(Kind::name).as_deref()
                    == Some(params::DEFAULT_TYPE)
            {
                row.kind = Editor::new(kind);
                row.kind.key("end", false, false, false);
                row.hint = Some(match schema {
                    Some(s) => format!("{s}.{table}.{column}"),
                    None => format!("{table}.{column}"),
                });
            }
        }
        self.params.dialog = Some(d);
    }

    /// Tables whose column types the open dialog could still use.
    pub(super) fn parameter_tables(&self) -> Vec<(String, String)> {
        let Some(d) = &self.params.dialog else {
            return vec![];
        };
        let c = self.conn();
        d.rows
            .iter()
            .filter(|r| !r.chosen)
            .filter_map(|r| r.column.as_ref())
            .map(|(schema, table, _)| (c.schema_of(schema.as_deref(), table), table.clone()))
            .collect()
    }

    pub fn parameters_act(&mut self, act: Act, ctx: &mut Ctx<'_>) {
        let page = self.page_rows();
        let Some(d) = &mut self.params.dialog else {
            return;
        };
        match act {
            Act::Field(row, part) if row < d.rows.len() => {
                d.focus = (row, part.min(2));
                d.list = None;
                d.reveal(page);
            }
            Act::Null(row) if row < d.rows.len() => {
                d.rows[row].null = !d.rows[row].null;
                d.focus = (row, 2);
                d.list = None;
                d.error = None;
            }
            Act::Types(row) if row < d.rows.len() => {
                let current = params::TYPES
                    .iter()
                    .position(|t| Kind::parse(t) == Kind::parse(&d.rows[row].kind.text))
                    .unwrap_or(0);
                d.list = match d.list {
                    Some((open, _)) if open == row => None,
                    _ => Some((row, current)),
                };
                d.focus = (row, 0);
            }
            Act::Pick(index) => {
                if let Some((row, _)) = d.list {
                    d.choose(row, index);
                    d.error = None;
                }
            }
            Act::Run => self.run_parameters(ctx),
            Act::Cancel => self.cancel_parameters(),
            _ => {}
        }
    }

    fn cancel_parameters(&mut self) {
        let t = self.t();
        if let Some(d) = self.params.dialog.take() {
            self.drop_parameter_run(d.owner);
        }
        self.notice = Some((t("Nothing ran.", "No se ejecutó nada.").into(), false));
    }

    /// Run: checks every value, remembers them for the tab and continues on
    /// the normal path with the values bound to exactly these batches.
    fn run_parameters(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let page = self.page_rows();
        let Some(d) = &mut self.params.dialog else {
            return;
        };
        let parameters = match collect(&d.rows) {
            Ok(parameters) => parameters,
            Err((row, problem)) => {
                d.error = Some((row, problem.message(&d.rows[row].name, t)));
                d.focus = (row, if problem == Problem::Type { 0 } else { 1 });
                d.list = None;
                d.reveal(page);
                return;
            }
        };
        let Some(d) = self.params.dialog.take() else {
            return;
        };
        if (self.conn().id, self.conn().active) != d.owner {
            return self.drop_parameter_run(d.owner);
        }
        let demo = self.conn().demo();
        let remembered = &mut self.doc_mut().parameters;
        for row in &d.rows {
            remembered.insert(
                key(&row.name, demo),
                Remembered {
                    kind: Kind::parse(&row.kind.text)
                        .map_or_else(|| row.kind.text.clone(), Kind::name),
                    value: row.value.text.clone(),
                    null: row.null,
                },
            );
        }
        let bound = Bound::new(d.owner.1, &d.batches, parameters);
        self.run_checked(d.origin, d.batches, d.entry, Some(bound), ctx);
    }

    /// Keys while the dialog is open. Returns false when it is closed.
    pub fn parameters_key(&mut self, k: &Keystroke, ctx: &mut Ctx<'_>) -> bool {
        if self.params.dialog.is_none() {
            return false;
        }
        let key = k.key.to_ascii_lowercase();
        let ctrl = k.ctrl || k.cmd;
        if ctrl && matches!(key.as_str(), "c" | "x" | "v") {
            let Some(d) = &mut self.params.dialog else {
                return true;
            };
            let (row, part) = d.focus;
            if key == "v" {
                let text = ctx.clipboard().read().plain_text;
                d.insert(&text);
            } else if let Some(field) = d.field(row, part)
                && !field.selected().is_empty()
            {
                ctx.clipboard()
                    .write(ClipboardContent::plain_text(field.selected().into()));
                if key == "x" {
                    d.insert("");
                }
            }
            return true;
        }
        let page = self.page_rows();
        let step = match &mut self.params.dialog {
            Some(d) => {
                let step = d.key(&key, ctrl, k.shift, page);
                if step == Step::Used && !matches!(key.as_str(), "tab" | "up" | "down") {
                    d.error = None;
                }
                step
            }
            None => return false,
        };
        match step {
            Step::Run => self.run_parameters(ctx),
            Step::Cancel => self.cancel_parameters(),
            Step::Used => {}
        }
        true
    }

    /// Typed text goes to the focused field while the dialog is open.
    pub fn parameters_text(&mut self, text: &str) -> bool {
        let Some(d) = &mut self.params.dialog else {
            return false;
        };
        let chars: String = text.chars().filter(|c| !c.is_control()).collect();
        if d.list.is_none() && !chars.is_empty() {
            d.insert(&chars);
        }
        true
    }

    pub fn parameters_scroll(&mut self, dy: f32) -> bool {
        let page = self.page_rows();
        let Some(d) = &mut self.params.dialog else {
            return false;
        };
        let max = d.rows.len().saturating_sub(page);
        d.top = if dy > 0. {
            d.top.saturating_sub(1)
        } else {
            (d.top + 1).min(max)
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::db::DbObject;
    use sql_studio::preferences::Language;

    fn variable(name: &str, kind: Option<&str>, hint: Option<&str>) -> Variable {
        Variable {
            name: name.into(),
            kind: kind.map(Into::into),
            hint: hint.map(Into::into),
            batches: vec![0],
            ..Default::default()
        }
    }

    fn server() -> Connection {
        let mut c = Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        c.database = "Shop".into();
        c
    }

    fn query(sql: &[&str]) -> Request {
        Request::Query {
            batches: sql.iter().map(|s| (*s).into()).collect(),
        }
    }

    #[test]
    fn values_go_only_with_the_confirmed_batches_of_their_tab() {
        let mut c = server();
        let batches: Vec<Batch> = vec!["SELECT @a;".into(), "SELECT 2;".into()];
        let p = Parameter::new("@a", Kind::Int, Some("1"), vec![0]).unwrap();
        // The guard releases exactly the checked batches: they get the values once.
        c.bound = Some(Bound::new(0, &batches, vec![p.clone()]));
        assert_eq!(
            c.bound_for(0, &query(&["SELECT @a;", "SELECT 2;"])),
            std::slice::from_ref(&p)
        );
        assert!(c.bound.is_none());
        assert!(
            c.bound_for(0, &query(&["SELECT @a;", "SELECT 2;"]))
                .is_empty()
        );
        // Another tab, other text, or a request that is not a run.
        for (tab, request) in [
            (1, query(&["SELECT @a;", "SELECT 2;"])),
            (0, query(&["SELECT @a;"])),
            (0, query(&["SELECT @a; DROP TABLE x;", "SELECT 2;"])),
        ] {
            c.bound = Some(Bound::new(0, &batches, vec![p.clone()]));
            assert!(c.bound_for(tab, &request).is_empty());
            assert!(c.bound.is_none(), "dropped, never kept for later");
        }
        c.bound = Some(Bound::new(0, &batches, vec![p.clone()]));
        let lookup = Request::Columns {
            schema: "dbo".into(),
            name: "t".into(),
        };
        assert!(c.bound_for(0, &lookup).is_empty());
        assert!(c.bound.is_some(), "a metadata request leaves them in place");
    }

    #[test]
    fn rows_take_remembered_values_then_inferred_then_default_types() {
        let mut c = server();
        c.set_catalog(
            vec!["Shop".into()],
            vec![DbObject {
                schema: "sales".into(),
                name: "Orders".into(),
                kind: "table".into(),
            }],
        );
        c.columns.insert(
            crate::suggest::column_key("Shop", "sales", "Orders"),
            vec![sql_studio::completion::Column {
                name: "Status".into(),
                kind: "varchar".into(),
            }],
        );
        let mut remembered = HashMap::new();
        remembered.insert(
            key("@Day", false),
            Remembered {
                kind: "date".into(),
                value: "2026-12-01".into(),
                null: false,
            },
        );
        let mut status = variable("@status", None, Some("o.Status"));
        status.table = Some("Orders".into());
        status.column = Some("Status".into());
        let list = rows(
            vec![
                variable("@DAY", None, None),
                variable("@top", Some("int"), Some("TOP")),
                status,
                variable("@note", None, None),
            ],
            &remembered,
            false,
            |v| c.column_source(v, ""),
            |(schema, table, column)| {
                c.column_type(&c.schema_of(schema.as_deref(), table), table, column)
            },
        );
        let shown: Vec<_> = list
            .iter()
            .map(|r| {
                (
                    r.kind.text.as_str(),
                    r.value.text.as_str(),
                    r.hint.as_deref(),
                    r.chosen,
                )
            })
            .collect();
        assert_eq!(
            shown,
            [
                ("date", "2026-12-01", None, true),
                ("int", "", Some("TOP"), false),
                ("varchar(8000)", "", Some("o.Status"), false),
                ("nvarchar(4000)", "", None, false),
            ]
        );
        // A temporary table has no catalog entry to look up.
        let mut temp = variable("@x", None, Some("t.Id"));
        temp.table = Some("#t".into());
        temp.column = Some("Id".into());
        assert_eq!(c.column_source(&temp, ""), None);
    }

    #[test]
    fn the_sample_resolves_aliases_to_catalog_columns() {
        let mut c = Connection::new(Profile::demo(), Language::En.translator());
        c.database = "main".into();
        c.set_catalog(
            vec!["main".into()],
            vec![DbObject {
                schema: "main".into(),
                name: "Sales".into(),
                kind: "view".into(),
            }],
        );
        c.columns.insert(
            crate::suggest::column_key("main", "main", "Sales"),
            vec![sql_studio::completion::Column {
                name: "OrderDate".into(),
                kind: "TEXT".into(),
            }],
        );
        let sql = "SELECT * FROM Sales AS s WHERE s.OrderDate >= @since";
        let found = params::sqlite_variables(sql);
        let source = c.column_source(&found[0], sql).unwrap();
        assert_eq!(
            source,
            (Some("main".into()), "Sales".into(), "OrderDate".into())
        );
        assert_eq!(
            c.column_type("main", "Sales", "orderdate"),
            Some("nvarchar(4000)")
        );
    }

    fn row(name: &str, kind: &str, value: &str, null: bool) -> Row {
        Row {
            name: name.into(),
            kind: Editor::new(kind),
            value: Editor::new(value),
            null,
            hint: None,
            batches: vec![0, 2],
            chosen: false,
            column: None,
        }
    }

    #[test]
    fn run_checks_every_value_and_binds_null_without_a_value() {
        let t = Language::En.translator();
        let rows = [
            row("@id", "int", "42", false),
            row("@born", "date", "not a date", true),
            row("@name", "nvarchar(100)", "'; DROP TABLE x; --", false),
        ];
        let ok = collect(&rows).unwrap();
        assert_eq!(ok[0].value.as_deref(), Some("42"));
        assert_eq!(
            (ok[1].kind.as_str(), ok[1].value.as_deref()),
            ("date", None)
        );
        assert_eq!(ok[2].value.as_deref(), Some("'; DROP TABLE x; --"));
        assert!(ok.iter().all(|p| p.batches == [0, 2]));
        let bad = [
            row("@id", "int", "42", false),
            row("@n", "decimal(5,2)", "1234", false),
        ];
        let (i, problem) = collect(&bad).unwrap_err();
        assert_eq!(i, 1);
        assert_eq!(
            problem.message("@n", t),
            "@n: Enter a number with up to 3 digits before the point and 2 after it."
        );
        let (i, problem) = collect(&[row("@x", "float", "1", false)]).unwrap_err();
        assert_eq!((i, problem), (0, Problem::Type));
    }

    fn dialog(rows: Vec<Row>) -> Dialog {
        Dialog {
            owner: (1, 0),
            origin: 0,
            batches: vec!["SELECT @a, @b;".into()],
            entry: None,
            rows,
            focus: (0, 1),
            error: None,
            top: 0,
            list: None,
            production: false,
        }
    }

    #[test]
    fn keys_edit_fields_move_focus_and_choose_types() {
        let mut d = dialog(vec![
            row("@a", "int", "", false),
            row("@b", "int", "", true),
        ]);
        for c in ["4", "2"] {
            d.insert(c);
        }
        assert_eq!(d.rows[0].value.text, "42");
        assert_eq!(d.key("tab", false, false, 8), Step::Used);
        assert_eq!(d.focus, (0, 2));
        d.key(" ", false, false, 8);
        assert!(d.rows[0].null);
        d.key("tab", false, false, 8);
        assert_eq!(d.focus, (1, 0));
        d.key("down", false, false, 8);
        assert_eq!(d.rows[1].kind.text, "bigint");
        assert!(d.rows[1].chosen);
        d.key("tab", false, true, 8);
        assert_eq!(d.focus, (0, 2));
        // Typing a value turns NULL off.
        d.focus = (1, 1);
        d.insert("7");
        assert!(!d.rows[1].null && d.rows[1].value.text == "7");
        // The type list: open, move, pick.
        d.list = Some((1, 0));
        d.key("down", false, false, 8);
        d.key("down", false, false, 8);
        d.key("enter", false, false, 8);
        assert_eq!(
            (d.rows[1].kind.text.as_str(), d.list),
            ("decimal(18,2)", None)
        );
        assert_eq!(d.key("enter", false, false, 8), Step::Run);
        assert_eq!(d.key("escape", false, false, 8), Step::Cancel);
        // A pasted value keeps only its first line.
        d.insert("one\ntwo");
        assert_eq!(d.rows[1].value.text, "7one");
    }

    #[test]
    fn the_dialog_fits_the_window() {
        let ((x, y, w, h), page) = frame(1240., 790., 3);
        assert_eq!(page, 3);
        assert!(x >= 20. && y >= 10. && x + w <= 1240. && y + h <= 790.);
        let (_, page) = frame(1240., 790., 40);
        assert_eq!(page, 8);
        let ((_, y, _, h), page) = frame(800., 420., 40);
        assert!(page >= 1 && y + h <= 420. + 60.);
    }
}
