use super::*;
use crate::workbench::{AccountState, PROVIDERS, create_title};
use sql_studio::editor::Editor;

pub(crate) fn chat_lines(s: &Studio) -> Vec<(String, bool)> {
    let m = s.metrics();
    let width = ((m.w - m.right - 44.) / 8.6).max(10.) as usize;
    let t = s.t();
    let chat = &s.doc().chat;
    let mut rows = Vec::new();
    for message in &chat.history {
        let title = if message.role == "user" {
            t("You", "Tú")
        } else {
            PROVIDERS[s.doc().chat.agent]
        };
        rows.push((title.to_string(), true));
        for line in message.content.lines() {
            let chars = line.chars().collect::<Vec<_>>();
            if chars.is_empty() {
                rows.push((String::new(), false));
            }
            for part in chars.chunks(width) {
                rows.push((part.iter().collect(), false));
            }
        }
        rows.push((String::new(), false));
    }
    rows
}

impl Canvas<'_> {
    fn input_box(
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
            r(x + 39., TOP + 8., w - 122., 21.),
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
                "Commit",
            ),
            Dialog::Pull => (
                "Git pull",
                "",
                t(
                    "Update local files by fast-forward only. Reopen old tabs.",
                    "Actualiza los archivos locales. Vuelve a abrir las pestañas.",
                ),
                "Pull",
            ),
            Dialog::Push => (
                "Git push",
                "",
                t(
                    "Push the current branch and its commits to origin.",
                    "Publicar la rama actual y sus commits en origin.",
                ),
                "Push",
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
            Dialog::Push | Dialog::Pull => s
                .desk
                .repo
                .as_ref()
                .map(|repo| format!("{} · {}", repo.branch, repo.root.display()))
                .unwrap_or_default(),
            Dialog::Settings if agent == 0 => "ChatGPT · Codex CLI".into(),
            Dialog::Settings if agent == 1 => "Claude · Claude Code".into(),
            Dialog::Settings if agent == 3 => "OPENAI_API_KEY".into(),
            Dialog::Settings if agent == 4 => "ANTHROPIC_API_KEY".into(),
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
                i == 1,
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
        let cli = if codex {
            "codex login"
        } else {
            "claude auth login"
        };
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

    fn chat_panel(&mut self, s: &Studio) {
        let t = s.t();
        let m = self.m;
        let x = m.right + 16.;
        let w = m.w - x - 12.;
        let chat = &s.doc().chat;
        let agent = s.doc().chat.agent;
        self.tool(
            r(m.w - 67., TOP + 3., 28., 28.),
            "plus.svg",
            "",
            Cmd::Tool(Tool::Clear),
            DIM,
        );
        let pick = r(x, TOP + 48., w - 94., 34.);
        self.round(pick, INPUT_BORDER, 5.);
        self.round(r(x + 1., pick.y + 1., pick.w - 2., 32.), SURFACE, 4.);
        self.text(
            r(x + 10., pick.y + 7., pick.w - 36., 21.),
            if agent == 2 {
                "Ollama · local"
            } else {
                PROVIDERS[agent]
            },
            INK,
            14.,
            true,
        );
        self.icon(x + pick.w - 25., pick.y + 9., "chevron-down.svg", DIM, 15.);
        self.hit(pick, Cmd::OpenMenu(Menu::Agent));
        if let Some(account) = s.desk.accounts.get(agent)
            && account.state != AccountState::Ready
        {
            self.sign_in(s, account.state);
            return;
        }
        self.button(
            r(x + w - 86., pick.y, 86., 34.),
            t("Settings", "Ajustes"),
            Cmd::Tool(Tool::Prompt(Dialog::Settings)),
            false,
        );
        self.text(
            r(x, TOP + 90., w, 19.),
            if agent < 2 {
                format!(
                    "{} · {}",
                    t("Signed in", "Sesión iniciada"),
                    s.desk.models[agent]
                )
            } else {
                s.desk.models[agent].clone()
            },
            DIM,
            13.,
            false,
        );
        if agent < 2 {
            self.tool(
                r(x + w - 28., TOP + 86., 26., 26.),
                "refresh-cw.svg",
                "",
                Cmd::Tool(Tool::Account("status")),
                BLUE,
            );
        }
        self.rect(r(x, TOP + 116., w, 1.), EDGE);
        let rows = chat_lines(s);
        let count = m.chat_rows();
        if rows.is_empty() {
            let y = TOP + 136. + ((m.end - TOP - 420.) / 2.).max(0.);
            self.icon(x, y, "sparkles.svg", BLUE, 25.);
            self.text(
                r(x, y + 35., w, 26.),
                t("Ask about your SQL", "Pregunta sobre tu SQL"),
                INK,
                18.,
                true,
            );
            self.label(
                x,
                y + 70.,
                w,
                t(
                    "Explain a query or suggest an index.",
                    "Explica una consulta o sugiere un índice.",
                ),
                DIM,
            );
            self.label(
                x,
                y + 94.,
                w,
                t(
                    "Review suggestions before running them.",
                    "Revisa el SQL antes de ejecutarlo.",
                ),
                DIM,
            );
        } else {
            let start = rows.len().saturating_sub(count + chat.scroll);
            for (i, (line, title)) in rows.iter().skip(start).take(count).enumerate() {
                let a = r(x, TOP + 127. + i as f32 * 21., w - 8., 21.);
                if *title {
                    self.text(a, line, BLUE, 13., true);
                } else {
                    self.part(
                        a,
                        Text::new(line.clone(), self.fonts.mono, 13.5)
                            .soft_wrap(false)
                            .with_color(INK.color(self.theme))
                            .finish(),
                    );
                }
            }
            self.scroller(
                m.w - 7.,
                TOP + 127.,
                count as f32 * 21.,
                start,
                count,
                rows.len(),
            );
        }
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
        } else if chat.pending.is_some() {
            self.label(
                x,
                y + 4.,
                w,
                t("Waiting for the model…", "Esperando al modelo…"),
                BLUE,
            );
        } else if chat.last().is_some() {
            self.tool(
                r(x, y, w / 2., 30.),
                "copy.svg",
                t("Copy", "Copiar"),
                Cmd::Tool(Tool::CopyAnswer),
                DIM,
            );
            if chat.can_insert() {
                self.tool(
                    r(x + w / 2., y, w / 2., 30.),
                    "file-plus.svg",
                    t("Insert SQL", "Insertar SQL"),
                    Cmd::Tool(Tool::Insert),
                    BLUE,
                );
            }
        }
        let check = r(x, y + 40., 15., 15.);
        self.round(check, if chat.context { PRIMARY } else { BORDER }, 3.);
        if chat.context {
            self.icon(x + 1., y + 41., "check.svg", WHITE, 13.);
        } else {
            self.round(r(x + 1., y + 41., 13., 13.), SURFACE, 2.);
        }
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
        self.input_box(
            r(x, y + 66., w, 35.),
            &chat.input,
            Cmd::Tool(Tool::Compose),
            s.desk.composing,
            false,
            t("Ask a question…", "Escribe una pregunta…"),
        );
        let pending = chat.pending.is_some();
        self.tool(
            r(x + w - 106., y + 104., 106., 31.),
            if pending { "square.svg" } else { "play.svg" },
            if pending {
                t("Stop", "Detener")
            } else {
                t("Send", "Enviar")
            },
            Cmd::Tool(if pending { Tool::Cancel } else { Tool::Send }),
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
