//! Execution plans: the estimated plan (Ctrl+L), the actual plan toggle
//! (Ctrl+M) and what the Plan view shows. An estimated plan is not an editor
//! run. It executes nothing, so it needs no Production check and the query
//! history does not record it. An actual plan is an ordinary run.
use super::*;
use sql_studio::db::RunOptions;
use sql_studio::plan::compare::{Baseline, Comparison, compare};
use sql_studio::plan::{self, Row};
use warpui::clipboard::ClipboardContent;
use warpui::platform::SaveFilePickerConfiguration;

/// The Plan view: its rows, built once per reply, and the selected row.
#[derive(Default)]
pub struct PlanView {
    pub rows: Vec<Row>,
    pub selected: usize,
    /// Compare with baseline: shown instead of the rows while set.
    pub compare: Option<Comparison>,
}

/// Lines the comparison's summary takes above its rows.
pub const COMPARE_SUMMARY: usize = 2;

impl PlanView {
    pub fn new(plans: &[plan::Plan], t: Translate) -> Self {
        Self {
            rows: plan::rows(plans, t),
            selected: 0,
            compare: None,
        }
    }

    /// Lines to scroll through: the plan's rows, or the comparison's.
    pub fn len(&self) -> usize {
        match &self.compare {
            Some(c) => c.rows.len() + COMPARE_SUMMARY,
            None => self.rows.len(),
        }
    }

    /// The plan the selected row belongs to.
    pub fn plan(&self) -> usize {
        self.rows.get(self.selected).map_or(0, |r| r.plan)
    }
}

impl Document {
    pub fn plan_view(&self) -> Option<&PlanView> {
        match &self.output {
            Output::Plan(view) => Some(view),
            _ => None,
        }
    }

    /// Shows the Plan tab for the current result, from its first row.
    pub fn show_plan(&mut self, t: Translate) {
        self.output = Output::Plan(PlanView::new(&self.result.plans, t));
        self.reset_scroll();
    }

    /// The XML of the selected plan, for Copy plan XML and Save as .sqlplan.
    pub fn plan_xml(&self) -> Option<&str> {
        let index = self.plan_view().map_or(0, PlanView::plan);
        self.result.plans.get(index)?.xml.as_deref()
    }

    /// The suggested index on a row of the Plan view.
    pub fn plan_index(&self, row: usize) -> Option<&str> {
        self.plan_view()?.rows.get(row)?.index.as_deref()
    }
}

impl Connection {
    /// How a request on this tab runs. The SQLite sample has no plans or statistics.
    pub(crate) fn run_options(&self, tab: usize, limit_simple: bool) -> RunOptions {
        let server = !self.demo();
        let doc = self.tabs.get(tab);
        RunOptions {
            limit_simple,
            actual_plan: server && doc.is_some_and(|d| d.actual_plan),
            statistics: server && doc.is_some_and(|d| d.statistics),
        }
    }
}

/// Why the sample shows no plans.
pub fn sample_has_no_plans(t: Translate) -> &'static str {
    t(
        "Execution plans need SQL Server. The SQLite sample has no SHOWPLAN or STATISTICS XML, so SQL Studio cannot show its plans.",
        "Los planes de ejecución requieren SQL Server. El ejemplo SQLite no tiene SHOWPLAN ni STATISTICS XML, así que SQL Studio no puede mostrar sus planes.",
    )
}

fn no_plans_here(t: Translate) -> &'static str {
    t(
        "Execution plans need SQL Server. See the Plan tab.",
        "Los planes de ejecución requieren SQL Server. Consulta la pestaña Plan.",
    )
}

/// What the actual plan (`plan`) or the statistics toggle says on the sample.
fn sample_cannot_capture(plan: bool, t: Translate) -> &'static str {
    if plan {
        no_plans_here(t)
    } else {
        t(
            "I/O and time statistics need SQL Server.",
            "Las estadísticas de E/S y tiempo requieren SQL Server.",
        )
    }
}

impl Studio {
    /// Query → Display estimated plan (Ctrl+L): the selection, or the whole script.
    pub fn estimate_plan(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        self.show_output = true;
        if self.conn().demo() {
            self.notice = Some((no_plans_here(t).into(), false));
            self.doc_mut().show_plan(t);
            return;
        }
        let sql = self.doc().editor.script();
        if sql.trim().is_empty() {
            self.doc_mut().status = Status::Empty;
            return;
        }
        let batches = match batches(sql) {
            Ok(parts) if !parts.is_empty() => parts,
            Ok(_) => return,
            Err(line) => {
                return self.error(format!(
                    "{} {line}. {}",
                    t("Invalid GO on line", "GO incorrecto en la línea"),
                    t(
                        "Use GO or GO followed by a positive integer.",
                        "Usa GO o GO seguido de un entero positivo."
                    )
                ));
            }
        };
        if self.conn().accepts() {
            let origin = self.doc().editor.script_line();
            self.doc_mut().origin = origin;
        }
        // Never an editor run: no history entry and no Production check.
        self.conn_mut().run = None;
        self.request(Request::Plan { batches }, ctx);
    }

    /// Query → Include actual plan (Ctrl+M) and I/O and time statistics, per tab.
    pub fn toggle_capture(&mut self, plan: bool) {
        let t = self.t();
        if self.conn().demo() {
            self.notice = Some((sample_cannot_capture(plan, t).into(), false));
            return;
        }
        let d = self.doc_mut();
        let on = if plan {
            d.actual_plan = !d.actual_plan;
            d.actual_plan
        } else {
            d.statistics = !d.statistics;
            d.statistics
        };
        let message = match (plan, on) {
            (true, true) => t(
                "Actual plan on: runs in this tab also return their plans",
                "Plan real activado: las ejecuciones de esta pestaña devuelven su plan",
            ),
            (true, false) => t("Actual plan off", "Plan real desactivado"),
            (false, true) => t(
                "I/O and time statistics on: they appear in Messages",
                "Estadísticas de E/S y tiempo activadas: aparecen en Mensajes",
            ),
            (false, false) => t(
                "I/O and time statistics off",
                "Estadísticas de E/S y tiempo desactivadas",
            ),
        };
        self.notice = Some((message.into(), false));
    }

    /// The Plan view follows the interface language.
    pub fn refresh_plan_views(&mut self) {
        let t = self.t();
        for c in &mut self.connections {
            for d in &mut c.tabs {
                if let Output::Plan(view) = &mut d.output {
                    let selected = view.selected;
                    let comparing = view.compare.take();
                    *view = PlanView::new(&d.result.plans, t);
                    view.compare = comparing;
                    view.selected = selected.min(view.len().saturating_sub(1));
                }
            }
        }
    }

    pub fn select_plan_row(&mut self, row: usize) {
        if let Output::Plan(view) = &mut self.doc_mut().output
            && row < view.len()
        {
            view.selected = row;
        }
        self.grid_focus = true;
    }

    /// Opens a suggested index in a new tab. It is text to review: nothing runs it.
    pub fn insert_plan_index(&mut self, row: usize) {
        let Some(sql) = self.doc().plan_index(row).map(str::to_owned) else {
            return;
        };
        let t = self.t();
        let name = format!("{}{}.sql", t("Index", "Indice"), self.next_tab);
        self.next_tab += 1;
        self.conn_mut().add_tab(Document::new(name, &sql));
        self.grid_focus = false;
    }

    fn plan_xml_or_notice(&mut self) -> Option<String> {
        let t = self.t();
        let xml = self.doc().plan_xml().map(str::to_owned);
        if xml.is_none() {
            self.notice = Some((
                t(
                    "This plan has no XML to copy: it was too large or is not loaded.",
                    "Este plan no tiene XML para copiar: era demasiado grande o no está cargado.",
                )
                .into(),
                true,
            ));
        }
        xml
    }

    pub fn copy_plan(&mut self, ctx: &mut Ctx<'_>) {
        if let Some(xml) = self.plan_xml_or_notice() {
            ctx.clipboard().write(ClipboardContent::plain_text(xml));
            self.doc_mut().status = Status::Copied;
        }
    }

    /// Plan → Pin as baseline: keeps the current plan in memory for Compare.
    pub fn pin_plan(&mut self) {
        let t = self.t();
        let d = self.doc();
        if d.result.plans.is_empty() {
            return;
        }
        let baseline = Baseline::new(&d.result.plans, &d.result.messages, d.name.clone());
        let message = if baseline.actual {
            t(
                "Actual plan pinned as the baseline. Change the query, run it again, then choose Compare with baseline.",
                "Plan real fijado como referencia. Cambia la consulta, vuelve a ejecutarla y elige Comparar con la referencia.",
            )
        } else {
            t(
                "Estimated plan pinned as the baseline. Change the query, get its plan again, then choose Compare with baseline.",
                "Plan estimado fijado como referencia. Cambia la consulta, vuelve a obtener su plan y elige Comparar con la referencia.",
            )
        };
        self.baseline = Some(baseline);
        self.notice = Some((message.into(), false));
    }

    /// Plan → Compare with baseline. It only reads plans already in memory.
    pub fn compare_plan(&mut self) {
        let t = self.t();
        let Some(baseline) = &self.baseline else {
            return;
        };
        let d = self.doc();
        if d.result.plans.is_empty() {
            return;
        }
        let comparison = compare(baseline, &d.result.plans, &d.result.messages);
        let d = self.doc_mut();
        if !matches!(d.output, Output::Plan(_)) {
            d.show_plan(t);
        }
        if let Output::Plan(view) = &mut d.output {
            view.compare = Some(comparison);
            view.selected = 0;
        }
        d.reset_scroll();
        self.grid_focus = true;
    }

    /// Plan → Clear baseline. Every comparison on screen closes with it.
    pub fn clear_baseline(&mut self) {
        let t = self.t();
        self.baseline = None;
        for c in &mut self.connections {
            for d in &mut c.tabs {
                if let Output::Plan(view) = &mut d.output {
                    view.compare = None;
                    view.selected = 0;
                }
            }
        }
        self.notice = Some((t("Baseline cleared", "Referencia eliminada").into(), false));
    }

    /// Save as .sqlplan, through the same save dialog as CSV exports.
    pub fn save_plan(&mut self, ctx: &mut Ctx<'_>) {
        let Some(xml) = self.plan_xml_or_notice() else {
            return;
        };
        let t = self.t();
        let connection = self.conn().id;
        let tab = self.conn().active;
        let options = SaveFilePickerConfiguration::new()
            .with_default_filename(t("ExecutionPlan.sqlplan", "PlanDeEjecucion.sqlplan").into());
        ctx.open_save_file_picker(
            move |path, s, ctx| {
                let Some(path) = path else {
                    return;
                };
                match std::fs::write(&path, &xml) {
                    Ok(()) => {
                        if let Some(d) = s
                            .index_of(connection)
                            .and_then(|i| s.connections[i].tabs.get_mut(tab))
                        {
                            d.status = Status::Saved;
                        }
                    }
                    Err(e) => s.error(format!(
                        "{} {e}",
                        t("Could not save.", "No se pudo guardar.")
                    )),
                }
                ctx.notify();
            },
            options,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sql_studio::plan::{Operator, Plan, Statement};
    use sql_studio::preferences::Language;

    fn server() -> Connection {
        Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        )
    }

    #[test]
    fn plan_flags_follow_the_tab_and_never_reach_the_sample() {
        let mut c = server();
        assert_eq!(c.run_options(0, true), RunOptions::default());
        c.tabs[0].actual_plan = true;
        c.tabs[0].statistics = true;
        let options = c.run_options(0, false);
        assert!(options.actual_plan && options.statistics && !options.limit_simple);
        c.add_tab(Document::new("Other.sql".into(), ""));
        assert!(
            !c.run_options(1, true).actual_plan,
            "another tab keeps its own toggle"
        );
        assert!(!c.run_options(9, true).actual_plan);
        let mut sample = Connection::new(Profile::demo(), Language::En.translator());
        sample.tabs[0].actual_plan = true;
        sample.tabs[0].statistics = true;
        assert_eq!(sample.run_options(0, true), RunOptions::default());
    }

    #[test]
    fn the_sample_names_what_each_toggle_needs() {
        for (language, plan, statistics) in [
            (
                Language::En,
                "Execution plans need SQL Server. See the Plan tab.",
                "I/O and time statistics need SQL Server.",
            ),
            (
                Language::Es,
                "Los planes de ejecución requieren SQL Server. Consulta la pestaña Plan.",
                "Las estadísticas de E/S y tiempo requieren SQL Server.",
            ),
        ] {
            let t = language.translator();
            assert_eq!(sample_cannot_capture(true, t), plan);
            assert_eq!(sample_cannot_capture(false, t), statistics);
        }
    }

    #[test]
    fn an_actual_plan_run_keeps_the_production_check_and_the_history() {
        let mut c = server();
        c.profile.environment = sql_studio::profiles::Environment::Production;
        c.tabs[0].actual_plan = true;
        // The toggle changes how the run executes, never whether it is checked.
        assert!(c.production() && c.guards_run());
        let entry = sql_studio::history::queries::Entry::new(1, "localhost", "master", "SELECT 1;");
        c.run = Some(entry.clone());
        let run = Request::Query {
            batches: vec!["SELECT 1;".into()],
        };
        assert!(
            c.take_run(&run) == Some(entry),
            "recorded like any editor run"
        );
        assert!(c.run_options(0, true).actual_plan);
    }

    #[test]
    fn an_estimated_plan_is_never_recorded_as_an_editor_run() {
        let mut c = server();
        c.run = Some(sql_studio::history::queries::Entry::new(
            1,
            "localhost",
            "master",
            "SELECT 1;",
        ));
        let plan = Request::Plan {
            batches: vec!["DELETE FROM t;".into()],
        };
        assert!(c.take_run(&plan).is_none() && c.run.is_none());
    }

    #[test]
    fn the_plan_view_copies_the_selected_plan_and_inserts_suggested_indexes() {
        let t = Language::En.translator();
        let statement = |name: &str| Statement {
            text: format!("SELECT * FROM {name}"),
            kind: "SELECT".into(),
            operators: vec![Operator {
                physical: "Table Scan".into(),
                cost: 1.,
                rows: 1.,
                ..Default::default()
            }],
            ..Default::default()
        };
        let mut first = statement("a");
        first.missing.push(sql_studio::plan::MissingIndex {
            impact: 50.,
            schema: "[dbo]".into(),
            table: "[a]".into(),
            equality: vec!["[id]".into()],
            ..Default::default()
        });
        let mut d = Document::new("q.sql".into(), "");
        d.result.plans = vec![
            Plan {
                xml: Some("<one/>".into()),
                statements: vec![first],
                ..Default::default()
            },
            Plan {
                too_large: true,
                ..Default::default()
            },
            Plan {
                xml: Some("<three/>".into()),
                statements: vec![statement("c")],
                ..Default::default()
            },
        ];
        assert!(d.plan_view().is_none());
        d.show_plan(t);
        assert_eq!(d.plan_xml(), Some("<one/>"));
        let rows = &d.plan_view().unwrap().rows;
        let index = rows.iter().position(|r| r.index.is_some()).unwrap();
        assert!(
            d.plan_index(index)
                .unwrap()
                .contains("CREATE NONCLUSTERED INDEX [IX_a_id]\nON [dbo].[a] ([id]);")
        );
        assert!(d.plan_index(0).is_none());
        let large = rows.iter().position(|r| r.plan == 1).unwrap();
        let last = rows.iter().rposition(|r| r.plan == 2).unwrap();
        if let Output::Plan(view) = &mut d.output {
            view.selected = large;
        }
        assert_eq!(d.plan_xml(), None, "a plan over the limit keeps no XML");
        if let Output::Plan(view) = &mut d.output {
            view.selected = last;
        }
        assert_eq!(d.plan_xml(), Some("<three/>"));
    }
}
