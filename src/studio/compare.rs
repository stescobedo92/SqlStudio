//! Connection → Compare schemas… reads two schema models, one connection at
//! a time, and shows how the target differs from the source. Reading uses
//! fixed catalog SQL and holds each connection like any other request, so a
//! busy connection is never interrupted. The sync script only opens in a new
//! tab of the target connection. Nothing here runs it.
use super::*;
use sql_studio::compare::{self, Comparison, Mapping, Model, Options, Status, Tag};
use sql_studio::db::Reply;
use sql_studio::preferences::Translate;
use std::time::Duration;
use warpui::r#async::Timer;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Open,
    Close,
    /// Opens the connection or database menu of a side: 0 source, 1 target.
    Connection(usize),
    Database(usize),
    PickConnection(usize, usize),
    PickDatabase(usize, usize),
    /// Puts the keyboard in a side's schema field.
    Schema(usize),
    Swap,
    Run,
    Cancel,
    ToggleDrops,
    ToggleIdentical,
    /// Shows one object of the result, by its index in the comparison.
    Select(usize),
    Script,
}

/// One side of the comparison.
#[derive(Default)]
pub struct Side {
    /// The connection's id, which survives reordering and reconnects.
    pub connection: Option<u64>,
    pub database: String,
    /// Empty compares every schema.
    pub schema: Editor,
}

/// A read in flight.
pub struct Running {
    pub side: usize,
    pub ticket: u64,
    pub connection: u64,
    /// The catalog view being read, as the driver reports it.
    pub step: String,
    /// The source's model, once read.
    source: Option<Model>,
}

/// What a finished comparison keeps: both models, for the sync script.
pub struct Outcome {
    pub source: Model,
    pub target: Model,
    pub mapping: Mapping,
    pub comparison: Comparison,
}

/// A row of the result tree.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Row {
    Group(compare::ObjectKind, usize),
    Item(usize),
}

#[derive(Default)]
pub struct Compare {
    pub sides: [Side; 2],
    pub include_drops: bool,
    pub show_identical: bool,
    /// The schema field with the keyboard.
    pub focus: Option<usize>,
    pub running: Option<Running>,
    pub outcome: Option<Outcome>,
    /// The comparison item on the right.
    pub selected: Option<usize>,
    /// The selected item's diff, computed when it is chosen.
    pub diff: Vec<(Tag, String)>,
    pub top: usize,
    pub diff_top: usize,
    pub error: Option<String>,
}

fn schema_name(editor: &Editor) -> Option<String> {
    Some(editor.text.trim().to_owned()).filter(|s| !s.is_empty())
}

impl Compare {
    /// Which source schema stands for which target schema. One name alone
    /// compares the schema of that name on both sides.
    pub fn mapping(&self) -> Mapping {
        let (source, target) = (
            schema_name(&self.sides[0].schema),
            schema_name(&self.sides[1].schema),
        );
        Mapping {
            source: source.clone().or_else(|| target.clone()),
            target: target.or(source),
        }
    }

    /// The tree: a heading per object type, then its objects. Identical
    /// objects show only when asked.
    pub fn rows(&self) -> Vec<Row> {
        let Some(outcome) = &self.outcome else {
            return Vec::new();
        };
        let mut rows = Vec::new();
        let items = &outcome.comparison.items;
        let shown = |i: &usize| self.show_identical || items[*i].status != Status::Identical;
        let mut i = 0;
        while i < items.len() {
            let kind = items[i].kind;
            let group: Vec<usize> = (i..items.len())
                .take_while(|&j| items[j].kind == kind)
                .filter(shown)
                .collect();
            let end = (i..items.len())
                .find(|&j| items[j].kind != kind)
                .unwrap_or(items.len());
            if !group.is_empty() {
                rows.push(Row::Group(kind, group.len()));
                rows.extend(group.into_iter().map(Row::Item));
            }
            i = end;
        }
        rows
    }

    /// The connections of both sides, if both can read now.
    pub fn check(&self, connections: &[Connection], t: Translate) -> Result<[usize; 2], String> {
        let mut found = [0; 2];
        for (side, at) in self.sides.iter().zip(&mut found) {
            let Some(i) = side
                .connection
                .and_then(|id| connections.iter().position(|c| c.id == id))
            else {
                return Err(t(
                    "Choose a SQL Server connection for both sides.",
                    "Elige una conexión de SQL Server para ambos lados.",
                )
                .into());
            };
            let c = &connections[i];
            if c.demo() || c.scratch() {
                return Err(t(
                    "Schema compare needs SQL Server. The SQLite sample has no catalog views.",
                    "La comparación de esquemas requiere SQL Server. El ejemplo SQLite no tiene vistas de catálogo.",
                )
                .into());
            }
            if side.database.trim().is_empty() {
                return Err(t(
                    "Choose a database for both sides.",
                    "Elige una base de datos para ambos lados.",
                )
                .into());
            }
            if c.azure && side.database != c.database {
                return Err(t(
                    "On Azure SQL Database, compare the connection's current database.",
                    "En Azure SQL Database, compara la base de datos actual de la conexión.",
                )
                .into());
            }
            *at = i;
        }
        let mapping = self.mapping();
        let same_place =
            |a: &Connection, b: &Connection| a.server_name().eq_ignore_ascii_case(&b.server_name());
        if same_place(&connections[found[0]], &connections[found[1]])
            && self.sides[0]
                .database
                .eq_ignore_ascii_case(&self.sides[1].database)
            && mapping.source.as_deref().map(str::to_lowercase)
                == mapping.target.as_deref().map(str::to_lowercase)
        {
            return Err(t(
                "The source and the target are the same. Choose another database or schema.",
                "El origen y el destino son el mismo. Elige otra base de datos u otro esquema.",
            )
            .into());
        }
        for &i in &found {
            let c = &connections[i];
            if c.transactions > 0 {
                return Err(format!(
                    "{} {}",
                    t(
                        "Commit or roll back the open transaction first on",
                        "Primero confirma o revierte la transacción abierta en",
                    ),
                    c.server_name()
                ));
            }
            if c.busy {
                return Err(format!(
                    "{} {}",
                    t(
                        "Wait for the running operation to finish on",
                        "Espera a que termine la operación en curso en",
                    ),
                    c.server_name()
                ));
            }
            if c.driver.is_none() {
                return Err(format!(
                    "{} {}",
                    t("Connect first to", "Conecta primero con"),
                    c.server_name()
                ));
            }
        }
        Ok(found)
    }

    /// Where each side reads: server · database · schema.
    pub fn place(&self, side: usize, connections: &[Connection], t: Translate) -> String {
        let s = &self.sides[side];
        let server = s
            .connection
            .and_then(|id| connections.iter().find(|c| c.id == id))
            .map(Connection::server_name)
            .unwrap_or_default();
        let schema = schema_name(&s.schema)
            .unwrap_or_else(|| t("all schemas", "todos los esquemas").to_owned());
        format!("{server} · {} · {schema}", s.database)
    }

    fn select(&mut self, item: usize) {
        let Some(outcome) = &self.outcome else {
            return;
        };
        let Some(d) = outcome.comparison.items.get(item) else {
            return;
        };
        self.selected = Some(item);
        self.diff = compare::diff_lines(
            d.target.as_deref().unwrap_or_default(),
            d.source.as_deref().unwrap_or_default(),
        );
        self.diff_top = 0;
    }

    /// Moves the selection to the previous or next object the tree shows.
    pub fn step(&mut self, forward: bool) {
        let items: Vec<usize> = self
            .rows()
            .into_iter()
            .filter_map(|r| match r {
                Row::Item(i) => Some(i),
                Row::Group(..) => None,
            })
            .collect();
        let at = self
            .selected
            .and_then(|s| items.iter().position(|&i| i == s));
        let next = match (at, forward) {
            (None, _) => items.first(),
            (Some(p), true) => items.get(p + 1).or(items.last()),
            (Some(p), false) => items.get(p.saturating_sub(1)),
        };
        if let Some(&i) = next {
            self.select(i);
        }
    }
}

/// Labels of the driver's reading steps, in the order it reads them.
pub const STEPS: [&str; 10] = [
    "objects",
    "schemas",
    "tables",
    "columns",
    "keys",
    "indexes",
    "foreign keys",
    "checks",
    "modules",
    "dependencies",
];

static NEXT_TICKET: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

impl Studio {
    pub fn compare_action(&mut self, act: Act, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if act == Act::Open {
            return self.open_compare();
        }
        let Some(c) = self.compare.as_deref_mut() else {
            return;
        };
        match act {
            Act::Close => {
                self.cancel_compare();
                self.compare = None;
            }
            Act::Connection(side) => {
                self.menu = Some(Menu::CompareConnection(side));
                self.menu_top = 0;
            }
            Act::Database(side) => {
                self.menu = Some(Menu::CompareDatabase(side));
                self.menu_top = 0;
            }
            Act::PickConnection(side, index) => {
                if let Some(conn) = self.connections.get(index) {
                    c.sides[side].connection = Some(conn.id);
                    c.sides[side].database = conn.database.clone();
                }
            }
            Act::PickDatabase(side, index) => {
                let databases = c.sides[side]
                    .connection
                    .and_then(|id| self.connections.iter().find(|x| x.id == id))
                    .map(|x| x.databases.clone())
                    .unwrap_or_default();
                if let Some(name) = databases.get(index) {
                    c.sides[side].database = name.clone();
                }
            }
            Act::Schema(side) => c.focus = Some(side.min(1)),
            Act::Swap if c.running.is_none() => c.sides.swap(0, 1),
            Act::Run if c.running.is_none() => match c.check(&self.connections, t) {
                Ok(_) => {
                    c.error = None;
                    c.outcome = None;
                    c.selected = None;
                    c.diff.clear();
                    c.top = 0;
                    self.read_schema(0, None, ctx);
                }
                Err(e) => c.error = Some(e),
            },
            Act::Cancel => self.cancel_compare(),
            Act::ToggleDrops => c.include_drops = !c.include_drops,
            Act::ToggleIdentical => {
                c.show_identical = !c.show_identical;
                c.top = 0;
            }
            Act::Select(item) => c.select(item),
            Act::Script => self.compare_script(),
            _ => {}
        }
    }

    /// Starts with the current connection on both sides, when it can compare.
    fn open_compare(&mut self) {
        let mut c = Compare::default();
        let first = std::iter::once(self.current)
            .chain(0..self.connections.len())
            .find(|&i| {
                let x = &self.connections[i];
                !x.demo() && !x.scratch() && x.driver.is_some()
            });
        if let Some(i) = first {
            for side in &mut c.sides {
                side.connection = Some(self.connections[i].id);
                side.database = self.connections[i].database.clone();
            }
        }
        c.focus = Some(0);
        self.compare = Some(Box::new(c));
        self.menu = None;
        self.grid_focus = false;
        self.completion = None;
    }

    /// Reads one side's model on its connection, which stays busy meanwhile.
    fn read_schema(&mut self, side: usize, source: Option<Model>, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let language = self.preferences.language;
        let Some(c) = self.compare.as_deref_mut() else {
            return;
        };
        let found = match c.check(&self.connections, t) {
            Ok(found) => found,
            Err(e) => {
                c.error = Some(e);
                c.running = None;
                return;
            }
        };
        let conn = &mut self.connections[found[side]];
        let request = Request::SchemaModel {
            database: c.sides[side].database.trim().to_owned(),
            schema: schema_name(&c.sides[side].schema),
        };
        let Some(driver) = conn.driver.as_ref() else {
            return;
        };
        let (send, events) = std::sync::mpsc::channel();
        let task = driver.send_chat(request, language, send);
        conn.busy = true;
        conn.clear_pending_preview();
        let ticket = NEXT_TICKET.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let connection = conn.id;
        c.running = Some(Running {
            side,
            ticket,
            connection,
            step: String::new(),
            source,
        });
        let ui = ctx.spawner();
        ctx.spawn(
            async move {
                loop {
                    Timer::after(Duration::from_millis(120)).await;
                    let last = events.try_iter().last();
                    let active = ui
                        .spawn(move |s, ctx| {
                            let Some(r) = s
                                .compare
                                .as_deref_mut()
                                .and_then(|c| c.running.as_mut())
                                .filter(|r| r.ticket == ticket)
                            else {
                                return false;
                            };
                            if let Some(step) = last.and_then(|a| a.text) {
                                r.step = step;
                                ctx.notify();
                            }
                            true
                        })
                        .await;
                    if !matches!(active, Ok(true)) {
                        break;
                    }
                }
            },
            |_, _, _| {},
        );
        ctx.spawn(task, move |s, result, ctx| {
            s.schema_read(ticket, connection, result, ctx);
            ctx.notify();
        });
    }

    /// One side was read: frees its connection, then reads the target or compares.
    fn schema_read(
        &mut self,
        ticket: u64,
        connection: u64,
        result: anyhow::Result<Reply>,
        ctx: &mut Ctx<'_>,
    ) {
        let t = self.t();
        if let Some(i) = self.index_of(connection) {
            let c = &mut self.connections[i];
            c.busy = false;
            c.cancelling = false;
            match &result {
                Ok(reply) if !reply.connected => c.driver = None,
                Ok(reply) => c.track(reply),
                Err(_) => {}
            }
        }
        let Some(c) = self.compare.as_deref_mut() else {
            return;
        };
        let Some(running) = c.running.take_if(|r| r.ticket == ticket) else {
            return;
        };
        let model = match result {
            Ok(reply) if reply.cancelled => {
                Err(t("Comparison cancelled.", "Comparación cancelada.").into())
            }
            Ok(reply) => match (reply.error, reply.model) {
                (Some(e), _) => Err(e),
                (None, Some(model)) => Ok(model),
                (None, None) => Err(t(
                    "The driver returned no schema.",
                    "El controlador no devolvió ningún esquema.",
                )
                .into()),
            },
            Err(e) => Err(e.to_string()),
        };
        let model = match model {
            Ok(model) => model,
            Err(e) => {
                let side = if running.side == 0 {
                    t("Source", "Origen")
                } else {
                    t("Target", "Destino")
                };
                c.error = Some(format!("{side}: {e}"));
                return;
            }
        };
        if running.side == 0 {
            return self.read_schema(1, Some(model), ctx);
        }
        let source = running.source.unwrap_or_default();
        let mapping = c.mapping();
        let comparison = compare::compare(&source, &model, &mapping);
        c.outcome = Some(Outcome {
            source,
            target: model,
            mapping,
            comparison,
        });
        // The first difference is ready to read.
        c.selected = None;
        c.step(true);
    }

    /// Stops a read in flight. Its connection frees itself when the driver answers.
    fn cancel_compare(&mut self) {
        let t = self.t();
        let Some(running) = self.compare.as_ref().and_then(|c| c.running.as_ref()) else {
            return;
        };
        if let Some(i) = self.index_of(running.connection) {
            let c = &mut self.connections[i];
            if let Some(driver) = &c.driver
                && driver.cancel(t).is_ok()
            {
                c.cancelling = true;
            }
        }
    }

    /// Opens the sync script in a new tab of the target connection. It never runs.
    fn compare_script(&mut self) {
        let t = self.t();
        let Some(c) = self.compare.as_deref_mut() else {
            return;
        };
        let Some(outcome) = &c.outcome else {
            return;
        };
        let Some(target) = c.sides[1]
            .connection
            .and_then(|id| self.connections.iter().position(|x| x.id == id))
        else {
            return;
        };
        let options = Options {
            include_drops: c.include_drops,
            source: c.place(0, &self.connections, t),
            target: c.place(1, &self.connections, t),
            database: Some(c.sides[1].database.trim().to_owned()),
        };
        let script = compare::sync_script(
            &outcome.source,
            &outcome.target,
            &outcome.mapping,
            &options,
            t,
        );
        if script.statements == 0 {
            c.error = Some(
                t(
                    "Nothing to change: the target already matches the source.",
                    "No hay nada que cambiar: el destino ya coincide con el origen.",
                )
                .into(),
            );
            return;
        }
        if script.text.len() > 4 * 1024 * 1024 {
            c.error = Some(t("Script exceeds 4 MiB.", "El script supera 4 MiB.").into());
            return;
        }
        let mut doc = Document::new(
            t("SchemaSync.sql", "SincronizarEsquema.sql").into(),
            &script.text,
        );
        doc.set_dirty(true);
        self.connections[target].add_tab(doc);
        self.current = target;
        self.compare = None;
        self.grid_focus = false;
        self.notice = Some((
            t(
                "Sync script opened, not run. Review it, back up the target and run it on this connection.",
                "Script de sincronización abierto, sin ejecutar. Revísalo, haz una copia del destino y ejecútalo en esta conexión.",
            )
            .into(),
            false,
        ));
    }

    /// Keys while the dialog is open, which keeps them all. Menus it opens
    /// see their keys first.
    pub(crate) fn compare_key(&mut self, k: &warpui::keymap::Keystroke, ctx: &mut Ctx<'_>) -> bool {
        if self.menu.is_some() || self.confirm.is_some() {
            return false;
        }
        let key = k.key.to_ascii_lowercase();
        let ctrl = k.ctrl || k.cmd;
        let Some(c) = self.compare.as_deref_mut() else {
            return false;
        };
        match key.as_str() {
            "escape" if c.running.is_some() => self.cancel_compare(),
            "escape" => self.compare = None,
            "enter" => {
                c.focus = None;
                self.compare_action(Act::Run, ctx);
            }
            "tab" => c.focus = Some(c.focus.map_or(0, |f| (f + 1) % 2)),
            "up" | "down" if c.focus.is_none() => c.step(key == "down"),
            "v" if ctrl => {
                let text = ctx.clipboard().read().plain_text;
                self.compare_text(&text);
            }
            _ => {
                if let Some(side) = c.focus {
                    c.sides[side].schema.key(&key, ctrl, k.shift, false);
                }
            }
        }
        true
    }

    /// Typing goes to the focused schema field.
    pub(crate) fn compare_text(&mut self, text: &str) -> bool {
        let Some(c) = self.compare.as_deref_mut() else {
            return false;
        };
        if let Some(side) = c.focus {
            let field = &mut c.sides[side].schema;
            let line = text.lines().next().unwrap_or_default();
            if field.text.len() + line.len() <= 128 {
                field.replace(line, false);
            }
        }
        true
    }

    /// The wheel scrolls the tree on the left and the diff on the right.
    pub(crate) fn compare_scroll(
        &mut self,
        x: f32,
        dy: f32,
        rows: usize,
        lines: usize,
        split: f32,
    ) {
        let Some(c) = self.compare.as_deref_mut() else {
            return;
        };
        let step = |at: usize, max: usize| {
            if dy > 0. {
                at.saturating_sub(3)
            } else {
                (at + 3).min(max)
            }
        };
        if x < split {
            let max = c.rows().len().saturating_sub(rows);
            c.top = step(c.top, max);
        } else {
            let max = c.diff.len().saturating_sub(lines);
            c.diff_top = step(c.diff_top, max);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::compare::{Difference, ObjectKind};
    use sql_studio::preferences::Language;
    use sql_studio::profiles::Profile;

    fn t() -> Translate {
        Language::En.translator()
    }

    fn server(name: &str) -> Connection {
        let mut c = Connection::new(
            Profile {
                server: name.into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            t(),
        );
        c.database = "Sales".into();
        c
    }

    fn sides(c: &mut Compare, connections: &[Connection], schemas: [&str; 2]) {
        for (side, schema) in c.sides.iter_mut().zip(schemas) {
            side.connection = Some(connections[0].id);
            side.database = "Sales".into();
            side.schema = Editor::new(schema);
        }
    }

    #[test]
    fn one_schema_name_compares_that_schema_on_both_sides() {
        let mut c = Compare::default();
        assert_eq!(c.mapping(), Mapping::default());
        c.sides[0].schema = Editor::new(" dev ");
        assert_eq!(
            (c.mapping().source.as_deref(), c.mapping().target.as_deref()),
            (Some("dev"), Some("dev"))
        );
        c.sides[1].schema = Editor::new("test");
        assert_eq!(c.mapping().target.as_deref(), Some("test"));
        c.sides[0].schema = Editor::default();
        assert_eq!(c.mapping().source.as_deref(), Some("test"));
    }

    #[test]
    fn both_sides_must_be_idle_sql_server_connections_in_different_places() {
        let mut connections = vec![server("sql-dev01")];
        let mut c = Compare::default();
        assert!(
            c.check(&connections, t())
                .unwrap_err()
                .contains("Choose a SQL Server")
        );
        sides(&mut c, &connections, ["dbo", "DBO"]);
        assert!(c.check(&connections, t()).unwrap_err().contains("the same"));
        sides(&mut c, &connections, ["dev", "test"]);
        connections[0].transactions = 1;
        assert!(
            c.check(&connections, t())
                .unwrap_err()
                .contains("open transaction")
        );
        connections[0].transactions = 0;
        connections[0].busy = true;
        assert!(c.check(&connections, t()).unwrap_err().contains("Wait for"));
        connections[0].busy = false;
        // Without a session nothing can read.
        assert!(
            c.check(&connections, t())
                .unwrap_err()
                .contains("Connect first")
        );
        c.sides[1].database = " ".into();
        assert!(c.check(&connections, t()).unwrap_err().contains("database"));
        let sample = Connection::new(Profile::demo(), t());
        c.sides[0].connection = Some(sample.id);
        assert!(
            c.check(&[sample], t())
                .unwrap_err()
                .contains("needs SQL Server")
        );
        // Azure SQL Database reads only the connection's current database.
        let mut azure = server("example.database.windows.net");
        azure.azure = true;
        let mut c = Compare::default();
        sides(&mut c, std::slice::from_ref(&azure), ["a", "b"]);
        c.sides[0].database = "Other".into();
        assert!(c.check(&[azure], t()).unwrap_err().contains("Azure"));
    }

    fn item(kind: ObjectKind, name: &str, status: Status) -> Difference {
        Difference {
            kind,
            schema: "dbo".into(),
            name: name.into(),
            status,
            changes: Vec::new(),
            source: Some(format!("CREATE {name}\nA")),
            target: Some(format!("CREATE {name}\nB")),
        }
    }

    #[test]
    fn the_tree_groups_by_type_and_hides_identical_objects() {
        let mut c = Compare {
            outcome: Some(Outcome {
                source: Model::default(),
                target: Model::default(),
                mapping: Mapping::default(),
                comparison: Comparison {
                    items: vec![
                        item(ObjectKind::Table, "A", Status::Different),
                        item(ObjectKind::Table, "B", Status::Identical),
                        item(ObjectKind::View, "C", Status::Identical),
                        item(ObjectKind::Procedure, "D", Status::OnlyInTarget),
                    ],
                },
            }),
            ..Default::default()
        };
        assert_eq!(
            c.rows(),
            [
                Row::Group(ObjectKind::Table, 1),
                Row::Item(0),
                Row::Group(ObjectKind::Procedure, 1),
                Row::Item(3),
            ]
        );
        c.show_identical = true;
        assert_eq!(c.rows().len(), 7);
        c.show_identical = false;
        // Selecting an object computes its diff once.
        c.step(true);
        assert_eq!(c.selected, Some(0));
        assert_eq!(
            c.diff,
            [
                (Tag::Same, "CREATE A".into()),
                (Tag::Removed, "B".into()),
                (Tag::Added, "A".into())
            ]
        );
        c.step(true);
        assert_eq!(c.selected, Some(3));
        c.step(true);
        assert_eq!(c.selected, Some(3));
        c.step(false);
        assert_eq!(c.selected, Some(0));
    }

    #[test]
    fn each_side_names_where_it_reads() {
        let connections = vec![server("sql-dev01")];
        let mut c = Compare::default();
        sides(&mut c, &connections, ["dev", ""]);
        assert_eq!(c.place(0, &connections, t()), "sql-dev01 · Sales · dev");
        assert_eq!(
            c.place(1, &connections, t()),
            "sql-dev01 · Sales · all schemas"
        );
    }
}
