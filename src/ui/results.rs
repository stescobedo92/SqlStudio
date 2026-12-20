use super::*;
use crate::studio::{Output, PlanView};
use sql_studio::db::Grid;
use sql_studio::edit::Row;
use sql_studio::plan::{Kind, Warning, number};

pub(super) fn column_widths(grid: &Grid, first: usize, available: f32) -> Vec<f32> {
    let mut widths = vec![];
    let mut used = 0.;
    for (index, name) in grid.columns.iter().enumerate().skip(first) {
        let chars = grid
            .rows
            .iter()
            .take(40)
            .filter_map(|row| row[index].as_deref())
            .map(|t| t.chars().take(40).count())
            .max()
            .unwrap_or(0)
            .max(name.chars().count());
        let ideal = (chars as f32 * 7.6 + 28.).clamp(86., 320.);
        if ideal + used > available && !widths.is_empty() {
            break;
        }
        let width = ideal.min(available);
        widths.push(width);
        used += width;
    }
    if !widths.is_empty() && used < available {
        let extra = ((available - used) / widths.len() as f32).floor().min(95.);
        for w in &mut widths {
            *w += extra;
        }
    }
    widths
}

/// Splits a note into lines of at most `chars` characters, between words.
fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= chars => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

impl Canvas<'_> {
    pub(super) fn results(&mut self, s: &Studio) {
        let m = self.m;
        if m.split >= m.end {
            return;
        }
        let t = s.t();
        let doc = s.doc();
        // The Activity Monitor's tab draws its own list here.
        if doc.monitor.is_some() {
            return;
        }
        let x = m.x;
        let y = m.split;
        self.rect(r(x, y, m.w - x, m.end - y), SURFACE);
        self.rect(r(x, y, m.w - x, 36.), FAINT);
        self.rect(r(x, y + 35., m.w - x, 1.), EDGE);
        let compact = m.w - x < 680.;
        let tiny = m.w - x < 540.;
        let mut tx = x + 4.;
        let problems = s.problems().len();
        let problems_title = if problems == 0 {
            t("Problems", "Problemas").to_owned()
        } else {
            format!("{} {problems}", t("Problems", "Problemas"))
        };
        for (title, icon, cmd, active) in [
            (
                t("Results", "Resultados"),
                "table-2.svg",
                Cmd::Results,
                matches!(doc.output, Output::Table),
            ),
            ("JSON", "braces.svg", Cmd::Json, doc.json().is_some()),
            (
                t("Messages", "Mensajes"),
                "terminal.svg",
                Cmd::Messages,
                matches!(doc.output, Output::Messages),
            ),
            ("Plan", "activity.svg", Cmd::Plan, doc.plan_view().is_some()),
            (
                t("Chart", "Gráfico"),
                "chart-column.svg",
                Cmd::Chart,
                matches!(doc.output, Output::Chart),
            ),
            (
                problems_title.as_str(),
                "triangle-alert.svg",
                Cmd::Problems,
                matches!(doc.output, Output::Problems),
            ),
        ] {
            if matches!(cmd, Cmd::Json | Cmd::Chart) && doc.grid().is_none() {
                continue;
            }
            let w = if matches!(cmd, Cmd::Json | Cmd::Plan) {
                if tiny { 66. } else { 83. }
            } else if matches!(cmd, Cmd::Problems | Cmd::Chart) {
                if tiny {
                    92.
                } else {
                    self.text_width(title, 13.5) + 44.
                }
            } else if tiny {
                80.
            } else if compact {
                105.
            } else {
                119.
            };
            let area = r(tx, y, w, 35.);
            if active || self.hot(cmd) {
                self.rect(area, SURFACE);
            }
            if active {
                self.rect(r(tx, y + 33., w, 2.), BLUE);
            }
            self.hit(area, cmd);
            let pad = if tiny { 6. } else { 30. };
            if !tiny {
                self.icon(tx + 9., y + 10., icon, if active { BLUE } else { DIM }, 15.);
            }
            self.text(
                r(tx + pad, y + 9., w - pad - 1., 19.),
                title,
                if active { BLUE } else { DIM },
                13.5,
                active,
            );
            tx += w;
        }
        if let Some(view) = doc.plan_view() {
            return self.plan(s, view, tx);
        }
        if matches!(doc.output, Output::Problems) {
            return self.problems_panel(s);
        }
        if doc.result.sets.len() > 1 {
            let n = doc.result.sets.len();
            self.tool(
                r(tx + 4., y + 4., 22., 27.),
                "chevron-left.svg",
                "",
                Cmd::Set((doc.set + n - 1) % n),
                DIM,
            );
            self.text(
                r(tx + 31., y + 9., 50., 18.),
                format!("{}/{}", doc.set + 1, n),
                DIM,
                13.,
                false,
            );
            self.tool(
                r(tx + 74., y + 4., 22., 27.),
                "chevron-right.svg",
                "",
                Cmd::Set((doc.set + 1) % n),
                DIM,
            );
        }
        if matches!(doc.output, Output::Chart) {
            let sets = if doc.result.sets.len() > 1 { 100. } else { 0. };
            return self.chart(s, tx + sets);
        }
        if let Some(view) = doc.json() {
            let w = if tiny { 92. } else { 142. };
            self.tool(
                r(m.w - w - 6., y + 4., w, 28.),
                "copy.svg",
                if tiny {
                    t("Copy", "Copiar")
                } else {
                    t("Copy JSON", "Copiar JSON")
                },
                Cmd::CopyGrid,
                DIM,
            );
            let page = m.json_rows();
            let top = doc.row.min(view.len().saturating_sub(page));
            let cols = ((m.w - x - 40.) / self.fonts.advance).max(1.) as usize;
            let left = doc.col.min(view.width.saturating_sub(cols));
            self.hit(r(x, y + 36., m.w - x, m.end - y - 36.), Cmd::JsonBody);
            for row in top..(top + page).min(view.len()) {
                let py = y + 43. + (row - top) as f32 * LINE;
                let line = view.line(row);
                let part: String = line.chars().skip(left).take(cols).collect();
                let base = x + 16.;
                if left == 0
                    && line.starts_with("    ")
                    && let Some((key, rest)) = part.split_once(": ")
                {
                    let key_width = (key.chars().count() + 2) as f32 * self.fonts.advance;
                    self.mono(base, py, key_width, format!("{key}: "), KEYWORD);
                    self.mono(
                        base + key_width,
                        py,
                        (m.w - base - key_width - 13.).max(1.),
                        rest,
                        if rest.starts_with('"') {
                            LITERAL
                        } else {
                            NUMBER
                        },
                    );
                } else {
                    self.mono(base, py, m.w - x - 24., part, INK);
                }
            }
            self.scroller(m.w - 10., y + 42., m.end - y - 48., top, page, view.len());
            return;
        }
        let widths = doc
            .grid()
            .map(|grid| column_widths(grid, doc.col, m.w - x - 53.))
            .unwrap_or_default();
        if matches!(doc.output, Output::Table)
            && let Some(grid) = doc.grid()
        {
            let more = doc.col + widths.len() < grid.columns.len();
            let pad = if compact { 67. } else { 170. };
            if doc.col > 0 || more {
                self.tool(
                    r(m.w - pad - 61., y + 4., 28., 27.),
                    "chevron-left.svg",
                    "",
                    if doc.col > 0 {
                        Cmd::PrevCols
                    } else {
                        Cmd::Nothing
                    },
                    if doc.col > 0 { BLUE } else { GRAY },
                );
                self.tool(
                    r(m.w - pad - 31., y + 4., 28., 27.),
                    "chevron-right.svg",
                    "",
                    if more { Cmd::NextCols } else { Cmd::Nothing },
                    if more { BLUE } else { GRAY },
                );
            }
            self.tool(
                r(m.w - pad, y + 4., if compact { 30. } else { 81. }, 28.),
                "copy.svg",
                if compact { "" } else { t("Copy", "Copiar") },
                Cmd::CopyGrid,
                DIM,
            );
            self.tool(
                r(
                    m.w - pad + if compact { 32. } else { 84. },
                    y + 4.,
                    if compact { 30. } else { 82. },
                    28.,
                ),
                "download.svg",
                if compact { "" } else { "CSV" },
                Cmd::Export,
                DIM,
            );
            // While editing, the edit bar takes the filter's place.
            match doc.editing() {
                Some(e) => {
                    self.edit_bar(s, e);
                    if e.review {
                        self.review(s, e);
                    } else {
                        self.grid(s, grid, &widths);
                    }
                }
                None => {
                    self.view_bar(s, grid);
                    self.grid(s, grid, &widths);
                }
            }
        } else if matches!(doc.output, Output::Messages) {
            self.tool(
                r(m.w - 38., y + 4., 31., 28.),
                "copy.svg",
                "",
                Cmd::CopyGrid,
                DIM,
            );
            let mut right = m.w - 44.;
            if let Some(line) = s.error_target() {
                let label = format!("{} {}", t("Go to line", "Ir a la línea"), line + 1);
                let w = if tiny { 34. } else { 182. };
                if m.w - 44. - w > tx + 100. {
                    self.tool(
                        r(m.w - 44. - w, y + 4., w, 28.),
                        "chevron-right.svg",
                        if tiny { "" } else { &label },
                        Cmd::GoToError,
                        BLUE,
                    );
                    right -= w + 6.;
                }
            }
            // A failed run's error can go to the assistant, which sends nothing yet.
            if s.explainable().is_some() {
                let w = if tiny || compact { 34. } else { 214. };
                if right - w > tx + 100. {
                    self.tool(
                        r(right - w, y + 4., w, 28.),
                        "sparkles.svg",
                        if tiny || compact {
                            ""
                        } else {
                            t("Explain with assistant", "Explicar con el asistente")
                        },
                        Cmd::Tool(Tool::ExplainError),
                        BLUE,
                    );
                }
            }
            let msg = doc.result_messages(t);
            let max = ((m.w - x - 34.) / s.fonts.advance).floor().max(1.) as usize;
            let mut lines = vec![];
            for line in msg.lines() {
                if line.is_empty() {
                    lines.push(String::new());
                }
                for chunk in line.chars().collect::<Vec<_>>().chunks(max) {
                    lines.push(chunk.iter().collect::<String>());
                }
            }
            let top = doc.row.min(lines.len().saturating_sub(m.rows));
            for (idx, t) in lines.iter().skip(top).take(m.rows).enumerate() {
                self.mono(
                    x + 16.,
                    y + 49. + idx as f32 * LINE,
                    m.w - x - 25.,
                    t,
                    if doc.result.error.is_some() { RED } else { INK },
                );
            }
            self.scroller(
                m.w - 10.,
                y + 42.,
                m.end - y - 48.,
                top,
                m.rows,
                lines.len(),
            );
        } else {
            self.label(
                x + 20.,
                y + 55.,
                m.w - x - 40.,
                if let Some(progress) = &doc.exporting {
                    progress.label(t)
                } else if matches!(doc.status, crate::studio::Status::Executing) {
                    t("Loading results…", "Cargando resultados…").into()
                } else {
                    t(
                        "Run a query with F5 to see results.",
                        "Ejecuta una consulta con F5 para ver los resultados.",
                    )
                    .into()
                },
                DIM,
            );
        }
    }

    /// The Plan tab: each statement's operator tree as indented rows, with its
    /// estimates, costs and highlighted warnings. Nothing here runs SQL.
    fn plan(&mut self, s: &Studio, view: &PlanView, tabs_end: f32) {
        let m = self.m;
        let t = s.t();
        let doc = s.doc();
        let (x, y) = (m.x, m.split);
        let plans = &doc.result.plans;
        if !plans.is_empty() {
            let mut buttons = vec![
                (
                    "download.svg",
                    t("Save .sqlplan", "Guardar .sqlplan"),
                    Cmd::SavePlan,
                    136.,
                ),
                ("copy.svg", t("Copy XML", "Copiar XML"), Cmd::CopyPlan, 106.),
                (
                    "sparkles.svg",
                    t("Explain", "Explicar"),
                    Cmd::Tool(Tool::ExplainPlan),
                    96.,
                ),
            ];
            // Compare with baseline: pin this plan, compare a later one, clear it.
            if view.compare.is_some() {
                buttons.push((
                    "activity.svg",
                    t("Back to plan", "Volver al plan"),
                    Cmd::Plan,
                    128.,
                ));
            } else {
                if s.baseline.is_some() {
                    buttons.push((
                        "rows-3.svg",
                        t("Compare with baseline", "Comparar con la referencia"),
                        Cmd::PlanCompare,
                        0.,
                    ));
                }
                buttons.push((
                    "save.svg",
                    t("Pin as baseline", "Fijar como referencia"),
                    Cmd::PlanPin,
                    0.,
                ));
            }
            if s.baseline.is_some() {
                buttons.push((
                    "x.svg",
                    t("Clear baseline", "Quitar referencia"),
                    Cmd::PlanClearBaseline,
                    32.,
                ));
            }
            // The baseline buttons are as wide as their labels need.
            for button in &mut buttons {
                if matches!(button.2, Cmd::PlanPin | Cmd::PlanCompare | Cmd::Plan) {
                    button.3 = f32::max(button.3, self.text_width(button.1, 14.) + 42.);
                }
            }
            let needed: f32 = buttons.iter().map(|b| b.3 + 4.).sum();
            let labels = m.w - tabs_end > needed.max(420.);
            let mut right = m.w - 6.;
            for (icon, label, cmd, width) in buttons {
                let w = if labels { width } else { 32. };
                right -= w;
                if right < tabs_end {
                    break;
                }
                self.tool(
                    r(right, y + 4., w, 28.),
                    icon,
                    if labels && cmd != Cmd::PlanClearBaseline {
                        label
                    } else {
                        ""
                    },
                    cmd,
                    if matches!(cmd, Cmd::Tool(Tool::ExplainPlan) | Cmd::PlanCompare) {
                        BLUE
                    } else {
                        DIM
                    },
                );
                right -= 4.;
            }
        }
        if let Some(comparison) = &view.compare {
            return self.plan_compare(s, view, comparison);
        }
        if view.rows.is_empty() {
            let note = if s.conn().demo() {
                crate::studio::sample_has_no_plans(t)
            } else if matches!(doc.status, crate::studio::Status::Executing) {
                t("Loading the plan…", "Cargando el plan…")
            } else {
                t(
                    "Press Ctrl+L for the estimated plan, which runs nothing, or turn on Query → Include actual plan (Ctrl+M) and run the query.",
                    "Pulsa Ctrl+L para ver el plan estimado, que no ejecuta nada, o activa Consulta → Incluir plan real (Ctrl+M) y ejecuta la consulta.",
                )
            };
            let chars = ((m.w - x - 40.) / 7.2).max(20.) as usize;
            for (i, line) in wrap(note, chars).iter().enumerate() {
                self.label(x + 20., y + 55. + i as f32 * 22., m.w - x - 40., line, DIM);
            }
            return;
        }
        let actual = plans.iter().any(|p| p.actual);
        let width = m.w - x - 24.;
        // A narrow pane drops the subtree, then the warnings text: rows with
        // warnings stay tinted and marked, and the status bar names them on hover.
        let narrow = width < 640.;
        let numbers = [
            (t("Est. rows", "Filas est."), 86.),
            (
                t("Actual rows", "Filas reales"),
                if actual { 86. } else { 0. },
            ),
            (t("Cost", "Costo"), 54.),
            (t("Subtree", "Subárbol"), if narrow { 0. } else { 76. }),
        ];
        let fixed: f32 = numbers.iter().map(|(_, w)| w).sum();
        let rest = (width - fixed).max(120.);
        let (name_w, object_w, warn_w) = if rest < 380. {
            (rest * 0.6, rest * 0.4, 0.)
        } else {
            (rest * 0.36, rest * 0.28, rest * 0.36)
        };
        let warn_x = x + 12. + name_w + object_w + fixed;
        let head = y + 36.;
        self.rect(r(x, head, m.w - x, LINE + 4.), GRID_HEADER);
        self.rect(r(x, head + LINE + 3., m.w - x, 1.), EDGE);
        self.hit(r(x, y + 36., m.w - x, m.end - y - 36.), Cmd::PlanBody);
        let mut px = x + 12.;
        for (title, w) in [
            (t("Operator", "Operador"), name_w),
            (t("Object or index", "Objeto o índice"), object_w),
        ]
        .into_iter()
        .chain(numbers)
        .chain([(t("Warnings", "Advertencias"), warn_w)])
        {
            if w > 0. {
                self.text(r(px, head + 4., w - 8., 19.), title, DIM, 12.5, true);
            }
            px += w;
        }
        let page = m.plan_rows();
        let top = doc.row.min(view.rows.len().saturating_sub(page));
        let start = head + LINE + 4.;
        for (i, row) in view.rows.iter().enumerate().skip(top).take(page) {
            let py = start + (i - top) as f32 * LINE;
            let area = r(x, py, m.w - x - 12., LINE);
            if i == view.selected && s.grid_focus {
                self.rect(area, SELECTED);
            } else if !row.warnings.is_empty() {
                self.rect(area, NULL_CELL);
            } else if row.kind == Kind::Statement || row.kind == Kind::Plan {
                self.rect(area, FAINT);
            }
            self.hit(area, Cmd::PlanRow(i));
            let indent = (row.depth.min(24) as f32) * 14.;
            let bold = matches!(row.kind, Kind::Statement | Kind::Plan);
            let color = match row.kind {
                Kind::Plan => DIM,
                Kind::Note if !row.warnings.is_empty() => GOLD,
                Kind::Note => DIM,
                _ => INK,
            };
            let span = match row.kind {
                Kind::Operator => name_w,
                Kind::Statement => name_w + object_w,
                _ => m.w - x - 40.,
            };
            let mut label_w = (span - indent - 8.).max(10.);
            if row.index.is_some() {
                // A suggested index is text: this only opens it in a new tab.
                let button = if m.w - x > 640. { 150. } else { 32. };
                let bx = x + 12. + span - button - 16.;
                label_w = (bx - x - 12. - indent - 8.).max(10.);
                self.tool(
                    r(bx, py, button, LINE),
                    "file-plus.svg",
                    if button > 40. {
                        t("Insert in new tab", "Insertar en pestaña")
                    } else {
                        ""
                    },
                    Cmd::PlanIndex(i),
                    BLUE,
                );
            }
            if !row.warnings.is_empty() && row.kind == Kind::Operator {
                self.text(
                    r(x + 12. + indent - 12., py + 3., 12., 18.),
                    "!",
                    RED,
                    13.,
                    true,
                );
            }
            self.text(
                r(x + 12. + indent, py + 3., label_w, 18.),
                &row.label,
                color,
                13.,
                bold,
            );
            if row.kind == Kind::Operator {
                self.text(
                    r(x + 12. + name_w, py + 3., object_w - 8., 18.),
                    &row.object,
                    DIM,
                    13.,
                    false,
                );
            }
            if matches!(row.kind, Kind::Operator | Kind::Statement) {
                let mut nx = x + 12. + name_w + object_w;
                let values = [
                    row.estimated.map(number),
                    row.actual.map(number),
                    row.cost.map(|c| format!("{c:.0}%")),
                    row.subtree.map(number),
                ];
                for ((_, w), value) in numbers.iter().zip(values) {
                    if *w > 0.
                        && let Some(value) = value
                    {
                        self.text(r(nx, py + 3., w - 10., 18.), value, INK, 13., false);
                    }
                    nx += w;
                }
                if row.kind == Kind::Operator && warn_w > 20. && !row.warnings.is_empty() {
                    let text = row
                        .warnings
                        .iter()
                        .map(|w| w.label(t))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    let tone = if row
                        .warnings
                        .iter()
                        .all(|w| matches!(w, Warning::Misestimate { .. }))
                    {
                        GOLD
                    } else {
                        RED
                    };
                    self.text(r(warn_x, py + 3., warn_w, 18.), text, tone, 13., false);
                }
            }
        }
        self.scroller(
            m.w - 10.,
            start,
            m.end - start - 6.,
            top,
            page,
            view.rows.len(),
        );
    }

    // Filter box, visible row count and the totals of the selected cells.
    // Everything here works on the rows already loaded and never re-queries.
    fn view_bar(&mut self, s: &Studio, grid: &Grid) {
        let m = self.m;
        let t = s.t();
        let doc = s.doc();
        let (x, y) = (m.x, m.split + 36.);
        self.rect(r(x, y + VIEW_BAR - 1., m.w - x, 1.), EDGE);
        let width = ((m.w - x) * 0.3).clamp(150., 250.);
        let empty = sql_studio::editor::Editor::default();
        self.input_box(
            r(x + 8., y + 3., width, 28.),
            doc.view().map_or(&empty, |v| &v.filter),
            Cmd::GridFilter,
            s.grid_focus && doc.filtering,
            false,
            t("Filter loaded rows", "Filtrar filas cargadas"),
        );
        let loaded = grid.rows.len();
        let rows = if loaded == 1 {
            t("loaded row", "fila cargada")
        } else {
            t("loaded rows", "filas cargadas")
        };
        let mut count = if doc.filter_text().is_empty() {
            format!("{loaded} {rows}")
        } else {
            format!("{} {} {loaded} {rows}", doc.visible(), t("of", "de"))
        };
        if grid.truncated {
            count.push_str(t(" (limit)", " (límite)"));
        }
        let left = x + width + 20.;
        let count_width = count.chars().count() as f32 * 7. + 18.;
        self.text(r(left, y + 9., count_width, 19.), count, DIM, 13., false);
        let note = match doc.summary() {
            Some(sum) => {
                let mut parts = vec![format!("{} {}", t("Count", "Recuento"), sum.count)];
                if sum.numbers > 0 {
                    let exact = |v: Option<String>| v.unwrap_or_else(|| "—".into());
                    parts.push(format!("{} {}", t("Sum", "Suma"), exact(sum.sum)));
                    parts.push(format!("{} {}", t("Avg", "Prom."), exact(sum.avg)));
                    parts.push(format!("{} {}", t("Min", "Mín."), exact(sum.min)));
                    parts.push(format!("{} {}", t("Max", "Máx."), exact(sum.max)));
                }
                parts.join("  ·  ")
            }
            None => t(
                "Sort and filter use loaded rows only and never query again",
                "Orden y filtro usan solo filas cargadas, sin volver a consultar",
            )
            .into(),
        };
        let start = left + count_width;
        // An export of this run says how far it got, or what it wrote.
        let (note, tone) = match &doc.exporting {
            Some(progress) => (progress.label(t), BLUE),
            None => (note, DIM),
        };
        // A result the grid can edit offers Edit rows at the end of the bar.
        let end = self.edit_button_bar(s, y);
        if end - 12. - start > 60. {
            self.text(
                r(start, y + 9., end - 12. - start, 19.),
                note,
                tone,
                13.,
                false,
            );
        }
    }

    fn grid(&mut self, s: &Studio, grid: &Grid, widths: &[f32]) {
        let m = self.m;
        let doc = s.doc();
        // While editing, new rows follow the loaded ones and pending values
        // show over the loaded values, which never change.
        let editing = doc.editing();
        let total = doc.edit_rows();
        // Why the last apply failed, in full, above the grid.
        let failed = editing.and_then(|e| e.failed.as_deref());
        let mut m = m;
        let mut y = m.split + 36. + VIEW_BAR;
        if let Some(reason) = failed {
            self.rect(r(m.x, y, m.w - m.x, 26.), EDIT_DELETED);
            self.icon(m.x + 12., y + 5., "triangle-alert.svg", RED, 15.);
            self.text(
                r(m.x + 34., y + 4., m.w - m.x - 46., 19.),
                reason.lines().next().unwrap_or_default(),
                RED,
                13.,
                true,
            );
            y += 26.;
            m.rows = m.rows.saturating_sub(1).max(1);
        }
        let top = doc.row.min(total.saturating_sub(m.rows));
        let x = m.x;
        let mut px = x + 43.;
        self.rect(r(x, y, m.w - x, 29.), GRID_HEADER);
        self.rect(r(x, y + 28., m.w - x, 1.), EDGE);
        self.text(r(x + 18., y + 5., 25., 20.), "#", DIM, 13., true);
        for (n, &width) in widths.iter().enumerate() {
            let col = n + doc.col;
            let cmd = Cmd::Sort(col);
            if self.hot(cmd) {
                self.rect(r(px, y, width, 28.), TAB_HOT);
            }
            self.hit(r(px, y, width, 28.), cmd);
            let arrow = match doc.sorted(col) {
                Some(sql_studio::grid::Direction::Ascending) => "↑",
                Some(sql_studio::grid::Direction::Descending) => "↓",
                None => "",
            };
            self.text(
                r(
                    px + 10.,
                    y + 5.,
                    width - if arrow.is_empty() { 14. } else { 32. },
                    20.,
                ),
                &grid.columns[col],
                INK,
                13.5,
                true,
            );
            if !arrow.is_empty() {
                self.text(
                    r(px + width - 22., y + 4., 16., 20.),
                    arrow,
                    BLUE,
                    14.,
                    true,
                );
            }
            px += width;
        }
        let shown = m.rows.min(total.saturating_sub(top));
        let bottom = y + 29. + shown as f32 * ROW;
        if total == 0 && !grid.rows.is_empty() {
            self.label(
                x + 20.,
                y + 40.,
                m.w - x - 40.,
                s.t()(
                    "No loaded rows match the filter.",
                    "Ninguna fila cargada coincide con el filtro.",
                ),
                DIM,
            );
        }
        let range = doc.range();
        for pos in top..top + shown {
            let Some(row) = doc.edit_row(pos) else {
                break;
            };
            let py = y + 29. + (pos - top) as f32 * ROW;
            let tint = editing.and_then(|e| super::edit::row_tone(e, row, grid.rows.len()));
            self.rect(r(x, py, 43., ROW), tint.unwrap_or(FAINT));
            let (number, deleted) = match row {
                Row::Loaded(i) => (
                    (i + 1).to_string(),
                    editing.is_some_and(|e| e.pending.deleted(i)),
                ),
                Row::New(_) => ("+".into(), false),
            };
            self.text(r(x + 9., py + 4., 33., 20.), number, DIM, 13., false);
            let mut px = x + 43.;
            for (j, &w) in widths.iter().enumerate() {
                let col = j + doc.col;
                let area = r(px, py, w, ROW);
                self.hit(area, Cmd::Cell(pos, col));
                let look = super::edit::look(doc, grid, row, col);
                let in_range = range
                    .as_ref()
                    .is_some_and(|(rows, cols)| rows.contains(&pos) && cols.contains(&col));
                if doc.selected == Some((pos, col)) {
                    self.rect(area, BLUE);
                    self.rect(r(px + 1., py + 1., w - 2., ROW - 2.), PALE);
                } else if in_range {
                    self.rect(area, SELECTION);
                } else if look.changed {
                    self.rect(area, EDIT_CHANGED);
                } else if let Some(tint) = tint {
                    self.rect(area, tint);
                } else if look.value.is_none() {
                    self.rect(area, NULL_CELL);
                }
                let editor = editing
                    .and_then(|e| e.cell.as_ref())
                    .filter(|c| c.row == row && c.col == col);
                if let Some(cell) = editor {
                    self.input_box(
                        r(px + 2., py + 1., w - 4., ROW - 2.),
                        &cell.editor,
                        Cmd::Cell(pos, col),
                        true,
                        false,
                        "",
                    );
                } else {
                    let value = match look.value {
                        Some(v) => v,
                        None if look.default => "DEFAULT",
                        None => "NULL",
                    };
                    self.text(
                        r(px + 10., py + 4., w - 17., 20.),
                        value,
                        if look.value.is_none() { DIM } else { INK },
                        13.5,
                        look.changed,
                    );
                }
                px += w;
            }
            if deleted {
                // Struck through: the row is marked for deletion.
                self.rect(r(x + 43., py + ROW / 2., px - x - 43., 1.5), RED);
            }
            self.rect(r(x, py + ROW - 1., px - x, 1.), EDGE);
        }
        let mut px = x + 43.;
        self.rect(r(px, y, 1., bottom - y), EDGE);
        for w in widths {
            px += w;
            self.rect(r(px, y, 1., bottom - y), EDGE);
        }
        self.scroller(m.w - 8., y + 32., m.end - y - 35., top, m.rows, total);
    }
}
