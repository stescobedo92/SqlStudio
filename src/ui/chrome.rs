use super::*;

// WarpUI draws into the full NSWindow. Leave the native traffic lights and
// their drag margin clear, including while transitioning into fullscreen.
const TITLE_INSET: f32 = if cfg!(target_os = "macos") { 82. } else { 0. };
pub(super) const MENU_X: f32 = 152. + TITLE_INSET;
const RIGHT_CONTROLS: f32 = if cfg!(target_os = "macos") { 8. } else { 116. };

pub(crate) fn menus(t: Translate) -> [(Menu, &'static str, f32); 7] {
    [
        (Menu::File, t("File", "Archivo"), 68.),
        (Menu::Edit, t("Edit", "Editar"), 58.),
        (Menu::View, t("View", "Ver"), 57.),
        (Menu::Query, t("Query", "Consulta"), 79.),
        (Menu::Git, "Git", 45.),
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
        self.app_icon(TITLE_INSET + 6., 2., 33.);
        self.text(
            r(TITLE_INSET + 46., 8., 106., 24.),
            "SQL Studio",
            WHITE,
            16.,
            true,
        );
        let mut x = MENU_X;
        for (menu, title, width) in menus(t) {
            if x + width > m.w - RIGHT_CONTROLS {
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
        #[cfg(not(target_os = "macos"))]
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
        // A column lookup for autocompletion defers a Run instead of refusing it.
        let can_run = conn.driver.is_some() && (!conn.busy || conn.lookup.is_some());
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
        if m.w - x > 94. {
            let cmd = Cmd::Tool(Tool::Toggle(Panel::Chat));
            let area = r(x, 44., 92., 31.);
            if s.desk.panel == Some(Panel::Chat) {
                self.round(area, PALE, 4.);
            }
            self.tool(area, "sparkles.svg", t("AI Chat", "Chat IA"), cmd, BLUE);
            x += 100.;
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
        // A Plan row names its warnings, also when the pane is too narrow for them.
        let row_hint = match s.hover {
            Cmd::PlanRow(i) if let Some(c) = d.plan_view().and_then(|v| v.compare.as_ref()) => {
                c.rows.get(i).map(|row| super::plan_compare::hint(row, t))
            }
            Cmd::PlanRow(i) => d
                .plan_view()
                .and_then(|v| v.rows.get(i))
                .filter(|row| !row.warnings.is_empty())
                .map(|row| {
                    let warnings: Vec<_> = row.warnings.iter().map(|w| w.label(t)).collect();
                    format!("{} · {}", row.label, warnings.join(" · "))
                }),
            _ => None,
        };
        // Analysis and grid editing name what their controls do.
        let feature_hint = super::analysis::hint(s);
        let hint = match s.hover {
            Cmd::PlanRow(_) => row_hint.as_deref(),
            _ if feature_hint.is_some() => feature_hint.as_deref(),
            Cmd::Tool(Tool::Prompt(Dialog::Filter)) => Some(t("Filter objects", "Filtrar objetos")),
            Cmd::Tool(Tool::Prompt(Dialog::Database)) => {
                Some(crate::workbench::create_title(conn.azure, t))
            }
            Cmd::Tool(Tool::History) => Some(t("Chat history", "Historial de chats")),
            Cmd::Tool(Tool::LoadChat(_)) => Some(t("Resume conversation", "Retomar conversación")),
            Cmd::Tool(Tool::Forget(_)) => Some(t("Delete conversation", "Eliminar conversación")),
            Cmd::Tool(Tool::Clear) => Some(t("New chat", "Nuevo chat")),
            Cmd::Tool(Tool::CopyBlock(_)) => Some(t("Copy code block", "Copiar bloque de código")),
            Cmd::Tool(Tool::InsertBlock(_)) => {
                Some(t("Insert SQL into the editor", "Insertar SQL en el editor"))
            }
            Cmd::Tool(Tool::RunBlock(_)) => Some(t(
                "Review SQL before execution",
                "Revisar SQL antes de ejecutar",
            )),
            Cmd::Tool(Tool::ExplainResult) => Some(t(
                "Send the SQL and result preview to the selected assistant",
                "Enviar el SQL y la vista previa al asistente seleccionado",
            )),
            Cmd::Tool(Tool::ExplainPlan) => Some(t(
                "Open the AI chat with this plan attached. Nothing is sent until you press Send",
                "Abrir el chat de IA con este plan adjunto. No se envía nada hasta pulsar Enviar",
            )),
            Cmd::Tool(Tool::DropPlan) => {
                Some(t("Remove the plan attachment", "Quitar el plan adjunto"))
            }
            Cmd::Tool(Tool::ExplainError) => Some(t(
                "Open the AI chat with this error and its SQL attached. Nothing is sent until you press Send",
                "Abrir el chat de IA con este error y su SQL adjuntos. No se envía nada hasta pulsar Enviar",
            )),
            Cmd::Tool(Tool::DropError) => {
                Some(t("Remove the error attachment", "Quitar el error adjunto"))
            }
            Cmd::CopyGrid if matches!(d.output, crate::studio::Output::Chart) => Some(t(
                "Copy the chart's points as a table, with exact values",
                "Copiar los puntos del gráfico como tabla, con valores exactos",
            )),
            Cmd::CopyPlan => Some(t(
                "Copy the selected plan's XML",
                "Copiar el XML del plan seleccionado",
            )),
            Cmd::SavePlan => Some(t(
                "Save the selected plan as a .sqlplan file",
                "Guardar el plan seleccionado como archivo .sqlplan",
            )),
            Cmd::Monitor(crate::studio::monitor::Mon::Kill) => Some(t(
                "End the selected session. SQL Studio asks first",
                "Terminar la sesión seleccionada. SQL Studio pregunta antes",
            )),
            Cmd::Monitor(crate::studio::monitor::Mon::OpenSql) => Some(t(
                "Insert this SQL in a new tab. SQL Studio never runs it",
                "Insertar este SQL en una pestaña nueva. SQL Studio nunca lo ejecuta",
            )),
            Cmd::Monitor(crate::studio::monitor::Mon::Pause) => Some(t(
                "Pause or resume the automatic refresh",
                "Pausar o reanudar la actualización automática",
            )),
            Cmd::PlanPin => Some(t(
                "Keep this plan in memory to compare a later plan with it",
                "Guardar este plan en memoria para comparar con él uno posterior",
            )),
            Cmd::PlanCompare => Some(t(
                "Compare the current plan with the baseline, side by side. Runs nothing",
                "Comparar el plan actual con la referencia, lado a lado. No ejecuta nada",
            )),
            Cmd::PlanClearBaseline => Some(t(
                "Clear the baseline from memory",
                "Quitar la referencia de la memoria",
            )),
            Cmd::PlanIndex(_) => Some(t(
                "Insert this index in a new tab. SQL Studio never runs it",
                "Insertar este índice en una pestaña nueva. SQL Studio nunca lo ejecuta",
            )),
            Cmd::Report(report) => Some(report.label(t)),
            Cmd::Disconnect => Some(t("Disconnect", "Desconectar")),
            Cmd::Stop => Some(t("Cancel execution", "Cancelar ejecución")),
            Cmd::Refresh => Some(t("Refresh catalog", "Actualizar catálogo")),
            Cmd::Expand(_) => Some(t("Columns, keys and indexes", "Columnas, claves e índices")),
            Cmd::FindCase => Some(t("Match case", "Coincidir mayúsculas y minúsculas")),
            Cmd::FindWord => Some(t("Whole word", "Palabra completa")),
            Cmd::FindNext(true) => Some(t("Next match · Enter or F3", "Siguiente · Intro o F3")),
            Cmd::FindNext(false) => Some(t(
                "Previous match · Shift+Enter or Shift+F3",
                "Anterior · Mayús+Intro o Mayús+F3",
            )),
            Cmd::CloseFind => Some(t("Close · Esc", "Cerrar · Esc")),
            Cmd::ReplaceAll => Some(t(
                "Replace every match as one undo step",
                "Reemplazar todo en un solo paso de deshacer",
            )),
            Cmd::Transactions => Some(t(
                "Commit or roll back the open transaction",
                "Confirmar o revertir la transacción abierta",
            )),
            Cmd::GoToError => Some(t(
                "Place the cursor on the line SQL Server reported",
                "Llevar el cursor a la línea que indicó SQL Server",
            )),
            _ => None,
        };
        let notice = s.notice.as_ref().filter(|_| hint.is_none());
        let exporting = d
            .exporting
            .as_ref()
            .filter(|p| conn.busy && !p.done)
            .map(|p| p.label(t));
        // While a snippet is active, how to move between its placeholders.
        let placeholder = s
            .snippets
            .stops
            .as_ref()
            .filter(|(owner, _)| *owner == (conn.id, conn.active))
            .map(|(_, stops)| {
                let (n, total) = stops.position();
                format!(
                    "{} {n}/{total} · {}",
                    t("Placeholder", "Marcador"),
                    t(
                        "Tab next · Shift+Tab back · Esc ends",
                        "Tab siguiente · Mayús+Tab anterior · Esc termina"
                    )
                )
            });
        let status = if let Some(hint) = hint {
            hint
        } else if let Some((notice, _)) = notice {
            notice
        } else if let Some(placeholder) = &placeholder {
            placeholder
        } else if conn.opening.is_some() {
            t("Connecting…", "Conectando…")
        } else if let Some(exporting) = &exporting {
            exporting
        } else if s.params.checking() {
            t("Looking for parameters…", "Buscando parámetros…")
        } else if conn.busy && d.result.partial {
            t("Loading remaining rows…", "Cargando filas restantes…")
        } else if conn.busy {
            t("Working…", "Procesando…")
        } else if conn.driver.is_none() {
            t("Disconnected", "Sin conexión")
        } else {
            &ready
        };
        let bg = if notice.is_some_and(|(_, error)| *error)
            || notice.is_none() && !conn.busy && d.result.error.is_some() && !d.result.cancelled
        {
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
            } else if d.result.cancelled {
                "square.svg"
            } else if d.result.error.is_some() {
                "x.svg"
            } else {
                "circle-check.svg"
            },
            WHITE,
            16.,
        );
        let sx = self.session_badges(s, 33., bottom + 3.);
        let sx = self.problem_badge(s, sx, bottom + 3.);
        self.text(
            r(sx, bottom + 4., (m.w - 552. - sx).max(95.), 20.),
            status,
            WHITE,
            13.,
            false,
        );
        if m.w > 755. {
            let left = m.w - 562.;
            let cmd = Cmd::Tool(Tool::Toggle(Panel::Git));
            let area = r(left, bottom, 174., BOTTOM);
            if self.hot(cmd) {
                self.rect(area, CONTROL_HOT);
            }
            self.hit(area, cmd);
            self.icon(left + 7., bottom + 5., "branch.svg", WHITE, 16.);
            let label = s.desk.repo.as_ref().map_or_else(
                || t("Select Repository", "Seleccionar repositorio").into(),
                |repo| {
                    format!(
                        "{} · {}",
                        repo.root.file_name().unwrap_or_default().to_string_lossy(),
                        repo.branch
                    )
                },
            );
            self.text(
                r(left + 29., bottom + 4., 142., 20.),
                label,
                WHITE,
                13.,
                false,
            );
        }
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
                if d.result.partial {
                    "…"
                } else if d.grid().is_some_and(|g| g.truncated) {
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
