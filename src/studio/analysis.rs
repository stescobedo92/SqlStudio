//! T-SQL analysis while typing. Once the editor has been quiet for 600 ms,
//! the batches of the current tab go to a worker of their own that only
//! parses: it has no database connection and never runs anything. The run
//! gate uses the same worker, so typing never delays Format SQL or the
//! Production guard, which share the parser in `safety.rs`.
use super::*;
use sql_studio::analysis::{Finding, SYNTAX, Severity, locate};
use sql_studio::editor::Batch;
use std::time::Duration;
use warpui::r#async::Timer;

/// How long the editor stays quiet before its text is analyzed.
pub const QUIET: Duration = Duration::from_millis(600);
/// Scripts over this size are not analyzed while typing.
pub const MAX_TEXT: usize = 4 * 1024 * 1024;

/// Why a tab has no findings although its text was not analyzed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Skip {
    /// The SQLite sample: its SQL is not T-SQL.
    Sample,
    /// Over 4 MiB.
    Large,
    /// The worker failed. The next edit tries again.
    Failed,
}

/// The analysis of one editor revision.
#[derive(Default)]
pub struct Checked {
    pub revision: u64,
    pub findings: Vec<Finding>,
    pub skipped: Option<Skip>,
}

/// The analysis worker and its requests.
#[derive(Default)]
pub struct Lint {
    pub(super) worker: Option<Bridge>,
    /// A request is in flight on the worker.
    pub(super) busy: bool,
    ticket: u64,
    /// The text changed while a request was in flight.
    again: bool,
    /// The editor run that waits for the run gate.
    pub(super) gate: Option<super::gate::Gated>,
    /// The gate waits for the worker to finish a request first.
    pub(super) gate_waiting: bool,
}

impl Checked {
    /// Findings of the rules the user keeps on, with syntax errors always.
    pub fn shown<'a>(
        &'a self,
        rules: &'a sql_studio::analysis::Rules,
    ) -> impl Iterator<Item = &'a Finding> + 'a {
        self.findings.iter().filter(|f| rules.enabled(&f.rule))
    }
}

/// A copy of the batches: one set goes to the worker, the other places its findings.
pub(super) fn copy(batches: &[Batch]) -> Vec<Batch> {
    batches
        .iter()
        .map(|b| Batch {
            text: b.text.clone(),
            count: b.count,
            line: b.line,
        })
        .collect()
}

impl Studio {
    /// After input: analyze the current tab once typing pauses.
    pub fn analyze_soon(&mut self, ctx: &mut Ctx<'_>) {
        self.lint.ticket += 1;
        let ticket = self.lint.ticket;
        ctx.spawn(Timer::after(QUIET), move |s, _, ctx| {
            if s.lint.ticket == ticket {
                s.analyze_now(ctx);
                ctx.notify();
            }
        });
    }

    pub(super) fn analysis_worker(&mut self) -> Option<&Bridge> {
        if self.lint.worker.is_none() {
            self.lint.worker = Bridge::open(self.t()).ok();
        }
        self.lint.worker.as_ref()
    }

    /// A request is in flight on the analysis worker.
    pub fn analysis_busy(&self) -> bool {
        self.lint.busy
    }

    /// Findings shown for the current tab, in editor order.
    pub fn problems(&self) -> Vec<&Finding> {
        self.doc()
            .problems
            .shown(&self.preferences.disabled_rules)
            .collect()
    }

    fn set_checked(&mut self, revision: u64, findings: Vec<Finding>, skipped: Option<Skip>) {
        self.doc_mut().problems = Checked {
            revision,
            findings,
            skipped,
        };
    }

    pub(crate) fn analyze_now(&mut self, ctx: &mut Ctx<'_>) {
        let (id, tab) = (self.conn().id, self.conn().active);
        let revision = self.doc().editor.revision();
        if self.doc().problems.revision == revision {
            return;
        }
        if self.conn().demo() {
            return self.set_checked(revision, vec![], Some(Skip::Sample));
        }
        if self.doc().editor.text.len() > MAX_TEXT {
            return self.set_checked(revision, vec![], Some(Skip::Large));
        }
        // One request at a time, and a waiting run goes first.
        if self.lint.busy || self.gate_pending() {
            self.lint.again = true;
            return;
        }
        let batches = match batches(&self.doc().editor.text) {
            Ok(batches) => batches,
            Err(line) => {
                let go = Finding {
                    rule: SYNTAX.into(),
                    severity: Severity::Error,
                    line: line - 1,
                    column: 0,
                    end_line: line - 1,
                    end_column: 2,
                    detail: Some("go".into()),
                    target: None,
                };
                return self.set_checked(revision, vec![go], None);
            }
        };
        if batches.is_empty() {
            return self.set_checked(revision, vec![], None);
        }
        let placed = copy(&batches);
        let language = self.preferences.language;
        let Some(worker) = self.analysis_worker() else {
            return self.set_checked(revision, vec![], Some(Skip::Failed));
        };
        let task = worker.send_localized(Request::Analyze { batches }, language);
        self.lint.busy = true;
        ctx.spawn(task, move |s, reply, ctx| {
            s.lint.busy = false;
            if reply.is_err() {
                s.lint.worker = None;
            }
            if let Some(i) = s.index_of(id)
                && let Some(d) = s.connections[i].tabs.get_mut(tab)
                && d.editor.revision() == revision
            {
                d.problems = match reply {
                    Ok(r) if r.error.is_none() => Checked {
                        revision,
                        findings: locate(&placed, &r.problems, 0),
                        skipped: None,
                    },
                    _ => Checked {
                        revision,
                        findings: vec![],
                        skipped: Some(Skip::Failed),
                    },
                };
            }
            s.after_analysis(ctx);
            ctx.notify();
        });
    }

    /// The worker is free: a waiting run goes first, then any newer text.
    pub(super) fn after_analysis(&mut self, ctx: &mut Ctx<'_>) {
        if self.lint.gate_waiting {
            return self.start_gate(ctx);
        }
        if std::mem::take(&mut self.lint.again) {
            self.analyze_now(ctx);
        }
    }

    /// View → Problems (Ctrl+Shift+M): opens the panel, or returns to the results.
    pub fn toggle_problems(&mut self, ctx: &mut Ctx<'_>) {
        self.show_output = true;
        let d = self.doc_mut();
        d.output = if matches!(d.output, Output::Problems) {
            Output::Table
        } else {
            Output::Problems
        };
        d.reset_scroll();
        self.grid_focus = false;
        self.analyze_now(ctx);
    }

    /// A click on a finding places the cursor on its line and column.
    pub fn go_to_problem(&mut self, index: usize) {
        let Some((line, column)) = self.problems().get(index).map(|f| (f.line, f.column)) else {
            return;
        };
        self.go_to(line);
        let m = self.metrics();
        let editor = &mut self.doc_mut().editor;
        let (row, _) = editor.location();
        editor.click(row, column, false);
        editor.reveal(m.lines, m.cols);
    }

    /// Turns a rule on or off and saves the choice.
    pub fn toggle_rule(&mut self, index: usize) {
        let Some(rule) = sql_studio::analysis::RULES.get(index) else {
            return;
        };
        self.preferences.disabled_rules.toggle(rule.id);
        if !self.checking_ui
            && let Err(err) = self.preferences.save()
        {
            self.error(format!(
                "{} {err}",
                self.t()(
                    "Could not save settings.",
                    "No se pudieron guardar los ajustes."
                )
            ));
        }
    }
}
