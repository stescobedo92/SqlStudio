//! Query → History: the runs the user started from the editor, newest first.
//! Opening an entry only inserts its SQL in a new tab. Nothing here runs SQL,
//! and nothing here is sent to an AI provider.
use crate::studio::{Cmd, Connection, Ctx, Document, Status, Studio};
use sql_studio::{
    db::Request,
    editor::Editor,
    history::queries::{self, Change, Entry},
};
use warpui::{clipboard::ClipboardContent, keymap::Keystroke};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Act {
    Toggle,
    Select(usize),
    Open,
    Copy,
    Delete,
    Clear,
    Search,
}

pub const ROW: f32 = 52.;

/// The history dialog for a window, and how many rows its list shows.
pub fn frame(w: f32, h: f32) -> ((f32, f32, f32, f32), usize) {
    let (dw, dh) = ((w - 40.).min(820.), (h - 40.).min(600.));
    let rows = ((dh - 206.) / ROW).max(1.) as usize;
    (
        (((w - dw) / 2.).round(), ((h - dh) / 2.).round(), dw, dh),
        rows,
    )
}

#[derive(Default)]
pub struct Queries {
    pub open: bool,
    pub search: Editor,
    pub entries: Vec<Entry>,
    pub selected: usize,
    pub top: usize,
    pub busy: bool,
    /// The credential store or the file failed. Entries live in memory only.
    pub temporary: bool,
    pub dirty: bool,
    queue: Vec<Change>,
}

impl Queries {
    /// Entries that match the search, newest first.
    pub fn shown(&self) -> Vec<&Entry> {
        let search = self.search.text.trim();
        self.entries
            .iter()
            .filter(|e| search.is_empty() || e.matches(search))
            .collect()
    }

    pub fn current(&self) -> Option<&Entry> {
        self.shown().get(self.selected).copied()
    }

    fn select(&mut self, index: usize, page: usize) {
        self.selected = index;
        self.top = self.top.min(index).max((index + 1).saturating_sub(page));
    }
}

/// An editor run is recorded when the preference is on and there is SQL.
/// It keeps the server name and database, never the login or a password.
pub fn editor_run(c: &Connection, sql: &str, enabled: bool, now: i64) -> Option<Entry> {
    (enabled && !sql.trim().is_empty()).then(|| Entry::new(now, &c.server_name(), &c.database, sql))
}

impl Connection {
    /// Only the query that `Studio::run` announced is recorded, once.
    pub fn take_run(&mut self, request: &Request) -> Option<Entry> {
        let entry = self.run.take();
        entry.filter(|_| matches!(request, Request::Query { .. }))
    }

    /// Opens an entry in a new tab. Its SQL is inserted, never executed. A
    /// truncated entry is incomplete, so it can only be copied.
    pub fn open_entry(&mut self, entry: &Entry, name: String) -> bool {
        if entry.truncated {
            return false;
        }
        self.add_tab(Document::new(name, &entry.sql));
        true
    }
}

impl Studio {
    pub fn queries_action(&mut self, act: Act, ctx: &mut Ctx<'_>) {
        let page = frame(self.size.get().0, self.size.get().1).1;
        let t = self.t();
        match act {
            Act::Toggle => {
                self.queries.open = !self.queries.open;
                if self.queries.open {
                    self.menu = None;
                    self.grid_focus = false;
                    self.desk.composing = false;
                    self.queries.selected = 0;
                    self.queries.top = 0;
                    self.sync_queries(ctx);
                }
            }
            Act::Select(i) if i < self.queries.shown().len() => self.queries.select(i, page),
            Act::Open => {
                let name = format!("{}{}.sql", t("Query", "Consulta"), self.next_tab);
                if let Some(entry) = self.queries.current().cloned()
                    && self.conn_mut().open_entry(&entry, name)
                {
                    self.next_tab += 1;
                    self.queries.open = false;
                    self.grid_focus = false;
                }
            }
            Act::Copy => {
                if let Some(entry) = self.queries.current() {
                    ctx.clipboard()
                        .write(ClipboardContent::plain_text(entry.sql.clone()));
                    self.doc_mut().status = Status::Copied;
                }
            }
            Act::Delete => {
                if let Some(id) = self.queries.current().map(|e| e.id) {
                    self.change_queries(Change::Delete(id), ctx);
                    let last = self.queries.shown().len().saturating_sub(1);
                    self.queries.select(self.queries.selected.min(last), page);
                }
            }
            Act::Clear if !self.queries.entries.is_empty() => {
                self.confirm = Some(Cmd::Queries(Act::Clear));
            }
            _ => {}
        }
    }

    pub fn clear_queries(&mut self, ctx: &mut Ctx<'_>) {
        self.change_queries(Change::Clear, ctx);
        self.queries.select(0, 1);
    }

    pub fn record_query(&mut self, entry: Entry, ctx: &mut Ctx<'_>) {
        self.change_queries(Change::Add(entry), ctx);
        if self.queries.open {
            self.queries.selected = 0;
            self.queries.top = 0;
        }
    }

    // The same pattern as the chat archive: apply now, write in the background,
    // keep failed changes queued in memory and warn until a retry succeeds.
    fn change_queries(&mut self, change: Change, ctx: &mut Ctx<'_>) {
        queries::apply(&mut self.queries.entries, &change);
        if self.checking_ui {
            return;
        }
        self.queries.dirty = true;
        self.queries.queue.push(change);
        self.sync_queries(ctx);
    }

    pub(crate) fn sync_queries(&mut self, ctx: &mut Ctx<'_>) {
        let history = &mut self.queries;
        if self.checking_ui || history.busy {
            return;
        }
        history.busy = true;
        let batch = std::mem::take(&mut history.queue);
        ctx.spawn(queries::sync(batch.clone()), move |s, result, ctx| {
            let history = &mut s.queries;
            history.busy = false;
            history.temporary = result.is_err();
            match result {
                Ok(mut records) => {
                    for change in &history.queue {
                        queries::apply(&mut records, change);
                    }
                    history.entries = records;
                    history.dirty = !history.queue.is_empty();
                    let last = history.shown().len().saturating_sub(1);
                    history.selected = history.selected.min(last);
                    if !history.queue.is_empty() {
                        s.sync_queries(ctx);
                    }
                    // An open command palette lists the entries that just loaded.
                    s.refresh_palette(false);
                }
                Err(_) => {
                    history.queue.splice(..0, batch);
                }
            }
            ctx.notify();
        });
    }

    /// Keys while the history dialog is open. Typing edits the search.
    pub fn queries_key(&mut self, k: &Keystroke, ctx: &mut Ctx<'_>) {
        let key = k.key.to_ascii_lowercase();
        let ctrl = k.ctrl || k.cmd;
        let page = frame(self.size.get().0, self.size.get().1).1;
        let count = self.queries.shown().len();
        let at = self.queries.selected;
        match key.as_str() {
            "h" if ctrl && k.shift => self.queries.open = false,
            "enter" => self.queries_action(Act::Open, ctx),
            "up" => self.queries.select(at.saturating_sub(1), page),
            "down" => self
                .queries
                .select((at + 1).min(count.saturating_sub(1)), page),
            "pageup" => self.queries.select(at.saturating_sub(page), page),
            "pagedown" => self
                .queries
                .select((at + page).min(count.saturating_sub(1)), page),
            "c" if ctrl && self.queries.search.selected().is_empty() => {
                self.queries_action(Act::Copy, ctx)
            }
            "c" | "x" if ctrl => {
                ctx.clipboard().write(ClipboardContent::plain_text(
                    self.queries.search.selected().into(),
                ));
                if key == "x" {
                    self.queries_text("");
                }
            }
            "v" if ctrl => {
                let text = ctx.clipboard().read().plain_text;
                self.queries_text(&text);
            }
            _ => {
                let before = self.queries.search.text.clone();
                self.queries.search.key(&key, ctrl, k.shift, false);
                if self.queries.search.text != before {
                    self.queries.select(0, page);
                }
            }
        }
    }

    pub fn queries_text(&mut self, text: &str) {
        let line = text.lines().next().unwrap_or_default();
        if self.queries.search.text.len() + line.len() <= 1024 {
            self.queries.search.replace(line, false);
            self.queries.selected = 0;
            self.queries.top = 0;
        }
    }

    pub fn queries_scroll(&mut self, dy: f32) {
        let page = frame(self.size.get().0, self.size.get().1).1;
        let max = self.queries.shown().len().saturating_sub(page);
        let step = if dy > 0. { -3 } else { 3 };
        self.queries.top = self.queries.top.saturating_add_signed(step).min(max);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::{
        db::{Auth, DbObject},
        preferences::Language,
        profiles::Profile,
    };

    fn server() -> Connection {
        let mut c = Connection::new(
            Profile {
                server: "tcp:db.example.com,1433".into(),
                auth: Auth::Sql,
                user: "reporting_login".into(),
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        c.database = "Sales".into();
        c
    }

    #[test]
    fn only_editor_runs_with_history_on_are_recorded() {
        let t = Language::En.translator();
        let mut c = server();
        let entry = editor_run(&c, "SELECT 1;", true, 5).unwrap();
        assert_eq!(
            (
                entry.server.as_str(),
                entry.database.as_str(),
                entry.sql.as_str()
            ),
            ("db.example.com", "Sales", "SELECT 1;")
        );
        assert!(
            !serde_json::to_string(&entry)
                .unwrap()
                .contains("reporting_login")
        );
        assert!(editor_run(&c, "  \n", true, 5).is_none());
        assert!(editor_run(&c, "SELECT 1;", false, 5).is_none());
        // Metadata, catalog, scripts, database creation and the chat use other requests.
        let others = [
            Request::Catalog {
                database: String::new(),
            },
            Request::Members {
                schema: "dbo".into(),
                name: "t".into(),
            },
            Request::Script {
                schema: "dbo".into(),
                name: "t".into(),
                action: "select".into(),
            },
            Request::Create {
                database: "x".into(),
            },
            Request::AgentQuery {
                provider: "ollama".into(),
                database: "Sales".into(),
                batches: vec!["SELECT 1;".into()],
                write: false,
            },
        ];
        for request in &others {
            c.run = Some(entry.clone());
            assert!(c.take_run(request).is_none());
            assert!(c.run.is_none());
        }
        // An explorer preview and a report run a query that nothing announced.
        c.set_catalog(
            vec![],
            vec![DbObject {
                schema: "dbo".into(),
                name: "Orders".into(),
                kind: "table".into(),
            }],
        );
        let preview = c.open_object(0, t, 100).unwrap();
        assert!(c.take_run(&preview).is_none());
        let query = Request::Query {
            batches: vec!["SELECT 1;".into()],
        };
        c.run = Some(entry.clone());
        assert!(c.take_run(&query) == Some(entry));
        assert!(c.take_run(&query).is_none());
        let sample = Connection::new(Profile::demo(), t);
        assert_eq!(
            editor_run(&sample, "SELECT 1;", true, 5).unwrap().server,
            ""
        );
    }

    #[test]
    fn reopening_an_entry_inserts_it_without_running() {
        let mut c = server();
        let entry = Entry::new(1, "db.example.com", "Sales", "DELETE FROM Orders;");
        let tabs = c.tabs.len();
        assert!(c.open_entry(&entry, "Query7.sql".into()));
        assert_eq!(c.tabs.len(), tabs + 1);
        assert_eq!(c.active, tabs);
        let doc = c.doc();
        assert_eq!(doc.editor.text, "DELETE FROM Orders;");
        assert_eq!(doc.name, "Query7.sql");
        assert!(matches!(doc.status, Status::Ready));
        assert!(doc.result.sets.is_empty() && doc.result.error.is_none());
        assert!(!c.busy && c.run.is_none());
        let long = Entry::new(1, "", "main", &"x".repeat(queries::MAX_SQL + 1));
        assert!(!c.open_entry(&long, "Query8.sql".into()));
        assert_eq!(c.tabs.len(), tabs + 1);
    }

    #[test]
    fn search_keeps_the_selection_on_matching_entries() {
        let mut q = Queries::default();
        for (n, sql) in [
            "SELECT 1;",
            "UPDATE Orders SET a = 1;",
            "SELECT * FROM Orders;",
        ]
        .iter()
        .enumerate()
        {
            queries::apply(
                &mut q.entries,
                &Change::Add(Entry::new(n as i64, "srv", "db", sql)),
            );
        }
        assert_eq!(q.shown().len(), 3);
        q.search = Editor::new("orders");
        let shown: Vec<_> = q.shown().iter().map(|e| e.sql.as_str()).collect();
        assert_eq!(shown, ["SELECT * FROM Orders;", "UPDATE Orders SET a = 1;"]);
        q.select(1, 10);
        assert_eq!(q.current().unwrap().sql, "UPDATE Orders SET a = 1;");
        q.search = Editor::new("nothing");
        assert!(q.current().is_none());
    }
}
