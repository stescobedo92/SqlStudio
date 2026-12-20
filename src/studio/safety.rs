//! Production connections and open transactions. Both protect the user's own
//! work: the guard asks before SQL that it cannot prove read-only runs on a
//! Production connection, and SQL Studio never ends a session with an open
//! transaction without asking.
use super::*;
use sql_studio::editor::Batch;
use sql_studio::profiles::Environment;
use warpui::platform::TerminationMode;

/// A script that waits for the Production check or for the user's answer.
pub struct Guarded {
    id: u64,
    tab: usize,
    origin: usize,
    batches: Vec<Batch>,
    ticket: u64,
    /// The query history entry, recorded once the confirmed script runs.
    run: Option<sql_studio::history::queries::Entry>,
}

impl Connection {
    /// A user request can start now: the session is idle, or it only runs an
    /// autocompletion lookup that makes way for it (see `Studio::request_at`).
    pub fn accepts(&self) -> bool {
        !self.busy || self.lookup.is_some() && self.deferred.is_none()
    }

    /// An editor run on Production waits for the guard whenever it would start,
    /// including right after a column lookup it interrupts.
    pub fn guards_run(&self) -> bool {
        self.production() && self.accepts()
    }

    /// Hands a confirmed script to its tab: error lines count from its origin
    /// and the query history records it like any other editor run.
    fn release(&mut self, g: Guarded) -> Option<(usize, Request)> {
        if !self.accepts() || g.tab >= self.tabs.len() {
            return None;
        }
        self.tabs[g.tab].origin = g.origin;
        self.run = g.run;
        Some((g.tab, Request::Query { batches: g.batches }))
    }

    pub fn environment(&self) -> Environment {
        if self.demo() || self.scratch() {
            Environment::None
        } else {
            self.profile.environment
        }
    }

    pub fn production(&self) -> bool {
        self.environment() == Environment::Production
    }

    /// Follows @@TRANCOUNT from a driver reply. A closed session has none.
    pub fn track(&mut self, reply: &Reply) {
        if !reply.connected {
            self.transactions = 0;
        } else if let Some(count) = reply.transactions {
            self.transactions = count;
        }
    }

    /// Disconnect and Delete connection first ask to commit or roll back.
    pub fn ends_with_transaction(&self, cmd: Cmd) -> bool {
        matches!(cmd, Cmd::Disconnect | Cmd::Remove) && self.transactions > 0
    }

    /// Where a Production run or a transaction choice applies.
    pub fn target(&self, t: Translate) -> String {
        let database = if self.database.is_empty() {
            t("default database", "base predeterminada")
        } else {
            &self.database
        };
        let title = self.title(t);
        let server = title.split(" · ").next().unwrap_or_default();
        format!("{server} · {database}")
    }
}

pub fn transaction_count(count: u32, t: Translate) -> String {
    if count == 1 {
        t("Open transaction", "Transacción abierta").into()
    } else {
        format!(
            "{} ({count})",
            t("Open transactions", "Transacciones abiertas")
        )
    }
}

/// Connections whose session would lose an open transaction on exit.
pub fn open_sessions(connections: &[Connection]) -> usize {
    connections.iter().filter(|c| c.transactions > 0).count()
}

impl Studio {
    pub fn open_transactions(&self) -> usize {
        open_sessions(&self.connections)
    }

    /// A long-lived worker without a database connection that only parses SQL.
    pub(super) fn parser(&mut self) -> Option<&Bridge> {
        if self.parser.is_none() {
            self.parser = Bridge::open(self.t()).ok();
        }
        self.parser.as_ref()
    }

    /// On a Production connection, checks the script before it runs. Unless
    /// every statement is read-only, the user confirms the run first.
    pub(super) fn guard(
        &mut self,
        origin: usize,
        batches: Vec<Batch>,
        run: Option<sql_studio::history::queries::Entry>,
        ctx: &mut Ctx<'_>,
    ) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let language = self.preferences.language;
        let copy = batches
            .iter()
            .map(|b| Batch {
                text: b.text.clone(),
                count: b.count,
                line: b.line,
            })
            .collect();
        self.guarded = Some(Guarded {
            id: self.conn().id,
            tab: self.conn().active,
            origin,
            batches,
            ticket,
            run,
        });
        let task = if self.parsing {
            None
        } else {
            self.parser()
                .map(|parser| parser.send_localized(Request::Classify { batches: copy }, language))
        };
        let Some(task) = task else {
            return self.ask_production();
        };
        self.parsing = true;
        ctx.spawn(task, move |s, reply, ctx| {
            s.parsing = false;
            if reply.is_err() {
                s.parser = None;
            }
            if s.guarded.as_ref().is_some_and(|g| g.ticket == ticket) {
                if reply.is_ok_and(|r| r.read_only && r.error.is_none()) {
                    s.run_guarded(ctx);
                } else {
                    s.ask_production();
                }
            }
            ctx.notify();
        });
    }

    fn ask_production(&mut self) {
        if self.confirm.is_some() || self.form.is_some() || self.desk.prompt.is_some() || self.about
        {
            self.guarded = None;
            return;
        }
        self.menu = None;
        self.confirm = Some(Cmd::RunProduction);
    }

    pub fn drop_guarded(&mut self) {
        self.guarded = None;
    }

    /// The connection a Production confirmation is about.
    pub fn guarded(&self) -> Option<&Connection> {
        let id = self.guarded.as_ref()?.id;
        self.connections.iter().find(|c| c.id == id)
    }

    /// Runs exactly the checked batches, never the editor's current text.
    pub fn run_guarded(&mut self, ctx: &mut Ctx<'_>) {
        let Some(g) = self.guarded.take() else {
            return;
        };
        let Some(i) = self.index_of(g.id) else {
            return;
        };
        let c = &mut self.connections[i];
        if c.driver.is_none() {
            return;
        }
        let Some((tab, request)) = c.release(g) else {
            return;
        };
        if self.current == i {
            self.show_output = true;
        }
        self.request_at(i, tab, request, None, ctx);
    }

    /// Commits or rolls back with fixed SQL, then continues with `then`.
    pub fn end_transaction(
        &mut self,
        i: usize,
        commit: bool,
        then: Option<Cmd>,
        ctx: &mut Ctx<'_>,
    ) {
        let t = self.t();
        let language = self.preferences.language;
        let c = &mut self.connections[i];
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
        let id = c.id;
        let action = if commit { "commit" } else { "rollback" };
        let task = driver.send_localized(Request::Transaction { action }, language);
        c.busy = true;
        ctx.spawn(task, move |s, reply, ctx| {
            let Some(i) = s.index_of(id) else {
                return s.exit_step(then, ctx);
            };
            let t = s.t();
            let c = &mut s.connections[i];
            c.busy = false;
            let reply = reply.unwrap_or_else(|e| Reply {
                error: Some(e.to_string()),
                ..Default::default()
            });
            if !reply.connected {
                c.driver = None;
            }
            c.track(&reply);
            let ended = reply.error.is_none() && c.transactions == 0;
            s.notice = Some(match &reply.error {
                Some(e) => (e.clone(), true),
                None if commit => (
                    t("Transaction committed", "Transacción confirmada").into(),
                    false,
                ),
                None => (
                    t("Transaction rolled back", "Transacción revertida").into(),
                    false,
                ),
            });
            match then {
                Some(Cmd::Exit) => s.exit_step(then, ctx),
                Some(Cmd::Disconnect) if ended => {
                    s.connections[i].disconnect();
                    s.restore_next(ctx);
                }
                Some(Cmd::Remove) if ended && s.confirm.is_none() && s.form.is_none() => {
                    s.current = i;
                    s.confirm = Some(Cmd::Remove);
                }
                _ => {}
            }
            ctx.notify();
        });
    }

    /// Exits once every rollback started for exiting has answered. Closing
    /// the app ends each session, which also rolls back what is left.
    fn exit_step(&mut self, then: Option<Cmd>, ctx: &mut Ctx<'_>) {
        if then == Some(Cmd::Exit) {
            self.exiting = self.exiting.saturating_sub(1);
            if self.exiting == 0 {
                ctx.terminate_app(TerminationMode::ForceTerminate, None);
            }
        }
    }

    /// Rolls back each idle session with an open transaction, then exits.
    pub fn exit_after_rollback(&mut self, ctx: &mut Ctx<'_>) {
        let idle: Vec<usize> = (0..self.connections.len())
            .filter(|&i| {
                let c = &self.connections[i];
                c.transactions > 0 && c.driver.is_some() && !c.busy
            })
            .collect();
        if idle.is_empty() {
            return ctx.terminate_app(TerminationMode::ForceTerminate, None);
        }
        self.exiting = idle.len();
        for i in idle {
            self.end_transaction(i, false, Some(Cmd::Exit), ctx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::preferences::Language;

    fn production() -> Connection {
        Connection::new(
            Profile {
                server: "prod-sql".into(),
                database: "Sales".into(),
                auth: Auth::Windows,
                environment: Environment::Production,
                ..Profile::demo()
            },
            Language::En.translator(),
        )
    }

    #[test]
    fn only_tagged_server_connections_are_production() {
        let t = Language::En.translator();
        let c = production();
        assert!(c.production());
        assert_eq!(c.target(t), "prod-sql · Sales");
        let sample = Connection::new(Profile::demo(), t);
        assert_eq!(sample.environment(), Environment::None);
        let mut untagged = production();
        untagged.profile.environment = Environment::Test;
        assert!(!untagged.production());
    }

    #[test]
    fn transaction_count_follows_replies_and_ends_with_the_session() {
        let t = Language::Es.translator();
        let mut c = production();
        let reply = |connected, transactions| Reply {
            connected,
            transactions,
            ..Default::default()
        };
        c.track(&reply(true, Some(2)));
        assert_eq!(c.transactions, 2);
        assert_eq!(
            transaction_count(c.transactions, t),
            "Transacciones abiertas (2)"
        );
        // A catalog reply has no count and leaves it in place.
        c.track(&reply(true, None));
        assert_eq!(c.transactions, 2);
        assert!(c.ends_with_transaction(Cmd::Disconnect) && c.ends_with_transaction(Cmd::Remove));
        assert!(!c.ends_with_transaction(Cmd::Close(0)));
        assert_eq!(open_sessions(std::slice::from_ref(&c)), 1);
        c.track(&reply(false, Some(5)));
        assert_eq!(c.transactions, 0);
        assert!(!c.ends_with_transaction(Cmd::Disconnect));
        c.track(&reply(true, Some(1)));
        assert_eq!(transaction_count(c.transactions, t), "Transacción abierta");
        c.disconnect();
        assert_eq!((c.transactions, open_sessions(&[c])), (0, 0));
    }

    /// An autocompletion lookup keeps the session busy but makes way for a run.
    fn looking_up_columns(c: &mut Connection) {
        c.busy = true;
        c.lookup = Some((1, crate::suggest::column_key("Sales", "dbo", "Orders")));
    }

    fn confirmed(c: &Connection, sql: &str) -> Guarded {
        Guarded {
            id: c.id,
            tab: 0,
            origin: 7,
            batches: vec![sql.into()],
            ticket: 1,
            run: Some(sql_studio::history::queries::Entry::new(
                1, "prod-sql", "Sales", sql,
            )),
        }
    }

    #[test]
    fn a_production_run_during_a_column_lookup_still_waits_for_the_guard() {
        let mut c = production();
        assert!(c.accepts() && c.guards_run());
        // The lookup makes way for the run, so the run would start: guard it.
        looking_up_columns(&mut c);
        assert!(c.accepts(), "a lookup makes way for a run");
        assert!(c.guards_run(), "a run that starts on Production is guarded");
        // A queued request already holds the slot, so nothing else starts.
        c.deferred = Some(Deferred {
            tab: 0,
            request: Request::Query { batches: vec![] },
            new_query: None,
            run: None,
        });
        assert!(!c.accepts());
        // A user's own operation runs: a new run is ignored, not guarded.
        c.deferred = None;
        c.lookup = None;
        assert!(!c.accepts() && !c.guards_run());
    }

    #[test]
    fn a_confirmed_production_run_is_recorded_in_query_history() {
        let mut c = production();
        looking_up_columns(&mut c);
        let (tab, request) = c
            .release(confirmed(&c, "DELETE FROM Orders WHERE Id = 1;"))
            .expect("a column lookup makes way for the confirmed run");
        assert_eq!((tab, c.tabs[0].origin), (0, 7));
        let recorded = c.take_run(&request).expect("recorded like any editor run");
        assert_eq!(recorded.sql, "DELETE FROM Orders WHERE Id = 1;");
        // While the user's own operation runs, nothing is released or recorded.
        let mut busy = production();
        busy.busy = true;
        assert!(busy.release(confirmed(&busy, "SELECT 1;")).is_none());
        assert!(busy.run.is_none());
    }
}
