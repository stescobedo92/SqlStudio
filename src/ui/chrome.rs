use super::*;

pub(super) fn menus(t: Translate) -> [(Menu, &'static str, f32); 6] {
    [
        (Menu::File, t("File", "Archivo"), 68.),
        (Menu::Edit, t("Edit", "Editar"), 58.),
        (Menu::View, t("View", "Ver"), 57.),
        (Menu::Query, t("Query", "Consulta"), 79.),
        (Menu::Connection, t("Connection", "Conexión"), 103.),
        (Menu::Help, t("Help", "Ayuda"), 63.),
    ]
}

impl Canvas<'_> {
    pub(super) fn scroller(
        &mut self,
        x: f32,
        y: f32,
        h: f32,
        offset: usize,
        page: usize,
        total: usize,
    ) {
        if total <= page || h < 20. {
            return;
        }
        let size = (h * page as f32 / total as f32).max(18.);
        let pos = (h - size) * offset.min(total - page) as f32 / (total - page) as f32;
        self.round(r(x, y + pos, 5., size), SCROLLBAR, 2.);
    }

    pub(super) fn chrome(&mut self, s: &Studio) {
        let m = self.m;
        let conn = s.conn();
        let t = s.t();
        let d = conn.doc();
        self.rect(r(0., 0., m.w, 37.), DARK);
        self.app_icon(6., 2., 33.);
        self.text(r(46., 8., 106., 24.), "SQL Studio", WHITE, 16., true);
        let mut x = 152.;
        for (menu, title, width) in menus(t) {
            if x + width > m.w - 116. {
                break;
            }
            let a = r(x, 4., width, 29.);
            let cmd = Cmd::OpenMenu(menu);
            if self.hot(cmd) || s.menu == Some(menu) {
                self.round(a, MENU_HOT, 4.);
            }
            self.hit(a, cmd);
            self.label(x + 10., 9., width - 12., title, WHITE);
            x += width;
        }
        for (i, (icon, cmd)) in [
            ("minus.svg", Cmd::Minimize),
            ("maximize.svg", Cmd::Maximize),
            ("x.svg", Cmd::Exit),
        ]
        .into_iter()
        .enumerate()
        {
            let x = m.w - 114. + 38. * i as f32;
            let area = r(x, 0., 38., 37.);
            if self.hot(cmd) {
                self.rect(
                    area,
                    if cmd == Cmd::Exit {
                        FAILURE
                    } else {
                        CONTROL_HOT
                    },
                );
            }
            self.hit(area, cmd);
            self.icon(x + 12., 11., icon, WHITE, 14.);
        }

        self.rect(r(0., 37., m.w, 45.), TOOLBAR);
        self.rect(r(0., 82., m.w, 1.), EDGE);
        let compact = m.w < 890.;
        let mut x = 8.;
        for (icon, title, cmd, width) in [
            ("plug.svg", t("Connect", "Conectar"), Cmd::Connect, 102.),
            (
                "file-plus.svg",
                t("New query", "Nueva consulta"),
                Cmd::New,
                151.,
            ),
            ("folder-open.svg", "", Cmd::Open, 34.),
            ("save.svg", "", Cmd::Save, 34.),
        ] {
            let w = if compact { 34. } else { width };
            self.tool(
                r(x, 44., w, 31.),
                icon,
                if compact { "" } else { title },
                cmd,
                BLUE,
            );
            x += w + 2.;
        }
        self.rect(r(x + 5., 47., 1., 25.), EDGE);
        x += 16.;
        let width = if compact { 124. } else { 195. };
        let cmd = Cmd::OpenMenu(Menu::Databases);
        let db = r(x, 45., width, 29.);
        self.round(db, if self.hot(cmd) { BLUE } else { BORDER }, 4.);
        self.round(r(x + 1., 46., width - 2., 27.), SURFACE, 3.);
        self.icon(x + 9., 52., "database.svg", BLUE, 15.);
        self.label(
            x + 31.,
            50.,
            width - 55.,
            if conn.database.is_empty() {
                t("Database", "Base de datos")
            } else {
                &conn.database
            },
            INK,
        );
        self.icon(x + width - 22., 52., "chevron-down.svg", DIM, 15.);
        self.hit(db, cmd);
        x += width + 16.;
        let can_run = conn.driver.is_some() && !conn.busy;
        let run = if can_run { Cmd::Run } else { Cmd::Nothing };
        let w = if compact { 103. } else { 133. };
        let btn = r(x, 44., w, 31.);
        if self.hot(run) {
            self.round(btn, RUN_HOT, 4.);
        }
        self.hit(btn, run);
        self.icon(
            x + 6.,
            51.,
            "play.svg",
            if can_run { GREEN } else { GRAY },
            17.,
        );
        self.text(
            r(x + 28., 50., 72., 20.),
            t("Execute", "Ejecutar"),
            if can_run { INK } else { GRAY },
            14.,
            true,
        );
        if !compact {
            self.text(r(x + 101., 51., 27., 18.), "F5", DIM, 12.5, false);
        }
        x += w + 1.;
        self.tool(
            r(x, 44., 32., 31.),
            "square.svg",
            "",
            if conn.busy { Cmd::Stop } else { Cmd::Nothing },
            if conn.busy { RED } else { GRAY },
        );
        x += 43.;
        if m.w - x > 91. {
            self.rect(r(x, 47., 1., 25.), EDGE);
            self.tool(
                r(x + 8., 44., 31., 31.),
                "panel-left.svg",
                "",
                Cmd::ToggleTree,
                if s.show_tree { BLUE } else { DIM },
            );
            self.tool(
                r(x + 41., 44., 31., 31.),
                "rows-3.svg",
                "",
                Cmd::ToggleOutput,
                if s.show_output { BLUE } else { DIM },
            );
            x += 87.;
        }
        if m.w - x > 190. && !conn.scratch() {
            let left = x.max(m.w - 235.);
            self.round(
                r(left, 56., 8., 8.),
                if conn.driver.is_none() { GRAY } else { GREEN },
                4.,
            );
            self.text(
                r(left + 15., 51., m.w - left - 27., 20.),
                format!(
                    "{}  ·  {}",
                    if conn.demo() {
                        t("Local sample", "Ejemplo local")
                    } else {
                        &conn.profile.server
                    },
                    if conn.demo() {
                        "SQLite"
                    } else {
                        conn.profile.auth.label()
                    }
                ),
                DIM,
                13.,
                false,
            );
        }

        let bottom = m.end;
        let ready = d.status.label(t, d.result.affected);
        let status = if conn.opening.is_some() {
            t("Connecting…", "Conectando…")
        } else if conn.busy {
            t("Working…", "Procesando…")
        } else if conn.driver.is_none() {
            t("Disconnected", "Sin conexión")
        } else {
            &ready
        };
        let bg = if !conn.busy && d.result.error.is_some() {
            FAILURE
        } else {
            STATUS
        };
        self.rect(r(0., bottom, m.w, BOTTOM), bg);
        self.icon(
            10.,
            bottom + 5.,
            if conn.busy {
                "clock.svg"
            } else if d.result.error.is_some() {
                "x.svg"
            } else {
                "circle-check.svg"
            },
            WHITE,
            16.,
        );
        self.text(
            r(33., bottom + 4., (m.w - 398.).max(110.), 20.),
            status,
            WHITE,
            13.,
            false,
        );
        let (line, col) = d.editor.location();
        if m.w > 640. {
            self.text(
                r(m.w - 382., bottom + 4., 146., 20.),
                format!("{} {}    Col. {}", t("Ln.", "Lín."), line + 1, col + 1),
                WHITE,
                13.,
                false,
            );
        }
        self.text(
            r(m.w - 232., bottom + 4., 108., 19.),
            format!("{} ms", d.result.elapsed),
            WHITE,
            13.,
            false,
        );
        let count = d.grid().map_or(0, |g| g.rows.len());
        self.text(
            r(m.w - 119., bottom + 4., 112., 19.),
            format!(
                "{} {}{}",
                count,
                if count == 1 {
                    t("row", "fila")
                } else {
                    t("rows", "filas")
                },
                if d.grid().is_some_and(|g| g.truncated) {
                    t(" (limit)", " (límite)")
                } else {
                    ""
                }
            ),
            WHITE,
            13.,
            false,
        );
    }
}
