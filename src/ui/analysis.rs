//! T-SQL analysis on screen: line markers in the editor, the Problems panel,
//! the status bar count and the question before an UPDATE or DELETE without
//! WHERE runs.
use super::*;
use crate::studio::{Skip, Studio};
use sql_studio::analysis::{Finding, RULES, Severity, Verdict, message};

pub(super) fn tone(severity: Severity) -> Tone {
    match severity {
        Severity::Error => RED,
        Severity::Warning => GOLD,
        Severity::Info => BLUE,
    }
}

/// A status bar hint for what the pointer is over, from these features.
pub(crate) fn hint(s: &Studio) -> Option<String> {
    let t = s.t();
    match s.hover {
        Cmd::Problem(i) => s
            .problems()
            .get(i)
            .map(|f| format!("{} · {} · {}", f.rule, f.severity.label(t), message(f, t))),
        Cmd::ToggleRule(i) => RULES.get(i).map(|r| {
            let state = if s.preferences.disabled_rules.enabled(r.id) {
                t(
                    "on, click to turn off",
                    "activada, haz clic para desactivarla",
                )
            } else {
                t(
                    "off, click to turn on",
                    "desactivada, haz clic para activarla",
                )
            };
            format!(
                "{} · {} · {}. {}",
                r.id,
                state,
                t(r.title.0, r.title.1),
                t(r.why.0, r.why.1)
            )
        }),
        Cmd::Problems => Some(
            t(
                "Problems: T-SQL analysis of this tab · Ctrl+Shift+M",
                "Problemas: análisis T-SQL de esta pestaña · Ctrl+Shift+M",
            )
            .into(),
        ),
        _ => super::edit::hint(s),
    }
}

impl Canvas<'_> {
    /// Gutter marker and underline for the findings on one visible editor line.
    pub(super) fn problem_marks(
        &mut self,
        s: &Studio,
        findings: &[&Finding],
        idx: usize,
        text: &str,
        y: f32,
    ) {
        let x = self.m.x;
        let e = &s.doc().editor;
        let (step, cols) = (s.fonts.advance, self.m.cols);
        let length = text.chars().count();
        let mut worst: Option<(Severity, usize)> = None;
        for (i, f) in findings.iter().enumerate() {
            if idx < f.line || idx > f.end_line {
                continue;
            }
            if worst.is_none_or(|(w, _)| f.severity < w) && idx == f.line {
                worst = Some((f.severity, i));
            }
            let from = if idx == f.line { f.column } else { 0 };
            let to = if idx == f.end_line && f.end_column > from {
                f.end_column.min(length)
            } else {
                length
            };
            let (a, b) = (
                from.saturating_sub(e.left).min(cols),
                to.max(from + 1).saturating_sub(e.left).min(cols),
            );
            if b > a {
                self.rect(
                    r(
                        self.m.text_x + a as f32 * step,
                        y + LINE - 4.,
                        (b - a) as f32 * step,
                        2.,
                    ),
                    tone(f.severity),
                );
            }
        }
        if let Some((severity, i)) = worst {
            self.round(r(x + 3., y + 3., 5., 16.), tone(severity), 2.);
            self.hit(r(x, y - 1., 12., LINE), Cmd::Problem(i));
        }
    }

    /// The Problems output tab: rule switches, then one row per finding.
    pub(super) fn problems_panel(&mut self, s: &Studio) {
        let m = self.m;
        let t = s.t();
        let (x, y) = (m.x, m.split + 36.);
        // Rule switches. Off rules keep their markers hidden; the run gate ignores them.
        self.rect(r(x, y + VIEW_BAR - 1., m.w - x, 1.), EDGE);
        let label = t("Rules", "Reglas");
        self.text(r(x + 14., y + 9., 60., 19.), label, DIM, 13., true);
        let mut px = x + 18. + self.text_width(label, 13.) + 8.;
        for (i, r_) in RULES.iter().enumerate() {
            let on = s.preferences.disabled_rules.enabled(r_.id);
            let w = 74.;
            if px + w > m.w - 10. {
                break;
            }
            let cmd = Cmd::ToggleRule(i);
            let a = r(px, y + 4., w, 26.);
            self.round(
                a,
                if on {
                    PALE
                } else if self.hot(cmd) {
                    TAB_HOT
                } else {
                    FAINT
                },
                4.,
            );
            self.round(
                r(px + 8., y + 13., 8., 8.),
                if on { tone(r_.severity) } else { GRAY },
                4.,
            );
            self.text(
                r(px + 22., y + 8., w - 24., 19.),
                r_.id,
                if on { INK } else { GRAY },
                12.5,
                on,
            );
            self.hit(a, cmd);
            px += w + 4.;
        }
        let head = y + VIEW_BAR;
        let findings = s.problems();
        let doc = s.doc();
        if findings.is_empty() {
            let note = match doc.problems.skipped {
                _ if s.conn().demo() => t(
                    "Analysis reads T-SQL. The SQLite sample uses SQLite syntax, so it isn't analyzed.",
                    "El análisis lee T-SQL. El ejemplo usa sintaxis SQLite, así que no se analiza.",
                ),
                Some(Skip::Large) => t(
                    "Scripts over 4 MiB aren't analyzed while you type.",
                    "Los scripts de más de 4 MiB no se analizan mientras escribes.",
                ),
                Some(Skip::Failed) => t(
                    "The analysis could not run. It tries again after your next edit.",
                    "El análisis no pudo ejecutarse. Lo intentará de nuevo tras tu próxima edición.",
                ),
                _ if s.analysis_busy() || doc.problems.revision != doc.editor.revision() => {
                    t("Analyzing…", "Analizando…")
                }
                _ => t(
                    "No problems found in this tab.",
                    "No se encontraron problemas en esta pestaña.",
                ),
            };
            self.label(x + 20., head + 18., m.w - x - 40., note, DIM);
            return;
        }
        self.rect(r(x, head, m.w - x, LINE + 4.), GRID_HEADER);
        self.rect(r(x, head + LINE + 3., m.w - x, 1.), EDGE);
        let (sev_w, rule_w, line_w) = (110., 76., 86.);
        let message_w = (m.w - x - 24. - sev_w - rule_w - line_w).max(80.);
        let mut px = x + 14.;
        for (title, w) in [
            (t("Severity", "Gravedad"), sev_w),
            (t("Rule", "Regla"), rule_w),
            (t("Message", "Mensaje"), message_w),
            (t("Line", "Línea"), line_w),
        ] {
            self.text(r(px, head + 4., w - 8., 19.), title, DIM, 12.5, true);
            px += w;
        }
        let start = head + LINE + 4.;
        let page = m.rows;
        let top = doc.row.min(findings.len().saturating_sub(page));
        for (i, f) in findings.iter().enumerate().skip(top).take(page) {
            let py = start + (i - top) as f32 * ROW;
            let area = r(x, py, m.w - x - 12., ROW);
            let cmd = Cmd::Problem(i);
            if self.hot(cmd) {
                self.rect(area, TAB_HOT);
            }
            self.hit(area, cmd);
            let mut px = x + 14.;
            self.round(r(px, py + 9., 9., 9.), tone(f.severity), 4.5);
            self.text(
                r(px + 16., py + 4., sev_w - 24., 19.),
                f.severity.label(t),
                INK,
                13.,
                false,
            );
            px += sev_w;
            self.text(r(px, py + 4., rule_w - 8., 19.), &f.rule, DIM, 13., true);
            px += rule_w;
            let text = message(f, t);
            self.text(r(px, py + 4., message_w - 10., 19.), text, INK, 13., false);
            px += message_w;
            self.text(
                r(px, py + 4., line_w - 8., 19.),
                format!("{} {}", t("Ln", "Lín."), f.line + 1),
                BLUE,
                13.,
                false,
            );
            self.rect(r(x, py + ROW - 1., m.w - x, 1.), EDGE);
        }
        self.scroller(
            m.w - 8.,
            start,
            m.end - start - 6.,
            top,
            page,
            findings.len(),
        );
    }

    /// The count in the status bar, colored by the most serious finding.
    pub(super) fn problem_badge(&mut self, s: &Studio, x: f32, y: f32) -> f32 {
        let t = s.t();
        let findings = s.problems();
        let Some(worst) = findings.iter().map(|f| f.severity).min() else {
            return x;
        };
        let count = findings.len();
        let label = format!(
            "{count} {}",
            if count == 1 {
                t("problem", "problema")
            } else {
                t("problems", "problemas")
            }
        );
        let tones = match worst {
            Severity::Error => (ENV_PRODUCTION, WHITE),
            Severity::Warning => (ENV_TEST, ENV_TEST_TEXT),
            Severity::Info => (PALE, BLUE),
        };
        x + self.badge(x, y, &label, tones, Cmd::Problems) + 8.
    }

    /// Before a script with an UPDATE or DELETE without WHERE runs, or one the
    /// analysis could not read.
    pub(super) fn unfiltered_prompt(&mut self, s: &Studio) {
        let t = s.t();
        let Some((g, c)) = s.gated() else {
            return;
        };
        let (findings, unchecked) = match &g.verdict {
            Some(Verdict::Unfiltered(found)) => (found.as_slice(), None),
            Some(Verdict::Unchecked(why)) => (&[][..], Some(why.clone())),
            _ => return,
        };
        let shown = findings.len().min(3);
        let h = 196. + shown as f32 * 24. + if unchecked.is_some() { 24. } else { 0. };
        let w = (self.m.w - 24.).min(560.);
        let x = ((self.m.w - w) / 2.).round();
        let y = ((self.m.h - h) / 2.).round();
        self.panel(r(x, y, w, h));
        let title = if unchecked.is_some() {
            t("Run without a check?", "¿Ejecutar sin comprobar?")
        } else {
            t("Run without WHERE?", "¿Ejecutar sin WHERE?")
        };
        self.text(r(x + 22., y + 18., w - 44., 26.), title, INK, 18., true);
        let badge = self.environment_badge(x + 22., y + 58., c.environment(), t);
        let gap = if badge > 0. { 10. } else { 0. };
        self.text(
            r(x + 22. + badge + gap, y + 58., w - 44. - badge - gap, 20.),
            c.target(t),
            INK,
            13.5,
            true,
        );
        let mut ly = y + 94.;
        if let Some(why) = unchecked {
            self.label(
                x + 22.,
                ly,
                w - 44.,
                t(
                    "SQL Studio could not check this script for UPDATE or DELETE without WHERE.",
                    "SQL Studio no pudo comprobar si este script tiene UPDATE o DELETE sin WHERE.",
                ),
                INK,
            );
            ly += 24.;
            let reason = why.unwrap_or_else(|| {
                t(
                    "The analysis worker did not answer.",
                    "El proceso de análisis no respondió.",
                )
                .into()
            });
            self.label(x + 22., ly, w - 44., reason, DIM);
            ly += 24.;
        }
        for f in findings.iter().take(shown) {
            self.round(r(x + 22., ly + 5., 8., 8.), RED, 4.);
            self.label(
                x + 38.,
                ly,
                w - 60.,
                format!("{} {} · {}", t("Line", "Línea"), f.line + 1, message(f, t)),
                INK,
            );
            ly += 24.;
        }
        if findings.len() > shown {
            self.label(
                x + 38.,
                ly,
                w - 60.,
                format!("+{} {}", findings.len() - shown, t("more", "más")),
                DIM,
            );
        }
        self.label(
            x + 22.,
            y + h - 80.,
            w - 44.,
            t(
                "Add a WHERE clause to change only the rows you mean.",
                "Añade una cláusula WHERE para cambiar solo las filas que quieres.",
            ),
            DIM,
        );
        let run = t("Run anyway", "Ejecutar de todos modos");
        let run_w = self.text_width(run, 14.).max(120.) + 30.;
        self.button(
            r(x + w - 32. - run_w - 100., y + h - 50., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        let a = r(x + w - 22. - run_w, y + h - 50., run_w, 34.);
        self.round(
            a,
            if self.hot(Cmd::Confirm) {
                FAILURE
            } else {
                ENV_PRODUCTION
            },
            5.,
        );
        self.text(
            r(a.x + 14., a.y + 7., a.w - 18., 22.),
            run,
            WHITE,
            14.,
            true,
        );
        self.hit(a, Cmd::Confirm);
    }
}
