use super::*;
use crate::suggest::ROWS;
use sql_studio::completion::ItemKind;

const ITEM: f32 = 25.;

impl Canvas<'_> {
    /// Suggestions under the word being typed, or above it near the bottom.
    pub(super) fn completion(&mut self, s: &Studio) {
        let Some(p) = &s.completion else {
            return;
        };
        if p.owner != (s.conn().id, s.conn().active) || !s.editing() {
            return;
        }
        let t = s.t();
        let m = self.m;
        let e = &s.doc().editor;
        let start = p.range.start.min(e.text.len());
        if !e.text.is_char_boundary(start) {
            return;
        }
        let before = &e.text[..start];
        let line = before.matches('\n').count();
        let col = before.rsplit('\n').next().unwrap_or("").chars().count();
        let total = e.text.matches('\n').count() + 1;
        let top = e.top.min(total.saturating_sub(m.lines));
        if line < top || line >= top + m.lines || col < e.left {
            return;
        }
        let note = if p.waiting {
            Some(t("Loading columns…", "Cargando columnas…"))
        } else if p.busy {
            Some(t(
                "More columns appear when the connection is idle.",
                "Más columnas al quedar libre la conexión.",
            ))
        } else {
            None
        };
        let rows = p.items.len().min(ROWS);
        let h = rows as f32 * ITEM + if note.is_some() { ITEM } else { 0. } + 8.;
        let w = 440f32.min(m.w - m.x - 24.).max(200.);
        let line_y = EDIT_Y + (line - top) as f32 * LINE;
        let mut y = line_y + LINE + 2.;
        if y + h > m.end - 6. {
            y = (line_y - h - 3.).max(TOP + 36.);
        }
        let x = (m.text_x + (col - e.left) as f32 * self.fonts.advance - 10.)
            .min(m.w - w - 10.)
            .max(m.x + 8.);
        self.round(r(x - 1., y - 1., w + 2., h + 2.), BORDER, 6.);
        self.round(r(x, y, w, h), SURFACE, 5.);
        self.hit(r(x, y, w, h), Cmd::Nothing);
        for (n, item) in p.items.iter().enumerate().skip(p.top).take(ROWS) {
            let ry = y + 4. + (n - p.top) as f32 * ITEM;
            let row = r(x + 4., ry, w - 8., ITEM);
            let cmd = Cmd::Complete(n);
            let selected = n == p.selected;
            if selected || self.hot(cmd) {
                self.round(row, if selected { PALE } else { FAINT }, 4.);
            }
            self.hit(row, cmd);
            let (tag, tone) = match item.kind {
                ItemKind::Column => (t("column", "columna"), BLUE),
                ItemKind::Table => (t("table", "tabla"), GREEN),
                ItemKind::View => (t("view", "vista"), GREEN),
                ItemKind::Procedure => (t("proc", "proc."), FUNCTION),
                ItemKind::Schema => (t("schema", "esquema"), DIM),
                ItemKind::Function => (t("function", "función"), FUNCTION),
                ItemKind::Keyword => (t("keyword", "clave"), KEYWORD),
                ItemKind::Snippet => (t("snippet", "fragmento"), GOLD),
            };
            self.text(r(x + 12., ry + 5., 70., 17.), tag, tone, 11.5, true);
            let detail = w > 300. && !item.detail.is_empty();
            self.text(
                r(
                    x + 84.,
                    ry + 3.,
                    w - 96. - if detail { 110. } else { 0. },
                    20.,
                ),
                &item.name,
                if selected { BLUE } else { INK },
                13.5,
                selected,
            );
            if detail {
                self.text(
                    r(x + w - 118., ry + 5., 108., 17.),
                    &item.detail,
                    DIM,
                    12.,
                    false,
                );
            }
        }
        if let Some(note) = note {
            let ny = y + 4. + rows as f32 * ITEM;
            self.text(r(x + 12., ny + 4., w - 24., 18.), note, DIM, 12.5, false);
        }
        self.scroller(
            x + w - 7.,
            y + 4.,
            rows as f32 * ITEM,
            p.top,
            ROWS,
            p.items.len(),
        );
    }
}
