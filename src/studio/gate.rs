//! The run gate protects data on every SQL Server connection, whatever its
//! environment tag. Before an editor run starts, the analysis worker reads the
//! exact batches that would run. An UPDATE or DELETE without WHERE asks first,
//! and so does a script the analysis cannot read, because then nothing is
//! proven. A script that passes, or that the user confirms, continues to the
//! Production guard unchanged: the gate never decides for the guard. On a
//! Production connection such a script asks twice, once per risk, and the run
//! executes exactly the batches both checks saw.
//!
//! The gate is a step in front of `Studio::guard`. It doesn't change `guard`,
//! `release`, `accepts` or `guards_run`: it calls them as an editor run would.
use super::*;
use sql_studio::analysis::{Verdict, verdict};
use sql_studio::editor::Batch;
use sql_studio::history::queries::Entry;

/// A script that waits for the run gate or for the user's answer.
pub struct Gated {
    pub(super) id: u64,
    pub(super) tab: usize,
    origin: usize,
    batches: Vec<Batch>,
    run: Option<Entry>,
    ticket: u64,
    /// What the analysis found, once it answered.
    pub verdict: Option<Verdict>,
}

/// Where checked batches go next.
pub(super) enum Next {
    /// To the Production guard, which checks them itself and may ask.
    Guard(Gated),
    /// To the session, on this tab.
    Run(usize, Request),
    /// Nowhere: the session is gone or busy with the user's own operation.
    Drop,
}

impl Connection {
    /// An editor run on a SQL Server connection waits for the run gate
    /// whenever it would start, including right after a column lookup it
    /// interrupts. The SQLite sample, in memory and in its own dialect, is
    /// not gated.
    pub fn gates_run(&self) -> bool {
        !self.demo() && self.accepts()
    }

    /// Hands batches that passed the gate on, unchanged. When the run would
    /// start on Production they go to the guard; elsewhere they run, recorded
    /// in the query history like any editor run.
    pub(super) fn pass_gate(&mut self, g: Gated) -> Next {
        if g.tab >= self.tabs.len() {
            return Next::Drop;
        }
        if self.guards_run() {
            return Next::Guard(g);
        }
        if !self.accepts() {
            return Next::Drop;
        }
        self.tabs[g.tab].origin = g.origin;
        self.run = g.run;
        Next::Run(g.tab, Request::Query { batches: g.batches })
    }
}

impl Studio {
    /// The step in front of the Production guard. Keeps the batches, then has
    /// the analysis worker read them.
    pub(super) fn gate(
        &mut self,
        origin: usize,
        batches: Vec<Batch>,
        run: Option<Entry>,
        ctx: &mut Ctx<'_>,
    ) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        self.lint.gate = Some(Gated {
            id: self.conn().id,
            tab: self.conn().active,
            origin,
            batches,
            run,
            ticket: TICKET.fetch_add(1, Ordering::Relaxed),
            verdict: None,
        });
        // The worker answers one request at a time. This run goes next.
        if self.lint.busy {
            self.lint.gate_waiting = true;
            return;
        }
        self.start_gate(ctx);
    }

    pub(super) fn start_gate(&mut self, ctx: &mut Ctx<'_>) {
        self.lint.gate_waiting = false;
        let Some(g) = &self.lint.gate else {
            return;
        };
        let (ticket, copy) = (g.ticket, super::analysis::copy(&g.batches));
        let language = self.preferences.language;
        let Some(worker) = self.analysis_worker() else {
            return self.judge(ticket, None, ctx);
        };
        let task = worker.send_localized(Request::Analyze { batches: copy }, language);
        self.lint.busy = true;
        ctx.spawn(task, move |s, reply, ctx| {
            s.lint.busy = false;
            if reply.is_err() {
                s.lint.worker = None;
            }
            s.judge(ticket, reply.ok(), ctx);
            s.after_analysis(ctx);
            ctx.notify();
        });
    }

    /// Applies the analysis to the waiting run. An answer for an earlier
    /// run, which a newer F5 replaced, changes nothing.
    fn judge(&mut self, ticket: u64, reply: Option<Reply>, ctx: &mut Ctx<'_>) {
        let Some(g) = self.lint.gate.as_mut().filter(|g| g.ticket == ticket) else {
            return;
        };
        match verdict(&g.batches, reply.as_ref(), g.origin) {
            Verdict::Pass => {
                if let Some(g) = self.lint.gate.take() {
                    self.continue_run(g, ctx);
                }
            }
            other => {
                g.verdict = Some(other);
                self.ask_unfiltered();
            }
        }
    }

    fn ask_unfiltered(&mut self) {
        if self.confirm.is_some() || self.form.is_some() || self.desk.prompt.is_some() || self.about
        {
            self.lint.gate = None;
            return;
        }
        self.menu = None;
        self.confirm = Some(Cmd::RunUnfiltered);
    }

    /// Run anyway: the checked batches continue to the Production guard or run.
    pub fn run_gated(&mut self, ctx: &mut Ctx<'_>) {
        if let Some(g) = self.lint.gate.take().filter(|g| g.verdict.is_some()) {
            self.continue_run(g, ctx);
        }
    }

    pub fn drop_gate(&mut self) {
        self.lint.gate = None;
        self.lint.gate_waiting = false;
    }

    /// The run that waits for the user's answer, and its connection.
    pub fn gated(&self) -> Option<(&Gated, &Connection)> {
        let g = self.lint.gate.as_ref()?;
        Some((g, self.connections.iter().find(|c| c.id == g.id)?))
    }

    /// The analysis of a run hasn't answered yet.
    pub fn gate_pending(&self) -> bool {
        self.lint.gate.as_ref().is_some_and(|g| g.verdict.is_none())
    }

    fn continue_run(&mut self, g: Gated, ctx: &mut Ctx<'_>) {
        let Some(i) = self.index_of(g.id) else {
            return;
        };
        // A session that closed meanwhile runs nothing.
        if self.connections[i].driver.is_none() {
            return;
        }
        match self.connections[i].pass_gate(g) {
            Next::Guard(g) => {
                // The guard checks the run of the current tab. Point it at the
                // gated one, which the user may have left meanwhile.
                let (current, active) = (self.current, self.connections[i].active);
                self.current = i;
                self.connections[i].active = g.tab;
                self.guard(g.origin, g.batches, g.run, ctx);
                self.connections[i].active = active;
                self.current = current;
            }
            Next::Run(tab, request) => {
                if self.current == i {
                    self.show_output = true;
                }
                self.request_at(i, tab, request, None, ctx);
            }
            Next::Drop => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::analysis::{Problem, Verdict};
    use sql_studio::preferences::Language;
    use sql_studio::profiles::Environment;

    fn server(environment: Environment) -> Connection {
        Connection::new(
            Profile {
                server: "prod-sql".into(),
                database: "Sales".into(),
                auth: Auth::Windows,
                environment,
                ..Profile::demo()
            },
            Language::En.translator(),
        )
    }

    fn gated(c: &Connection, sql: &str) -> Gated {
        Gated {
            id: c.id,
            tab: 0,
            origin: 3,
            batches: vec![sql.into()],
            run: Some(Entry::new(1, "prod-sql", "Sales", sql)),
            ticket: 7,
            verdict: None,
        }
    }

    fn looking_up_columns(c: &mut Connection) {
        c.busy = true;
        c.lookup = Some((1, crate::suggest::column_key("Sales", "dbo", "Orders")));
    }

    fn unfiltered_delete() -> Reply {
        Reply {
            problems: vec![Problem {
                rule: "SQL001".into(),
                batch: 0,
                line: 1,
                column: 1,
                end_line: 1,
                end_column: 15,
                detail: Some("DELETE".into()),
                target: Some("[dbo].[Orders]".into()),
                deferred: false,
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_run_during_a_column_lookup_still_waits_for_the_gate() {
        let mut c = server(Environment::Test);
        assert!(c.gates_run());
        // The lookup makes way for the run, so the run would start: gate it.
        looking_up_columns(&mut c);
        assert!(c.accepts() && c.gates_run());
        // Once it passes, exactly the checked batches run on the gated tab and
        // are recorded. request_at then defers them behind the lookup.
        let Next::Run(tab, Request::Query { batches }) =
            c.pass_gate(gated(&c, "DELETE FROM Orders WHERE Id = 1;"))
        else {
            panic!("a passing script runs");
        };
        assert_eq!((tab, c.tabs[0].origin), (0, 3));
        assert_eq!(batches, [Batch::from("DELETE FROM Orders WHERE Id = 1;")]);
        assert!(c.take_run(&Request::Query { batches }).is_some());
        // A request already waits for the lookup: nothing else starts, gated or not.
        c.deferred = Some(Deferred {
            tab: 0,
            request: Request::Query { batches: vec![] },
            new_query: None,
            run: None,
        });
        assert!(!c.gates_run());
        assert!(matches!(c.pass_gate(gated(&c, "SELECT 1;")), Next::Drop));
        // The user's own operation runs: a new run is ignored, never gated or sent.
        c.deferred = None;
        c.lookup = None;
        assert!(!c.gates_run() && matches!(c.pass_gate(gated(&c, "SELECT 1;")), Next::Drop));
        // The sample is not gated.
        let sample = Connection::new(Profile::demo(), Language::En.translator());
        assert!(!sample.gates_run());
    }

    #[test]
    fn production_with_an_unfiltered_delete_asks_both_questions() {
        let mut c = server(Environment::Production);
        let g = gated(&c, "DELETE FROM dbo.Orders;");
        let Verdict::Unfiltered(found) = verdict(&g.batches, Some(&unfiltered_delete()), g.origin)
        else {
            panic!("an unfiltered DELETE asks first");
        };
        assert_eq!(found[0].target.as_deref(), Some("[dbo].[Orders]"));
        // Run anyway hands the same batches to the Production guard, never to the session.
        let Next::Guard(next) = c.pass_gate(g) else {
            panic!("the Production guard still checks the run");
        };
        assert_eq!(next.batches, [Batch::from("DELETE FROM dbo.Orders;")]);
        assert!(c.run.is_none(), "only the guard's release records the run");
        // Also during a column lookup.
        looking_up_columns(&mut c);
        assert!(matches!(
            c.pass_gate(gated(&c, "DELETE FROM dbo.Orders;")),
            Next::Guard(_)
        ));
        // Another environment runs right after the confirmation.
        let mut test = server(Environment::Test);
        assert!(matches!(
            test.pass_gate(gated(&test, "DELETE FROM dbo.Orders;")),
            Next::Run(..)
        ));
    }

    #[test]
    fn a_classifier_failure_asks_instead_of_running() {
        let c = server(Environment::None);
        let g = gated(&c, "DELETE FROM dbo.Orders;");
        // The worker could not start or stopped: nothing is proven.
        assert_eq!(verdict(&g.batches, None, 0), Verdict::Unchecked(None));
        let failed = Reply {
            error: Some("Invalid driver response".into()),
            ..Default::default()
        };
        assert!(matches!(
            verdict(&g.batches, Some(&failed), 0),
            Verdict::Unchecked(Some(_))
        ));
        // A batch the parser can't read may still hold an unfiltered DELETE.
        let syntax = Reply {
            problems: vec![Problem {
                rule: "SQL000".into(),
                detail: Some("Incorrect syntax near 'FORM'.".into()),
                ..unfiltered_delete().problems[0].clone()
            }],
            ..Default::default()
        };
        assert!(matches!(
            verdict(&g.batches, Some(&syntax), 0),
            Verdict::Unchecked(_)
        ));
        // Only an answer without either passes.
        assert_eq!(
            verdict(&g.batches, Some(&Reply::default()), 0),
            Verdict::Pass
        );
    }
}
