use super::*;
use crate::studio::Output;
use sql_studio::db::Grid;

fn column_widths(grid: &Grid, first: usize, available: f32) -> Vec<f32> {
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

impl Canvas<'_> {
    pub(super) fn results(&mut self, s: &Studio) {
        let m = self.m;
        if m.split >= m.end {
            return;
        }
        let t = s.t();
        let doc = s.doc();
        let x = m.x;
        let y = m.split;
        self.rect(r(x, y, m.w - x, m.end - y), SURFACE);
        self.rect(r(x, y, m.w - x, 36.), FAINT);
        self.rect(r(x, y + 35., m.w - x, 1.), EDGE);
        let compact = m.w - x < 680.;
        let tiny = m.w - x < 540.;
        let mut tx = x + 4.;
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
        ] {
            if cmd == Cmd::Json && doc.grid().is_none() {
                continue;
            }
            let w = if cmd == Cmd::Json {
                if tiny { 66. } else { 83. }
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
            self.grid(s, grid, &widths);
        } else if matches!(doc.output, Output::Messages) {
            self.tool(
                r(m.w - 38., y + 4., 31., 28.),
                "copy.svg",
                "",
                Cmd::CopyGrid,
                DIM,
            );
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
                if matches!(doc.status, crate::studio::Status::Executing) {
                    t("Loading results…", "Cargando resultados…")
                } else {
                    t(
                        "Run a query with F5 to see results.",
                        "Ejecuta una consulta con F5 para ver los resultados.",
                    )
                },
                DIM,
            );
        }
    }

    fn grid(&mut self, s: &Studio, grid: &Grid, widths: &[f32]) {
        let m = self.m;
        let doc = s.doc();
        let top = doc.row.min(grid.rows.len().saturating_sub(m.rows));
        let y = m.split + 36.;
        let x = m.x;
        let mut px = x + 43.;
        self.rect(r(x, y, m.w - x, 29.), GRID_HEADER);
        self.rect(r(x, y + 28., m.w - x, 1.), EDGE);
        self.text(r(x + 18., y + 5., 25., 20.), "#", DIM, 13., true);
        for (n, &width) in widths.iter().enumerate() {
            self.text(
                r(px + 10., y + 5., width - 14., 20.),
                &grid.columns[n + doc.col],
                INK,
                13.5,
                true,
            );
            px += width;
        }
        let bottom = y + 29. + m.rows.min(grid.rows.len()) as f32 * ROW;
        for (i, row) in grid.rows.iter().enumerate().skip(top).take(m.rows) {
            let py = y + 29. + (i - top) as f32 * ROW;
            self.rect(r(x, py, 43., ROW), FAINT);
            self.text(
                r(x + 9., py + 4., 33., 20.),
                (i + 1).to_string(),
                DIM,
                13.,
                false,
            );
            let mut px = x + 43.;
            for (j, &w) in widths.iter().enumerate() {
                let col = j + doc.col;
                let area = r(px, py, w, ROW);
                self.hit(area, Cmd::Cell(i, col));
                if doc.selected == Some((i, col)) {
                    self.rect(area, BLUE);
                    self.rect(r(px + 1., py + 1., w - 2., ROW - 2.), PALE);
                } else if row[col].is_none() {
                    self.rect(area, NULL_CELL);
                }
                let value = row[col].as_deref().unwrap_or("NULL");
                self.text(
                    r(px + 10., py + 4., w - 17., 20.),
                    value,
                    if row[col].is_none() { DIM } else { INK },
                    13.5,
                    false,
                );
                px += w;
            }
            self.rect(r(x, py + ROW - 1., px - x, 1.), EDGE);
        }
        let mut px = x + 43.;
        self.rect(r(px, y, 1., bottom - y), EDGE);
        for w in widths {
            px += w;
            self.rect(r(px, y, 1., bottom - y), EDGE);
        }
        self.scroller(
            m.w - 8.,
            y + 32.,
            m.end - y - 35.,
            top,
            m.rows,
            grid.rows.len(),
        );
    }
}
