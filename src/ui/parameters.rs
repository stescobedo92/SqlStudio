use super::*;
use crate::studio::parameters::{Act, LIST_ROW, ROW as PARAM_ROW, TYPE_W, frame};
use sql_studio::params::TYPES;

impl Canvas<'_> {
    /// The query parameters dialog: one row per variable with its type, its
    /// value and NULL, then Cancel and Run.
    pub(super) fn parameters(&mut self, s: &Studio) {
        let Some(d) = &s.params.dialog else {
            return;
        };
        let t = s.t();
        let m = self.m;
        let ((x, y, w, h), page) = frame(m.w, m.h, d.rows.len());
        self.panel(r(x, y, w, h));
        self.icon(x + 22., y + 21., "braces.svg", BLUE, 18.);
        self.text(
            r(x + 48., y + 17., w - 70., 26.),
            t("Query parameters", "Parámetros de la consulta"),
            INK,
            18.,
            true,
        );
        let count = d.rows.len();
        self.label(
            x + 22.,
            y + 52.,
            w - 44.,
            if count == 1 {
                t(
                    "The script uses a variable it never declares. Give it a type and a value.",
                    "El script usa una variable que no declara. Dale un tipo y un valor.",
                )
            } else {
                t(
                    "The script uses variables it never declares. Give each a type and a value.",
                    "El script usa variables que no declara. Dale a cada una un tipo y un valor.",
                )
            },
            DIM,
        );
        let header = y + 84.;
        let type_x = x + 196.;
        let value_x = type_x + TYPE_W + 34.;
        let null_x = x + w - 58.;
        let value_w = null_x - value_x - 14.;
        for (label, at) in [
            (t("Variable", "Variable"), x + 22.),
            (t("Type", "Tipo"), type_x),
            (t("Value", "Valor"), value_x),
            ("NULL", null_x - 6.),
        ] {
            self.text(r(at, header, 140., 18.), label, DIM, 12., true);
        }
        let top = d.top.min(count.saturating_sub(page));
        let list_y = header + 24.;
        for (i, row) in d.rows.iter().enumerate().skip(top).take(page) {
            let ry = list_y + (i - top) as f32 * PARAM_ROW;
            let failed = d.error.as_ref().is_some_and(|(at, _)| *at == i);
            self.mono(
                x + 22.,
                ry + 1.,
                168.,
                &row.name,
                if failed { RED } else { INK },
            );
            if let Some(hint) = &row.hint {
                self.text(
                    r(x + 22., ry + 24., 168., 16.),
                    format!("{} {hint}", t("from", "de")),
                    GRAY,
                    11.5,
                    false,
                );
            }
            let focused = |part| d.focus == (i, part) && d.list.is_none();
            self.input_box(
                r(type_x, ry, TYPE_W, 34.),
                &row.kind,
                Cmd::Parameters(Act::Field(i, 0)),
                focused(0),
                false,
                "nvarchar(4000)",
            );
            self.tool(
                r(type_x + TYPE_W + 2., ry + 3., 28., 28.),
                "chevron-down.svg",
                "",
                Cmd::Parameters(Act::Types(i)),
                DIM,
            );
            if row.null {
                let area = r(value_x, ry, value_w, 34.);
                self.round(area, if focused(1) { BLUE } else { INPUT_BORDER }, 5.);
                self.round(
                    r(area.x + 1., area.y + 1., area.w - 2., area.h - 2.),
                    FAINT,
                    4.,
                );
                self.mono(area.x + 10., ry + 5., area.w - 16., "NULL", GRAY);
                self.hit(area, Cmd::Parameters(Act::Field(i, 1)));
            } else {
                self.input_box(
                    r(value_x, ry, value_w, 34.),
                    &row.value,
                    Cmd::Parameters(Act::Field(i, 1)),
                    focused(1),
                    false,
                    "",
                );
            }
            let check = r(null_x + 4., ry + 9., 16., 16.);
            if focused(2) {
                self.round(r(check.x - 3., check.y - 3., 22., 22.), BLUE, 5.);
            }
            self.round(check, if row.null { PRIMARY } else { GRAY }, 3.);
            if row.null {
                self.icon(check.x + 1., check.y + 1., "check.svg", WHITE, 14.);
            } else {
                self.rect(r(check.x + 1., check.y + 1., 14., 14.), SURFACE);
            }
            self.hit(r(null_x - 6., ry, 40., 34.), Cmd::Parameters(Act::Null(i)));
        }
        self.scroller(
            x + w - 12.,
            list_y,
            page as f32 * PARAM_ROW - 16.,
            top,
            page,
            count,
        );
        let foot = y + h - 96.;
        if let Some((_, error)) = &d.error {
            self.text(r(x + 22., foot, w - 44., 20.), error, RED, 13., true);
        } else {
            self.text(
                r(x + 22., foot, w - 44., 20.),
                if d.production {
                    t(
                        "Production: the guard still checks the SQL before it runs.",
                        "Producción: la protección revisa el SQL antes de ejecutarlo.",
                    )
                } else {
                    t(
                        "Values go to the server as parameters, never as SQL text.",
                        "Los valores van al servidor como parámetros, nunca como texto SQL.",
                    )
                },
                if d.production { RED } else { DIM },
                13.,
                false,
            );
        }
        self.text(
            r(x + 22., foot + 22., w - 44., 18.),
            t(
                "Remembered for this tab until SQL Studio closes. Never saved.",
                "Se recuerdan en esta pestaña hasta cerrar SQL Studio. Nunca se guardan.",
            ),
            GRAY,
            12.,
            false,
        );
        self.button(
            r(x + w - 246., y + h - 52., 96., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Parameters(Act::Cancel),
            false,
        );
        self.button(
            r(x + w - 138., y + h - 52., 116., 34.),
            t("Run", "Ejecutar"),
            Cmd::Parameters(Act::Run),
            true,
        );
        // The type list opens under the type of its row.
        if let Some((row, selected)) = d.list
            && row >= top
            && row < top + page
        {
            let ly = list_y + (row - top) as f32 * PARAM_ROW + 38.;
            let lh = TYPES.len() as f32 * LIST_ROW + 8.;
            let ly = ly.min(m.h - lh - 8.);
            self.panel(r(type_x, ly, TYPE_W + 30., lh));
            for (n, name) in TYPES.iter().enumerate() {
                let item = r(
                    type_x + 4.,
                    ly + 4. + n as f32 * LIST_ROW,
                    TYPE_W + 22.,
                    LIST_ROW,
                );
                let cmd = Cmd::Parameters(Act::Pick(n));
                if n == selected || self.hot(cmd) {
                    self.round(item, if n == selected { PALE } else { FAINT }, 4.);
                }
                self.hit(item, cmd);
                self.mono(item.x + 8., item.y + 3., item.w - 12., *name, INK);
            }
        }
    }
}
