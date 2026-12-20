use super::*;
use crate::studio::ask::{
    Act, Ask, REQUEST_ROWS, Stage, dialect, diff_rows, message, prompt_width, provider,
    request_cols, review_cols, review_frame, wrap,
};
use sql_studio::aiedit::{self, Change};

impl Canvas<'_> {
    /// Ask AI in the editor: the prompt at the SQL it works on, then the
    /// review of the proposal. The editor stays in view behind it.
    pub(super) fn ask_ai(&mut self, s: &Studio) {
        let Some(a) = &s.ask else {
            return;
        };
        // Clicks outside never reach the editor while Ask AI is open.
        self.hit(r(0., 0., self.m.w, self.m.h), Cmd::Nothing);
        if matches!(a.stage, Stage::Review(_)) {
            self.ask_review(s, a);
        } else {
            self.ask_prompt(s, a);
        }
    }

    fn ask_checkbox(&mut self, x: f32, y: f32, checked: bool, enabled: bool) {
        let a = r(x, y, 16., 16.);
        self.round(a, if checked && enabled { PRIMARY } else { GRAY }, 3.);
        if checked {
            self.icon(a.x + 1., a.y + 1., "check.svg", WHITE, 14.);
        } else {
            self.rect(r(a.x + 1., a.y + 1., 14., 14.), SURFACE);
        }
    }

    fn ask_prompt(&mut self, s: &Studio, a: &Ask) {
        let t = s.t();
        let m = self.m;
        let c = s.conn();
        let agent = s.doc().chat.agent;
        let named = provider(agent, s.model(), t);
        let step = self.fonts.advance;
        let w = prompt_width(&m);
        let x = (m.text_x - 8.).min(m.right - w - 12.).max(m.x + 8.);
        let cols = request_cols(&m, step);
        let request: Vec<String> = if a.show {
            wrap(&message(a, c), cols)
        } else {
            vec![]
        };
        let shown = request.len().min(REQUEST_ROWS);
        let extra = if a.show {
            shown as f32 * LINE + 46.
        } else {
            0.
        };
        let h = 184. + extra;
        // Below the SQL it works on when that fits, otherwise above it,
        // otherwise at the top of the editor.
        let e = &s.doc().editor;
        let total = e.text.matches('\n').count() + 1;
        let top = e.top.min(total.saturating_sub(m.lines));
        let row = |line: usize| EDIT_Y + (line as f32 - top as f32) * LINE;
        let below = row(a.lines.1 + 1) + 6.;
        let above = row(a.lines.0) - h - 8.;
        let y = if below >= EDIT_Y && below + h <= m.end - 8. {
            below
        } else if above >= TOP + 40. {
            above
        } else {
            (EDIT_Y + 8.).min(m.end - h - 8.).max(TOP + 4.)
        };
        self.panel(r(x, y, w, h));
        self.icon(x + 16., y + 15., "sparkles.svg", BLUE, 17.);
        self.text(
            r(x + 41., y + 12., w - 330., 22.),
            t("Ask AI to edit", "Preguntar a la IA"),
            INK,
            15.,
            true,
        );
        self.text(
            r(x + w - 290., y + 14., 274., 20.),
            &named,
            DIM,
            12.5,
            false,
        );
        let composing = matches!(a.stage, Stage::Compose);
        self.input_box(
            r(x + 16., y + 42., w - 32., 36.),
            &a.instruction,
            Cmd::Ask(Act::Field),
            composing,
            false,
            t(
                "Describe the change, such as Add paging or Rewrite as a CTE",
                "Describe el cambio, como Añadir paginación o Reescribir como CTE",
            ),
        );
        let (first, last) = (a.lines.0 + 1, a.lines.1 + 1);
        let place = match (a.selected, first == last) {
            (true, true) => format!("{} {first}", t("selection, line", "selección, línea")),
            (true, false) => format!(
                "{} {first}–{last}",
                t("selection, lines", "selección, líneas")
            ),
            (false, true) => format!("{} {first}", t("the batch, line", "el lote, línea")),
            (false, false) => format!(
                "{} {first}–{last}",
                t("the batch, lines", "el lote, líneas")
            ),
        };
        self.text(
            r(x + 16., y + 89., w - 170., 20.),
            format!(
                "{} {place} · {} · {}",
                t("Sends", "Envía"),
                aiedit::size(a.original.len()),
                dialect(c)
            ),
            DIM,
            13.,
            false,
        );
        let toggle = r(x + w - 146., y + 85., 130., 26.);
        if self.hot(Cmd::Ask(Act::Request)) {
            self.round(toggle, PALE, 4.);
        }
        self.text(
            r(toggle.x + 8., toggle.y + 4., 120., 19.),
            if a.show {
                t("Hide request", "Ocultar petición")
            } else {
                t("Show request", "Ver la petición")
            },
            BLUE,
            12.5,
            true,
        );
        self.hit(toggle, Cmd::Ask(Act::Request));
        // The schema: table names and column types, never a row.
        let sy = y + 120.;
        let enabled = composing && !a.tables.is_empty();
        self.ask_checkbox(x + 16., sy, a.schema, enabled);
        let label = if a.tables.is_empty() {
            t(
                "Include the schema · no catalog table in this SQL",
                "Incluir el esquema · ninguna tabla del catálogo en este SQL",
            )
            .to_owned()
        } else {
            let names: Vec<String> = a
                .tables
                .iter()
                .map(|(schema, name)| match c.cached_columns(schema, name) {
                    Some(columns) => format!(
                        "{schema}.{name} ({} {})",
                        columns.len(),
                        t("columns", "columnas")
                    ),
                    None if c.busy && a.schema => {
                        format!("{schema}.{name} ({})", t("loading…", "cargando…"))
                    }
                    None => format!("{schema}.{name}"),
                })
                .collect();
            let mut label = format!(
                "{}: {}",
                t("Include the schema", "Incluir el esquema"),
                names.join(", ")
            );
            if a.schema {
                let size = crate::studio::ask::schema_text(c, &a.tables).len();
                label.push_str(&format!(" · {}", aiedit::size(size)));
            }
            label
        };
        self.text(
            r(x + 42., sy - 1., w - 58., 20.),
            label,
            if enabled { INK } else { GRAY },
            13.,
            false,
        );
        if enabled {
            self.hit(r(x + 12., sy - 4., w - 28., 24.), Cmd::Ask(Act::Schema));
        }
        let fy = y + 150.;
        let account = s
            .desk
            .accounts
            .get(agent)
            .map(|account| account.state)
            .filter(|state| *state != crate::workbench::AccountState::Ready);
        let (note, tone, bold) = match (&a.stage, &a.error) {
            (Stage::Failed(problem), _) => (problem.clone(), RED, true),
            (_, Some(error)) => (error.clone(), RED, true),
            (Stage::Waiting { .. }, _) => (
                format!(
                    "{} {named}… {}",
                    t("Waiting for", "Esperando a"),
                    t("Esc stops the request.", "Esc detiene la petición.")
                ),
                DIM,
                false,
            ),
            _ if account.is_some() => (
                t(
                    "Sign in first: the provider's client manages your login.",
                    "Inicia sesión primero: el cliente del proveedor gestiona tu sesión.",
                )
                .into(),
                GOLD,
                false,
            ),
            _ => (
                format!(
                    "{} {named} · {}",
                    t("Enter sends to", "Intro envía a"),
                    t(
                        "Esc cancels · Nothing runs",
                        "Esc cancela · No se ejecuta nada"
                    )
                ),
                GRAY,
                false,
            ),
        };
        let waiting = matches!(a.stage, Stage::Waiting { .. });
        let buttons = matches!(a.stage, Stage::Failed(_))
            || waiting
            || account.is_some() && a.error.is_some();
        self.text(
            r(x + 16., fy + 7., w - if buttons { 270. } else { 32. }, 20.),
            note,
            tone,
            12.5,
            bold,
        );
        if waiting {
            self.button(
                r(x + w - 112., fy, 96., 32.),
                t("Stop", "Detener"),
                Cmd::Ask(Act::Cancel),
                false,
            );
        } else if matches!(a.stage, Stage::Failed(_)) {
            self.button(
                r(x + w - 236., fy, 116., 32.),
                t("Try again", "Reintentar"),
                Cmd::Ask(Act::Send),
                true,
            );
            self.button(
                r(x + w - 112., fy, 96., 32.),
                t("Close", "Cerrar"),
                Cmd::Ask(Act::Reject),
                false,
            );
        } else if account.is_some() && a.error.is_some() {
            self.button(
                r(x + w - 196., fy, 180., 32.),
                t("Open the AI panel", "Abrir el panel de IA"),
                Cmd::Ask(Act::SignIn),
                true,
            );
        }
        if a.show {
            let by = y + 190.;
            self.text(
                r(x + 16., by, w - 32., 18.),
                t(
                    "Exactly what goes, after SQL Studio's fixed instructions for edits:",
                    "Exactamente lo que se envía, tras las instrucciones fijas de SQL Studio para ediciones:",
                ),
                GRAY,
                12.,
                false,
            );
            let box_y = by + 22.;
            self.round(
                r(x + 16., box_y, w - 32., shown as f32 * LINE + 12.),
                FAINT,
                5.,
            );
            let first = a.top.min(request.len().saturating_sub(REQUEST_ROWS));
            for (i, line) in request.iter().skip(first).take(REQUEST_ROWS).enumerate() {
                self.mono(x + 26., box_y + 6. + i as f32 * LINE, w - 52., line, INK);
            }
            self.scroller(
                x + w - 26.,
                box_y + 4.,
                shown as f32 * LINE + 4.,
                first,
                REQUEST_ROWS,
                request.len(),
            );
        }
    }

    fn ask_review(&mut self, s: &Studio, a: &Ask) {
        let Stage::Review(review) = &a.stage else {
            return;
        };
        let t = s.t();
        let m = self.m;
        let agent = s.doc().chat.agent;
        let step = self.fonts.advance;
        let ((x, y, w, h), rows) = review_frame(&m);
        self.panel(r(x, y, w, h));
        self.icon(x + 18., y + 16., "sparkles.svg", BLUE, 17.);
        self.text(
            r(x + 43., y + 13., w - 230., 22.),
            format!(
                "{} {}",
                t("Proposal from", "Propuesta de"),
                provider(agent, s.model(), t)
            ),
            INK,
            15.,
            true,
        );
        let added = format!("+{}", review.added);
        let removed = format!("−{}", review.removed);
        let counts_x = x + w - 160.;
        self.text(r(counts_x, y + 15., 60., 20.), &added, GREEN, 13.5, true);
        self.text(
            r(counts_x + 56., y + 15., 60., 20.),
            &removed,
            RED,
            13.5,
            true,
        );
        self.text(
            r(counts_x + 108., y + 15., 50., 20.),
            t("lines", "líneas"),
            GRAY,
            12.5,
            false,
        );
        self.text(
            r(x + 18., y + 42., w - 36., 20.),
            format!("“{}”", a.instruction.text.trim()),
            DIM,
            13.,
            false,
        );
        let mut notes: Vec<(String, Tone, bool)> = vec![];
        if !review.note.is_empty() {
            notes.push((review.note.clone(), INK, false));
        }
        if review.blocks > 1 {
            notes.push((
                format!(
                    "{} {} {}",
                    t("The reply had", "La respuesta tenía"),
                    review.blocks,
                    t(
                        "SQL blocks. This is the first.",
                        "bloques SQL. Este es el primero."
                    )
                ),
                GOLD,
                false,
            ));
        }
        if !review.displayable {
            notes.push((
                crate::studio::ask::Refusal::Hidden.message(t).into(),
                RED,
                true,
            ));
        }
        if let Some(error) = &a.error {
            notes.push((error.clone(), RED, true));
        }
        for (i, (note, tone, bold)) in notes.iter().take(2).enumerate() {
            self.text(
                r(x + 18., y + 66. + i as f32 * 22., w - 36., 20.),
                note,
                *tone,
                13.,
                *bold,
            );
        }
        let dy = y + 116.;
        let dh = rows as f32 * LINE + 12.;
        self.round(r(x + 16., dy, w - 32., dh), FAINT, 5.);
        // Long lines wrap, so every character that Accept inserts is on screen.
        let shown = diff_rows(&review.lines, review_cols(&m, step));
        let top = a.top.min(shown.len().saturating_sub(rows));
        for (n, (i, part)) in shown.iter().enumerate().skip(top).take(rows) {
            let line = &review.lines[*i];
            let ly = dy + 6. + (n - top) as f32 * LINE;
            let (mark, tone) = match line.change {
                Change::Same => (" ", GRAY),
                Change::Removed => ("-", RED),
                Change::Added => ("+", GREEN),
            };
            match line.change {
                Change::Removed => self.rect(r(x + 17., ly - 1., w - 34., LINE), DIFF_REMOVED),
                Change::Added => self.rect(r(x + 17., ly - 1., w - 34., LINE), DIFF_ADDED),
                Change::Same => {}
            }
            // Numbers and the mark go on the first row of each line.
            if n == 0 || shown[n - 1].0 != *i {
                for (number, at) in [(line.old, x + 22.), (line.new, x + 58.)] {
                    if let Some(number) = number {
                        self.text(
                            r(at, ly + 3., 34., 18.),
                            number.to_string(),
                            GRAY,
                            12.,
                            false,
                        );
                    }
                }
                self.mono(x + 96., ly, 16., mark, tone);
            }
            self.mono(x + 114., ly, w - 140., part, INK);
        }
        self.scroller(x + w - 24., dy + 4., dh - 8., top, rows, shown.len());
        let fy = y + h - 52.;
        self.text(
            r(x + 18., fy + 8., (w - 500.).max(120.), 20.),
            t(
                "Nothing runs. Accept replaces the SQL as one undo step.",
                "No se ejecuta nada. Aceptar es un solo paso de deshacer.",
            ),
            GRAY,
            12.5,
            false,
        );
        let mut bx = x + w - 18.;
        let accept = r(bx - 110., fy, 110., 34.);
        if review.displayable {
            self.button(accept, t("Accept", "Aceptar"), Cmd::Ask(Act::Accept), true);
        } else {
            self.round(accept, FAINT, 5.);
            self.text(
                r(accept.x + 13., accept.y + 7., accept.w - 18., 22.),
                t("Accept", "Aceptar"),
                GRAY,
                14.,
                true,
            );
        }
        bx -= 118.;
        for (title, cmd, width) in [
            (t("Copy", "Copiar"), Cmd::Ask(Act::Copy), 88.),
            (
                t("Regenerate", "Regenerar"),
                Cmd::Ask(Act::Regenerate),
                126.,
            ),
            (t("Reject", "Rechazar"), Cmd::Ask(Act::Reject), 100.),
        ] {
            self.button(r(bx - width, fy, width, 34.), title, cmd, false);
            bx -= width + 8.;
        }
    }
}
