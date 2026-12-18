use crate::{
    catalog::Destination,
    repository::{Operation, Repo},
    studio::{Ctx, Document, Status, Studio},
};
use sql_studio::{
    db::{Bridge, ChatMessage, DbObject, Request},
    editor::Editor,
    preferences::Translate,
};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};
use warpui::{clipboard::ClipboardContent, platform::FilePickerConfiguration};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Panel {
    Chat,
    Git,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dialog {
    Database,
    Filter,
    Settings,
    Clone,
    Attach,
    Commit,
    Push,
    Pull,
    Init,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Toggle(Panel),
    ClosePanel,
    Prompt(Dialog),
    Field(usize),
    Accept,
    ClearFilter,
    ChooseRepo,
    RefreshRepo,
    OpenSql(usize),
    CloseRepo,
    Agent(usize),
    Context,
    Compose,
    Send,
    Clear,
    Insert,
    CopyAnswer,
    Cancel,
}

pub const PROVIDERS: [&str; 3] = ["OpenAI", "Claude", "Ollama"];
const MODELS: [&str; 3] = ["gpt-5-mini", "claude-sonnet-4-6", "llama3.2"];

pub struct Prompt {
    pub kind: Dialog,
    pub fields: [Editor; 2],
    pub focus: usize,
    pub error: String,
}
impl Prompt {
    pub fn count(&self, agent: usize) -> usize {
        match self.kind {
            Dialog::Settings if agent < 2 => 2,
            Dialog::Push | Dialog::Pull | Dialog::Init => 0,
            _ => 1,
        }
    }
}

pub struct Desk {
    pub panel: Option<Panel>,
    pub width: f32,
    pub prompt: Option<Prompt>,
    pub composing: bool,
    pub object: Option<DbObject>,
    pub action: &'static str,
    pub destination: Destination,
    pub models: [String; 3],
    keys: [String; 3],
    pub repo: Option<Repo>,
    pub git_busy: bool,
    pub notice: String,
    pub git_top: usize,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            panel: None,
            width: 348.,
            prompt: None,
            composing: false,
            object: None,
            action: "",
            destination: Destination::Editor,
            models: MODELS.map(str::to_owned),
            keys: Default::default(),
            repo: None,
            git_busy: false,
            notice: String::new(),
            git_top: 0,
        }
    }
}

#[derive(Default)]
pub struct Chat {
    pub agent: usize,
    pub input: Editor,
    pub context: bool,
    pub history: Vec<ChatMessage>,
    pub error: String,
    pub pending: Option<(u64, Bridge)>,
    pub scroll: usize,
}

impl Chat {
    pub fn can_insert(&self) -> bool {
        self.last().and_then(fenced_sql).is_some()
    }
    pub fn last(&self) -> Option<&str> {
        self.history
            .iter()
            .rev()
            .find(|m| m.role == "assistant")
            .map(|m| m.content.as_str())
    }
}

fn fenced_sql(answer: &str) -> Option<&str> {
    answer
        .split("\x60\x60\x60")
        .skip(1)
        .step_by(2)
        .find_map(|part| {
            let (kind, code) = part.split_once('\n')?;
            matches!(
                kind.trim().to_ascii_lowercase().as_str(),
                "" | "sql" | "tsql" | "t-sql" | "sqlite"
            )
            .then_some(code.trim())
            .filter(|s| !s.is_empty())
        })
}

impl Studio {
    pub fn tool(&mut self, tool: Tool, ctx: &mut Ctx<'_>) {
        use Tool::*;
        let t = self.t();
        self.desk.composing = false;
        match tool {
            Toggle(panel) => {
                self.desk.panel = if self.desk.panel == Some(panel) {
                    None
                } else {
                    Some(panel)
                };
            }
            ClosePanel => self.desk.panel = None,
            Prompt(kind) => {
                let mut fields: [Editor; 2] = Default::default();
                match kind {
                    Dialog::Filter => fields[0] = Editor::new(&self.conn().filter),
                    Dialog::Settings => {
                        fields[0] = Editor::new(&self.desk.models[self.doc().chat.agent]);
                        fields[1] = Editor::new(&self.desk.keys[self.doc().chat.agent]);
                    }
                    Dialog::Database
                        if self.conn().busy
                            || self.conn().driver.is_none()
                            || self.conn().demo() =>
                    {
                        return;
                    }
                    Dialog::Commit if self.doc().dirty || self.doc().path.is_none() => {
                        self.desk.notice = t(
                            "Save this tab in the repository first.",
                            "Primero guarda la pestaña en el repositorio.",
                        )
                        .into();
                        self.desk.panel = Some(Panel::Git);
                        return;
                    }
                    _ => {}
                }
                self.desk.prompt = Some(crate::workbench::Prompt {
                    kind,
                    fields,
                    focus: 0,
                    error: String::new(),
                });
                self.grid_focus = false;
            }
            Field(i) => {
                if let Some(p) = &mut self.desk.prompt {
                    p.focus = i;
                }
            }
            Accept => self.accept(ctx),
            ClearFilter => {
                let c = self.conn_mut();
                c.filter_objects(String::new());
                self.tree_top = 0;
            }
            ChooseRepo => self.choose_folder(Operation::Open, ctx),
            RefreshRepo => self.git(Operation::Open, ctx),
            CloseRepo if !self.desk.git_busy => {
                self.desk.repo = None;
                self.desk.notice.clear();
                self.desk.git_top = 0;
            }
            OpenSql(i) => {
                if let Some(repo) = &self.desk.repo {
                    match repo.read(i) {
                        Ok((path, sql)) => {
                            let name = path
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned();
                            let mut doc = Document::new(name, sql.trim_start_matches('\u{feff}'));
                            doc.path = Some(path);
                            self.conn_mut().add_tab(doc);
                            self.grid_focus = false;
                        }
                        Err(e) => self.desk.notice = e.to_string(),
                    }
                }
            }
            Agent(i) if i < PROVIDERS.len() && i != self.doc().chat.agent => {
                // An explicit provider change only resets the current tab's conversation.
                let chat = &mut self.doc_mut().chat;
                *chat = Chat {
                    agent: i,
                    input: std::mem::take(&mut chat.input),
                    ..Default::default()
                };
            }
            Context => self.doc_mut().chat.context = !self.doc().chat.context,
            Clear => {
                self.doc_mut().chat = Chat {
                    agent: self.doc().chat.agent,
                    ..Default::default()
                }
            }
            Compose => {
                self.desk.composing = true;
                self.grid_focus = false;
            }
            Send => {
                self.desk.composing = true;
                self.ask(ctx);
            }
            Cancel => {
                self.doc_mut().chat.pending = None;
            }
            Insert => {
                if let Some(code) = self
                    .doc()
                    .chat
                    .last()
                    .and_then(fenced_sql)
                    .map(str::to_owned)
                {
                    self.insert(&code);
                }
            }
            CopyAnswer => {
                if let Some(a) = self.doc().chat.last() {
                    ctx.clipboard()
                        .write(ClipboardContent::plain_text(a.to_owned()));
                    self.doc_mut().status = Status::Copied;
                }
            }
            _ => {}
        }
    }

    fn accept(&mut self, ctx: &mut Ctx<'_>) {
        let Some(mut form) = self.desk.prompt.take() else {
            return;
        };
        let text = form.fields[0].text.trim().to_owned();
        let t = self.t();
        let agent = self.doc().chat.agent;
        if form.count(agent) > 0 && text.is_empty() && form.kind != Dialog::Filter {
            form.error = t("Enter a value.", "Indica un valor.").into();
            self.desk.prompt = Some(form);
            return;
        }
        match form.kind {
            Dialog::Database => {
                if text.encode_utf16().count() > 128 || text.chars().any(char::is_control) {
                    form.error = t("Use up to 128 characters.", "Usa hasta 128 caracteres.").into();
                    self.desk.prompt = Some(form);
                    return;
                }
                if self.conn().driver.is_none() || self.conn().busy {
                    return;
                }
                self.new_tab(self.current);
                self.request(Request::Create { database: text }, ctx);
            }
            Dialog::Filter => {
                let c = self.conn_mut();
                c.filter_objects(text);
                self.tree_top = 0;
            }
            Dialog::Settings => {
                self.desk.models[agent] = text;
                self.desk.keys[agent] = form.fields[1].text.trim().to_owned();
            }
            Dialog::Attach => self.git(Operation::Attach(text), ctx),
            Dialog::Clone => self.choose_folder(Operation::Clone(text), ctx),
            Dialog::Init => self.choose_folder(Operation::Init, ctx),
            Dialog::Commit => {
                if let Some(path) = self.doc().path.clone() {
                    self.git(Operation::Commit(path, text), ctx);
                }
            }
            Dialog::Pull => self.git(Operation::Pull, ctx),
            Dialog::Push => self.git(Operation::Push, ctx),
        }
    }
    fn choose_folder(&mut self, op: Operation, ctx: &mut Ctx<'_>) {
        if self.desk.git_busy {
            return;
        }
        self.desk.panel = Some(Panel::Git);
        ctx.open_file_picker(
            move |paths, ctx| {
                let Some(handle) = ctx.handle().upgrade(ctx) else {
                    return;
                };
                handle.update(ctx, |s, ctx| {
                    match paths {
                        Ok(paths) => {
                            if let Some(path) = paths.into_iter().next() {
                                s.run_git(path.into(), op, ctx);
                            }
                        }
                        Err(e) => s.desk.notice = e.to_string(),
                    }
                    ctx.notify();
                });
            },
            FilePickerConfiguration::new().folders_only(),
        );
    }
    fn git(&mut self, op: Operation, ctx: &mut Ctx<'_>) {
        if let Some(repo) = &self.desk.repo {
            self.run_git(repo.root.clone(), op, ctx);
        }
    }
    fn run_git(&mut self, path: PathBuf, op: Operation, ctx: &mut Ctx<'_>) {
        if self.desk.git_busy {
            return;
        }
        self.desk.git_busy = true;
        self.desk.panel = Some(Panel::Git);
        self.desk.notice.clear();
        let (tx, rx) = futures::channel::oneshot::channel();
        std::thread::spawn(move || {
            let _ = tx.send(Repo::run(path, op));
        });
        ctx.spawn(rx, |s, result, ctx| {
            s.desk.git_busy = false;
            match result {
                Ok(Ok(repo)) => {
                    s.desk.repo = Some(repo);
                    s.desk.git_top = 0;
                    s.desk.notice = s.t()("Repository updated", "Repositorio actualizado").into();
                }
                Ok(Err(e)) => s.desk.notice = e.to_string(),
                Err(e) => s.desk.notice = e.to_string(),
            }
            ctx.notify();
        });
    }

    fn ask(&mut self, ctx: &mut Ctx<'_>) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let t = self.t();
        let chat = &self.doc().chat;
        if chat.pending.is_some() || chat.input.text.trim().is_empty() {
            return;
        }
        let provider = self.doc().chat.agent;
        let context = if chat.context {
            let text = self.doc().editor.script();
            if text.len() > 32768 {
                self.doc_mut().chat.error = t(
                    "Select up to 32 KiB of SQL.",
                    "Selecciona hasta 32 KiB de SQL.",
                )
                .into();
                return;
            }
            format!(
                "{}\n{}",
                if self.conn().demo() {
                    "SQLite"
                } else {
                    "SQL Server"
                },
                text
            )
        } else {
            String::new()
        };
        let bridge = match Bridge::open(t) {
            Ok(b) => b,
            Err(e) => {
                self.doc_mut().chat.error = e.to_string();
                return;
            }
        };
        let mut messages = chat.history.clone();
        messages.push(ChatMessage {
            role: "user".into(),
            content: chat.input.text.trim().into(),
        });
        while messages.len() > 11
            || messages.iter().map(|m| m.content.len()).sum::<usize>() > 96000 && messages.len() > 2
        {
            messages.drain(..2);
        }
        let request = Request::Chat {
            provider: PROVIDERS[provider].to_lowercase(),
            model: self.desk.models[provider].clone(),
            key: self.desk.keys[provider].clone(),
            messages: messages.clone(),
            context,
        };
        let task = bridge.send_localized(request, self.preferences.language);
        let ticket = TICKET.fetch_add(1, Ordering::Relaxed);
        let chat = &mut self.doc_mut().chat;
        chat.error.clear();
        chat.scroll = 0;
        chat.pending = Some((ticket, bridge));
        chat.context = false;
        ctx.spawn(task, move |s, response, ctx| {
            let Some(d) = s
                .connections
                .iter_mut()
                .flat_map(|c| &mut c.tabs)
                .find(|d| d.chat.pending.as_ref().is_some_and(|(id, _)| *id == ticket))
            else {
                return;
            };
            let chat = &mut d.chat;
            chat.pending = None;
            match response {
                Ok(r) => {
                    if let Some(answer) = r.answer {
                        if chat.input.text.trim() == messages.last().unwrap().content {
                            chat.input = Editor::default();
                        }
                        messages.push(ChatMessage {
                            role: "assistant".into(),
                            content: answer,
                        });
                        chat.history = messages;
                    } else {
                        chat.error = r.error.unwrap_or_else(|| "Empty response".into());
                    }
                }
                Err(e) => chat.error = e.to_string(),
            }
            ctx.notify();
        });
    }

    pub fn extra_editor(&mut self) -> Option<&mut Editor> {
        let agent = self.doc().chat.agent;
        if let Some(form) = &mut self.desk.prompt {
            if form.count(agent) == 0 {
                return None;
            }
            return Some(&mut form.fields[form.focus]);
        }
        if self.desk.composing {
            return Some(&mut self.connections[self.current].doc_mut().chat.input);
        }
        None
    }

    pub fn extra_cols(&self) -> usize {
        let m = self.metrics();
        let w = if self.desk.prompt.is_some() {
            m.form_w - 64.
        } else {
            m.w - m.right - 55.
        };
        (w / self.fonts.advance).max(1.) as usize
    }
}

pub fn create_title(azure: bool, t: Translate) -> &'static str {
    if azure {
        t("New Database Azure", "Nueva base de datos Azure")
    } else {
        t("New Database", "Nueva base de datos")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn insert_only_sql_from_an_answer() {
        assert_eq!(
            fenced_sql("Review\n\x60\x60\x60sql\nSELECT 42;\n\x60\x60\x60\nEnd"),
            Some("SELECT 42;")
        );
        assert!(fenced_sql("No code").is_none());
        assert!(fenced_sql("\x60\x60\x60sh\necho hi\n\x60\x60\x60").is_none());
    }
}
