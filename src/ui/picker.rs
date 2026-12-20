use super::*;
use crate::palette::{Action, Kind, Mode, ROW, frame};

impl Canvas<'_> {
    /// View → Command palette and Edit → Insert snippet…: a search field over
    /// a ranked list.
    pub(super) fn palette(&mut self, s: &Studio) {
        let Some(p) = &s.palette else {
            return;
        };
        let t = s.t();
        let m = self.m;
        let ((x, y, w, _), page) = frame(m.w, m.h);
        // The panel grows with the matches, up to a page of rows.
        let h = 112. + p.items.len().clamp(1, page) as f32 * ROW;
        self.panel(r(x, y, w, h));
        self.input_box(
            r(x + 16., y + 14., w - 32., 34.),
            &p.query,
            Cmd::PaletteQuery,
            true,
            false,
            if p.mode == Mode::Snippets {
                t(
                    "Search snippets by title or prefix",
                    "Busca fragmentos por título o prefijo",
                )
            } else {
                t(
                    "Search commands, tabs, snippets, tables and query history",
                    "Busca comandos, pestañas, fragmentos, tablas e historial de consultas",
                )
            },
        );
        let list = y + 60.;
        let top = p.top.min(p.items.len().saturating_sub(page));
        if p.items.is_empty() {
            self.text(
                r(x + 24., list + 8., w - 48., 21.),
                t("No matches.", "No hay coincidencias."),
                DIM,
                13.5,
                false,
            );
        }
        for (n, item) in p.items.iter().enumerate().skip(top).take(page) {
            let ry = list + (n - top) as f32 * ROW;
            let row = r(x + 10., ry, w - 26., ROW - 2.);
            let cmd = Cmd::PaletteItem(n);
            let selected = n == p.selected;
            if selected || self.hot(cmd) {
                self.round(row, if selected { PALE } else { FAINT }, 5.);
            }
            self.hit(row, cmd);
            let tone = match item.kind {
                Kind::Command => BLUE,
                Kind::Tab => DIM,
                Kind::Snippet => FUNCTION,
                Kind::History => GOLD,
                Kind::Object => GREEN,
            };
            self.text(r(x + 20., ry + 10., 96., 17.), item.tag, tone, 11.5, true);
            // Fixed columns: the menu or database, then the shortcut.
            let hint_x = x + w - 140.;
            let detail_x = if w < 560. { hint_x } else { hint_x - 150. };
            let user = match item.action {
                Action::Snippet { user, .. } if p.mode == Mode::Snippets => user,
                _ => None,
            };
            // The picker shows a snippet's description under its title.
            let stacked = p.mode == Mode::Snippets;
            let label_end = if stacked && user.is_none() || item.detail.is_empty() {
                if item.hint.is_empty() {
                    x + w - 30.
                } else {
                    hint_x - 10.
                }
            } else {
                detail_x - 10.
            };
            self.text(
                r(
                    x + 120.,
                    ry + if stacked { 1. } else { 7. },
                    label_end - x - 120.,
                    21.,
                ),
                &item.label,
                if selected { BLUE } else { INK },
                if stacked { 13.5 } else { 14. },
                selected,
            );
            if stacked {
                self.text(
                    r(x + 120., ry + 18., label_end - x - 120., 17.),
                    &item.detail,
                    DIM,
                    11.5,
                    false,
                );
            }
            // The user's own snippets can be edited or deleted from the picker.
            if let Some(index) = user
                && detail_x < hint_x
            {
                for (title, cmd, left, width, tone) in [
                    (t("Edit", "Editar"), Cmd::EditSnippet(index), 0., 66., BLUE),
                    (
                        t("Delete", "Eliminar"),
                        Cmd::DeleteSnippet(index),
                        70.,
                        76.,
                        RED,
                    ),
                ] {
                    let button = r(detail_x + left, ry + 5., width, ROW - 12.);
                    if self.hot(cmd) {
                        self.round(button, if selected { SURFACE } else { PALE }, 4.);
                    }
                    self.text(
                        r(button.x + 8., button.y + 4., width - 10., 18.),
                        title,
                        tone,
                        12.5,
                        true,
                    );
                    self.hit(button, cmd);
                }
            } else if !stacked && !item.detail.is_empty() && detail_x < hint_x {
                self.text(
                    r(detail_x, ry + 9., 140., 19.),
                    &item.detail,
                    DIM,
                    12.5,
                    false,
                );
            }
            if item.hint == "✓" {
                self.icon(x + w - 50., ry + 9., "check.svg", BLUE, 16.);
            } else if !item.hint.is_empty() {
                self.text(r(hint_x, ry + 9., 112., 19.), &item.hint, DIM, 12.5, false);
            }
        }
        self.scroller(
            x + w - 13.,
            list,
            page as f32 * ROW,
            top,
            page,
            p.items.len(),
        );
        let foot = y + h - 44.;
        self.rect(r(x + 16., foot, w - 32., 1.), EDGE);
        self.text(
            r(x + 20., foot + 12., w - 40., 19.),
            if p.mode == Mode::Snippets {
                t(
                    "Enter inserts · Tab moves between placeholders · Inserting never runs anything",
                    "Intro inserta · Tab salta entre marcadores · Insertar nunca ejecuta nada",
                )
            } else {
                t(
                    "Enter chooses · Esc closes · Commands act as in their menus · History opens without running",
                    "Intro elige · Esc cierra · Los comandos actúan como en su menú · El historial se abre sin ejecutarse",
                )
            },
            DIM,
            12.5,
            false,
        );
    }
}
