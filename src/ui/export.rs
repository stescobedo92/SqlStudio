use super::*;
use sql_studio::db::ExportFormat;

impl Canvas<'_> {
    /// Query → Export all rows: the format, before the save dialog asks for a file.
    pub(super) fn export_prompt(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        let w = (m.w - 24.).min(560.);
        let h = 362.;
        let x = ((m.w - w) / 2.).round();
        let y = ((m.h - h) / 2.).round();
        self.panel(r(x, y, w, h));
        self.text(
            r(x + 22., y + 18., w - 44., 26.),
            t("Export all rows", "Exportar todas las filas"),
            INK,
            18.,
            true,
        );
        self.label(
            x + 22.,
            y + 54.,
            w - 44.,
            t(
                "Runs the selection or the whole script and writes every row to a file.",
                "Ejecuta la selección o todo el script y escribe todas las filas en un archivo.",
            ),
            DIM,
        );
        self.label(
            x + 22.,
            y + 76.,
            w - 44.,
            t(
                "The grid still shows the first 1,000 rows of each result.",
                "La cuadrícula sigue mostrando las primeras 1.000 filas de cada resultado.",
            ),
            DIM,
        );
        for (i, format) in ExportFormat::ALL.into_iter().enumerate() {
            let (title, about) = match format {
                ExportFormat::Csv => (
                    t("CSV (.csv)", "CSV (.csv)"),
                    t(
                        "UTF-8, quoted fields. One file per result.",
                        "UTF-8, campos entre comillas. Un archivo por resultado.",
                    ),
                ),
                ExportFormat::Xlsx => (
                    t("Excel workbook (.xlsx)", "Libro de Excel (.xlsx)"),
                    t(
                        "One sheet per result. Text is never a formula.",
                        "Una hoja por resultado. El texto nunca es una fórmula.",
                    ),
                ),
                ExportFormat::Json => (
                    t("JSON (.json)", "JSON (.json)"),
                    t(
                        "An array of objects that keeps numbers and true/false.",
                        "Un arreglo de objetos que conserva números y true/false.",
                    ),
                ),
            };
            let chosen = s.export_format == format;
            let cmd = Cmd::ExportFormat(format);
            let area = r(x + 18., y + 110. + i as f32 * 58., w - 36., 52.);
            self.round(
                area,
                if chosen {
                    BLUE
                } else if self.hot(cmd) {
                    BORDER
                } else {
                    EDGE
                },
                6.,
            );
            self.round(
                r(area.x + 1., area.y + 1., area.w - 2., area.h - 2.),
                if chosen { PALE } else { SURFACE },
                5.,
            );
            let (cx, cy) = (area.x + 14., area.y + 17.);
            self.round(r(cx, cy, 18., 18.), if chosen { BLUE } else { GRAY }, 9.);
            self.round(r(cx + 2., cy + 2., 14., 14.), SURFACE, 7.);
            if chosen {
                self.round(r(cx + 5., cy + 5., 8., 8.), BLUE, 4.);
            }
            self.text(
                r(area.x + 44., area.y + 7., area.w - 56., 20.),
                title,
                if chosen { BLUE } else { INK },
                14.,
                true,
            );
            self.text(
                r(area.x + 44., area.y + 28., area.w - 56., 19.),
                about,
                DIM,
                13.,
                false,
            );
            self.hit(area, cmd);
        }
        self.text(
            r(x + 22., y + 288., w - 44., 19.),
            t(
                "The Production check, query history and transaction warnings apply as for Execute.",
                "Como en Ejecutar, se aplican la protección de Producción, el historial y las transacciones.",
            ),
            DIM,
            12.5,
            false,
        );
        let choose = t("Choose file…", "Elegir archivo…");
        let choose_w = (self.text_width(choose, 14.) + 30.).max(130.);
        self.button(
            r(x + w - 22. - choose_w - 110., y + h - 54., 100., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.button(
            r(x + w - 22. - choose_w, y + h - 54., choose_w, 34.),
            choose,
            Cmd::Confirm,
            true,
        );
    }
}
