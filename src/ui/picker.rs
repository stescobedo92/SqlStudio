use super::*;
use crate::palette::{Kind, ROW, frame};

impl Canvas<'_> {
    /// View → Command palette: a search field over a ranked list.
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
            t(
                "Search commands, tabs, tables and query history",
                "Busca comandos, pestañas, tablas e historial de consultas",
            ),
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
                Kind::History => GOLD,
                Kind::Object => GREEN,
            };
            self.text(r(x + 20., ry + 10., 96., 17.), item.tag, tone, 11.5, true);
            // Fixed columns: the menu or database, then the shortcut.
            let hint_x = x + w - 140.;
            let detail_x = if w < 560. { hint_x } else { hint_x - 150. };
            let label_end = if item.detail.is_empty() && item.hint.is_empty() {
                x + w - 30.
            } else if item.detail.is_empty() {
                hint_x - 10.
            } else {
                detail_x - 10.
            };
            self.text(
                r(x + 120., ry + 7., label_end - x - 120., 21.),
                &item.label,
                if selected { BLUE } else { INK },
                14.,
                selected,
            );
            if !item.detail.is_empty() && detail_x < hint_x {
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
            t(
                "Enter chooses · Esc closes · Commands act as in their menus · History opens without running",
                "Intro elige · Esc cierra · Los comandos actúan como en su menú · El historial se abre sin ejecutarse",
            ),
            DIM,
            12.5,
            false,
        );
    }
}
