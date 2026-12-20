//! Connection → Live Activity Monitor (Ctrl+Shift+A): a tab that refreshes
//! sessions, blocking chains or Query Store's top queries every few seconds
//! while it is on screen. A refresh is fixed, read-only SQL on the
//! connection's own session, so it waits whenever that session runs anything
//! else, and it makes way for the user's run as a column lookup does. Ending
//! a session asks first, and on Production asks again.
use super::*;
use sql_studio::activity::{self, Refusal, Snapshot, Tick};
use std::time::{Duration, Instant};
use warpui::r#async::Timer;
use warpui::clipboard::ClipboardContent;

/// Monitor tickets carry this bit, so a column lookup's ticket never matches one.
const TICKET: u64 = 1 << 62;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum View {
    Sessions,
    Blocking,
    Top,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sort {
    Cpu,
    Duration,
    Reads,
}

impl Sort {
    fn wire(self) -> &'static str {
        match self {
            Self::Cpu => "cpu",
            Self::Duration => "duration",
            Self::Reads => "reads",
        }
    }
}

/// What the monitor's buttons, rows and dialogs do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mon {
    Open,
    View(View),
    Sort(Sort),
    /// Refresh every 2, 5 or 10 seconds.
    Every(u64),
    Pause,
    Refresh,
    Row(usize),
    Copy,
    /// Inserts the selected SQL in a new tab. Never runs it.
    OpenSql,
    /// Asks before ending the selected session.
    Kill,
    /// The second confirmation on a Production connection.
    KillProduction,
}

pub struct Monitor {
    pub ticket: u64,
    pub view: View,
    pub sort: Sort,
    pub every: u64,
    pub paused: bool,
    pub snapshot: Option<Snapshot>,
    pub error: Option<String>,
    /// The last refresh was skipped because the connection runs a query.
    pub waiting: bool,
    /// Local time of the last refresh, for its label.
    pub refreshed: Option<String>,
    last: Option<Instant>,
    /// A refresh is in flight.
    pub loading: bool,
    pub selected: usize,
    pub top: usize,
    /// The session the kill confirmation is about, as the user saw it.
    pub kill: Option<activity::Session>,
}

impl Monitor {
    pub fn new(paused: bool) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            ticket: TICKET | NEXT.fetch_add(1, Ordering::Relaxed),
            view: View::Sessions,
            sort: Sort::Cpu,
            every: 5,
            paused,
            snapshot: None,
            error: None,
            waiting: false,
            refreshed: None,
            last: None,
            loading: false,
            selected: 0,
            top: 0,
            kill: None,
        }
    }

    /// The blocking chains of the last refresh.
    pub fn tree(&self) -> Vec<activity::Node> {
        self.snapshot
            .as_ref()
            .map_or_else(Vec::new, |s| activity::blocking_tree(&s.sessions))
    }

    /// Lines of the current view, for scrolling and selection.
    pub fn len(&self) -> usize {
        let Some(s) = &self.snapshot else {
            return 0;
        };
        match self.view {
            View::Sessions => s.sessions.len(),
            View::Blocking => self.tree().len(),
            View::Top => s.top.len(),
        }
    }

    /// The session on the selected line of Sessions or Blocking.
    pub fn session(&self) -> Option<&activity::Session> {
        let s = self.snapshot.as_ref()?;
        match self.view {
            View::Sessions => s.sessions.get(self.selected),
            View::Blocking => s.sessions.get(self.tree().get(self.selected)?.session?),
            View::Top => None,
        }
    }

    /// The SQL on the selected line, for Copy SQL and Open SQL in a new tab.
    pub fn sql(&self) -> Option<&str> {
        let text = match self.view {
            View::Top => self.snapshot.as_ref()?.top.get(self.selected)?.sql.as_str(),
            _ => self.session()?.sql.as_str(),
        };
        (!text.trim().is_empty()).then_some(text)
    }

    /// Why the selected session cannot be ended, if it cannot.
    pub fn refusal(&self) -> Option<Refusal> {
        let spid = self.snapshot.as_ref()?.spid;
        activity::can_kill(self.session()?, spid).err()
    }
}

pub fn refusal_text(refusal: Refusal, t: Translate) -> &'static str {
    match refusal {
        Refusal::Own => t(
            "This is SQL Studio's own session.",
            "Es la propia sesión de SQL Studio.",
        ),
        Refusal::System => t(
            "System sessions cannot be ended from SQL Studio.",
            "Las sesiones del sistema no se terminan desde SQL Studio.",
        ),
    }
}

impl Connection {
    /// The tab of this connection that holds its monitor.
    pub fn monitor_tab(&self) -> Option<usize> {
        self.tabs.iter().position(|d| d.monitor.is_some())
    }

    /// The connection runs something the monitor must not interrupt. A
    /// refresh of its own is not that.
    pub(crate) fn busy_for_monitor(&self) -> bool {
        self.busy && !self.lookup.as_ref().is_some_and(|(n, _)| n & TICKET != 0)
    }
}

impl Studio {
    pub fn monitor_action(&mut self, act: Mon, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if act == Mon::Open {
            return self.open_monitor(ctx);
        }
        let Some(m) = self.doc_mut().monitor.as_deref_mut() else {
            return;
        };
        match act {
            Mon::Open => {}
            Mon::View(view) => {
                if m.view != view {
                    m.view = view;
                    m.selected = 0;
                    m.top = 0;
                    // Top queries come from another query: fetch them now.
                    m.last = None;
                }
            }
            Mon::Sort(sort) => {
                m.sort = sort;
                m.last = None;
            }
            Mon::Every(seconds) => m.every = seconds,
            Mon::Pause => {
                m.paused = !m.paused;
                m.waiting = false;
            }
            Mon::Refresh => {
                m.last = None;
                m.paused = false;
            }
            Mon::Row(i) if i < m.len() => {
                m.selected = i;
                self.grid_focus = true;
            }
            Mon::Row(_) => {}
            Mon::Copy => {
                if let Some(sql) = m.sql().map(str::to_owned) {
                    ctx.clipboard().write(ClipboardContent::plain_text(sql));
                    self.notice = Some((t("SQL copied", "SQL copiado").into(), false));
                }
            }
            Mon::OpenSql => {
                if let Some(sql) = m.sql().map(str::to_owned) {
                    let name = format!("{}{}.sql", t("Query", "Consulta"), self.next_tab);
                    self.next_tab += 1;
                    // Inserted as text, like a history entry: nothing runs it.
                    self.conn_mut().add_tab(Document::new(name, &sql));
                    self.grid_focus = false;
                }
            }
            Mon::Kill => {
                let Some(session) = m.session().cloned() else {
                    return;
                };
                if let Some(refusal) = m.refusal() {
                    self.notice = Some((refusal_text(refusal, t).into(), true));
                    return;
                }
                m.kill = Some(session);
                self.menu = None;
                self.confirm = Some(Cmd::Monitor(Mon::Kill));
            }
            Mon::KillProduction => {}
        }
        ctx.notify();
    }

    /// Opens this connection's monitor, or brings its tab forward.
    pub fn open_monitor(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if self.conn().demo() {
            self.notice = Some((
                t(
                    "The Activity Monitor needs SQL Server. The SQLite sample has no sessions to watch.",
                    "El monitor de actividad requiere SQL Server. El ejemplo SQLite no tiene sesiones que observar.",
                )
                .into(),
                true,
            ));
            return;
        }
        if self.conn().driver.is_none() {
            return self.error(t(
                "Connect to a server to continue.",
                "Abre una conexión para continuar.",
            ));
        }
        if let Some(tab) = self.conn().monitor_tab() {
            self.conn_mut().active = tab;
            self.grid_focus = false;
            return;
        }
        self.add_monitor(false, ctx);
    }

    /// A monitor tab on the current connection, and its refresh timer.
    pub(crate) fn add_monitor(&mut self, paused: bool, ctx: &mut Ctx<'_>) -> u64 {
        let t = self.t();
        let monitor = Monitor::new(paused);
        let ticket = monitor.ticket;
        let mut doc = Document::new(t("Activity Monitor", "Monitor de actividad").into(), "");
        doc.monitor = Some(Box::new(monitor));
        self.conn_mut().add_tab(doc);
        self.grid_focus = true;
        let ui = ctx.spawner();
        ctx.spawn(
            async move {
                loop {
                    Timer::after(Duration::from_millis(250)).await;
                    let open = ui.spawn(move |s, ctx| s.monitor_tick(ticket, ctx)).await;
                    if !matches!(open, Ok(true)) {
                        break;
                    }
                }
            },
            |_, _, _| {},
        );
        ticket
    }

    /// The connection and tab of a monitor.
    fn find_monitor(&self, ticket: u64) -> Option<(usize, usize)> {
        self.connections.iter().enumerate().find_map(|(i, c)| {
            c.tabs
                .iter()
                .position(|d| d.monitor.as_ref().is_some_and(|m| m.ticket == ticket))
                .map(|tab| (i, tab))
        })
    }

    /// One step of the refresh timer. Returns false once the tab is closed.
    fn monitor_tick(&mut self, ticket: u64, ctx: &mut Ctx<'_>) -> bool {
        let Some((i, tab)) = self.find_monitor(ticket) else {
            return false;
        };
        // Only while the tab is on screen, and never under a dialog, Compare
        // schemas included: its Run then never finds a refresh holding the session.
        let visible = self.current == i
            && self.connections[i].active == tab
            && self.confirm.is_none()
            && self.form.is_none()
            && self.desk.prompt.is_none()
            && self.compare.is_none();
        let c = &mut self.connections[i];
        let busy = c.busy || c.cancelling || c.opening.is_some();
        let users = c.busy_for_monitor();
        let driver = c.driver.is_some();
        let Some(m) = c.tabs[tab].monitor.as_deref_mut() else {
            return false;
        };
        let step = activity::tick(
            m.paused,
            visible,
            busy,
            m.last,
            Instant::now(),
            Duration::from_secs(m.every),
        );
        let waiting = step == Tick::Busy && users;
        if m.waiting != waiting {
            m.waiting = waiting;
            ctx.notify();
        }
        if step != Tick::Refresh || !driver {
            return true;
        }
        self.refresh_monitor(i, tab, ctx);
        true
    }

    /// Starts one refresh as a lookup: a user's run cancels it and starts right after.
    fn refresh_monitor(&mut self, i: usize, tab: usize, ctx: &mut Ctx<'_>) {
        let language = self.preferences.language;
        let c = &mut self.connections[i];
        let Some(m) = c.tabs[tab].monitor.as_deref_mut() else {
            return;
        };
        let Some(driver) = &c.driver else {
            return;
        };
        let request = Request::Monitor {
            view: if m.view == View::Top {
                "top"
            } else {
                "sessions"
            },
            sort: m.sort.wire(),
        };
        let ticket = m.ticket;
        let view = m.view;
        m.last = Some(Instant::now());
        m.loading = true;
        let task = driver.send_localized(request, language);
        let id = c.id;
        c.busy = true;
        c.lookup = Some((ticket, (String::new(), String::new(), String::new())));
        ctx.spawn(task, move |s, result, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let c = &mut s.connections[i];
            if c.lookup.take_if(|(n, _)| *n == ticket).is_none() {
                return;
            }
            c.busy = false;
            c.cancelling = false;
            let reply = result.unwrap_or_else(|e| Reply {
                error: Some(e.to_string()),
                ..Default::default()
            });
            if !reply.connected {
                c.driver = None;
            }
            c.track(&reply);
            s.monitor_loaded(ticket, view, reply);
            s.after_lookup(i, ctx);
            ctx.notify();
        });
    }

    /// A refresh came back: its sessions or top queries replace the last ones.
    pub(crate) fn monitor_loaded(&mut self, ticket: u64, view: View, reply: Reply) {
        let Some((i, tab)) = self.find_monitor(ticket) else {
            return;
        };
        let Some(m) = self.connections[i].tabs[tab].monitor.as_deref_mut() else {
            return;
        };
        m.loading = false;
        // A refresh that made way for the user's run keeps what was on screen.
        if reply.cancelled {
            m.last = None;
            return;
        }
        if let Some(e) = reply.error {
            m.error = Some(e);
            return;
        }
        m.error = None;
        if let Some(mut snapshot) = reply.monitor {
            let previous = m.snapshot.take();
            // Each view keeps the list the other query brought last time.
            if let Some(previous) = previous {
                if view == View::Top {
                    snapshot.sessions = previous.sessions;
                } else {
                    snapshot.top = previous.top;
                    snapshot.store = snapshot.store.or(previous.store);
                }
            }
            m.snapshot = Some(snapshot);
            m.refreshed = Some(chrono::Local::now().format("%H:%M:%S").to_string());
            m.selected = m.selected.min(m.len().saturating_sub(1));
        }
    }

    /// Arrow keys, Page Up and Down, Home and End move through the list.
    pub(crate) fn monitor_key(&mut self, key: &str, page: usize) {
        let Some(m) = self.doc_mut().monitor.as_deref_mut() else {
            return;
        };
        let last = m.len().saturating_sub(1);
        m.selected = match key {
            "up" => m.selected.saturating_sub(1),
            "down" => (m.selected + 1).min(last),
            "pageup" => m.selected.saturating_sub(page),
            "pagedown" => (m.selected + page).min(last),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        m.top = m
            .top
            .min(m.selected)
            .max((m.selected + 1).saturating_sub(page));
        self.grid_focus = true;
    }

    pub(crate) fn monitor_scroll(&mut self, dy: f32, page: usize) {
        let Some(m) = self.doc_mut().monitor.as_deref_mut() else {
            return;
        };
        let max = m.len().saturating_sub(page);
        m.top = if dy > 0. {
            m.top.saturating_sub(3)
        } else if dy < 0. {
            (m.top + 3).min(max)
        } else {
            m.top
        };
    }

    /// The user confirmed ending the session in the dialog.
    pub(crate) fn kill_confirmed(&mut self, production_checked: bool, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let language = self.preferences.language;
        let c = self.conn();
        let Some(tab) = c.monitor_tab() else {
            return;
        };
        if c.production() && !production_checked {
            // Ending a session is destructive: Production asks once more.
            self.confirm = Some(Cmd::Monitor(Mon::KillProduction));
            return;
        }
        let c = self.conn_mut();
        let Some(m) = c.tabs[tab].monitor.as_deref_mut() else {
            return;
        };
        let Some(session) = m.kill.take() else {
            return;
        };
        let spid = m.snapshot.as_ref().map_or(0, |s| s.spid);
        if let Err(refusal) = activity::can_kill(&session, spid) {
            self.notice = Some((refusal_text(refusal, t).into(), true));
            return;
        }
        if c.busy {
            self.notice = Some((
                t(
                    "Wait for the running query to finish.",
                    "Espera a que termine la consulta en curso.",
                )
                .into(),
                true,
            ));
            return;
        }
        let Some(driver) = &c.driver else {
            return;
        };
        let request = Request::Kill {
            session: session.id,
            login: session.login.clone(),
            since: session.login_time.clone(),
        };
        let task = driver.send_localized(request, language);
        let id = c.id;
        c.busy = true;
        ctx.spawn(task, move |s, result, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let c = &mut s.connections[i];
            c.busy = false;
            let reply = result.unwrap_or_else(|e| Reply {
                error: Some(e.to_string()),
                ..Default::default()
            });
            if !reply.connected {
                c.driver = None;
            }
            s.notice = Some(match reply.error {
                Some(e) => (e, true),
                None => (
                    reply.messages.last().cloned().unwrap_or_else(|| {
                        format!(
                            "{} {}",
                            s.t()("Session ended:", "Sesión terminada:"),
                            session.id
                        )
                    }),
                    false,
                ),
            });
            // Show the result of the kill right away.
            if let Some(tab) = s.connections[i].monitor_tab()
                && let Some(m) = s.connections[i].tabs[tab].monitor.as_deref_mut()
            {
                m.last = None;
            }
            ctx.notify();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::activity::Session;
    use sql_studio::preferences::Language;

    fn snapshot() -> Snapshot {
        let session = |id: i32, blocked_by: i32, user_process: bool, sql: &str| Session {
            id,
            blocked_by,
            user_process,
            login: format!("login{id}"),
            sql: sql.into(),
            ..Default::default()
        };
        Snapshot {
            spid: 58,
            sessions: vec![
                session(64, 61, true, "UPDATE dbo.Orders SET Total = 0;"),
                session(61, 0, true, "BEGIN TRAN;"),
                session(12, 0, false, ""),
                session(70, 0, true, "  "),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn selection_follows_the_view_and_its_sql() {
        let mut m = Monitor::new(true);
        assert_eq!(m.len(), 0);
        m.snapshot = Some(snapshot());
        assert_eq!(m.len(), 4);
        assert_eq!(m.sql(), Some("UPDATE dbo.Orders SET Total = 0;"));
        m.selected = 3;
        assert_eq!(m.sql(), None, "blank SQL is not copied or opened");
        m.view = View::Blocking;
        m.selected = 0;
        assert_eq!(m.len(), 2);
        assert_eq!(
            m.session().map(|s| s.id),
            Some(61),
            "the head blocker first"
        );
        assert_eq!(m.sql(), Some("BEGIN TRAN;"));
        m.view = View::Top;
        assert_eq!((m.len(), m.session().is_none()), (0, true));
    }

    #[test]
    fn the_kill_button_refuses_system_sessions() {
        let mut m = Monitor::new(true);
        m.snapshot = Some(snapshot());
        m.selected = 1;
        assert_eq!(m.refusal(), None);
        m.selected = 2;
        assert_eq!(m.refusal(), Some(Refusal::System));
        let t = Language::Es.translator();
        assert!(refusal_text(Refusal::Own, t).contains("SQL Studio"));
    }

    #[test]
    fn a_monitor_refresh_is_not_a_query_the_monitor_waits_for() {
        let mut c = Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        assert!(!c.busy_for_monitor());
        // A user's query: the monitor skips its refresh and says so.
        c.busy = true;
        assert!(c.busy_for_monitor());
        // Its own refresh, held like a column lookup: a user's run still starts.
        c.lookup = Some((Monitor::new(true).ticket, Default::default()));
        assert!(!c.busy_for_monitor());
        assert!(c.accepts(), "a refresh makes way for the user's run");
        // A column lookup's ticket never looks like a monitor's.
        c.lookup = Some((7, Default::default()));
        assert!(c.busy_for_monitor());
    }

    fn refreshing(c: &mut Connection) {
        c.busy = true;
        c.lookup = Some((Monitor::new(true).ticket, Default::default()));
    }

    #[test]
    fn a_run_during_a_monitor_refresh_still_passes_the_gate_and_the_guard() {
        use sql_studio::profiles::Environment;
        for environment in [Environment::Test, Environment::Production] {
            let mut c = Connection::new(
                Profile {
                    server: "prod-sql".into(),
                    auth: Auth::Windows,
                    environment,
                    ..Profile::demo()
                },
                Language::En.translator(),
            );
            refreshing(&mut c);
            assert!(!c.busy_for_monitor());
            // The refresh makes way like a column lookup, so the run would
            // start: it waits for the run gate, then on Production the guard.
            assert!(c.accepts() && c.gates_run());
            assert_eq!(c.guards_run(), environment == Environment::Production);
            // A run already waits behind the refresh: nothing else starts.
            c.deferred = Some(Deferred {
                tab: 0,
                request: Request::Query { batches: vec![] },
                new_query: None,
                run: None,
            });
            assert!(!c.accepts() && !c.gates_run() && !c.guards_run());
        }
    }

    #[test]
    fn schema_compare_refuses_a_session_a_refresh_holds_and_the_monitor_waits_for_it() {
        use crate::studio::compare::Compare;
        let mut c = Connection::new(
            Profile {
                server: "sql-dev01".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        c.database = "Sales".into();
        let mut compare = Compare::default();
        for (side, schema) in compare.sides.iter_mut().zip(["dev", "test"]) {
            side.connection = Some(c.id);
            side.database = "Sales".into();
            side.schema = Editor::new(schema);
        }
        let t = Language::En.translator();
        let check = |c: &Connection| compare.check(std::slice::from_ref(c), t).unwrap_err();
        // A refresh holds the session like a lookup. Compare's Run refuses at
        // once and sends nothing: it neither interleaves nor waits.
        refreshing(&mut c);
        assert!(check(&c).contains("Wait for the running operation"));
        // Back from the refresh, Run gets past the busy check.
        c.busy = false;
        c.lookup = None;
        assert!(check(&c).contains("Connect first"));
        // A compare read holds the session without a lookup: the monitor skips
        // its refreshes and says so until the read is back.
        c.busy = true;
        assert!(c.busy_for_monitor());
    }

    #[test]
    fn the_monitor_waits_while_grid_changes_apply() {
        let mut c = Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        // Apply holds the session without a lookup, as send_edits does.
        c.busy = true;
        assert!(c.lookup.is_none() && c.busy_for_monitor());
        // So the refresh timer reports the user's operation and sends nothing.
        let now = Instant::now();
        let step = activity::tick(false, true, c.busy, None, now, Duration::from_secs(2));
        assert_eq!(step, Tick::Busy);
        // Nor does a user run start during Apply: it is neither gated nor guarded.
        assert!(!c.accepts() && !c.gates_run());
    }
}
