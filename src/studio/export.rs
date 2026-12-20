//! Query → Export all rows (Ctrl+Shift+E). The user picks a format and a file
//! first. Then the selection or the whole script runs through the ordinary
//! editor run: the run gate, the Production guard, the query history and the
//! transaction probe all apply, and unsent grid edits refuse it as they refuse
//! any run. The export travels with that run's request and is bound to the
//! exact batches the user chose, which are the batches the gate and the guard
//! hand on, so no other run can pick it up. Dismissing either question drops it.
use super::*;
use sql_studio::db::{ExportFormat, ExportTarget, Exported, is_partial_export};
use sql_studio::editor::Batch;
use std::time::Duration;
use warpui::r#async::Timer;
use warpui::platform::SaveFilePickerConfiguration;

/// An export waiting for its run: the file and the batches it belongs to.
pub struct Pending {
    pub target: ExportTarget,
    batches: Vec<Batch>,
    /// The run Export all rows started has reached the run checks. Any later
    /// run of the tab finds the export claimed and drops it.
    claimed: bool,
}

impl Pending {
    fn matches(&self, request: &Request) -> bool {
        matches!(request, Request::Query { batches } if *batches == self.batches)
    }
}

/// An export in progress or just finished, for the results bar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Progress {
    /// The file name only. The full path is in Messages.
    pub file: String,
    pub rows: u64,
    pub bytes: u64,
    /// The files were moved into place.
    pub done: bool,
    pub files: usize,
}

impl Progress {
    fn new(target: &ExportTarget) -> Self {
        Self {
            file: file_name(&target.path),
            rows: 0,
            bytes: 0,
            done: false,
            files: 0,
        }
    }

    /// The line the results bar and the status bar show.
    pub fn label(&self, t: Translate) -> String {
        let rows = count(self.rows, t);
        if self.done {
            let more = match self.files {
                0 | 1 => String::new(),
                2 => t(" and 1 more file", " y 1 archivo más").into(),
                n => format!(
                    "{} {} {}",
                    t(" and", " y"),
                    n - 1,
                    t("more files", "archivos más")
                ),
            };
            format!(
                "{} {rows} {} · {}{more} · {}",
                t("Exported", "Se exportaron"),
                t("rows", "filas"),
                self.file,
                size(self.bytes)
            )
        } else {
            format!(
                "{} {} · {rows} {} · {}",
                t("Exporting to", "Exportando a"),
                self.file,
                t("rows written", "filas escritas"),
                size(self.bytes)
            )
        }
    }
}

fn file_name(path: &str) -> String {
    std::path::Path::new(path)
        .file_name()
        .map_or_else(|| path.into(), |n| n.to_string_lossy().into_owned())
}

/// 5,001 in English and 5.001 in Spanish.
pub fn count(value: u64, t: Translate) -> String {
    let separator = t(",", ".");
    let digits = value.to_string();
    let mut out = String::new();
    for (i, digit) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(digit);
    }
    out
}

pub fn size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let b = bytes as f64;
    if b < KB {
        format!("{bytes} B")
    } else if b < KB * KB {
        format!("{:.1} KB", b / KB)
    } else if b < KB * KB * KB {
        format!("{:.1} MB", b / KB / KB)
    } else {
        format!("{:.2} GB", b / KB / KB / KB)
    }
}

/// What a file of this format is called before the user renames it.
pub fn default_name(format: ExportFormat, t: Translate) -> String {
    format!("{}.{}", t("Results", "Resultados"), format.extension())
}

/// Deletes the hidden partial files of `target` that a driver which stopped
/// could not delete itself. Nothing else in the folder is touched.
pub fn remove_partials(target: &str) -> usize {
    let path = std::path::Path::new(target);
    let (Some(folder), Some(name)) = (path.parent(), path.file_name()) else {
        return 0;
    };
    let name = name.to_string_lossy();
    let Ok(entries) = std::fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .filter(|e| is_partial_export(&e.file_name().to_string_lossy(), &name))
        .filter(|e| std::fs::remove_file(e.path()).is_ok())
        .count()
}

impl Document {
    /// Every editor run of the tab passes here before the run gate. Only the
    /// run Export all rows starts takes the export along. A later run, such as
    /// a grid Refresh after the gate or the guard dropped the export's run
    /// without asking, finds it claimed and drops it.
    pub(super) fn claim_export(&mut self) {
        match self.export.as_mut() {
            Some(p) if !p.claimed => p.claimed = true,
            Some(_) => self.export = None,
            None => {}
        }
    }
}

impl Connection {
    /// The export a request carries: only the editor run of `tab` whose
    /// batches are exactly the ones the user chose to export.
    pub(crate) fn export_for(&self, tab: usize, request: &Request) -> Option<ExportTarget> {
        let pending = self.tabs.get(tab)?.export.as_ref()?;
        pending.matches(request).then(|| pending.target.clone())
    }

    /// Drops every export that waits for a run on this connection.
    pub(crate) fn disarm_exports(&mut self) {
        for d in &mut self.tabs {
            d.export = None;
        }
    }
}

impl Studio {
    /// The batches an editor run of the current tab would send, as `run_script` splits them.
    fn run_batches(&self) -> Option<Vec<Batch>> {
        let sql = self.doc().editor.script();
        if sql.trim().is_empty() {
            return None;
        }
        if self.conn().demo() {
            Some(vec![sql.into()])
        } else {
            batches(sql).ok().filter(|b| !b.is_empty())
        }
    }

    /// Query → Export all rows: asks for the format first.
    pub fn export_all(&mut self) {
        let t = self.t();
        self.grid_focus = false;
        if self.conn().driver.is_none() {
            return self.error(t(
                "Connect to a server to continue.",
                "Abre una conexión para continuar.",
            ));
        }
        if !self.conn().accepts() {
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
        if self.doc().editor.script().trim().is_empty() {
            self.doc_mut().status = Status::Empty;
            return;
        }
        // A new result would replace the rows that unsent grid edits change.
        if self.keeps_edits() {
            return;
        }
        self.confirm = Some(Cmd::ExportAll);
    }

    /// Then the file, in the save dialog, which asks before it replaces one.
    pub fn choose_export_file(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        let format = self.export_format;
        let connection = self.conn().id;
        let tab = self.conn().active;
        let options =
            SaveFilePickerConfiguration::new().with_default_filename(default_name(format, t));
        ctx.open_save_file_picker(
            move |path, s, ctx| {
                let Some(path) = path else {
                    return;
                };
                if s.conn().id != connection || s.conn().active != tab {
                    s.notice = Some((
                        t(
                            "The export was not started: another tab is active.",
                            "No se inició la exportación: hay otra pestaña activa.",
                        )
                        .into(),
                        true,
                    ));
                    ctx.notify();
                    return;
                }
                s.start_export(ExportTarget { path, format }, ctx);
                ctx.notify();
            },
            options,
        );
    }

    /// Runs the current tab's selection or script as an editor run that
    /// exports to `target`. The save dialog's callback lands here.
    pub fn start_export(&mut self, target: ExportTarget, ctx: &mut Ctx<'_>) {
        let Some(batches) = self.run_batches() else {
            // run_script explains an empty script or a bad GO.
            return self.run_script(true, ctx);
        };
        self.doc_mut().export = Some(Pending {
            target,
            batches,
            claimed: false,
        });
        self.run_script(true, ctx);
        // The run waits for the parameters dialog, the run gate, the
        // Production check or a column lookup, or it already left with the export. A run that never reached
        // the checks, refused for unsent grid edits for example, did not start.
        let reached = self.doc().export.as_ref().is_some_and(|p| p.claimed);
        let held = self.lint.gate.is_some()
            || self.guarded.is_some()
            || self.conn().deferred.is_some()
            || self.params.holds_run();
        if !(reached && held) {
            self.doc_mut().export = None;
        }
    }

    /// A pending export ends with its run: a dismissed run gate or Production
    /// check drops it. Call before the gate or the guard forgets its run.
    pub(crate) fn drop_pending_exports(&mut self) {
        let ids: Vec<u64> = self
            .guarded()
            .map(|c| c.id)
            .into_iter()
            .chain(self.gated().map(|(_, c)| c.id))
            .collect();
        for c in &mut self.connections {
            if ids.contains(&c.id) {
                c.disarm_exports();
            }
        }
    }

    /// Follows the progress of an export while its run lasts.
    pub(crate) fn watch_export(
        id: u64,
        generation: u64,
        tab: usize,
        events: std::sync::mpsc::Receiver<Exported>,
        ctx: &mut Ctx<'_>,
    ) {
        let ui = ctx.spawner();
        ctx.spawn(
            async move {
                loop {
                    Timer::after(Duration::from_millis(150)).await;
                    let latest = events.try_iter().last();
                    let running = ui
                        .spawn(move |s, ctx| {
                            let Some(i) = s.index_of(id) else {
                                return false;
                            };
                            let c = &mut s.connections[i];
                            if c.generation != generation || !c.busy {
                                return false;
                            }
                            let Some(progress) =
                                c.tabs.get_mut(tab).and_then(|d| d.exporting.as_mut())
                            else {
                                return false;
                            };
                            if let Some(latest) = latest {
                                progress.rows = latest.rows;
                                progress.bytes = latest.bytes;
                                ctx.notify();
                            }
                            !progress.done
                        })
                        .await;
                    if !matches!(running, Ok(true)) {
                        break;
                    }
                }
            },
            |_, _, _| {},
        );
    }

    /// The run of an export ended. The report says which files were written.
    pub(crate) fn finish_export(
        &mut self,
        i: usize,
        tab: usize,
        target: &ExportTarget,
        report: Option<Exported>,
        connected: bool,
    ) {
        let t = self.t();
        if !connected {
            // The driver stopped before it could delete its partial file.
            remove_partials(&target.path);
        }
        let Some(d) = self.connections[i].tabs.get_mut(tab) else {
            return;
        };
        match report {
            Some(report) if report.done => {
                let progress = Progress {
                    rows: report.rows,
                    bytes: report.bytes,
                    done: true,
                    files: report.files.len(),
                    ..Progress::new(target)
                };
                self.notice = Some((progress.label(t), false));
                d.exporting = Some(progress);
            }
            _ => {
                d.exporting = None;
                self.notice = Some((
                    t(
                        "Export stopped. SQL Studio deleted the partial file: nothing was written.",
                        "Exportación detenida. SQL Studio borró el archivo parcial: no se escribió nada.",
                    )
                    .into(),
                    true,
                ));
            }
        }
    }
}

/// Marks the tab as exporting once its request left.
pub(crate) fn begin(c: &mut Connection, tab: usize, target: &ExportTarget) {
    if let Some(d) = c.tabs.get_mut(tab) {
        d.exporting = Some(Progress::new(target));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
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

    fn target() -> ExportTarget {
        // Built with the platform's separator: "C:\\Exports\\Orders.csv" has
        // no file name on Linux or macOS, where "\\" is part of the name.
        let path = std::path::Path::new("Exports").join("Orders.csv");
        ExportTarget {
            path: path.to_string_lossy().into_owned(),
            format: ExportFormat::Csv,
        }
    }

    fn query(sql: &[&str]) -> Request {
        Request::Query {
            batches: sql.iter().map(|s| (*s).into()).collect(),
        }
    }

    #[test]
    fn an_export_travels_only_with_the_batches_it_was_chosen_for() {
        let mut c = server(Environment::None);
        c.tabs[0].export = Some(Pending {
            target: target(),
            batches: vec!["SELECT * FROM Orders;".into()],
            claimed: true,
        });
        assert_eq!(
            c.export_for(0, &query(&["SELECT * FROM Orders;"])),
            Some(target())
        );
        // Another script, another tab or another kind of request never exports.
        assert_eq!(c.export_for(0, &query(&["DELETE FROM Orders;"])), None);
        assert_eq!(
            c.export_for(0, &query(&["SELECT * FROM Orders;", "SELECT 1;"])),
            None
        );
        c.add_tab(Document::new("Other.sql".into(), ""));
        assert_eq!(c.export_for(1, &query(&["SELECT * FROM Orders;"])), None);
        assert_eq!(c.export_for(9, &query(&["SELECT * FROM Orders;"])), None);
        let plan = Request::Plan {
            batches: vec!["SELECT * FROM Orders;".into()],
        };
        assert_eq!(c.export_for(0, &plan), None);
    }

    #[test]
    fn an_export_keeps_the_production_guard_and_the_history() {
        let mut c = server(Environment::Production);
        c.tabs[0].export = Some(Pending {
            target: target(),
            batches: vec!["SELECT * FROM Orders;".into()],
            claimed: true,
        });
        // The export changes where rows go, never whether the run is checked.
        assert!(c.production() && c.guards_run());
        let entry = sql_studio::history::queries::Entry::new(
            1,
            "prod-sql",
            "Sales",
            "SELECT * FROM Orders;",
        );
        c.run = Some(entry.clone());
        let run = query(&["SELECT * FROM Orders;"]);
        assert!(
            c.take_run(&run) == Some(entry),
            "recorded like any editor run"
        );
        assert!(c.export_for(0, &run).is_some());
    }

    #[test]
    fn an_export_waits_behind_the_run_gate_and_a_dismissal_disarms_it() {
        // Every SQL Server connection gates its runs, Production also guards them.
        for environment in [Environment::None, Environment::Production] {
            let mut c = server(environment);
            c.add_tab(Document::new("Other.sql".into(), ""));
            for tab in [0, 1] {
                c.tabs[tab].export = Some(Pending {
                    target: target(),
                    batches: vec!["DELETE FROM dbo.Orders;".into()],
                    claimed: true,
                });
            }
            assert!(c.gates_run());
            assert_eq!(c.guards_run(), environment == Environment::Production);
            // The gate and the guard hand on exactly the batches they checked:
            // only those carry the export.
            let checked = query(&["DELETE FROM dbo.Orders;"]);
            assert_eq!(c.export_for(0, &checked), Some(target()));
            assert_eq!(
                c.export_for(0, &query(&["DELETE FROM dbo.Orders WHERE Id = 1;"])),
                None
            );
            // Run without WHERE? or Run on Production? dismissed: nothing stays armed.
            c.disarm_exports();
            assert_eq!(c.export_for(0, &checked), None);
            assert_eq!(c.export_for(1, &checked), None);
            assert!(c.tabs.iter().all(|d| d.export.is_none()));
        }
    }

    #[test]
    fn only_the_run_export_all_rows_starts_carries_the_export() {
        let mut c = server(Environment::None);
        let refresh = query(&["SELECT * FROM Orders;"]);
        c.tabs[0].export = Some(Pending {
            target: target(),
            batches: vec!["SELECT * FROM Orders;".into()],
            claimed: false,
        });
        // The export's own run reaches the run checks and keeps it.
        c.tabs[0].claim_export();
        assert_eq!(c.export_for(0, &refresh), Some(target()));
        // The gate or the guard dropped that run without asking, for example
        // under another dialog. A grid Refresh then reruns the same batches:
        // it passes the checks as a new run and never writes the file.
        c.tabs[0].claim_export();
        assert!(c.tabs[0].export.is_none());
        assert_eq!(c.export_for(0, &refresh), None);
        // A tab without an export stays without one.
        c.tabs[0].claim_export();
        assert!(c.tabs[0].export.is_none());
    }

    #[test]
    fn progress_and_reports_name_the_file_rows_and_size() {
        let en = Language::En.translator();
        let es = Language::Es.translator();
        let mut p = Progress::new(&target());
        p.rows = 50_000;
        p.bytes = 2_202_009;
        assert_eq!(
            p.label(en),
            "Exporting to Orders.csv · 50,000 rows written · 2.1 MB"
        );
        assert_eq!(
            p.label(es),
            "Exportando a Orders.csv · 50.000 filas escritas · 2.1 MB"
        );
        p.done = true;
        p.files = 1;
        assert_eq!(p.label(en), "Exported 50,000 rows · Orders.csv · 2.1 MB");
        p.files = 3;
        p.rows = 1;
        p.bytes = 900;
        assert_eq!(
            p.label(en),
            "Exported 1 rows · Orders.csv and 2 more files · 900 B"
        );
        assert_eq!(count(1_234_567, en), "1,234,567");
        assert_eq!(count(999, es), "999");
        assert_eq!(size(1536), "1.5 KB");
        assert_eq!(default_name(ExportFormat::Xlsx, es), "Resultados.xlsx");
    }

    #[test]
    fn only_the_partial_files_of_the_target_are_removed() {
        let dir = tempfile::tempdir().unwrap();
        let id = "0123456789abcdef0123456789abcdef";
        for name in [
            "Orders.csv".to_string(),
            "Orders-2.csv".into(),
            format!(".Orders.csv.{id}.sqlstudio-partial"),
            format!(".Other.csv.{id}.sqlstudio-partial"),
            "notes.txt".into(),
        ] {
            std::fs::write(dir.path().join(name), "x").unwrap();
        }
        let target = dir.path().join("Orders.csv");
        assert_eq!(remove_partials(&target.to_string_lossy()), 1);
        let mut left: Vec<_> = std::fs::read_dir(dir.path())
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        left.sort();
        assert_eq!(
            left,
            [
                format!(".Other.csv.{id}.sqlstudio-partial"),
                "Orders-2.csv".into(),
                "Orders.csv".into(),
                "notes.txt".into()
            ]
        );
    }
}
