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
            ("JSON", "", Json),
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
        Menu::Explorer if s.context_database.is_some() => vec![(
            t("New Query", "Nueva consulta"),
            "",
            if s.conn().busy { Nothing } else { NewHere },
        )],
        Menu::Explorer => vec![
            (t("New Query", "Nueva consulta"), "", NewHere),
            if s.conn().driver.is_some() || s.conn().opening.is_some() {
                (t("Disconnect", "Desconectar"), "", Disconnect)
            } else {
                (t("Connect", "Conectar"), "", Reconnect)
            },
            (t("Delete connection…", "Eliminar conexión…"), "", Remove),
        ],
        Menu::Connection => vec![
            (
                t("Connect to SQL Server…", "Conectar a SQL Server…"),
                "",
                Connect,
            ),
            (
                t("Refresh catalog", "Actualizar catálogo"),
                "",
                if s.conn().driver.is_some() {
                    Refresh
                } else {
                    Nothing
                },
            ),
            if s.conn().driver.is_some() || s.conn().opening.is_some() {
                (t("Disconnect", "Desconectar"), "", Disconnect)
            } else {
                (
                    t("Reconnect", "Reconectar"),
                    "",
                    if s.conn().scratch() {
                        Nothing
                    } else {
                        Reconnect
                    },
                )
            },
            (
                t("Delete connection…", "Eliminar conexión…"),
                "",
                if s.conn().scratch() { Nothing } else { Remove },
            ),
            (t("Open local sample", "Abrir ejemplo local"), "", Sample),
        ],
        Menu::Help => vec![(t("About SQL Studio", "Acerca de SQL Studio"), "", About)],
        Menu::Databases => {
            let mut options: Vec<_> = s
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
            if s.conn().profile.auth == sql_studio::db::Auth::Azure {
                options.push((
                    t("Open another database…", "Abrir otra base de datos…").into(),
                    "",
                    AnotherDatabase,
                ));
            }
            return options;
        }
        Menu::Tabs => {
            return s
                .conn()
                .tabs
                .iter()
                .enumerate()
                .map(|(i, d)| (d.tab_label(), "", Tab(i)))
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
        if s.updating_vault {
            self.surface.overlay = Some(self.surface.parts.len());
            self.surface.hits.clear();
            let x = (self.m.w - 390.) / 2.;
            let y = (self.m.h - 62.) / 2.;
            self.panel(r(x, y, 390., 62.));
            self.label(
                x + 18.,
                y + 21.,
                354.,
                s.t()(
                    "Updating secure storage…",
                    "Actualizando el almacén de credenciales…",
                ),
                INK,
            );
            return;
        }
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
                Menu::Explorer => {
                    let height = if s.context_database.is_some() {
                        38.
                    } else {
                        98.
                    };
                    (
                        s.context_at.0,
                        s.context_at.1.min(m.h - height - 10.).max(6.),
                    )
                }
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
                if *cmd != Cmd::Nothing && self.hot(*cmd) {
                    self.round(row, PALE, 4.);
                }
                self.hit(row, *cmd);
                self.label(
                    x + 12.,
                    top + 6.,
                    if shortcut.is_empty() { 242. } else { 179. },
                    title,
                    match cmd {
                        Cmd::Remove => RED,
                        Cmd::Nothing => GRAY,
                        _ => INK,
                    },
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
                Cmd::Remove => (
                    t("Delete connection?", "¿Eliminar conexión?"),
                    t(
                        "Saved login, tabs and unsaved edits will be removed.",
                        "Se borrarán el perfil, las pestañas y los cambios.",
                    ),
                    t("Delete", "Eliminar"),
                ),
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
            if confirm == Cmd::Remove {
                self.text(
                    r(x + 20., y + 81., 400., 20.),
                    s.conn().title(t),
                    RED,
                    13.5,
                    true,
                );
            }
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
            self.app_icon(x + 16., y + 15., 36.);
            self.text(
                r(x + 62., y + 19., 320., 27.),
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
            if f.details {
                self.text(
                    r(x + 23., y + 17., w - 85., 29.),
                    t("Connection error", "Error de conexión"),
                    RED,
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
                self.round(r(x + 16., y + 56., w - 32., h - 124.), FAINT, 5.);
                let lines = f.error_lines(m.error_cols);
                let top = f.error_row.min(lines.len().saturating_sub(m.error_rows));
                for (i, line) in lines.iter().skip(top).take(m.error_rows).enumerate() {
                    self.mono(x + 25., y + 61. + i as f32 * LINE, w - 51., line, INK);
                }
                self.scroller(
                    x + w - 28.,
                    y + 60.,
                    h - 134.,
                    top,
                    m.error_rows,
                    lines.len(),
                );
                self.button(
                    r(x + 19., y + h - 52., 159., 34.),
                    if f.copied {
                        t("Copied", "Copiado")
                    } else {
                        t("Copy error", "Copiar error")
                    },
                    Cmd::CopyError,
                    false,
                );
                self.button(
                    r(x + w - 139., y + h - 52., 118., 34.),
                    t("Back", "Volver"),
                    Cmd::Dismiss,
                    true,
                );
                return;
            }
            self.app_icon(x + 18., y + 13., 34.);
            self.text(
                r(x + 62., y + 17., w - 105., 27.),
                if f.auth == Auth::Azure {
                    t(
                        "Azure SQL with Microsoft Entra ID",
                        "Azure SQL con Microsoft Entra ID",
                    )
                } else {
                    t("Connect to SQL Server", "Conectar a SQL Server")
                },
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
            let widths = [0.21, 0.23, 0.34, 0.22];
            let mut tx = x + 22.;
            for (i, auth) in [Auth::Windows, Auth::Sql, Auth::Entra, Auth::Azure]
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
                    if f.auth.is_entra() {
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
                            if f.auth == Auth::Azure {
                                "example.database.windows.net"
                            } else {
                                t(
                                    "server or server\\instance",
                                    "servidor o servidor\\instancia",
                                )
                            },
                            if f.auth == Auth::Azure {
                                t("Database name or master", "Nombre de la base o master")
                            } else {
                                t("User default", "Predeterminada del usuario")
                            },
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
            if !f.auth.is_entra() {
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
                        "Confiar en certificado del servidor",
                    ),
                    INK,
                );
                self.hit(r(x + 20., sy - 4., w - 48., 24.), Cmd::Trust);
            }
            if f.auth == Auth::Sql {
                let bx = x + w - 205.;
                let a = r(bx, sy, 16., 16.);
                self.round(a, if f.forget_password { GRAY } else { PRIMARY }, 3.);
                if f.forget_password {
                    self.rect(r(a.x + 1., a.y + 1., 14., 14.), SURFACE);
                } else {
                    self.icon(a.x + 1., a.y + 1., "check.svg", WHITE, 14.);
                }
                self.label(
                    bx + 23.,
                    sy - 1.,
                    168.,
                    t("Remember password", "Guardar contraseña"),
                    INK,
                );
                self.hit(r(bx - 4., sy - 4., 188., 24.), Cmd::RememberPassword);
            }
            let hint = match f.auth {
                Auth::Azure | Auth::Entra if cfg!(windows) => t(
                    "Sign in with Microsoft in the Windows account dialog.",
                    "Inicia sesión con Microsoft en la ventana de Windows.",
                ),
                Auth::Azure | Auth::Entra => t(
                    "Sign in to Microsoft in your browser.",
                    "Inicia sesión con Microsoft en tu navegador.",
                ),
                Auth::Windows => t(
                    "Uses your current Windows or Kerberos identity.",
                    "Se usará la identidad actual de Windows o Kerberos.",
                ),
                _ => "",
            };
            if !hint.is_empty() && sy + 42. < y + h - 88. && f.error.is_empty() {
                self.text(r(x + 23., sy + 27., w - 46., 20.), hint, DIM, 13., false);
            }
            if !f.error.is_empty() {
                self.text(
                    r(x + 23., y + h - 90., w - 46., 22.),
                    f.error.lines().next().unwrap_or_default(),
                    RED,
                    13.,
                    true,
                );
                self.button(
                    r(x + 23., y + h - 52., 108., 34.),
                    t("Details", "Detalles"),
                    Cmd::ShowError,
                    false,
                );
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
