//! Grid editing on screen: the edit bar, pending values over the loaded
//! rows, the cell editor, the review of pending statements and the
//! Production confirmation before Apply.
use super::*;
use crate::studio::{Document, Editing, Studio};
use sql_studio::db::Grid;
use sql_studio::edit::{self, Row};

/// What a grid cell shows while editing.
pub(super) struct Look<'a> {
    pub value: Option<&'a str>,
    /// The cell holds a pending value, not the loaded one.
    pub changed: bool,
    /// A new row's column that keeps its default.
    pub default: bool,
}

/// The value and state of a cell, with pending edits on top of the loaded rows.
pub(super) fn look<'a>(doc: &'a Document, grid: &'a Grid, row: Row, col: usize) -> Look<'a> {
    let pending = doc.editing().and_then(|e| e.pending.value(row, col));
    match (row, pending) {
        (_, Some(value)) => Look {
            value,
            changed: true,
            default: false,
        },
        (Row::Loaded(i), None) => Look {
            value: grid.rows[i].get(col).and_then(Option::as_deref),
            changed: false,
            default: false,
        },
        (Row::New(_), None) => Look {
            value: None,
            changed: false,
            default: true,
        },
    }
}

/// The tint of a row while editing: marked for deletion, new, or the row
/// that rolled the last apply back. `loaded` is the grid's row count.
pub(super) fn row_tone(e: &Editing, row: Row, loaded: usize) -> Option<Tone> {
    let conflict = e.conflict.is_some_and(|c| match row {
        Row::Loaded(i) => c.row == i,
        Row::New(i) => c.row == loaded + i,
    });
    match row {
        _ if conflict => Some(EDIT_DELETED),
        Row::Loaded(i) if e.pending.deleted(i) => Some(EDIT_DELETED),
        Row::New(_) => Some(EDIT_NEW),
        _ => None,
    }
}

/// Characters that fit in the grid column `col`, for the cell editor.
pub(crate) fn cell_cols(s: &Studio, col: usize) -> usize {
    let m = s.metrics();
    let doc = s.doc();
    let Some(grid) = doc.grid() else {
        return 20;
    };
    let widths = super::results::column_widths(grid, doc.col, m.right - m.x - 53.);
    let w = col
        .checked_sub(doc.col)
        .and_then(|i| widths.get(i))
        .copied()
        .unwrap_or(200.);
    // The cell editor sits 2 px inside the cell, as `input_box` lays it out.
    ((w - 25.) / s.fonts.advance).max(1.) as usize
}

/// Status bar hints for the editing controls.
pub(super) fn hint(s: &Studio) -> Option<String> {
    let t = s.t();
    let text = match s.hover {
        Cmd::EditMode if s.doc().editing().is_some() => t(
            "Stop editing. Apply or revert the changes first",
            "Dejar de editar. Aplica o revierte primero los cambios",
        ),
        Cmd::EditMode => t(
            "Edit these rows: F2 or a double-click edits a cell. Nothing changes until you apply",
            "Editar estas filas: F2 o doble clic edita una celda. Nada cambia hasta que aplicas",
        ),
        Cmd::SetNull => t("Set the cell to NULL", "Poner la celda en NULL"),
        Cmd::InsertRow => t("Add a row · Insert", "Añadir una fila · Insert"),
        Cmd::DeleteRow => t(
            "Mark the row for deletion, or clear the mark · Delete",
            "Marcar la fila para eliminarla, o quitar la marca · Supr",
        ),
        Cmd::RevertCell => t(
            "Revert the cell to its loaded value",
            "Revertir la celda a su valor cargado",
        ),
        Cmd::RevertRow => t(
            "Revert every change of the row",
            "Revertir todos los cambios de la fila",
        ),
        Cmd::RevertAll => t(
            "Revert every pending change",
            "Revertir todos los cambios pendientes",
        ),
        Cmd::ReviewChanges => t(
            "Review the statements Apply runs, with their parameters",
            "Revisar las instrucciones que ejecuta Aplicar, con sus parámetros",
        ),
        Cmd::ApplyEdits => t(
            "Run every change in one transaction · Ctrl+Shift+Enter",
            "Ejecutar todos los cambios en una transacción · Ctrl+Mayús+Intro",
        ),
        Cmd::RefreshGrid => t(
            "Run the query that loaded these rows again",
            "Volver a ejecutar la consulta que cargó estas filas",
        ),
        _ => return None,
    };
    Some(text.into())
}

impl Canvas<'_> {
    /// A small labeled button. Returns its width.
    fn edit_button(
        &mut self,
        (right, y): (f32, f32),
        icon: &'static str,
        label: &str,
        cmd: Cmd,
        tone: Tone,
        on: bool,
    ) -> f32 {
        let w = if label.is_empty() {
            30.
        } else {
            self.text_width(label, 13.) + if icon.is_empty() { 22. } else { 40. }
        };
        let a = r(right - w, y, w, 27.);
        if on {
            self.round(a, PALE, 4.);
        } else if self.hot(cmd) {
            self.round(a, TAB_HOT, 4.);
        }
        let mut tx = a.x + 10.;
        if !icon.is_empty() {
            self.icon(a.x + 8., y + 6., icon, tone, 15.);
            tx = a.x + 29.;
        }
        if !label.is_empty() {
            self.text(
                r(tx, y + 4., w - (tx - a.x) - 4., 19.),
                label,
                if cmd == Cmd::Nothing { GRAY } else { INK },
                13.,
                on,
            );
        }
        self.hit(a, cmd);
        w
    }

    /// The Edit button at the end of the view bar. Returns where it starts.
    pub(super) fn edit_button_bar(&mut self, s: &Studio, y: f32) -> f32 {
        let m = self.m;
        let t = s.t();
        if s.doc().editable().is_none() || s.conn().demo() {
            return m.w;
        }
        let w = self.edit_button(
            (m.w - 8., y + 3.),
            "pencil.svg",
            t("Edit rows", "Editar filas"),
            Cmd::EditMode,
            BLUE,
            false,
        );
        m.w - 8. - w
    }

    /// The bar above the grid while editing.
    pub(super) fn edit_bar(&mut self, s: &Studio, e: &Editing) {
        let m = self.m;
        let t = s.t();
        let (x, y) = (m.x, m.split + 36.);
        self.rect(r(x, y, m.w - x, VIEW_BAR - 1.), PALE);
        self.rect(r(x, y + VIEW_BAR - 1., m.w - x, 1.), EDGE);
        let by = y + 3.;
        let mut right = m.w - 8.;
        let compact = m.w - x < 820.;
        right -= self.edit_button(
            (right, by),
            "",
            t("Done", "Listo"),
            Cmd::EditMode,
            BLUE,
            false,
        ) + 4.;
        if e.applied.is_some() {
            right -= self.edit_button(
                (right, by),
                "refresh-cw.svg",
                t("Refresh", "Actualizar"),
                Cmd::RefreshGrid,
                BLUE,
                false,
            ) + 4.;
        } else {
            let count = e.pending.count();
            let apply = format!("{} ({count})", t("Apply", "Aplicar"));
            let w = self.text_width(&apply, 13.) + 40.;
            let a = r(right - w, by, w, 27.);
            let enabled = count > 0 && !e.applying;
            let cmd = if enabled {
                Cmd::ApplyEdits
            } else {
                Cmd::Nothing
            };
            self.round(
                a,
                match (enabled, self.hot(cmd)) {
                    (false, _) => FAINT,
                    (true, true) => PRIMARY_HOT,
                    (true, false) => PRIMARY,
                },
                4.,
            );
            self.icon(
                a.x + 9.,
                by + 6.,
                "check.svg",
                if enabled { WHITE } else { GRAY },
                15.,
            );
            self.text(
                r(a.x + 29., by + 4., w - 31., 19.),
                apply,
                if enabled { WHITE } else { GRAY },
                13.,
                true,
            );
            self.hit(a, cmd);
            right -= w + 4.;
            let review = if compact { "" } else { t("Changes", "Cambios") };
            right -= self.edit_button(
                (right, by),
                "file-code.svg",
                review,
                Cmd::ReviewChanges,
                BLUE,
                e.review,
            ) + 8.;
            if !e.review {
                for (cmd, text) in [
                    (Cmd::RevertAll, t("All", "Todo")),
                    (Cmd::RevertRow, t("Row", "Fila")),
                    (Cmd::RevertCell, t("Cell", "Celda")),
                ] {
                    right -=
                        self.edit_button((right, by), "undo-2.svg", text, cmd, DIM, false) + 2.;
                }
                right -= 6.;
                right -=
                    self.edit_button((right, by), "trash-2.svg", "", Cmd::DeleteRow, RED, false)
                        + 2.;
                right -= self.edit_button(
                    (right, by),
                    "plus.svg",
                    t("Row", "Fila"),
                    Cmd::InsertRow,
                    GREEN,
                    false,
                ) + 2.;
                right -= self.edit_button((right, by), "", "NULL", Cmd::SetNull, DIM, false) + 4.;
            }
        }
        // The table and what waits, in the room the buttons leave.
        self.icon(x + 12., y + 9., "pencil.svg", BLUE, 15.);
        let state = if e.applying {
            t("Applying…", "Aplicando…").to_owned()
        } else if e.failed.is_some() {
            // The reason shows in full above the grid.
            t("Nothing was applied", "No se aplicó nada").to_owned()
        } else if let Some(n) = e.applied {
            format!(
                "{n} {} · {}",
                if n == 1 {
                    t("change applied", "cambio aplicado")
                } else {
                    t("changes applied", "cambios aplicados")
                },
                t(
                    "rows as loaded, with the applied values",
                    "filas como se cargaron, con los valores aplicados"
                )
            )
        } else {
            let n = e.pending.count();
            format!(
                "{n} {}",
                if n == 1 {
                    t("pending change", "cambio pendiente")
                } else {
                    t("pending changes", "cambios pendientes")
                }
            )
        };
        let target = e.source.target();
        let tw = self.text_width(&target, 13.) + 8.;
        if right - x - 36. > 60. {
            self.text(
                r(x + 34., y + 8., (right - x - 40.).min(tw), 19.),
                &target,
                INK,
                13.,
                true,
            );
            let sx = x + 34. + tw + 6.;
            if right - sx > 60. {
                self.text(
                    r(sx, y + 8., right - sx - 8., 19.),
                    state,
                    if e.failed.is_some() { RED } else { DIM },
                    13.,
                    false,
                );
            }
        }
    }

    /// The pending statements, as the driver will run them, for review.
    pub(super) fn review(&mut self, s: &Studio, e: &Editing) {
        let m = self.m;
        let t = s.t();
        let (x, y) = (m.x, m.split + 36. + VIEW_BAR);
        let Some(grid) = s.doc().grid() else {
            return;
        };
        let changes = e.pending.changes(&e.source, grid);
        let statements = edit::statements(&e.source, &changes);
        self.rect(r(x, y, m.w - x, 29.), GRID_HEADER);
        self.rect(r(x, y + 28., m.w - x, 1.), EDGE);
        self.text(
            r(x + 14., y + 5., m.w - x - 28., 20.),
            t(
                "Apply runs these statements in one transaction. Each must change exactly one row, or nothing is applied.",
                "Aplicar ejecuta estas instrucciones en una transacción. Cada una debe cambiar exactamente una fila, o no se aplica nada.",
            ),
            DIM,
            13.,
            false,
        );
        if statements.is_empty() {
            self.label(
                x + 20.,
                y + 44.,
                m.w - x - 40.,
                t("No pending changes.", "No hay cambios pendientes."),
                DIM,
            );
            return;
        }
        let page = (m.rows / 2).max(1);
        let top = e.top.min(statements.len().saturating_sub(page));
        let start = y + 33.;
        for (i, st) in statements.iter().enumerate().skip(top).take(page) {
            let py = start + (i - top) as f32 * (2. * LINE + 8.);
            let conflict = e.conflict.is_some_and(|c| c.change == i);
            if conflict {
                self.rect(r(x, py - 2., m.w - x - 12., 2. * LINE + 6.), EDIT_DELETED);
            }
            let row = if st.row < grid.rows.len() {
                format!("{} {}", t("Row", "Fila"), st.row + 1)
            } else {
                format!(
                    "{} {}",
                    t("New row", "Fila nueva"),
                    st.row - grid.rows.len() + 1
                )
            };
            self.text(
                r(x + 14., py + 2., 96., 19.),
                row,
                if conflict { RED } else { DIM },
                12.5,
                true,
            );
            self.mono(x + 112., py, m.w - x - 130., &st.text, INK);
            if !st.parameters.is_empty() {
                self.mono(
                    x + 112.,
                    py + LINE,
                    m.w - x - 130.,
                    format!("-- {}", st.parameters),
                    COMMENT,
                );
            }
            self.rect(r(x, py + 2. * LINE + 5., m.w - x, 1.), EDGE);
        }
        self.scroller(
            m.w - 8.,
            start,
            m.end - start - 6.,
            top,
            page,
            statements.len(),
        );
    }

    /// Before grid changes apply on a Production connection.
    pub(super) fn apply_prompt(&mut self, s: &Studio) {
        let t = s.t();
        let Some(a) = s.applying.as_ref() else {
            return;
        };
        let Some(c) = s.connections.iter().find(|c| c.id == a.id) else {
            return;
        };
        let h = 232.;
        let w = (self.m.w - 24.).min(520.);
        let x = ((self.m.w - w) / 2.).round();
        let y = ((self.m.h - h) / 2.).round();
        self.panel(r(x, y, w, h));
        self.text(
            r(x + 22., y + 18., w - 44., 26.),
            t(
                "Apply changes on Production?",
                "¿Aplicar cambios en Producción?",
            ),
            INK,
            18.,
            true,
        );
        let badge = self.environment_badge(x + 22., y + 58., c.environment(), t);
        self.text(
            r(x + 32. + badge, y + 58., w - 64. - badge, 20.),
            c.target(t),
            INK,
            13.5,
            true,
        );
        let n = a.changes.len();
        self.label(
            x + 22.,
            y + 96.,
            w - 44.,
            format!(
                "{n} {} {} {}",
                if n == 1 {
                    t("statement changes", "instrucción cambia")
                } else {
                    t("statements change", "instrucciones cambian")
                },
                a.source.target(),
                t("in one transaction.", "en una transacción.")
            ),
            INK,
        );
        self.label(
            x + 22.,
            y + 122.,
            w - 44.,
            t(
                "Review them in Changes before you apply them.",
                "Revísalas en Cambios antes de aplicarlas.",
            ),
            DIM,
        );
        self.button(
            r(x + w - 336., y + h - 52., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        let a = r(x + w - 226., y + h - 52., 204., 34.);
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
            r(a.x + 13., a.y + 7., a.w - 18., 22.),
            t("Apply on Production", "Aplicar en Producción"),
            WHITE,
            14.,
            true,
        );
        self.hit(a, Cmd::Confirm);
    }
}
