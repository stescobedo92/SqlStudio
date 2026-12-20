//! Connection → Compare schemas…: two sides to choose, the differences as a
//! tree by object type, the selected object's script as a diff, and a button
//! that opens the sync script in a new tab. Nothing here runs SQL.
use super::*;
use crate::studio::compare::{Act, Compare, Row, STEPS};
use sql_studio::compare::{Edit, ObjectKind, Part, Status, Tag};

const TREE_ROW: f32 = 26.;
const DIFF_LINE: f32 = 19.;

/// Splits a message into lines of at most `chars` characters, between words.
fn wrap(text: &str, chars: usize) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for word in text.split_whitespace() {
        match lines.last_mut() {
            Some(line) if line.chars().count() + 1 + word.chars().count() <= chars => {
                line.push(' ');
                line.push_str(word);
            }
            _ => lines.push(word.into()),
        }
    }
    lines
}

/// The dialog for a window: (x, y, w, h).
fn frame(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (dw, dh) = ((w - 40.).min(1160.), (h - 40.).min(720.));
    (((w - dw) / 2.).round(), ((h - dh) / 2.).round(), dw, dh)
}

/// The tree on the left and the diff on the right: their tops, bottom and split.
fn panes(w: f32, h: f32) -> (f32, f32, f32, f32) {
    let (x, y, dw, dh) = frame(w, h);
    let tree_w = (dw * 0.36).round();
    (y + 184., y + dh - 66., x + 16. + tree_w, tree_w)
}

/// How many tree rows and diff lines fit, and where the panes split.
pub(crate) fn compare_layout(m: &Metrics) -> (usize, usize, f32) {
    let (top, bottom, split, _) = panes(m.w, m.h);
    let rows = ((bottom - top) / TREE_ROW).max(1.) as usize;
    let lines = ((bottom - top - 140.) / DIFF_LINE).max(1.) as usize;
    (rows, lines, split)
}

fn kind_label(kind: ObjectKind, t: Translate) -> &'static str {
    match kind {
        ObjectKind::Schema => t("Schemas", "Esquemas"),
        ObjectKind::Table => t("Tables", "Tablas"),
        ObjectKind::View => t("Views", "Vistas"),
        ObjectKind::Function => t("Functions", "Funciones"),
        ObjectKind::Procedure => t("Stored procedures", "Procedimientos almacenados"),
        ObjectKind::Trigger => t("Triggers", "Desencadenadores"),
    }
}

fn status_label(status: Status, t: Translate) -> &'static str {
    match status {
        Status::OnlyInSource => t("Only in source", "Solo en origen"),
        Status::OnlyInTarget => t("Only in target", "Solo en destino"),
        Status::Different => t("Different", "Diferente"),
        Status::Identical => t("Identical", "Idéntico"),
    }
}

fn status_mark(status: Status) -> (&'static str, Tone) {
    match status {
        Status::OnlyInSource => ("+", GREEN),
        Status::OnlyInTarget => ("−", RED),
        Status::Different => ("≠", GOLD),
        Status::Identical => ("=", GRAY),
    }
}

fn part_label(part: Part, t: Translate) -> &'static str {
    match part {
        Part::Column => t("Column", "Columna"),
        Part::PrimaryKey => t("Primary key", "Clave principal"),
        Part::Unique => t("Unique constraint", "Restricción UNIQUE"),
        Part::Index => t("Index", "Índice"),
        Part::ForeignKey => t("Foreign key", "Clave externa"),
        Part::Check => t("Check constraint", "Restricción CHECK"),
        Part::Definition => t("Definition", "Definición"),
    }
}

fn edit_label(edit: Edit, t: Translate) -> &'static str {
    match edit {
        Edit::Added => t("added", "se agrega"),
        Edit::Removed => t("removed", "se quita"),
        Edit::Changed => t("changed", "cambia"),
    }
}

/// The items of the connection and database menus of a side.
pub(super) fn menu_items(s: &Studio, menu: Menu) -> Vec<(String, &'static str, Cmd)> {
    let Some(c) = s.compare.as_deref() else {
        return Vec::new();
    };
    let mark = |on: bool| if on { "✓" } else { "" };
    match menu {
        Menu::CompareConnection(side) => s
            .connections
            .iter()
            .enumerate()
            .filter(|(_, x)| !x.demo() && !x.scratch())
            .map(|(i, x)| {
                let label = if x.database.is_empty() {
                    x.server_name()
                } else {
                    format!("{} · {}", x.server_name(), x.database)
                };
                let cmd = if x.driver.is_some() {
                    Cmd::Compare(Act::PickConnection(side, i))
                } else {
                    Cmd::Nothing
                };
                (label, mark(c.sides[side].connection == Some(x.id)), cmd)
            })
            .collect(),
        Menu::CompareDatabase(side) => c.sides[side]
            .connection
            .and_then(|id| s.connections.iter().find(|x| x.id == id))
            .map(|x| {
                x.databases
                    .iter()
                    .enumerate()
                    .map(|(i, name)| {
                        (
                            name.clone(),
                            mark(*name == c.sides[side].database),
                            Cmd::Compare(Act::PickDatabase(side, i)),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default(),
        _ => Vec::new(),
    }
}

/// Where the choices of each side sit: connection, database and schema.
fn side_areas(x: f32, y: f32, side: usize) -> [Area; 3] {
    let top = y + 58. + side as f32 * 42.;
    [
        r(x + 96., top, 280., 32.),
        r(x + 384., top, 200., 32.),
        r(x + 592., top, 200., 32.),
    ]
}

impl Canvas<'_> {
    /// Where a side's menu opens: under its button.
    pub(super) fn compare_menu_at(&self, menu: Menu) -> (f32, f32) {
        let (x, y, _, _) = frame(self.m.w, self.m.h);
        let (side, at) = match menu {
            Menu::CompareConnection(side) => (side, 0),
            Menu::CompareDatabase(side) => (side, 1),
            _ => (0, 0),
        };
        let a = side_areas(x, y, side.min(1))[at];
        (a.x, a.y + a.h + 4.)
    }

    fn dropdown(&mut self, a: Area, label: &str, hint: &str, cmd: Cmd, open: bool) {
        self.round(a, if open { BLUE } else { INPUT_BORDER }, 5.);
        self.round(
            r(a.x + 1., a.y + 1., a.w - 2., a.h - 2.),
            if self.hot(cmd) || open { PALE } else { SURFACE },
            4.,
        );
        let (text, tone) = if label.is_empty() {
            (hint, GRAY)
        } else {
            (label, INK)
        };
        self.text(
            r(a.x + 10., a.y + 7., a.w - 36., 19.),
            text,
            tone,
            13.5,
            false,
        );
        self.icon(a.x + a.w - 24., a.y + 8., "chevron-down.svg", DIM, 16.);
        self.hit(a, cmd);
    }

    fn checkbox(&mut self, x: f32, y: f32, label: &str, on: bool, cmd: Cmd) -> f32 {
        let a = r(x, y, 16., 16.);
        self.round(a, if on { PRIMARY } else { GRAY }, 3.);
        if on {
            self.icon(a.x + 1., a.y + 1., "check.svg", WHITE, 14.);
        } else {
            self.rect(r(a.x + 1., a.y + 1., 14., 14.), SURFACE);
        }
        let w = self.text_width(label, 13.5);
        self.text(r(x + 24., y - 1., w + 6., 20.), label, INK, 13.5, false);
        self.hit(r(x - 4., y - 4., w + 36., 24.), cmd);
        x + w + 36.
    }

    /// The Compare schemas dialog, over everything but the menus it opens.
    pub(super) fn compare(&mut self, s: &Studio) {
        let Some(c) = s.compare.as_deref() else {
            return;
        };
        let t = s.t();
        let m = self.m;
        self.surface.overlay = Some(self.surface.parts.len());
        self.surface.hits.clear();
        self.part(
            r(0., 0., m.w, m.h),
            Rect::new()
                .with_background_color(ColorU::new(12, 27, 45, 98))
                .finish(),
        );
        self.hit(r(0., 0., m.w, m.h), Cmd::Nothing);
        let (x, y, w, h) = frame(m.w, m.h);
        self.panel(r(x, y, w, h));
        self.icon(x + 21., y + 21., "git-compare.svg", BLUE, 18.);
        self.text(
            r(x + 48., y + 17., w - 110., 27.),
            t("Compare schemas", "Comparar esquemas"),
            INK,
            18.,
            true,
        );
        self.tool(
            r(x + w - 43., y + 13., 28., 28.),
            "x.svg",
            "",
            Cmd::Compare(Act::Close),
            DIM,
        );
        let running = c.running.is_some();
        for side in 0..2 {
            let [conn_a, db_a, schema_a] = side_areas(x, y, side);
            self.text(
                r(x + 20., conn_a.y + 7., 72., 19.),
                if side == 0 {
                    t("Source", "Origen")
                } else {
                    t("Target", "Destino")
                },
                INK,
                13.5,
                true,
            );
            let conn = c.sides[side]
                .connection
                .and_then(|id| s.connections.iter().find(|x| x.id == id));
            self.dropdown(
                conn_a,
                &conn.map(|x| x.server_name()).unwrap_or_default(),
                t("SQL Server connection", "Conexión de SQL Server"),
                Cmd::Compare(Act::Connection(side)),
                s.menu == Some(Menu::CompareConnection(side)),
            );
            self.dropdown(
                db_a,
                &c.sides[side].database,
                t("Database", "Base de datos"),
                Cmd::Compare(Act::Database(side)),
                s.menu == Some(Menu::CompareDatabase(side)),
            );
            self.input_box(
                schema_a,
                &c.sides[side].schema,
                Cmd::Compare(Act::Schema(side)),
                c.focus == Some(side) && s.menu.is_none(),
                false,
                t("All schemas", "Todos los esquemas"),
            );
        }
        let bx = x + w - 156.;
        if running {
            self.button(
                r(bx, y + 58., 136., 34.),
                t("Cancel", "Cancelar"),
                Cmd::Compare(Act::Cancel),
                false,
            );
        } else {
            self.button(
                r(bx, y + 58., 136., 34.),
                t("Compare", "Comparar"),
                Cmd::Compare(Act::Run),
                true,
            );
            self.button(
                r(bx, y + 100., 136., 32.),
                t("Swap sides", "Intercambiar"),
                Cmd::Compare(Act::Swap),
                false,
            );
        }
        let oy = y + 148.;
        let next = self.checkbox(
            x + 20.,
            oy,
            t("Show identical objects", "Mostrar objetos idénticos"),
            c.show_identical,
            Cmd::Compare(Act::ToggleIdentical),
        );
        let next = self.checkbox(
            next + 8.,
            oy,
            t(
                "Include drops and changes that lose data",
                "Incluir eliminaciones y cambios con pérdida de datos",
            ),
            c.include_drops,
            Cmd::Compare(Act::ToggleDrops),
        );
        let status = if let Some(r) = &c.running {
            let side = if r.side == 0 {
                t("Reading the source", "Leyendo el origen")
            } else {
                t("Reading the target", "Leyendo el destino")
            };
            let at = STEPS.iter().position(|step| *step == r.step);
            match at {
                Some(i) => format!("{side} · {} {} {}", i + 1, t("of", "de"), STEPS.len()),
                None => format!("{side}…"),
            }
        } else {
            String::new()
        };
        if !status.is_empty() {
            self.text(
                r(next + 16., oy - 1., x + w - next - 36., 20.),
                status,
                BLUE,
                13.,
                true,
            );
        }
        self.rect(r(x + 16., y + 174., w - 32., 1.), EDGE);
        self.compare_body(s, c, (x, y, w, h));
        self.compare_footer(s, c, (x, y, w, h));
    }

    fn compare_body(&mut self, s: &Studio, c: &Compare, (x, _, w, _): (f32, f32, f32, f32)) {
        let t = s.t();
        let m = self.m;
        let (top, bottom, split, tree_w) = panes(m.w, m.h);
        let message = |c: &Compare| -> Option<(String, Tone)> {
            if let Some(e) = &c.error {
                return Some((e.clone(), RED));
            }
            if c.outcome.is_some() {
                return None;
            }
            let sql = s.connections.iter().any(|x| !x.demo() && !x.scratch());
            Some(if !sql {
                (
                    t(
                        "Connect to SQL Server first. The SQLite sample has no catalog views to compare.",
                        "Conéctate antes a SQL Server. El ejemplo SQLite no tiene vistas de catálogo que comparar.",
                    )
                    .into(),
                    DIM,
                )
            } else if c.running.is_some() {
                (
                    t(
                        "Reading the catalog views of each side, one connection at a time…",
                        "Leyendo las vistas de catálogo de cada lado, una conexión a la vez…",
                    )
                    .into(),
                    DIM,
                )
            } else {
                (
                    t(
                        "Choose the source and the target, then press Compare. Reading runs fixed, read-only queries on the catalog views.",
                        "Elige el origen y el destino y pulsa Comparar. La lectura ejecuta consultas fijas de solo lectura sobre las vistas de catálogo.",
                    )
                    .into(),
                    DIM,
                )
            })
        };
        if let Some((text, tone)) = message(c) {
            let chars = ((w - 48.) / 7.4).max(20.) as usize;
            for (i, line) in wrap(&text, chars).iter().enumerate() {
                self.text(
                    r(x + 24., top + i as f32 * 22., w - 48., 20.),
                    line,
                    tone,
                    13.5,
                    false,
                );
            }
            if c.outcome.is_none() {
                return;
            }
        }
        let Some(outcome) = &c.outcome else {
            return;
        };
        let items = &outcome.comparison.items;
        let rows = c.rows();
        let top = if c.error.is_some() { top + 26. } else { top };
        let page = ((bottom - top) / TREE_ROW).max(1.) as usize;
        let first = c.top.min(rows.len().saturating_sub(page));
        self.round(r(x + 16., top, tree_w, bottom - top), FAINT, 5.);
        if rows.is_empty() {
            self.text(
                r(x + 28., top + 10., tree_w - 24., 20.),
                t("No differences.", "Sin diferencias."),
                DIM,
                13.5,
                false,
            );
        }
        for (n, row) in rows.iter().enumerate().skip(first).take(page) {
            let ry = top + (n - first) as f32 * TREE_ROW;
            match *row {
                Row::Group(kind, count) => {
                    self.text(
                        r(x + 26., ry + 5., tree_w - 20., 19.),
                        format!("{} ({count})", kind_label(kind, t)),
                        DIM,
                        12.5,
                        true,
                    );
                }
                Row::Item(i) => {
                    let d = &items[i];
                    let cmd = Cmd::Compare(Act::Select(i));
                    let area = r(x + 20., ry + 1., tree_w - 8., TREE_ROW - 2.);
                    let selected = c.selected == Some(i);
                    if selected || self.hot(cmd) {
                        self.round(area, if selected { PALE } else { TAB_HOT }, 4.);
                    }
                    self.hit(area, cmd);
                    let (mark, tone) = status_mark(d.status);
                    self.text(r(x + 30., ry + 3., 16., 20.), mark, tone, 15., true);
                    let label = status_label(d.status, t);
                    let lw = self.text_width(label, 12.);
                    self.text(
                        r(x + 50., ry + 4., tree_w - lw - 52., 19.),
                        format!("{}.{}", d.schema, d.name),
                        if selected { BLUE } else { INK },
                        13.5,
                        selected,
                    );
                    self.text(
                        r(x + tree_w - lw - 2., ry + 5., lw + 4., 18.),
                        label,
                        DIM,
                        12.,
                        false,
                    );
                }
            }
        }
        self.scroller(
            x + tree_w + 6.,
            top + 4.,
            bottom - top - 8.,
            first,
            page,
            rows.len(),
        );
        // The selected object: its changes, then its script as a diff.
        let (dx, dw) = (split + 12., x + w - 16. - split - 12.);
        let Some(d) = c.selected.and_then(|i| items.get(i)) else {
            return;
        };
        let (mark, tone) = status_mark(d.status);
        self.text(r(dx, top + 2., 18., 22.), mark, tone, 17., true);
        self.text(
            r(dx + 22., top + 2., dw - 22., 22.),
            format!("{}.{}", d.schema, d.name),
            INK,
            15.,
            true,
        );
        let mut info = format!("{} · {}", kind_label(d.kind, t), status_label(d.status, t));
        if d.status == Status::Different && !d.changes.is_empty() {
            let n = d.changes.len();
            let noun = if n == 1 {
                t("change", "cambio")
            } else {
                t("changes", "cambios")
            };
            info.push_str(&format!(" · {n} {noun}"));
        }
        self.text(r(dx, top + 26., dw, 19.), info, DIM, 12.5, false);
        let mut ly = top + 50.;
        let shown = d
            .changes
            .iter()
            .filter(|ch| ch.part != Part::Definition)
            .take(4);
        for change in shown {
            let mut line = format!(
                "{} {} · {}",
                part_label(change.part, t),
                change.name,
                edit_label(change.edit, t)
            );
            if !change.detail.is_empty() {
                line.push_str(" · ");
                line.push_str(&change.detail);
            }
            let lw = self.text_width(&line, 12.5).min(dw - 120.);
            self.text(r(dx, ly, lw + 4., 19.), &line, INK, 12.5, false);
            if change.data_loss {
                self.text(
                    r(dx + lw + 10., ly, 110., 19.),
                    t("data loss", "pérdida de datos"),
                    RED,
                    12.5,
                    true,
                );
            }
            ly += 20.;
        }
        let more = d.changes.len().saturating_sub(4);
        if more > 0 {
            self.text(
                r(dx, ly, dw, 19.),
                format!(
                    "+{more} {}",
                    t("more in the diff below", "más en la diferencia de abajo")
                ),
                DIM,
                12.5,
                false,
            );
            ly += 20.;
        }
        let legend = t(
            "−  only in the target script      +  only in the source script",
            "−  solo en el script de destino      +  solo en el script de origen",
        );
        self.text(r(dx, ly + 4., dw, 18.), legend, DIM, 12., false);
        let diff_top = ly + 26.;
        self.round(
            r(dx - 4., diff_top - 2., dw + 4., bottom - diff_top + 2.),
            FAINT,
            4.,
        );
        let page = ((bottom - diff_top - 4.) / DIFF_LINE).max(1.) as usize;
        let first = c.diff_top.min(c.diff.len().saturating_sub(page));
        let chars = ((dw - 34.) / 7.8).max(8.) as usize;
        for (n, (tag, line)) in c.diff.iter().enumerate().skip(first).take(page) {
            let ly = diff_top + (n - first) as f32 * DIFF_LINE;
            let (sign, tint, ink) = match tag {
                Tag::Same => (" ", None, DIM),
                Tag::Removed => ("−", Some(EDIT_DELETED), RED),
                Tag::Added => ("+", Some(EDIT_NEW), GREEN),
            };
            if let Some(tint) = tint {
                self.rect(r(dx - 4., ly, dw + 4., DIFF_LINE), tint);
            }
            self.text(r(dx + 2., ly + 1., 14., 18.), sign, ink, 13., true);
            let text: String = line.replace('\t', "    ").chars().take(chars).collect();
            self.part(
                r(dx + 18., ly + 1., dw - 26., DIFF_LINE),
                Text::new(text, self.fonts.mono, 13.)
                    .soft_wrap(false)
                    .with_color(INK.color(self.theme))
                    .finish(),
            );
        }
        self.scroller(
            x + w - 22.,
            diff_top + 2.,
            bottom - diff_top - 6.,
            first,
            page,
            c.diff.len(),
        );
    }

    fn compare_footer(&mut self, s: &Studio, c: &Compare, (x, y, w, h): (f32, f32, f32, f32)) {
        let t = s.t();
        let foot = y + h - 52.;
        self.rect(r(x + 16., foot - 10., w - 32., 1.), EDGE);
        if let Some(outcome) = &c.outcome {
            let [only_source, only_target, different, identical] = outcome.comparison.counts();
            let summary = format!(
                "{only_source} {}  ·  {only_target} {}  ·  {different} {}  ·  {identical} {}",
                t("only in source", "solo en origen"),
                t("only in target", "solo en destino"),
                t("different", "diferentes"),
                t("identical", "idénticos"),
            );
            self.text(
                r(x + 22., foot + 7., w - 470., 20.),
                summary,
                INK,
                13.5,
                true,
            );
        }
        let ready = c
            .outcome
            .as_ref()
            .is_some_and(|o| o.comparison.counts()[..3].iter().any(|&n| n > 0))
            && c.running.is_none();
        let script = t("Open sync script", "Abrir script de sincronización");
        let sw = self.text_width(script, 14.) + 40.;
        let cmd = if ready {
            Cmd::Compare(Act::Script)
        } else {
            Cmd::Nothing
        };
        let area = r(x + w - 20. - sw, foot, sw, 34.);
        if ready {
            self.button(area, script, cmd, true);
        } else {
            self.round(area, FAINT, 5.);
            self.text(
                r(area.x + 13., area.y + 7., sw - 18., 22.),
                script,
                GRAY,
                14.,
                true,
            );
        }
        let note = t(
            "Opens in a new tab of the target connection. It never runs.",
            "Se abre en una pestaña de la conexión de destino. Nunca se ejecuta.",
        );
        let nw = self.text_width(note, 12.5);
        self.text(
            r(x + w - 32. - sw - nw, foot + 9., nw + 6., 18.),
            note,
            DIM,
            12.5,
            false,
        );
    }
}
