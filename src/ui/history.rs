use super::*;
use crate::queries::{Act, ROW as ENTRY, frame};
use sql_studio::history::queries::Entry;

fn outcome(entry: &Entry, t: Translate) -> String {
    if let Some(error) = &entry.error {
        return format!("{} {error}", t("Failed:", "Error:"));
    }
    let rows: u64 = entry.rows.iter().sum();
    let label = |n: u64| {
        if n == 1 {
            t("row", "fila")
        } else {
            t("rows", "filas")
        }
    };
    let mut parts = vec![];
    match entry.rows.len() {
        0 => {}
        1 => parts.push(format!("{rows} {}", label(rows))),
        sets => parts.push(format!(
            "{sets} {} · {rows} {}",
            t("results", "resultados"),
            label(rows)
        )),
    }
    if entry.affected > 0 {
        let n = entry.affected;
        parts.push(format!(
            "{n} {}",
            if n == 1 {
                t("row affected", "fila afectada")
            } else {
                t("rows affected", "filas afectadas")
            }
        ));
    }
    if parts.is_empty() {
        parts.push(t("Completed", "Completada").into());
    }
    parts.join(" · ")
}

fn details(entry: &Entry, t: Translate) -> String {
    let stamp = chrono::DateTime::from_timestamp_millis(entry.started)
        .map(|date| {
            date.with_timezone(&chrono::Local)
                .format(t("%b %d, %H:%M:%S", "%d/%m, %H:%M:%S"))
                .to_string()
        })
        .unwrap_or_default();
    let mut parts = vec![
        stamp,
        if entry.server.is_empty() {
            t("Local sample", "Ejemplo local").into()
        } else {
            entry.server.clone()
        },
    ];
    if !entry.database.is_empty() {
        parts.push(entry.database.clone());
    }
    parts.push(format!("{} ms", entry.elapsed));
    parts.push(outcome(entry, t));
    if entry.truncated {
        parts.push(t("truncated, copy only", "truncada, solo copiar").into());
    }
    parts.join("  ·  ")
}

impl Canvas<'_> {
    fn action(&mut self, a: Area, title: &str, cmd: Cmd, main: bool) {
        if cmd == Cmd::Nothing {
            self.round(a, FAINT, 5.);
            self.text(
                r(a.x + 13., a.y + 7., a.w - 18., 22.),
                title,
                GRAY,
                14.,
                true,
            );
        } else {
            self.button(a, title, cmd, main);
        }
    }

    /// Query → History. Opening an entry only inserts its SQL in a new tab.
    pub(super) fn query_history(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        let q = &s.queries;
        let ((x, y, w, h), page) = frame(m.w, m.h);
        self.panel(r(x, y, w, h));
        self.icon(x + 21., y + 21., "clock.svg", BLUE, 18.);
        self.text(
            r(x + 48., y + 17., w - 110., 27.),
            t("Query history", "Historial de consultas"),
            INK,
            18.,
            true,
        );
        self.tool(
            r(x + w - 43., y + 13., 28., 28.),
            "x.svg",
            "",
            Cmd::Dismiss,
            DIM,
        );
        self.input_box(
            r(x + 20., y + 56., w - 40., 34.),
            &q.search,
            Cmd::Queries(Act::Search),
            true,
            false,
            t(
                "Search SQL, server, database or error",
                "Busca SQL, servidor, base de datos o error",
            ),
        );
        let shown = q.shown();
        let top = q.top.min(shown.len().saturating_sub(page));
        let list = y + 102.;
        if shown.is_empty() {
            let empty = if q.busy && q.entries.is_empty() {
                t("Loading history…", "Cargando historial…")
            } else if !q.entries.is_empty() {
                t(
                    "No entries match the search.",
                    "Ninguna entrada coincide con la búsqueda.",
                )
            } else {
                t(
                    "Queries you run from the editor appear here.",
                    "Aquí aparecen las consultas que ejecutas desde el editor.",
                )
            };
            self.text(
                r(x + 24., list + 12., w - 48., 21.),
                empty,
                DIM,
                13.5,
                false,
            );
        }
        for (n, entry) in shown.iter().enumerate().skip(top).take(page) {
            let ry = list + (n - top) as f32 * ENTRY;
            let row = r(x + 16., ry, w - 34., ENTRY - 4.);
            let cmd = Cmd::Queries(Act::Select(n));
            let selected = n == q.selected;
            if selected || self.hot(cmd) {
                self.round(row, if selected { PALE } else { FAINT }, 5.);
            }
            if selected {
                self.round(r(row.x, ry + 8., 3., ENTRY - 20.), BLUE, 1.5);
            }
            self.hit(row, cmd);
            let failed = entry.error.is_some();
            self.icon(
                x + 28.,
                ry + 7.,
                if failed { "x.svg" } else { "circle-check.svg" },
                if failed { RED } else { GREEN },
                16.,
            );
            self.text(
                r(x + 54., ry + 5., w - 92., 21.),
                entry.title(),
                if selected { BLUE } else { INK },
                14.,
                true,
            );
            self.text(
                r(x + 54., ry + 27., w - 92., 19.),
                details(entry, t),
                if failed { RED } else { DIM },
                12.5,
                false,
            );
        }
        self.scroller(
            x + w - 13.,
            list,
            page as f32 * ENTRY,
            top,
            page,
            shown.len(),
        );
        let foot = y + h - 98.;
        self.rect(r(x + 16., foot, w - 32., 1.), EDGE);
        let (note, tone) = if q.temporary {
            (
                t(
                    "Changes in memory only. Reopen to retry.",
                    "Solo en memoria. Reabre para reintentar.",
                ),
                RED,
            )
        } else if !s.preferences.save_history {
            (
                t(
                    "Recording is off. Turn on Query → Save query history.",
                    "No se registra. Activa Consulta → Guardar historial de consultas.",
                ),
                DIM,
            )
        } else if q.busy {
            (t("Updating history…", "Actualizando historial…"), DIM)
        } else {
            (
                t(
                    "Encrypted on this device. Opening an entry never runs it.",
                    "Cifrado en este equipo. Abrir una entrada nunca la ejecuta.",
                ),
                DIM,
            )
        };
        self.text(
            r(x + 22., foot + 10., w - 44., 20.),
            note,
            tone,
            12.5,
            false,
        );
        let current = q.current();
        let when = |ok: bool, cmd: Cmd| if ok { cmd } else { Cmd::Nothing };
        let bottom = y + h - 52.;
        self.action(
            r(x + 20., bottom, 136., 34.),
            t("Clear all…", "Borrar todo…"),
            when(!q.entries.is_empty(), Cmd::Queries(Act::Clear)),
            false,
        );
        let mut bx = x + w - 20.;
        for (title, width, cmd, main) in [
            (
                t("Open in new tab", "Abrir en pestaña nueva"),
                186.,
                when(
                    current.is_some_and(|e| !e.truncated),
                    Cmd::Queries(Act::Open),
                ),
                true,
            ),
            (
                t("Copy SQL", "Copiar SQL"),
                116.,
                when(current.is_some(), Cmd::Queries(Act::Copy)),
                false,
            ),
            (
                t("Delete", "Eliminar"),
                96.,
                when(current.is_some(), Cmd::Queries(Act::Delete)),
                false,
            ),
        ] {
            bx -= width;
            self.action(r(bx, bottom, width, 34.), title, cmd, main);
            bx -= 10.;
        }
    }
}
