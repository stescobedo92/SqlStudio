use super::*;
use sql_studio::db::Auth;

pub(crate) fn items(s: &Studio, menu: Menu) -> Vec<(String, &'static str, Cmd)> {
    use Cmd::*;
    let t = s.t();
    let mark = |selected| if selected { "✓" } else { "" };
    let list = match menu {
        Menu::File => vec![
            (t("New query", "Nueva consulta"), "Ctrl+N", New),
            (t("Open SQL file…", "Abrir archivo SQL…"), "Ctrl+O", Open),
            (t("Save as…", "Guardar como…"), "Ctrl+S", Save),
            (
                t("Close tab", "Cerrar pestaña"),
                "Ctrl+W",
                Close(s.conn().active),
            ),
            (t("Exit", "Salir"), "Alt+F4", Exit),
        ],
        Menu::Edit => vec![
            (t("Undo", "Deshacer"), "Ctrl+Z", Undo),
            (t("Redo", "Rehacer"), "Ctrl+Y", Redo),
            (t("Cut", "Cortar"), "Ctrl+X", Cut),
            (t("Copy", "Copiar"), "Ctrl+C", Copy),
            (t("Paste", "Pegar"), "Ctrl+V", Paste),
            (t("Select all", "Seleccionar todo"), "Ctrl+A", SelectAll),
        ],
        Menu::View => vec![
            (
                t("Object Explorer", "Explorador de objetos"),
                "F8",
                ToggleTree,
            ),
            (
                t("Results pane", "Panel de resultados"),
                "Ctrl+R",
                ToggleOutput,
            ),
            (t("Results", "Resultados"), "", Results),
            (t("Messages", "Mensajes"), "", Messages),
            (
                t("Light theme", "Tema claro"),
                mark(s.preferences.theme == Theme::Light),
                SetTheme(Theme::Light),
            ),
            (
                t("Dark theme", "Tema oscuro"),
                mark(s.preferences.theme == Theme::Dark),
                SetTheme(Theme::Dark),
            ),
            (
                "English",
                mark(s.preferences.language == Language::En),
                SetLanguage(Language::En),
            ),
            (
                "Español",
                mark(s.preferences.language == Language::Es),
                SetLanguage(Language::Es),
            ),
        ],
        Menu::Query => vec![
            (t("Execute", "Ejecutar"), "F5", Run),
            (t("Cancel execution", "Detener"), "Esc", Stop),
            (t("Copy results", "Copiar resultados"), "", CopyGrid),
            (t("Export to CSV…", "Exportar a CSV…"), "", Export),
        ],
        Menu::Connection => vec![
            (
                t("Connect to SQL Server…", "Conectar a SQL Server…"),
                "",
                Connect,
            ),
            (t("Refresh catalog", "Actualizar catálogo"), "", Refresh),
            (t("Disconnect", "Desconectar"), "", Disconnect),
        ],
        Menu::Help => vec![(t("About SQL Studio", "Acerca de SQL Studio"), "", About)],
        Menu::Databases => {
            return s
                .conn()
                .databases
                .iter()
                .enumerate()
                .map(|(i, n)| {
                    (
                        n.clone(),
                        if n == &s.conn().database {
                            t("Active", "Activa")
                        } else {
                            ""
                        },
                        Database(i),
                    )
                })
                .collect();
        }
        Menu::Tabs => {
            return s
                .conn()
                .tabs
                .iter()
                .enumerate()
                .map(|(i, d)| (d.name.clone(), "", Tab(i)))
                .collect();
        }
    };
    list.into_iter()
        .map(|(label, key, cmd)| (label.to_owned(), key, cmd))
        .collect()
}

impl Canvas<'_> {
    fn panel(&mut self, a: Area) {
        self.round(r(a.x - 3., a.y - 1., a.w + 6., a.h + 6.), BORDER, 8.);
        self.round(a, SURFACE, 6.);
        self.hit(a, Cmd::Nothing);
    }
    fn button(&mut self, a: Area, title: &str, cmd: Cmd, main: bool) {
        let hot = self.hot(cmd);
        self.round(
            a,
            match (main, hot) {
                (true, true) => PRIMARY_HOT,
                (true, false) => PRIMARY,
                (false, true) => PALE,
                _ => FAINT,
            },
            5.,
        );
        self.text(
            r(a.x + 13., a.y + 7., a.w - 18., 22.),
            title,
            if main { WHITE } else { INK },
            14.,
            true,
        );
        self.hit(a, cmd);
    }
    pub(super) fn popup(&mut self, s: &Studio) {
        if s.menu.is_none() && s.form.is_none() && s.confirm.is_none() && !s.about {
            return;
        }
        let t = s.t();
        let m = self.m;
        self.surface.overlay = Some(self.surface.parts.len());
        self.surface.hits.clear();
        self.hit(r(0., 0., m.w, m.h), Cmd::Dismiss);
        if let Some(menu) = s.menu {
            let (mut x, y) = match menu {
                Menu::Databases => (if m.w < 890. { 160. } else { 345. }, 76.),
                Menu::Tabs => (m.w - 278., TOP + 34.),
                _ => (
                    152. + chrome::menus(t)
                        .iter()
                        .take_while(|(k, _, _)| *k != menu)
                        .map(|(_, _, w)| w)
                        .sum::<f32>(),
                    36.,
                ),
            };
            x = x.min(m.w - 278.);
            let entries = items(s, menu);
            let page = ((m.h - y - 14.) / 30.).max(1.) as usize;
            let first = s.menu_top.min(entries.len().saturating_sub(page));
            let h = (entries.len().clamp(1, page) * 30 + 8) as f32;
            self.panel(r(x, y, 270., h));
            if entries.is_empty() {
                self.label(
                    x + 12.,
                    y + 10.,
                    240.,
                    t("No items", "No hay elementos"),
                    DIM,
                );
            }
            for (i, (title, shortcut, cmd)) in entries.iter().skip(first).take(page).enumerate() {
                let top = y + 4. + 30. * i as f32;
                let row = r(x + 4., top, 261., 30.);
                if self.hot(*cmd) {
                    self.round(row, PALE, 4.);
                }
                self.hit(row, *cmd);
                self.label(
                    x + 12.,
                    top + 6.,
                    if shortcut.is_empty() { 242. } else { 179. },
                    title,
                    INK,
                );
                if *shortcut == "✓" {
                    self.icon(x + 233., top + 7., "check.svg", BLUE, 16.);
                } else {
                    self.text(r(x + 192., top + 7., 73., 19.), *shortcut, DIM, 12.5, false);
                }
            }
            self.scroller(x + 264., y + 3., h - 6., first, page, entries.len());
            return;
        }

        self.part(
            r(0., 0., m.w, m.h),
            Rect::new()
                .with_background_color(ColorU::new(12, 27, 45, 98))
                .finish(),
        );
        self.hit(r(0., 0., m.w, m.h), Cmd::Nothing);
        if let Some(confirm) = s.confirm {
            let x = (m.w - 440.) / 2.;
            let y = (m.h - 166.) / 2.;
            self.panel(r(x, y, 440., 166.));
            let (title, info, ok) = match confirm {
                Cmd::Disconnect => (
                    t("Disconnect server", "Desconectar servidor"),
                    t(
                        "Close the session and keep your tabs open?",
                        "Se cerrará la sesión. Las pestañas seguirán abiertas.",
                    ),
                    t("Disconnect", "Desconectar"),
                ),
                Cmd::Exit => (
                    t("Exit SQL Studio", "Salir de SQL Studio"),
                    t(
                        "Unsaved changes and active operations will be lost.",
                        "Se perderán los cambios sin guardar y las tareas activas.",
                    ),
                    t("Exit", "Salir"),
                ),
                _ => (
                    t("Close query", "Cerrar consulta"),
                    t(
                        "Unsaved changes will be lost.",
                        "Los cambios sin guardar se perderán.",
                    ),
                    t("Discard", "Descartar"),
                ),
            };
            self.text(r(x + 20., y + 17., 370., 26.), title, INK, 18., true);
            self.label(x + 20., y + 59., 403., info, DIM);
            self.button(
                r(x + 187., y + 111., 91., 34.),
                t("Cancel", "Cancelar"),
                Cmd::Dismiss,
                false,
            );
            self.button(r(x + 290., y + 111., 130., 34.), ok, Cmd::Confirm, true);
        } else if s.about {
            let x = (m.w - 440.) / 2.;
            let y = (m.h - 183.) / 2.;
            self.panel(r(x, y, 440., 183.));
            self.icon(x + 20., y + 21., "database.svg", BLUE, 24.);
            self.text(
                r(x + 54., y + 19., 320., 27.),
                concat!("SQL Studio  ·  ", env!("CARGO_PKG_VERSION")),
                INK,
                19.,
                true,
            );
            self.label(
                x + 22.,
                y + 63.,
                395.,
                t(
                    "SQL Server client built with Rust, WarpUI and SqlClient.",
                    "Cliente SQL Server en Rust con WarpUI y SqlClient.",
                ),
                INK,
            );
            self.label(
                x + 22.,
                y + 90.,
                396.,
                t(
                    "The sample connection runs SQLite in memory.",
                    "La conexión de ejemplo usa SQLite en memoria.",
                ),
                DIM,
            );
            self.button(
                r(x + 333., y + 130., 85., 34.),
                t("Close", "Cerrar"),
                Cmd::Dismiss,
                true,
            );
        } else if let Some(f) = &s.form {
            let (x, y, w, h) = (m.form_x, m.form_y, m.form_w, m.form_h);
            self.panel(r(x, y, w, h));
            let waiting = s.pending.is_some();
            self.icon(x + 23., y + 19., "database.svg", BLUE, 23.);
            self.text(
                r(x + 55., y + 17., w - 97., 27.),
                t("Connect to SQL Server", "Conectar a SQL Server"),
                INK,
                19.,
                true,
            );
            self.tool(
                r(x + w - 43., y + 13., 28., 28.),
                "x.svg",
                "",
                Cmd::Dismiss,
                DIM,
            );
            let widths = [0.26, 0.30, 0.44];
            let mut tx = x + 22.;
            for (i, auth) in [Auth::Windows, Auth::Sql, Auth::Entra]
                .into_iter()
                .enumerate()
            {
                let width = (w - 44.) * widths[i];
                let area = r(tx, y + 56., width, 33.);
                let cmd = Cmd::Auth(auth);
                let active = f.auth == auth;
                self.rect(
                    area,
                    if active {
                        PALE
                    } else if self.hot(cmd) {
                        TAB_HOT
                    } else {
                        FAINT
                    },
                );
                if active {
                    self.rect(r(tx, y + 87., width, 2.), BLUE);
                }
                self.text(
                    r(tx + 12., y + 63., width - 16., 20.),
                    auth.label(),
                    if active { BLUE } else { INK },
                    14.,
                    active,
                );
                self.hit(area, cmd);
                tx += width;
            }
            let step = ((h - 219.) / 4.).clamp(32., 61.);
            for i in 0..f.fields_count() {
                let top = y + 101. + step * i as f32;
                let active = i == f.focus;
                let field = &f.fields[i];
                let title = [
                    t("Server", "Servidor"),
                    t("Database", "Base de datos"),
                    if f.auth == Auth::Entra {
                        t("Account (optional)", "Cuenta (opcional)")
                    } else {
                        t("Username", "Usuario")
                    },
                    t("Password", "Contraseña"),
                ][i];
                let narrow = step < 56.;
                let left = if narrow { x + 155. } else { x + 23. };
                self.text(
                    r(x + 23., top + if narrow { 6. } else { 0. }, w - 50., 19.),
                    title,
                    INK,
                    13.,
                    true,
                );
                let area = r(
                    left,
                    top + if narrow { 0. } else { 20. },
                    x + w - 23. - left,
                    32.,
                );
                self.round(area, if active { BLUE } else { INPUT_BORDER }, 4.);
                self.round(r(area.x + 1., area.y + 1., area.w - 2., 30.), SURFACE, 3.);
                self.hit(area, Cmd::Field(i));
                let (start, end) = (field.left, field.left + m.field_chars);
                let a = area.x + 10.;
                if field.text.is_empty() {
                    self.text(
                        r(a + 2., area.y + 7., area.w - 22., 20.),
                        [
                            t(
                                "server or server\\instance",
                                "servidor o servidor\\instancia",
                            ),
                            t("User default", "Predeterminada del usuario"),
                            if f.auth == Auth::Sql {
                                t("SQL login name", "Nombre de inicio de sesión")
                            } else {
                                t("user@example.com", "usuario@empresa.com")
                            },
                            "",
                        ][i],
                        GRAY,
                        13.5,
                        false,
                    );
                } else {
                    if active {
                        let sel = field.selection();
                        let pos = |idx| field.text[..idx].chars().count().clamp(start, end) - start;
                        self.rect(
                            r(
                                a + pos(sel.start) as f32 * self.fonts.advance,
                                area.y + 5.,
                                (pos(sel.end) - pos(sel.start)) as f32 * self.fonts.advance,
                                22.,
                            ),
                            SELECTION,
                        );
                    }
                    let text: String = field
                        .text
                        .chars()
                        .skip(start)
                        .take(m.field_chars)
                        .map(|c| if i == 3 { '•' } else { c })
                        .collect();
                    self.mono(a, area.y + 6., area.w - 16., text, INK);
                }
                if active && !waiting {
                    self.rect(
                        r(
                            a + (field.location().1.saturating_sub(start)) as f32
                                * self.fonts.advance,
                            area.y + 6.,
                            1.,
                            20.,
                        ),
                        INK,
                    );
                }
            }
            let sy = y + 101. + step * f.fields_count() as f32 + 6.;
            if f.auth != Auth::Entra {
                let a = r(x + 23., sy, 16., 16.);
                self.round(a, if f.trust { PRIMARY } else { GRAY }, 3.);
                if f.trust {
                    self.icon(a.x + 1., a.y + 1., "check.svg", WHITE, 14.);
                } else {
                    self.rect(r(a.x + 1., a.y + 1., 14., 14.), SURFACE);
                }
                self.label(
                    x + 48.,
                    sy - 1.,
                    w - 73.,
                    t(
                        "Trust server certificate",
                        "Confiar en el certificado del servidor",
                    ),
                    INK,
                );
                self.hit(r(x + 20., sy - 4., w - 48., 24.), Cmd::Trust);
            }
            let hint = match f.auth {
                Auth::Entra => t(
                    "Sign in to Microsoft in your browser.",
                    "El navegador abrirá el inicio de sesión de Microsoft.",
                ),
                Auth::Windows => t(
                    "Uses your current Windows or Kerberos identity.",
                    "Se usará la identidad actual de Windows o Kerberos.",
                ),
                _ => "",
            };
            if !hint.is_empty() && sy + 42. < y + h - 88. {
                self.text(r(x + 23., sy + 27., w - 46., 20.), hint, DIM, 13., false);
            }
            if !f.error.is_empty() {
                let msg = f.error.replace(['\r', '\n'], " ");
                let width = ((w - 54.) / 7.).max(1.) as usize;
                for (i, line) in msg
                    .chars()
                    .collect::<Vec<_>>()
                    .chunks(width)
                    .take(2)
                    .enumerate()
                {
                    self.text(
                        r(x + 23., y + h - 95. + 17. * i as f32, w - 44., 18.),
                        line.iter().collect::<String>(),
                        RED,
                        12.5,
                        false,
                    );
                }
            }
            self.button(
                r(x + w - 245., y + h - 52., 96., 34.),
                t("Cancel", "Cancelar"),
                Cmd::Dismiss,
                false,
            );
            self.button(
                r(x + w - 137., y + h - 52., 114., 34.),
                if waiting {
                    t("Connecting…", "Conectando…")
                } else {
                    t("Connect", "Conectar")
                },
                Cmd::Submit,
                true,
            );
        }
    }
}
