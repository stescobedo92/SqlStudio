use super::*;
use crate::workbench::{AccountState, PROVIDERS, create_title};
use sql_studio::editor::Editor;

/// The sign-in command the panel suggests for a terminal: the one the driver
/// runs for Sign in. SQL Studio requires Claude's subscription login.
fn login_command(codex: bool) -> &'static str {
    if codex {
        "codex login"
    } else {
        "claude auth login --claudeai"
    }
}

impl Canvas<'_> {
    pub(super) fn input_box(
        &mut self,
        area: Area,
        editor: &Editor,
        cmd: Cmd,
        active: bool,
        secret: bool,
        hint: &str,
    ) {
        let x = area.x + 10.;
        let y = area.y + (area.h - LINE) / 2.;
        let step = self.fonts.advance;
        let left = editor.left;
        let cols = ((area.w - 21.) / step).max(1.) as usize;
        self.round(area, if active { BLUE } else { INPUT_BORDER }, 5.);
        self.round(
            r(area.x + 1., area.y + 1., area.w - 2., area.h - 2.),
            SURFACE,
            4.,
        );
        self.hit(area, cmd);
        let pos = |i| {
            x + editor.text[..i]
                .chars()
                .count()
                .saturating_sub(left)
                .min(cols) as f32
                * step
        };
        if active {
            let sel = editor.selection();
            self.rect(
                r(pos(sel.start), y, pos(sel.end) - pos(sel.start), LINE),
                SELECTION,
            );
        }
        if editor.text.is_empty() {
            self.text(r(x + 2., y + 2., area.w - 24., 21.), hint, DIM, 13.5, false);
        } else {
            let text: String = editor
                .text
                .chars()
                .skip(left)
                .take(cols)
                .map(|ch| if secret { '•' } else { ch })
                .collect();
            self.mono(x, y, area.w - 16., text, INK);
        }
        if active {
            self.rect(r(pos(editor.cursor), y + 1., 1., 20.), BLUE);
        }
    }
    pub(super) fn side(&mut self, s: &Studio) {
        let Some(panel) = s.desk.panel else { return };
        let m = self.m;
        let x = m.right;
        let w = m.w - x;
        let t = s.t();
        self.rect(r(x, TOP, w, m.end - TOP), EXPLORER);
        self.hit(r(x, TOP, w, m.end - TOP), Cmd::Nothing);
        self.rect(r(x, TOP, w, 35.), TREE_HEADER);
        self.icon(
            x + 14.,
            TOP + 9.,
            if panel == Panel::Git {
                "branch.svg"
            } else {
                "sparkles.svg"
            },
            BLUE,
            17.,
        );
        self.text(
            r(
                x + 39.,
                TOP + 8.,
                if panel == Panel::Git {
                    w - 122.
                } else {
                    w - 216.
                },
                21.,
            ),
            if panel == Panel::Git {
                t("Git repository", "Repositorio Git")
            } else {
                t("AI Chat", "Chat de IA")
            },
            INK,
            14.,
            true,
        );
        self.tool(
            r(m.w - 34., TOP + 3., 28., 28.),
            "x.svg",
            "",
            Cmd::Tool(Tool::ClosePanel),
            DIM,
        );
        if panel == Panel::Git {
            self.git_panel(s);
        } else {
            self.chat_panel(s);
        }
        self.rect(
            r(x, TOP, 4., m.end - TOP),
            if self.hot(Cmd::PanelSplit) {
                BLUE
            } else {
                EDGE
            },
        );
        self.hit(r(x - 2., TOP, 7., m.end - TOP), Cmd::PanelSplit);
    }
    pub(super) fn prompt(&mut self, s: &Studio) {
        let Some(p) = &s.desk.prompt else {
            return;
        };
        let t = s.t();
        let m = self.m;
        let agent = s.doc().chat.agent;
        let count = p.count(agent);
        let h = 204. + count as f32 * 67.;
        let x = m.form_x;
        let y = (m.h - h) / 2.;
        let w = m.form_w;
        let db = s.conn();
        let (title, field, help, ok) = match p.kind {
            Dialog::Database => (
                create_title(db.azure, t),
                t("Database name", "Nombre de la base"),
                if db.azure {
                    t(
                        "Uses master and Azure defaults. Charges may apply.",
                        "Usa master y valores de Azure. Puede generar cargos.",
                    )
                } else {
                    t(
                        "Create on the selected SQL Server instance.",
                        "Crear en la instancia SQL Server seleccionada.",
                    )
                },
                t("Create", "Crear"),
            ),
            Dialog::Filter => (
                t("Filter objects", "Filtrar objetos"),
                t("Schema or name contains", "El esquema o nombre contiene"),
                t(
                    "Leave blank to show all objects.",
                    "Deja el campo vacío para ver todos los objetos.",
                ),
                t("Apply", "Aplicar"),
            ),
            Dialog::Settings => (
                PROVIDERS[agent],
                t("Model ID", "ID del modelo"),
                if agent < 2 {
                    t(
                        "Use auto for the default model on your plan.",
                        "Usa auto para el modelo predeterminado de tu plan.",
                    )
                } else if agent == 2 {
                    t(
                        "Use an installed model on port 11434.",
                        "Usa un modelo instalado en el puerto 11434.",
                    )
                } else {
                    t(
                        "Keys entered here are held in memory until exit.",
                        "La clave se conserva en memoria hasta salir.",
                    )
                },
                t("Save", "Guardar"),
            ),
            Dialog::Clone => (
                t("Clone repository", "Clonar repositorio"),
                "HTTPS URL",
                t(
                    "Choose a parent folder next. Git handles sign-in.",
                    "Elige la carpeta de destino. Git gestiona el acceso.",
                ),
                t("Next", "Siguiente"),
            ),
            Dialog::Attach => (
                t("Connect remote", "Conectar remoto"),
                "HTTPS URL",
                t(
                    "Add origin to this repository. Existing remotes are preserved.",
                    "Agrega origin al repositorio y conserva los remotos existentes.",
                ),
                t("Connect", "Conectar"),
            ),
            Dialog::Init => (
                t("Create Git repository", "Crear repositorio Git"),
                "",
                t(
                    "Choose a folder to initialize with git init.",
                    "Elige una carpeta para iniciar con git init.",
                ),
                t("Choose", "Elegir"),
            ),
            Dialog::Commit => (
                t("Commit current script", "Confirmar script actual"),
                t("Message", "Mensaje"),
                t(
                    "Commit just the saved SQL file shown below.",
                    "Confirma solo el archivo SQL guardado que se indica.",
                ),
                t("Commit", "Confirmar"),
            ),
            // Pull and Push stay Git's terms in Spanish, as in the panel and the Git menu.
            Dialog::Pull => (
                t("Git pull", "Hacer pull (fast-forward)"),
                "",
                t(
                    "Update local files by fast-forward only. Reopen old tabs.",
                    "Actualiza los archivos locales. Vuelve a abrir las pestañas.",
                ),
                "Pull",
            ),
            Dialog::Push => (
                t("Git push", "Hacer push"),
                "",
                t(
                    "Push the current branch and its commits to origin.",
                    "Publica la rama actual y sus commits en origin.",
                ),
                "Push",
            ),
            Dialog::Snippet if s.snippets.editing.is_some() => (
                t("Edit snippet", "Editar fragmento"),
                t("Title", "Título"),
                t(
                    "The SQL stays. Save a selection with this prefix to replace it.",
                    "El SQL se mantiene. Guarda una selección con este prefijo para cambiarlo.",
                ),
                t("Save", "Guardar"),
            ),
            Dialog::Snippet => (
                t(
                    "Save selection as snippet",
                    "Guardar selección como fragmento",
                ),
                t("Title", "Título"),
                t(
                    "Type the prefix and press Ctrl+Space to insert it. Saving never runs it.",
                    "Escribe el prefijo y pulsa Ctrl+Espacio para insertarlo. Guardar no lo ejecuta.",
                ),
                t("Save", "Guardar"),
            ),
            Dialog::GoToLine => (
                t("Go to line", "Ir a la línea"),
                t("Line number", "Número de línea"),
                t(
                    "Numbers outside the script go to its first or last line.",
                    "Un número fuera del script lleva a su primera o última línea.",
                ),
                t("Go", "Ir"),
            ),
        };
        self.panel(r(x, y, w, h));
        self.text(r(x + 22., y + 18., w - 48., 25.), title, INK, 18., true);
        self.text(r(x + 22., y + 56., w - 44., 21.), help, DIM, 13.5, false);
        let detail = match p.kind {
            Dialog::Database => db.profile.server.clone(),
            Dialog::Commit => s
                .doc()
                .path
                .as_ref()
                .map(|f| f.display().to_string())
                .unwrap_or_default(),
            // Name the machine or folder the commits come from or go to.
            Dialog::Push | Dialog::Pull => s
                .desk
                .repo
                .as_ref()
                .map(|repo| {
                    // The count comes first, so a clipped line still shows it.
                    let remote = match (&p.kind, repo.push_to.as_slice()) {
                        (Dialog::Push, [_, _, ..]) => format!(
                            "{} {}: {}",
                            repo.push_to.len(),
                            t("destinations", "destinos"),
                            repo.push_to.join(" + ")
                        ),
                        (Dialog::Push, _) => repo.push_to.concat(),
                        _ => repo.pull_from.clone(),
                    };
                    if remote.is_empty() {
                        format!("{} · {}", repo.branch, repo.root.display())
                    } else {
                        format!("{} → {remote}", repo.branch)
                    }
                })
                .unwrap_or_default(),
            Dialog::Settings if agent == 0 => "ChatGPT · Codex CLI".into(),
            Dialog::Settings if agent == 1 => "Claude · Claude Code".into(),
            Dialog::Settings if agent == 3 => "OPENAI_API_KEY".into(),
            Dialog::Settings if agent == 4 => "ANTHROPIC_API_KEY".into(),
            Dialog::GoToLine => format!("{} · 1–{}", s.doc().tab_label(), s.doc().editor.lines()),
            // The first line of the SQL and its size.
            Dialog::Snippet => {
                let body = &s.snippets.body;
                let first = body.lines().map(str::trim).find(|l| !l.is_empty());
                format!(
                    "{} · {} {}",
                    first.unwrap_or_default(),
                    body.len(),
                    t("bytes", "bytes")
                )
            }
            _ => String::new(),
        };
        self.text(r(x + 22., y + 79., w - 44., 20.), detail, BLUE, 13., true);
        for i in 0..count {
            let top = y + 104. + i as f32 * 67.;
            self.label(
                x + 22.,
                top,
                w - 44.,
                if i == 0 {
                    field
                } else if p.kind == Dialog::Snippet {
                    t(
                        "Prefix: letters, digits or _",
                        "Prefijo: letras, dígitos o _",
                    )
                } else {
                    t(
                        "API key (or use environment variable)",
                        "Clave API (o usa la variable de entorno)",
                    )
                },
                INK,
            );
            self.input_box(
                r(x + 22., top + 22., w - 44., 34.),
                &p.fields[i],
                Cmd::Tool(Tool::Field(i)),
                p.focus == i,
                i == 1 && p.kind == Dialog::Settings,
                "",
            );
        }
        self.text(
            r(x + 22., y + h - 82., w - 44., 20.),
            &p.error,
            RED,
            13.,
            false,
        );
        self.button(
            r(x + w - 252., y + h - 52., 105., 34.),
            t("Cancel", "Cancelar"),
            Cmd::Dismiss,
            false,
        );
        self.button(
            r(x + w - 136., y + h - 52., 114., 34.),
            ok,
            Cmd::Tool(Tool::Accept),
            true,
        );
    }
    fn git_panel(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        let x = m.right + 16.;
        let w = m.w - x - 12.;
        let busy = s.desk.git_busy;
        let action = |tool| if busy { Cmd::Nothing } else { Cmd::Tool(tool) };
        self.tool(
            r(m.w - 67., TOP + 3., 28., 28.),
            "refresh-cw.svg",
            "",
            action(Tool::RefreshRepo),
            DIM,
        );
        self.button(
            r(x, TOP + 48., w * 0.61, 34.),
            t("Open repository", "Abrir repositorio"),
            action(Tool::ChooseRepo),
            true,
        );
        self.button(
            r(x + w * 0.61 + 7., TOP + 48., w * 0.39 - 7., 34.),
            t("Clone…", "Clonar…"),
            action(Tool::Prompt(Dialog::Clone)),
            false,
        );
        if let Some(repo) = &s.desk.repo {
            self.text(
                r(x, TOP + 98., w, 22.),
                repo.root.file_name().unwrap_or_default().to_string_lossy(),
                INK,
                16.,
                true,
            );
            self.icon(x, TOP + 126., "branch.svg", BLUE, 16.);
            self.label(
                x + 23.,
                TOP + 124.,
                w - 24.,
                if repo.branch.is_empty() {
                    "HEAD"
                } else {
                    &repo.branch
                },
                BLUE,
            );
            let mut px = x;
            for (title, kind, factor) in [
                (t("Commit tab", "Confirmar"), Dialog::Commit, 0.44),
                ("Pull", Dialog::Pull, 0.26),
                ("Push", Dialog::Push, 0.30),
            ] {
                let width = (w + 6.) * factor;
                self.button(
                    r(px, TOP + 155., width - 6., 33.),
                    title,
                    action(Tool::Prompt(kind)),
                    false,
                );
                px += width;
            }
            self.text(
                r(x, TOP + 202., w, 20.),
                format!(
                    "{}  ·  {}",
                    t("SQL files", "Archivos SQL"),
                    repo.files.len()
                ),
                DIM,
                13.,
                true,
            );
            let count = m.git_rows();
            let top = s.desk.git_top.min(repo.files.len().saturating_sub(count));
            for (idx, (path, change)) in repo.files.iter().enumerate().skip(top).take(count) {
                let area = r(
                    x - 4.,
                    TOP + 226. + (idx - top) as f32 * TREE_ROW,
                    w + 4.,
                    TREE_ROW,
                );
                let cmd = Cmd::Tool(Tool::OpenSql(idx));
                if self.hot(cmd) {
                    self.round(area, PALE, 4.);
                }
                self.hit(area, cmd);
                self.icon(x, area.y + 5., "file-code.svg", DIM, 15.);
                self.label(x + 21., area.y + 3., w - 54., path, INK);
                self.label(x + w - 27., area.y + 3., 26., change, GREEN);
            }
            self.scroller(
                m.w - 7.,
                TOP + 226.,
                count as f32 * TREE_ROW,
                top,
                count,
                repo.files.len(),
            );
        } else {
            self.button(
                r(x, TOP + 92., w, 34.),
                t("Create Git repository…", "Crear repositorio Git…"),
                action(Tool::Prompt(Dialog::Init)),
                false,
            );
            self.label(
                x,
                TOP + 151.,
                w,
                t(
                    "Open a trusted folder with SQL files.",
                    "Abre una carpeta de confianza con SQL.",
                ),
                DIM,
            );
        }
        let notice = if busy {
            t("Working…", "Procesando…")
        } else {
            &s.desk.notice
        };
        if !notice.is_empty() {
            let width = (w / 8.).max(10.) as usize;
            let chars = notice.chars().collect::<Vec<_>>();
            let lines = chars.len().div_ceil(width).clamp(1, 5);
            let start = m.end - 7. - lines as f32 * 19.;
            self.rect(r(x - 8., start - 4., w + 12., m.end - start + 4.), TOOLBAR);
            for (i, chunk) in chars.chunks(width).take(lines).enumerate() {
                self.text(
                    r(x, start + i as f32 * 19., w, 19.),
                    chunk.iter().collect::<String>(),
                    INK,
                    13.,
                    false,
                );
            }
        }
    }

    fn sign_in(&mut self, s: &Studio, state: AccountState) {
        use AccountState::*;
        let t = s.t();
        let m = self.m;
        let x = m.right + 16.;
        let w = m.w - x - 12.;
        let codex = s.doc().chat.agent == 0;
        let client = if codex { "Codex CLI" } else { "Claude Code" };
        let cli = login_command(codex);
        let y = (TOP + 118. + ((m.end - TOP - 340.) * 0.45).max(0.))
            .min((m.end - 247.).max(TOP + 102.));
        self.button(
            r(x + w - 86., TOP + 48., 86., 34.),
            t("Refresh", "Revisar"),
            Cmd::Tool(Tool::Account("status")),
            false,
        );
        self.text(
            r(x, TOP + 89., w, 20.),
            format!("{} · {client}", t("Subscription", "Suscripción")),
            DIM,
            13.,
            false,
        );
        self.icon(x, y, "lock.svg", BLUE, 23.);
        let heading = match state {
            Missing => t("Official client required", "Se necesita el cliente oficial"),
            Checking => t("Checking your session…", "Verificando tu sesión…"),
            SigningIn => t("Finish in your browser", "Continúa en tu navegador"),
            Failed => t("Check the official client", "Revisa el cliente oficial"),
            _ => t("Use your subscription", "Usa tu suscripción"),
        };
        self.text(r(x, y + 34., w, 27.), heading, INK, 18., true);
        let (first, second) = match state {
            Missing => (
                format!("{} {client}.", t("Install", "Instala")),
                t(
                    "Then return here and click Refresh.",
                    "Regresa y pulsa Revisar.",
                ),
            ),
            SigningIn => (
                format!("{} {client}.", t("Sign in through", "Autentícate en")),
                t("Return after approval.", "Regresa después de autorizar."),
            ),
            Failed => (
                t(
                    "Try this command in your terminal",
                    "Prueba este comando en la terminal",
                )
                .to_string(),
                cli,
            ),
            _ => (
                format!("{} {client}.", t("Sign in through", "Inicia sesión con")),
                t(
                    "Your plan's usage limits apply.",
                    "Se aplican los límites de tu plan.",
                ),
            ),
        };
        self.label(x, y + 72., w, first, DIM);
        self.label(x, y + 95., w, second, DIM);
        if state == Checking {
            return;
        }
        let (label, action) = match state {
            Missing => (
                t("Installation guide", "Guía de instalación"),
                Tool::Account("guide"),
            ),
            SigningIn => (t("Cancel", "Cancelar"), Tool::StopLogin),
            _ if codex => (
                t("Sign in with ChatGPT", "Iniciar sesión con ChatGPT"),
                Tool::Account("login"),
            ),
            _ => (
                t("Sign in with Claude Code", "Iniciar sesión con Claude Code"),
                Tool::Account("login"),
            ),
        };
        self.button(
            r(x, y + 132., w, 36.),
            label,
            Cmd::Tool(action),
            state != SigningIn,
        );
        self.text(
            r(x, y + 185., w, 20.),
            t(
                "The official client manages your login.",
                "El cliente oficial gestiona tu sesión.",
            ),
            DIM,
            13.,
            false,
        );
        if state != Missing && state != Failed {
            self.text(
                r(x, y + 209., w, 20.),
                format!("{} · {cli}", t("Terminal", "Terminal")),
                DIM,
                13.,
                false,
            );
        }
    }

    fn history_panel(&mut self, s: &Studio, x: f32, w: f32) {
        let t = s.t();
        let m = self.m;
        let history = &s.desk.history;
        let busy = s.doc().chat.active();
        let entries: Vec<_> = s.sessions().collect();
        let count = m.history_rows();
        let start = history.top.min(entries.len().saturating_sub(count));
        self.tool(
            r(x - 6., TOP + 42., 158., 29.),
            "chevron-left.svg",
            t("Back to chat", "Volver al chat"),
            Cmd::Tool(Tool::History),
            BLUE,
        );
        self.text(
            r(x, TOP + 79., w, 24.),
            t("Previous sessions", "Sesiones anteriores"),
            INK,
            17.,
            true,
        );
        self.icon(x, TOP + 110., "database.svg", DIM, 14.);
        let db = if s.conn().database.is_empty() {
            t("No database", "Sin base de datos")
        } else {
            &s.conn().database
        };
        self.text(r(x + 21., TOP + 107., w - 21., 20.), db, DIM, 13., false);
        let top = TOP + 135.;
        self.rect(r(x, top - 3., w, 1.), EDGE);
        if entries.is_empty() {
            let empty = if history.busy {
                t("Loading chats…", "Cargando chats…")
            } else {
                t(
                    "No saved chats for this database.",
                    "No hay chats guardados en esta base.",
                )
            };
            self.text(r(x, top + 16., w, 21.), empty, DIM, 13., false);
        }
        for (i, saved) in entries.iter().skip(start).take(count).enumerate() {
            let y = top + i as f32 * 62.;
            let selected = s.doc().chat.session.is_some_and(|(id, _)| id == saved.id);
            let cmd = Cmd::Tool(Tool::LoadChat(saved.id));
            let row = r(x - 3., y, w + 4., 58.);
            if selected || self.hot(cmd) {
                self.round(row, if selected { PALE } else { FAINT }, 5.);
            }
            if selected {
                self.round(r(row.x, y + 7., 3., 44.), BLUE, 1.5);
            }
            let provider = crate::workbench::provider_name(&saved.provider);
            let mode = if saved.ask_only {
                t("Ask", "Preguntar")
            } else {
                t("Agent", "Agente")
            };
            let stamp = chrono::DateTime::from_timestamp_millis(saved.updated)
                .map(|date| {
                    date.with_timezone(&chrono::Local)
                        .format(t("%b %d, %H:%M", "%d/%m, %H:%M"))
                        .to_string()
                })
                .unwrap_or_default();
            self.text(
                r(x + 9., y + 6., w - 46., 22.),
                saved.title(),
                if selected { BLUE } else { INK },
                14.,
                true,
            );
            self.text(
                r(x + 9., y + 30., w - 41., 20.),
                format!("{provider} · {mode} · {stamp}"),
                DIM,
                12.5,
                false,
            );
            if !busy {
                self.hit(r(row.x, y, w - 30., 58.), cmd);
                self.tool(
                    r(x + w - 30., y + 14., 28., 28.),
                    "x.svg",
                    "",
                    Cmd::Tool(Tool::Forget(saved.id)),
                    DIM,
                );
            }
        }
        self.scroller(
            m.w - 7.,
            top,
            count as f32 * 62.,
            start,
            count,
            entries.len(),
        );
        let (label, color) = if history.temporary {
            (
                t(
                    "Changes in memory only. Reopen to retry.",
                    "Solo en memoria. Reabre para reintentar.",
                ),
                RED,
            )
        } else if busy {
            (
                t(
                    "Finish the current request to switch.",
                    "Termina la solicitud para cambiar de chat.",
                ),
                DIM,
            )
        } else if history.busy {
            (t("Updating history…", "Actualizando historial…"), DIM)
        } else {
            (t("Encrypted on this device", "Cifrado en este equipo"), DIM)
        };
        self.rect(r(x, m.end - 37., w, 1.), EDGE);
        self.text(r(x, m.end - 29., w, 21.), label, color, 12.5, false);
    }

    fn chat_panel(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        let x = m.right + 16.;
        let w = m.w - x - 12.;
        let chat = &s.doc().chat;
        let agent = s.doc().chat.agent;
        let history = r(m.w - 172., TOP + 3., 101., 28.);
        if s.desk.history.open {
            self.round(history, PALE, 4.);
        }
        self.tool(
            history,
            "clock.svg",
            t("History", "Historial"),
            Cmd::Tool(Tool::History),
            if s.desk.history.temporary { RED } else { BLUE },
        );
        self.tool(
            r(m.w - 67., TOP + 3., 28., 28.),
            "plus.svg",
            "",
            if chat.active() {
                Cmd::Nothing
            } else {
                Cmd::Tool(Tool::Clear)
            },
            if chat.active() { GRAY } else { DIM },
        );
        if s.desk.history.open {
            self.history_panel(s, x, w);
            return;
        }
        let locked = s
            .desk
            .accounts
            .get(agent)
            .filter(|a| a.state != AccountState::Ready);
        let provider_width = if locked.is_some() {
            w - 94.
        } else {
            (w * 0.44).min(200.)
        };
        let model = if s.model() == "auto" {
            "Auto"
        } else {
            s.model()
        };
        let pickers = [
            (
                r(x, TOP + 48., provider_width, 34.),
                PROVIDERS[agent],
                Menu::Agent,
            ),
            (
                r(
                    x + provider_width + 8.,
                    TOP + 48.,
                    w - provider_width - 8.,
                    34.,
                ),
                model,
                Menu::Model,
            ),
        ];
        for (pick, label, menu) in pickers {
            if locked.is_some() && menu == Menu::Model {
                continue;
            }
            let cmd = Cmd::OpenMenu(menu);
            self.round(
                pick,
                if self.hot(cmd) || s.menu == Some(menu) {
                    BLUE
                } else {
                    INPUT_BORDER
                },
                5.,
            );
            self.round(r(pick.x + 1., pick.y + 1., pick.w - 2., 32.), SURFACE, 4.);
            self.text(
                r(pick.x + 10., pick.y + 7., pick.w - 36., 21.),
                label,
                INK,
                13.5,
                menu == Menu::Agent,
            );
            self.icon(
                pick.x + pick.w - 24.,
                pick.y + 9.,
                "chevron-down.svg",
                DIM,
                15.,
            );
            if !chat.active() {
                self.hit(pick, cmd);
            }
        }
        if let Some(account) = locked {
            self.sign_in(s, account.state);
            return;
        }
        let status = match agent {
            0 | 1 => t("Signed in", "Sesión iniciada"),
            2 => t("Local model", "Modelo local"),
            _ => t("API access", "Acceso por API"),
        };
        self.text(r(x, TOP + 90., w - 122., 20.), status, DIM, 13., false);
        if agent < 2 && !chat.active() {
            self.tool(
                r(x + w - 116., TOP + 86., 26., 26.),
                "refresh-cw.svg",
                "",
                Cmd::Tool(Tool::Account("status")),
                BLUE,
            );
        }
        if !chat.active() {
            self.button(
                r(x + w - 84., TOP + 86., 84., 25.),
                t("Settings", "Ajustes"),
                Cmd::Tool(Tool::Prompt(Dialog::Settings)),
                false,
            );
        }
        self.chat_body(s, x, w);
        let y = m.end - 137.;
        self.rect(r(x - 8., y - 2., w + 12., 139.), EXPLORER);
        if !chat.error.is_empty() {
            let err: Vec<_> = chat.error.chars().collect();
            let width = (w / 8.).max(10.) as usize;
            self.rect(r(x - 4., y - 53., w + 4., 56.), EXPLORER);
            for (i, line) in err.chunks(width).take(4).enumerate() {
                self.text(
                    r(x, y - 52. + i as f32 * 19., w, 19.),
                    line.iter().collect::<String>(),
                    RED,
                    13.,
                    false,
                );
            }
        } else if let Some(live) = &chat.live {
            let elapsed = live.started.elapsed();
            let step = (elapsed.as_millis() / 240) % 3;
            for i in 0..3 {
                self.round(
                    r(x + 3. + i as f32 * 7., y + 12., 5., 5.),
                    if i == step { BLUE } else { INPUT_BORDER },
                    2.5,
                );
            }
            self.text(
                r(x + 30., y + 4., w - 86., 21.),
                live.label(t),
                BLUE,
                13.5,
                true,
            );
            let secs = elapsed.as_secs();
            self.text(
                r(x + w - 47., y + 4., 47., 21.),
                format!("{:02}:{:02}", secs / 60, secs % 60),
                DIM,
                13.,
                false,
            );
        } else if chat.running() {
            self.label(x, y + 4., w, t("Running SQL…", "Ejecutando SQL…"), BLUE);
        } else if chat.last().is_some() {
            self.tool(
                r(x, y, 96., 30.),
                "copy.svg",
                t("Copy", "Copiar"),
                Cmd::Tool(Tool::CopyAnswer),
                DIM,
            );
            if chat.failed_read(&s.conn().database).is_some() && s.conn().driver.is_some() {
                self.tool(
                    r(x + 98., y, w - 98., 30.),
                    "sparkles.svg",
                    t("Fix with Agent", "Corregir con agente"),
                    Cmd::Tool(Tool::Repair),
                    BLUE,
                );
            } else if !chat.ask_only
                && chat.execution.as_ref().is_some_and(|e| {
                    e.database == s.conn().database
                        && !e.share
                        && e.result.as_ref().is_some_and(|r| r.error.is_none())
                })
            {
                self.tool(
                    r(x + 98., y, w - 98., 30.),
                    "sparkles.svg",
                    t("Send preview", "Enviar vista previa"),
                    Cmd::Tool(Tool::ExplainResult),
                    BLUE,
                );
            }
        }
        let check = r(x, y + 40., 15., 15.);
        let attached = chat.context || chat.plan.is_some() || chat.failure.is_some();
        self.round(check, if attached { PRIMARY } else { BORDER }, 3.);
        if attached {
            self.icon(x + 1., y + 41., "check.svg", WHITE, 13.);
        } else {
            self.round(r(x + 1., y + 41., 13., 13.), SURFACE, 2.);
        }
        if let Some(plan) = &chat.plan {
            // A visible attachment: what goes with the next message, and how to remove it.
            self.icon(x + 23., y + 39., "activity.svg", BLUE, 15.);
            self.text(
                r(x + 44., y + 37., w - 45., 21.),
                format!(
                    "{} · {} · {:.1} KiB",
                    t("Execution plan", "Plan de ejecución"),
                    plan.tab,
                    plan.bytes as f32 / 1024.
                ),
                INK,
                13.,
                false,
            );
            if !chat.active() {
                self.hit(r(x, y + 34., w, 26.), Cmd::Tool(Tool::DropPlan));
            }
            if chat.error.is_empty()
                && chat.live.is_none()
                && !chat.running()
                && chat.last().is_none()
            {
                self.text(
                    r(x, y + 6., w, 20.),
                    t(
                        "Actual counts and parameters go only if you share results.",
                        "Conteos reales y parámetros: solo si compartes resultados.",
                    ),
                    DIM,
                    12.,
                    false,
                );
            }
        } else if let Some(failure) = &chat.failure {
            // The error and the SQL that ran, until sent or removed.
            self.icon(x + 23., y + 39., "terminal.svg", RED, 15.);
            self.text(
                r(x + 44., y + 37., w - 45., 21.),
                format!(
                    "{} · {} · {:.1} KiB",
                    failure.header(),
                    failure.tab,
                    failure.bytes as f32 / 1024.
                ),
                INK,
                13.,
                false,
            );
            if !chat.active() {
                self.hit(r(x, y + 34., w, 26.), Cmd::Tool(Tool::DropError));
            }
            if chat.error.is_empty()
                && chat.live.is_none()
                && !chat.running()
                && chat.last().is_none()
            {
                self.text(
                    r(x, y + 6., w, 20.),
                    t(
                        "The error and the SQL that ran go with your message.",
                        "El error y el SQL ejecutado van con tu mensaje.",
                    ),
                    DIM,
                    12.,
                    false,
                );
            }
        } else {
            let context = if s.doc().editor.selected().is_empty() {
                t("Attach current tab", "Adjuntar pestaña")
            } else {
                t("Attach selection", "Adjuntar selección")
            };
            self.text(
                r(x + 23., y + 37., w - 24., 21.),
                format!("{context} · {}", s.doc().tab_label()),
                INK,
                13.,
                false,
            );
            self.hit(r(x, y + 34., w, 26.), Cmd::Tool(Tool::Context));
        }
        self.input_box(
            r(x, y + 66., w, 35.),
            &chat.input,
            Cmd::Tool(Tool::Compose),
            s.desk.composing,
            false,
            t("Ask a question…", "Escribe una pregunta…"),
        );
        let pending = chat.active();
        self.tool(
            r(x + w - 106., y + 104., 106., 31.),
            if pending { "square.svg" } else { "play.svg" },
            if pending {
                t("Stop", "Detener")
            } else {
                t("Send", "Enviar")
            },
            if chat.running() || chat.database_task() {
                Cmd::Stop
            } else {
                Cmd::Tool(if pending { Tool::Cancel } else { Tool::Send })
            },
            if pending { RED } else { BLUE },
        );
        self.text(
            r(x, y + 111., w - 109., 20.),
            if agent == 0 {
                "ChatGPT · Codex CLI"
            } else if agent == 1 {
                "Claude Code"
            } else if agent == 2 {
                "127.0.0.1 · Ollama"
            } else if agent == 4 {
                "api.anthropic.com"
            } else {
                "api.openai.com"
            },
            DIM,
            12.,
            false,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::login_command;

    #[test]
    fn the_terminal_hint_is_the_sign_in_the_driver_runs() {
        // Claude needs the subscription login, which --claudeai selects.
        assert_eq!(login_command(false), "claude auth login --claudeai");
        assert_eq!(login_command(true), "codex login");
        let driver = include_str!("../../driver/Subscriptions.cs");
        assert!(driver.contains(r#"codex ? ["login"] : ["auth", "login", "--claudeai"]"#));
    }
}
