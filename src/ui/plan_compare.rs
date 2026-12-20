use super::*;
use crate::studio::{COMPARE_SUMMARY, PlanView};
use sql_studio::plan::compare::{Change, Comparison, Delta, Kind, Row};
use sql_studio::plan::number;

/// A number short enough for its column: whole above 100, two decimals
/// above 1, three significant digits below. The status bar keeps every digit.
pub(crate) fn short(value: f64) -> String {
    if !value.is_finite() || value == 0. {
        return "0".into();
    }
    let text = if value.abs() >= 100. {
        return format!("{value:.0}");
    } else if value.abs() >= 1. {
        format!("{value:.2}")
    } else {
        let decimals = (2 - value.abs().log10().floor() as i32).clamp(0, 12) as usize;
        format!("{value:.decimals$}")
    };
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// "before → after", or one value when both sides agree or only one has it.
pub(crate) fn pair(delta: Delta, format: impl Fn(f64) -> String) -> String {
    match (delta.before, delta.after) {
        (Some(b), Some(a)) if b == a => format(a),
        (Some(b), Some(a)) => format!("{} → {}", format(b), format(a)),
        (Some(b), None) => format!("{} →", format(b)),
        (None, Some(a)) => format!("→ {}", format(a)),
        (None, None) => String::new(),
    }
}

/// The change in percent, signed, when it means something.
pub(crate) fn change(delta: Delta) -> Option<String> {
    let p = delta.percent()?;
    if p.abs() < 0.05 {
        return None;
    }
    Some(format!("{p:+.1}%"))
}

/// Lower is better for costs, rows read and time.
fn tone(delta: Delta) -> Tone {
    match delta.percent() {
        Some(p) if p <= -0.5 => GREEN,
        Some(p) if p >= 0.5 => RED,
        _ => INK,
    }
}

/// The status bar line for a row of the comparison, with every number.
pub(crate) fn hint(row: &Row, t: Translate) -> String {
    let mut parts = vec![format!(
        "{} → {}",
        row.before.as_deref().unwrap_or("—"),
        row.after.as_deref().unwrap_or("—")
    )];
    for (label, delta) in [
        (t("est. rows", "filas est."), row.estimated),
        (t("actual rows", "filas reales"), row.actual),
        (t("cost", "costo"), row.cost),
        (t("subtree", "subárbol"), row.subtree),
    ] {
        if delta.before.is_none() && delta.after.is_none() {
            continue;
        }
        let mut text = format!("{label} {}", pair(delta, number));
        if let (Some(d), Some(p)) = (delta.diff(), change(delta)) {
            text.push_str(&format!(" ({d:+}, {p})"));
        }
        parts.push(text);
    }
    for flag in &row.added {
        parts.push(format!("+{}", flag.label(t)));
    }
    for flag in &row.removed {
        parts.push(format!("−{}", flag.label(t)));
    }
    parts.join(" · ")
}

impl Canvas<'_> {
    /// Text segments side by side on one line. Returns where the last one ended.
    fn segments(&mut self, mut x: f32, y: f32, right: f32, parts: &[(String, Tone, bool)]) -> f32 {
        for (text, tone, bold) in parts {
            if text.is_empty() || x >= right {
                continue;
            }
            let w = self.text_width(text, 13.) + 2.;
            self.text(
                r(x, y, (right - x).min(w + 4.), 19.),
                text.as_str(),
                *tone,
                13.,
                *bold,
            );
            x += w;
        }
        x
    }

    fn totals(&mut self, x: f32, y: f32, right: f32, c: &Comparison, t: Translate) {
        let items = [
            (
                t("Estimated cost", "Costo estimado"),
                Delta::new(c.before.cost, c.after.cost),
                "",
            ),
            (
                t("Elapsed", "Transcurrido"),
                Delta::new(c.before.elapsed_ms, c.after.elapsed_ms),
                " ms",
            ),
            (
                t("Logical reads", "Lecturas lógicas"),
                Delta::new(c.before.logical_reads, c.after.logical_reads),
                "",
            ),
        ];
        let mut parts = Vec::new();
        for (label, delta, unit) in items {
            // Time and reads only appear when the runs had the statistics on.
            if delta.before.is_none() && delta.after.is_none() {
                continue;
            }
            if !parts.is_empty() {
                parts.push(("   ·   ".to_string(), DIM, false));
            }
            parts.push((format!("{label}  "), DIM, false));
            parts.push((pair(delta, |v| format!("{}{unit}", short(v))), INK, true));
            if let Some(p) = change(delta) {
                parts.push((format!("  {p}"), tone(delta), true));
            }
        }
        if c.before.elapsed_ms.is_none() && c.after.elapsed_ms.is_none() {
            parts.push((
                format!(
                    "   ·   {}",
                    t(
                        "Turn on I/O and time statistics for time and reads",
                        "Activa las estadísticas de E/S y tiempo para ver tiempo y lecturas",
                    )
                ),
                DIM,
                false,
            ));
        }
        self.segments(x, y, right, &parts);
    }

    /// Compare with baseline: the summary, then both plans aligned row by row.
    pub(super) fn plan_compare(&mut self, s: &Studio, view: &PlanView, c: &Comparison) {
        let m = self.m;
        let t = s.t();
        let doc = s.doc();
        let (x, y) = (m.x, m.split);
        let right = m.w - 16.;
        let top = y + 36.;
        self.rect(r(x, top, m.w - x, 2. * LINE + 4.), FAINT);
        self.totals(x + 14., top + 5., right, c, t);
        let side = |actual: bool| {
            if actual {
                t("actual plan", "plan real")
            } else {
                t("estimated plan", "plan estimado")
            }
        };
        let current_actual = doc.result.plans.iter().any(|p| p.actual);
        let source = s.baseline.as_ref().map_or(String::new(), |b| {
            format!(
                "{} {} · {}",
                t("Baseline:", "Referencia:"),
                side(b.actual),
                b.source
            )
        });
        self.text(
            r(x + 14., top + LINE + 3., right - x - 14., 19.),
            format!(
                "{source}   →   {} {} · {}",
                t("Current:", "Actual:"),
                side(current_actual),
                t(
                    "Comparing never runs anything.",
                    "Comparar nunca ejecuta nada."
                )
            ),
            DIM,
            12.5,
            false,
        );
        let head = top + 2. * LINE + 4.;
        let width = m.w - x - 24.;
        let actual = c
            .rows
            .iter()
            .any(|r| r.actual.before.is_some() || r.actual.after.is_some());
        // A narrow pane drops the cost share first, so the warnings stay.
        let narrow = width < 1000.;
        let numbers = [
            (t("Est. rows", "Filas est."), 112.),
            (
                t("Actual rows", "Filas reales"),
                if actual { 112. } else { 0. },
            ),
            (t("Cost", "Costo"), if narrow { 0. } else { 90. }),
            (t("Subtree", "Subárbol"), 176.),
        ];
        let fixed: f32 = 22. + numbers.iter().map(|(_, w)| w).sum::<f32>();
        let rest = (width - fixed).max(160.);
        let (side_w, warn_w) = if rest < 400. {
            (rest / 2., 0.)
        } else {
            let side = (rest * 0.3).clamp(150., 260.);
            (side, rest - 2. * side)
        };
        let before_x = x + 12. + 22.;
        let after_x = before_x + side_w;
        let numbers_x = after_x + side_w;
        let warn_x = numbers_x + fixed - 22.;
        self.rect(r(x, head, m.w - x, LINE + 4.), GRID_HEADER);
        self.rect(r(x, head + LINE + 3., m.w - x, 1.), EDGE);
        self.hit(r(x, top, m.w - x, m.end - top), Cmd::PlanBody);
        let mut px = before_x;
        for (title, w) in [
            (t("Baseline", "Referencia"), side_w),
            (t("Current", "Actual"), side_w),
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
        let page = m.plan_rows().saturating_sub(COMPARE_SUMMARY).max(1);
        let first = doc.row.min(c.rows.len().saturating_sub(page));
        let start = head + LINE + 4.;
        for (i, row) in c.rows.iter().enumerate().skip(first).take(page) {
            let py = start + (i - first) as f32 * LINE;
            let area = r(x, py, m.w - x - 12., LINE);
            if i == view.selected && s.grid_focus {
                self.rect(area, SELECTED);
            } else if row.kind == Kind::Statement {
                self.rect(area, FAINT);
            } else if row.change != Change::Same {
                self.rect(area, NULL_CELL);
            }
            self.hit(area, Cmd::PlanRow(i));
            let (mark, mark_tone) = match row.change {
                Change::Same => ("", INK),
                Change::Changed => ("~", GOLD),
                Change::Added => ("+", GREEN),
                Change::Removed => ("−", RED),
            };
            self.text(r(x + 14., py + 2., 18., 19.), mark, mark_tone, 14., true);
            let indent = (row.depth.min(20) as f32) * 12.;
            let bold = row.kind == Kind::Statement;
            for (label, at, tone) in [
                (
                    &row.before,
                    before_x,
                    if row.change == Change::Removed {
                        RED
                    } else {
                        INK
                    },
                ),
                (
                    &row.after,
                    after_x,
                    if row.change == Change::Added {
                        GREEN
                    } else {
                        INK
                    },
                ),
            ] {
                if let Some(label) = label {
                    self.text(
                        r(at + indent, py + 3., (side_w - indent - 10.).max(10.), 18.),
                        label.as_str(),
                        tone,
                        13.,
                        bold,
                    );
                }
            }
            let mut nx = numbers_x;
            let percent = |v: f64| format!("{v:.0}%");
            let values = [
                (pair(row.estimated, short), INK),
                (pair(row.actual, short), INK),
                (pair(row.cost, percent), INK),
                (
                    match change(row.subtree) {
                        Some(p) => format!("{}  {p}", pair(row.subtree, short)),
                        None => pair(row.subtree, short),
                    },
                    tone(row.subtree),
                ),
            ];
            for ((_, w), (value, tone)) in numbers.iter().zip(values) {
                if *w > 0. && !value.is_empty() {
                    self.text(r(nx, py + 3., w - 10., 18.), value, tone, 13., false);
                }
                nx += w;
            }
            if warn_w > 20. {
                let mut parts: Vec<(String, Tone, bool)> = row
                    .added
                    .iter()
                    .map(|f| (format!("+{}  ", f.label(t)), RED, false))
                    .collect();
                parts.extend(
                    row.removed
                        .iter()
                        .map(|f| (format!("−{}  ", f.label(t)), GREEN, false)),
                );
                self.segments(warn_x, py + 3., warn_x + warn_w, &parts);
            }
        }
        self.scroller(
            m.w - 10.,
            start,
            m.end - start - 6.,
            first,
            page,
            c.rows.len(),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_fit_their_columns_and_pairs_read_before_to_after() {
        assert_eq!(short(8660.25), "8660");
        assert_eq!(short(236.024), "236");
        assert_eq!(short(12.5), "12.5");
        assert_eq!(short(1.), "1");
        assert_eq!(short(0.167906), "0.168");
        assert_eq!(short(0.0573213), "0.0573");
        assert_eq!(short(0.004706), "0.00471");
        assert_eq!(short(0.), "0");
        assert_eq!(pair(Delta::new(Some(2.), Some(0.5)), short), "2 → 0.5");
        assert_eq!(pair(Delta::new(Some(3.), Some(3.)), short), "3");
        assert_eq!(pair(Delta::new(None, Some(3.)), short), "→ 3");
        assert_eq!(pair(Delta::new(Some(3.), None), short), "3 →");
        assert_eq!(
            change(Delta::new(Some(2.), Some(0.5))).as_deref(),
            Some("-75.0%")
        );
        assert_eq!(change(Delta::new(Some(2.), Some(2.))), None);
    }
}
