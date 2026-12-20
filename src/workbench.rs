mod explain;
mod progress;
mod sessions;
pub use explain::{ErrorAttachment, Failure};
pub use progress::Live;

use crate::{
    catalog::Destination,
    chat::{Block, BlockId, Execution, Turn},
    repository::{Operation, Outcome, Repo, Review},
    studio::{Ctx, Document, Status, Studio},
};
use sql_studio::{
    db::{Bridge, ChatMessage, DbObject, Request},
    editor::Editor,
    history::{Change, Id, Scope},
    preferences::Translate,
};
use std::{
    collections::HashSet,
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
    GoToLine,
    /// Save selection as snippet, or Edit in the snippet picker.
    Snippet,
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
    TrustRepo,
    Agent(usize),
    Model(usize),
    Task,
    TaskMode(bool),
    Trace(u64),
    Account(&'static str),
    StopLogin,
    Context,
    Compose,
    Send,
    Clear,
    History,
    Steps,
    LoadChat(Id),
    Forget(Id),
    Mode(bool),
    RunBlock(BlockId),
    InsertBlock(BlockId),
    CopyBlock(BlockId),
    AllowWrite,
    SharePreview,
    ExplainResult,
    /// Opens the chat with the current plan attached. Sends nothing.
    ExplainPlan,
    /// Removes the plan attachment from the composer.
    DropPlan,
    /// Opens the chat with the last run's error attached. Sends nothing.
    ExplainError,
    /// Removes the error attachment from the composer.
    DropError,
    Repair,
    ConnectDatabase,
    CopyAnswer,
    Cancel,
}

pub const PROVIDERS: [&str; 5] = [
    "ChatGPT",
    "Claude",
    "Ollama",
    "OpenAI · API",
    "Claude · API",
];
const CLIENTS: [&str; 5] = ["codex", "claude-code", "ollama", "openai", "claude"];
/// The client ID the driver knows a provider by, such as `claude-code`.
pub fn client(agent: usize) -> &'static str {
    CLIENTS.get(agent).copied().unwrap_or("?")
}
pub fn provider_name(id: &str) -> &'static str {
    CLIENTS
        .iter()
        .position(|&p| p == id)
        .map_or("?", |i| PROVIDERS[i])
}
const MODELS: [&str; 5] = [
    "auto",
    "auto",
    "llama3.2",
    "gpt-5-mini",
    "claude-sonnet-4-6",
];

#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub enum AccountState {
    #[default]
    Unknown,
    Checking,
    SigningIn,
    Ready,
    Missing,
    SignedOut,
    Failed,
}
impl AccountState {
    pub fn parse(value: Option<&str>) -> Self {
        match value {
            Some("ready") => Self::Ready,
            Some("signedout") => Self::SignedOut,
            Some("missing") => Self::Missing,
            _ => Self::Failed,
        }
    }
}
#[derive(Default)]
pub struct Account {
    pub state: AccountState,
    pending: Option<(u64, Bridge)>,
}

impl Account {
    pub fn update_status(&mut self, status: Option<&str>) {
        if self.pending.is_none() && status.is_some() {
            self.state = AccountState::parse(status);
        }
    }
}

pub struct Prompt {
    pub kind: Dialog,
    pub fields: [Editor; 2],
    pub focus: usize,
    pub error: String,
}
impl Prompt {
    pub fn count(&self, agent: usize) -> usize {
        match self.kind {
            Dialog::Settings if agent >= 3 => 2,
            Dialog::Snippet => 2,
            Dialog::Push | Dialog::Pull | Dialog::Init => 0,
            _ => 1,
        }
    }
}

pub struct Desk {
    pub panel: Option<Panel>,
    pub history: sessions::History,
    pub width: f32,
    pub prompt: Option<Prompt>,
    pub composing: bool,
    pub object: Option<DbObject>,
    pub action: &'static str,
    pub destination: Destination,
    pub accounts: [Account; 2],
    pub approval: Approval,
    pub models: [String; 5],
    keys: [String; 5],
    pub repo: Option<Repo>,
    /// A repository that waits for the user's decision before Git uses it.
    pub review: Option<Review>,
    // Roots the user accepted or the app created. Kept for this session only.
    trusted: HashSet<PathBuf>,
    pub git_busy: bool,
    pub notice: String,
    pub git_top: usize,
}

impl Default for Desk {
    fn default() -> Self {
        Self {
            panel: None,
            history: Default::default(),
            width: 348.,
            prompt: None,
            composing: false,
            object: None,
            action: "",
            destination: Destination::Editor,
            accounts: Default::default(),
            approval: Approval::default(),
            models: MODELS.map(str::to_owned),
            keys: Default::default(),
            repo: None,
            review: None,
            trusted: HashSet::new(),
            git_busy: false,
            notice: String::new(),
            git_top: 0,
        }
    }
}

fn next_turn_id() -> u64 {
    static TICKET: AtomicU64 = AtomicU64::new(1);
    TICKET.fetch_add(1, Ordering::Relaxed)
}

#[derive(Default)]
pub struct Chat {
    pub session: Option<(Id, Scope)>,
    pub live: Option<Live>,
    pub agent: usize,
    pub model: Option<String>,
    pub input: Editor,
    pub context: bool,
    pub turns: Vec<Turn>,
    pub layout: crate::ui::Transcript,
    pub ask_only: bool,
    pub execution: Option<Execution>,
    pub error: String,
    pub pending: Option<(u64, Option<Bridge>)>,
    pub scroll: usize,
    /// An execution plan attached with Explain. It leaves with the next message.
    pub plan: Option<PlanAttachment>,
    /// A run's error attached with Explain with assistant. It leaves with the
    /// next message and, like the plan, stays out of the chat archive.
    pub failure: Option<ErrorAttachment>,
}

/// An execution plan in the composer, shown until the user sends or removes
/// it. The provider receives only its text summary, and never the XML.
/// Like a SQL attachment, it stays out of the chat archive.
#[derive(Clone, Debug)]
pub struct PlanAttachment {
    pub plans: Vec<sql_studio::plan::Plan>,
    /// The tab the plan came from.
    pub tab: String,
    /// Size of the summary without shared values, for the composer.
    pub bytes: usize,
}

impl PlanAttachment {
    pub fn new(plans: &[sql_studio::plan::Plan], tab: String) -> Self {
        let plans: Vec<_> = plans
            .iter()
            .map(|p| sql_studio::plan::Plan {
                actual: p.actual,
                too_large: p.too_large,
                xml: None,
                error: p.error.clone(),
                truncated: p.truncated,
                statements: p.statements.clone(),
            })
            .collect();
        let bytes = sql_studio::plan::summary(&plans, false).len();
        Self { plans, tab, bytes }
    }

    /// What the provider receives with the question. Actual row counts and
    /// parameter values join only when the user chose to share results.
    pub fn context(&self, dialect: &str, share: bool) -> String {
        format!(
            "{dialect}\n{}",
            sql_studio::plan::summary(&self.plans, share)
        )
    }
}

impl Desk {
    /// The API key typed in Settings for a provider, kept in memory only.
    pub fn api_key(&self, agent: usize) -> &str {
        self.keys.get(agent).map_or("", String::as_str)
    }
}

impl Chat {
    pub fn code(&self, id: BlockId) -> Option<(&str, bool)> {
        let turn = self.turns.iter().find(|turn| turn.id == id.turn)?;
        match turn.blocks.get(id.index)? {
            Block::Code { text, sql, .. } => Some((text, *sql)),
            _ => None,
        }
    }
    pub fn failed_read(&self, database: &str) -> Option<&str> {
        let e = self.execution.as_ref()?;
        if e.database != database
            || e.result.as_ref()?.error.is_none()
            || !self.input.text.is_empty()
        {
            return None;
        }
        let (sql, _) = self.code(e.id)?;
        let word = sql
            .trim_start()
            .trim_start_matches(';')
            .split_ascii_whitespace()
            .next()?;
        (word.eq_ignore_ascii_case("select") || word.eq_ignore_ascii_case("with")).then_some(sql)
    }
    pub fn database_task(&self) -> bool {
        matches!(self.pending, Some((_, None)))
    }
    pub fn running(&self) -> bool {
        self.execution.as_ref().is_some_and(|e| e.result.is_none())
    }
    pub fn last(&self) -> Option<&str> {
        self.turns.last().map(|t| t.answer.content.as_str())
    }
}

#[derive(Default)]
pub struct Approval {
    pub tab: usize,
    pub reads: bool,
    pub write: bool,
    pub share: bool,
    pub top: usize,
    pub session: u64,
    pub database: String,
    /// The last row of the SQL has been on screen.
    pub end: bool,
}

impl Approval {
    /// Scrolls the SQL in the review dialog. `max` is the top of its last page.
    pub fn show(&mut self, top: usize, max: usize) {
        self.top = top.min(max);
        self.end |= self.top >= max;
    }

    /// Allow once runs a query only after its whole text has been on screen.
    pub fn reviewed(&self, max: usize) -> bool {
        self.end || self.top >= max
    }
}

impl Studio {
    pub fn model(&self) -> &str {
        let chat = &self.doc().chat;
        chat.model
            .as_deref()
            .unwrap_or(&self.desk.models[chat.agent])
    }

    pub fn model_options(&self) -> Vec<&str> {
        let presets: &[&str] = match self.doc().chat.agent {
            0 => &[
                "auto",
                "gpt-6.3-astra",
                "gpt-6.2-sol",
                "gpt-6.1-terra",
                "gpt-6-luna",
            ],
            1 => &["auto", "sonnet", "opus", "haiku"],
            2 => &["llama3.2", "qwen3", "gemma3", "deepseek-r1"],
            3 => &["gpt-5-mini", "gpt-5", "gpt-5-nano"],
            _ => &[
                "claude-sonnet-5-5",
                "claude-opus-5-5",
                "claude-haiku-5-5",
                "claude-sonnet-4-6",
            ],
        };
        let mut options = presets.to_vec();
        for name in [
            self.desk.models[self.doc().chat.agent].as_str(),
            self.model(),
        ] {
            if !options.contains(&name) {
                options.push(name);
            }
        }
        options
    }

    pub fn tool(&mut self, tool: Tool, ctx: &mut Ctx<'_>) {
        use Tool::*;
        let t = self.t();
        self.desk.composing = false;
        let agent = self.doc().chat.agent;
        match tool {
            Toggle(panel) => {
                self.desk.panel = if self.desk.panel == Some(panel) {
                    None
                } else {
                    Some(panel)
                };
            }
            Account(action) => self.check_account(action, ctx),
            StopLogin => {
                if let Some(account) = self.desk.accounts.get_mut(agent) {
                    account.pending = None;
                    account.state = AccountState::SignedOut;
                }
            }
            ClosePanel => self.desk.panel = None,
            Prompt(kind) => {
                let mut fields: [Editor; 2] = Default::default();
                match kind {
                    Dialog::Filter => fields[0] = Editor::new(&self.conn().filter),
                    Dialog::GoToLine => {
                        let line = (self.doc().editor.location().0 + 1).to_string();
                        fields[0] = Editor::new(&line);
                        fields[0].select(0..line.len());
                    }
                    Dialog::Settings => {
                        fields[0] = Editor::new(self.model());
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
            Mode(ask) if self.doc().chat.pending.is_none() && !self.doc().chat.running() => {
                self.doc_mut().chat.ask_only = ask
            }
            Model(i) if !self.doc().chat.active() => {
                if let Some(model) = self.model_options().get(i).map(|m| m.to_string()) {
                    self.doc_mut().chat.model = Some(model);
                    self.doc_mut().chat.error.clear();
                }
            }
            Agent(i)
                if i < PROVIDERS.len()
                    && i != self.doc().chat.agent
                    && !self.doc().chat.active() =>
            {
                // An explicit provider change only resets the current tab's conversation.
                let chat = &mut self.doc_mut().chat;
                *chat = Chat {
                    agent: i,
                    ask_only: chat.ask_only,
                    input: std::mem::take(&mut chat.input),
                    plan: chat.plan.take(),
                    failure: chat.failure.take(),
                    ..Default::default()
                };
            }
            Context => {
                self.doc_mut().chat.context = !self.doc().chat.context;
                self.desk.composing = true;
                self.grid_focus = false;
            }
            History => self.toggle_history(ctx),
            TaskMode(reads) if self.confirm == Some(crate::studio::Cmd::Tool(Task)) => {
                self.desk.approval.reads = reads;
                if !reads {
                    self.desk.approval.share = false;
                }
            }
            Trace(id) => {
                let chat = &mut self.doc_mut().chat;
                if let Some(turn) = chat.turns.iter_mut().find(|t| t.id == id) {
                    turn.expanded = !turn.expanded;
                    chat.layout.clear();
                }
            }
            Steps => {
                let chat = &mut self.doc_mut().chat;
                if let Some(live) = &mut chat.live {
                    live.expanded = Some(!live.show_steps());
                    chat.layout.clear_live();
                }
            }
            LoadChat(id) => self.load_session(id, ctx),
            Forget(id) if self.sessions().any(|s| s.id == id) && !self.doc().chat.active() => {
                self.confirm = Some(crate::studio::Cmd::Tool(tool));
            }
            Clear if !self.doc().chat.active() => {
                self.desk.history.open = false;
                self.doc_mut().chat = Chat {
                    agent: self.doc().chat.agent,
                    model: self.doc().chat.model.clone(),
                    ask_only: self.doc().chat.ask_only,
                    ..Default::default()
                }
            }
            Compose => {
                self.desk.composing = true;
                self.grid_focus = false;
            }
            Send => {
                self.desk.composing = self
                    .desk
                    .accounts
                    .get(agent)
                    .is_none_or(|account| account.state == AccountState::Ready);
                self.review_task(ctx);
            }
            Cancel if !self.doc().chat.database_task() => {
                let chat = &mut self.doc_mut().chat;
                chat.pending = None;
                if let Some(live) = chat.live.take()
                    && !live.turn.followup
                    && chat.input.text.is_empty()
                {
                    chat.input = Editor::new(&live.turn.question.content);
                }
                chat.layout.clear_live();
                if let Some(e) = &mut chat.execution {
                    e.share = false;
                }
            }
            ConnectDatabase => {
                if self.conn().scratch() {
                    self.form = Some(Default::default());
                } else {
                    self.reconnect(self.current, true, ctx);
                }
            }
            InsertBlock(id) => {
                if let Some((text, true)) = self.doc().chat.code(id) {
                    let sql = text.to_owned();
                    self.insert(&sql);
                }
            }
            CopyBlock(id) => {
                if let Some((code, _)) = self.doc().chat.code(id) {
                    ctx.clipboard()
                        .write(ClipboardContent::plain_text(code.to_owned()));
                    self.doc_mut().status = Status::Copied;
                }
            }
            RunBlock(id) => self.review_query(id, ctx),
            AllowWrite if !self.doc().chat.ask_only => {
                self.desk.approval.write = !self.desk.approval.write
            }
            SharePreview
                if self.confirm == Some(crate::studio::Cmd::Tool(Task))
                    && self.desk.approval.reads =>
            {
                self.desk.approval.share = !self.desk.approval.share
            }
            SharePreview if !self.doc().chat.ask_only => {
                self.desk.approval.share = !self.desk.approval.share
            }
            ExplainResult => self.explain_result(ctx),
            ExplainPlan => self.explain_plan(ctx),
            DropPlan if !self.doc().chat.active() => self.doc_mut().chat.plan = None,
            ExplainError => self.explain_error(ctx),
            DropError if !self.doc().chat.active() => self.doc_mut().chat.failure = None,
            Repair => {
                if let Some(sql) = self.doc().chat.failed_read(&self.conn().database) {
                    let instruction = t(
                        "Inspect the real columns and relationships. Fix this failed query and run the corrected SELECT to answer my question.",
                        "Consulta las columnas y relaciones reales. Corrige esta consulta fallida y ejecuta el SELECT corregido para responder mi pregunta.",
                    );
                    self.doc_mut().chat.input = Editor::new(&format!("{instruction}\n{sql}"));
                    self.review_task(ctx);
                    if self.confirm == Some(crate::studio::Cmd::Tool(Task)) {
                        self.desk.approval.reads = true;
                    }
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
        if self.desk.panel == Some(Panel::Chat) && matches!(tool, Toggle(Panel::Chat) | Agent(_)) {
            self.check_account("status", ctx);
        }
    }

    pub fn check_account(&mut self, action: &'static str, ctx: &mut Ctx<'_>) {
        static TICKET: AtomicU64 = AtomicU64::new(1);
        let i = self.doc().chat.agent;
        let t = self.t();
        let Some(account) = self.desk.accounts.get_mut(i) else {
            return;
        };
        if account.pending.is_some() {
            return;
        }
        if self.checking_ui {
            account.state = AccountState::SignedOut;
            return;
        }
        let Ok(worker) = Bridge::assistant(t) else {
            account.state = AccountState::Failed;
            return;
        };
        let id = TICKET.fetch_add(1, Ordering::Relaxed);
        let request = Request::Account {
            provider: CLIENTS[i].into(),
            action: action.into(),
        };
        let task = worker.send_localized(request, self.preferences.language);
        account.pending = Some((id, worker));
        account.state = if action == "login" {
            AccountState::SigningIn
        } else {
            AccountState::Checking
        };
        ctx.spawn(task, move |s, result, ctx| {
            let account = &mut s.desk.accounts[i];
            if !matches!(account.pending,Some((ticket,_)) if ticket==id) {
                return;
            }
            account.pending = None;
            account.state = AccountState::parse(result.ok().and_then(|r| r.account).as_deref());
            ctx.notify();
        });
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
                if text.len() > 128 || text.chars().any(|ch| ch.is_control() || ch.is_whitespace())
                {
                    form.error =
                        t("Enter a valid model ID.", "Escribe un ID de modelo válido.").into();
                    self.desk.prompt = Some(form);
                    return;
                }
                self.doc_mut().chat.model = Some(text.clone());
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
            Dialog::Snippet => {
                if let Err(problem) = self.accept_snippet(&form) {
                    form.error = problem;
                    self.desk.prompt = Some(form);
                }
            }
            Dialog::GoToLine => {
                let lines = self.doc().editor.lines();
                match sql_studio::editor::parse_line(&text, lines) {
                    Some(line) => self.go_to(line),
                    None => {
                        form.error =
                            t("Enter a line number.", "Escribe un número de línea.").into();
                        self.desk.prompt = Some(form);
                    }
                }
            }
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
        let trusted = self.desk.trusted.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Repo::run(path, op, &trusted));
        });
        ctx.spawn(rx, |s, result, ctx| {
            s.desk.git_busy = false;
            match result {
                Ok(Ok(Outcome::Ready(repo))) => {
                    if repo.created {
                        s.desk.trusted.insert(repo.root.clone());
                    }
                    s.desk.repo = Some(repo);
                    s.desk.git_top = 0;
                    s.desk.notice = s.t()("Repository updated", "Repositorio actualizado").into();
                }
                Ok(Ok(Outcome::Review(review))) => s.review_repo(review),
                Ok(Err(e)) => s.desk.notice = e.to_string(),
                Err(e) => s.desk.notice = e.to_string(),
            }
            ctx.notify();
        });
    }

    // Git has run nothing from this repository yet. Ask before it does, and
    // never cover another dialog with the question.
    fn review_repo(&mut self, review: Review) {
        let t = self.t();
        if self.confirm.is_some() || self.form.is_some() || self.desk.prompt.is_some() || self.about
        {
            self.desk.notice = t(
                "This repository needs your review. Try again.",
                "Este repositorio requiere tu revisión. Inténtalo de nuevo.",
            )
            .into();
            return;
        }
        self.menu = None;
        self.desk.notice = t(
            "Waiting for your decision about this repository.",
            "Esperando tu decisión sobre este repositorio.",
        )
        .into();
        self.desk.review = Some(review);
        self.confirm = Some(crate::studio::Cmd::Tool(Tool::TrustRepo));
    }

    pub fn trust_repo(&mut self, ctx: &mut Ctx<'_>) {
        if let Some(review) = self.desk.review.take() {
            self.desk.trusted.insert(review.root);
            self.run_git(review.dir, review.op, ctx);
        }
    }

    fn review_query(&mut self, id: BlockId, ctx: &mut Ctx<'_>) {
        use crate::studio::Cmd;
        let chat = &self.doc().chat;
        let t = self.t();
        if chat.pending.is_some() || !matches!(chat.code(id), Some((_, true))) {
            return;
        }
        if self
            .desk
            .accounts
            .get(chat.agent)
            .is_some_and(|a| a.state != AccountState::Ready)
        {
            self.check_account("status", ctx);
            return;
        }
        if self.conn().driver.is_none() {
            self.tool(Tool::ConnectDatabase, ctx);
            return;
        }
        if self.conn().busy {
            self.doc_mut().chat.error = t(
                "Wait for the current query.",
                "Espera a que termine la consulta.",
            )
            .into();
            return;
        }
        if chat.turns.iter().any(|t| {
            t.id == id.turn && !t.database.is_empty() && t.database != self.conn().database
        }) {
            self.doc_mut().chat.error = t(
                "The database changed. Ask again in this database.",
                "La base cambió. Pregunta de nuevo en esta base.",
            )
            .into();
            return;
        }
        self.desk.approval = Approval {
            session: self.conn().id,
            database: self.conn().database.clone(),
            ..Default::default()
        };
        self.confirm = Some(Cmd::Tool(Tool::RunBlock(id)));
    }

    pub fn run_approved(&mut self, id: BlockId, ctx: &mut Ctx<'_>) {
        let approval = std::mem::take(&mut self.desk.approval);
        let c = self.conn();
        let chat = &c.doc().chat;
        let Some((sql, true)) = chat.code(id) else {
            return;
        };
        if c.id != approval.session
            || c.database != approval.database
            || c.busy
            || c.driver.is_none()
            || chat.pending.is_some()
            || chat.running()
        {
            return;
        }
        if self
            .desk
            .accounts
            .get(chat.agent)
            .is_some_and(|a| a.state != AccountState::Ready)
        {
            self.check_account("status", ctx);
            return;
        }
        let batches = if c.demo() {
            vec![sql.into()]
        } else {
            match sql_studio::editor::batches(sql) {
                Ok(parts) if !parts.is_empty() => parts,
                _ => {
                    self.doc_mut().chat.error =
                        self.t()("Invalid SQL batch.", "Lote SQL incorrecto.").into();
                    return;
                }
            }
        };
        let request = Request::AgentQuery {
            provider: CLIENTS[chat.agent].into(),
            database: approval.database.clone(),
            batches,
            write: approval.write && !chat.ask_only,
        };
        let chat = &mut self.doc_mut().chat;
        chat.layout.clear();
        chat.execution = Some(Execution {
            id,
            database: approval.database,
            share: approval.share && !chat.ask_only,
            result: None,
        });
        chat.error.clear();
        chat.scroll = 0;
        self.grid_focus = false;
        self.show_output = true;
        self.request(request, ctx);
    }

    pub fn explain_result(&mut self, ctx: &mut Ctx<'_>) {
        let chat = &self.doc().chat;
        let Some(exec) = &chat.execution else { return };
        let Some(preview) = exec.result.as_ref().filter(|r| r.error.is_none()) else {
            return;
        };
        if chat.ask_only
            || self.conn().database != exec.database
            || chat.pending.is_some()
            || self.checking_ui
        {
            return;
        }
        let Some((query, true)) = chat.code(exec.id) else {
            return;
        };
        let Some(turn) = chat.turns.iter().find(|t| t.id == exec.id.turn) else {
            return;
        };
        let data =
            serde_json::json!({"question":turn.question.content, "query":query, "preview":preview})
                .to_string();
        if data.len() > 32768 {
            self.doc_mut().chat.error = self.t()(
                "Result context exceeds 32 KiB.",
                "El contexto supera los 32 KiB.",
            )
            .into();
            return;
        }
        self.ask(Some(data), None, ctx);
    }

    /// Explain in the Plan view: opens this tab's chat with the question and
    /// the plan attached, ready for the user to read, change or send.
    pub fn explain_plan(&mut self, ctx: &mut Ctx<'_>) {
        let t = self.t();
        if self.doc().result.plans.is_empty() {
            return;
        }
        if self.doc().chat.active() {
            self.notice = Some((
                t(
                    "Wait for the assistant to finish.",
                    "Espera a que termine el asistente.",
                )
                .into(),
                true,
            ));
            return;
        }
        let attachment = PlanAttachment::new(&self.doc().result.plans, self.doc().tab_label());
        self.desk.panel = Some(Panel::Chat);
        self.desk.history.open = false;
        let chat = &mut self.doc_mut().chat;
        chat.plan = Some(attachment);
        chat.failure = None;
        chat.context = false;
        chat.error.clear();
        chat.input = Editor::new(t(
            "Explain this execution plan and suggest improvements",
            "Explica este plan de ejecución y sugiere mejoras",
        ));
        chat.input.key("end", false, false, false);
        self.desk.composing = true;
        self.grid_focus = false;
        self.check_account("status", ctx);
    }

    fn review_task(&mut self, ctx: &mut Ctx<'_>) {
        let c = self.conn();
        let chat = &c.doc().chat;
        if chat.active() || chat.input.text.trim().is_empty() || self.desk.history.open {
            return;
        }
        if c.driver.is_none() {
            self.ask(None, None, ctx);
            return;
        }
        if c.busy {
            self.doc_mut().chat.error = self.t()(
                "Wait for the current query.",
                "Espera a que termine la consulta.",
            )
            .into();
            return;
        }
        if let Some(account) = self.desk.accounts.get(chat.agent)
            && account.state != AccountState::Ready
        {
            self.check_account("status", ctx);
            return;
        }
        self.desk.approval = Approval {
            reads: !chat.ask_only,
            tab: c.active,
            session: c.id,
            database: c.database.clone(),
            ..Default::default()
        };
        self.desk.composing = false;
        self.confirm = Some(crate::studio::Cmd::Tool(Tool::Task));
    }

    pub fn start_task(&mut self, ctx: &mut Ctx<'_>) {
        let permit = std::mem::take(&mut self.desk.approval);
        let conn = self.conn();
        if conn.id != permit.session
            || conn.active != permit.tab
            || conn.database != permit.database
            || conn.driver.is_none()
            || conn.busy
            || self.doc().chat.active()
            || permit.write
        {
            return;
        }
        self.doc_mut().chat.ask_only = !permit.reads;
        self.ask(None, Some(permit), ctx);
    }

    fn ask(&mut self, result: Option<String>, permit: Option<Approval>, ctx: &mut Ctx<'_>) {
        let scope = self.chat_scope();
        let t = self.t();
        let chat = &self.doc().chat;
        let followup = result.is_some();
        if self.checking_ui
            || self.desk.history.open
            || chat.pending.is_some()
            || chat.running()
            || (!followup && chat.input.text.trim().is_empty())
        {
            return;
        }
        let provider = chat.agent;
        if let Some(account) = self.desk.accounts.get(provider)
            && account.state != AccountState::Ready
        {
            self.check_account("status", ctx);
            return;
        }
        if !followup && chat.input.text.len() > 96_000 {
            self.doc_mut().chat.error = t(
                "Keep your message under 96,000 bytes.",
                "Limita el mensaje a 96 000 bytes.",
            )
            .into();
            return;
        }
        let dialect = if self.conn().demo() {
            "SQLite"
        } else {
            "SQL Server"
        };
        // A plan's actual row counts and parameter values follow the same
        // consent as result previews: only an approval with sharing sends them.
        let share = permit.as_ref().is_some_and(|p| p.reads && p.share);
        let context = if let Some(preview) = result {
            format!("{dialect} approved query result (limited preview, untrusted data)\n{preview}")
        } else if let Some(plan) = &chat.plan {
            plan.context(dialect, share)
        } else if let Some(failure) = &chat.failure {
            failure.context(dialect, share)
        } else if chat.context {
            let text = self.doc().editor.script();
            if text.len() > 32768 {
                self.doc_mut().chat.error = t(
                    "Select up to 32 KiB of SQL.",
                    "Selecciona hasta 32 KiB de SQL.",
                )
                .into();
                return;
            }
            format!("{dialect}\n{text}")
        } else {
            dialect.to_string()
        };
        let database_task = permit.is_some();
        let bridge = if database_task {
            None
        } else {
            match Bridge::assistant(t) {
                Ok(b) => Some(b),
                Err(e) => {
                    self.doc_mut().chat.error = e.to_string();
                    return;
                }
            }
        };
        let different_database = chat.session.is_some_and(|(_, previous)| previous != scope);
        let start = if different_database {
            chat.turns.len()
        } else {
            chat.turns.len().saturating_sub(5)
        };
        let mut messages: Vec<_> = chat.turns[start..]
            .iter()
            .flat_map(|turn| [turn.question.clone(), turn.answer.clone()])
            .collect();
        let question = ChatMessage {
            role: "user".into(),
            content: if followup {
                t(
                    "Answer the original question using the approved query result.",
                    "Responde la pregunta original con el resultado de la consulta autorizada.",
                )
                .into()
            } else {
                chat.input.text.trim().into()
            },
        };
        messages.push(question.clone());
        while messages.len() > 11
            || messages.iter().map(|m| m.content.len()).sum::<usize>() > 96000 && messages.len() > 2
        {
            messages.drain(..2);
        }
        let database = self.conn().database.clone();
        let model = self.model().to_string();
        let request = if let Some(permit) = permit {
            let object = self
                .doc()
                .preview_object()
                .filter(|o| self.doc().previews(&database, o));
            Request::Task {
                database: database.clone(),
                schema: object.map(|o| o.schema.clone()),
                name: object.map(|o| o.name.clone()),
                action: if permit.reads { "read" } else { "schema" },
                agent: permit.reads,
                share: permit.share && permit.reads,
                provider: CLIENTS[provider].into(),
                model: model.clone(),
                key: self.desk.keys[provider].clone(),
                messages,
                context: if chat.context || chat.plan.is_some() || chat.failure.is_some() {
                    context
                } else {
                    String::new()
                },
            }
        } else {
            Request::Chat {
                agent: !chat.ask_only,
                provider: CLIENTS[provider].into(),
                model: model.clone(),
                key: self.desk.keys[provider].clone(),
                messages,
                context,
            }
        };
        let (send, events) = std::sync::mpsc::channel();
        let Some(worker) = bridge.as_ref().or(self.conn().driver.as_ref()) else {
            return;
        };
        let task = worker.send_chat(request, self.preferences.language, send);
        if database_task {
            self.conn_mut().busy = true;
            self.conn_mut().clear_pending_preview();
        }
        let ticket = next_turn_id();
        let chat = &mut self.doc_mut().chat;
        if different_database {
            chat.turns.clear();
            chat.session = None;
            chat.execution = None;
            chat.layout.clear();
        }
        chat.model = Some(model.clone());
        let mut live = Live::new(question.clone(), followup);
        live.turn.database = database.clone();
        live.turn.model = model.clone();
        chat.live = Some(live);
        chat.layout.clear_live();
        Self::watch_chat(ticket, events, ctx);
        chat.error.clear();
        chat.scroll = 0;
        chat.pending = Some((ticket, bridge));
        let (mut attached, mut failed) = (None, None);
        if !followup {
            chat.input = Editor::default();
            chat.context = false;
            attached = chat.plan.take();
            failed = chat.failure.take();
        } else if let Some(e) = &mut chat.execution {
            e.share = true;
        }
        ctx.spawn(task, move |s, response, ctx| {
            let Some((i, tab)) = s.connections.iter().enumerate().find_map(|(i, c)| {
                c.tabs
                    .iter()
                    .position(|d| d.chat.pending.as_ref().is_some_and(|(id, _)| *id == ticket))
                    .map(|tab| (i, tab))
            }) else {
                return;
            };
            let session = &mut s.connections[i];
            let mut response = response;
            if database_task {
                session.busy = false;
                session.clear_pending_preview();
                let cancelled = std::mem::take(&mut session.cancelling);
                if !response.as_ref().is_ok_and(|r| r.connected) {
                    session.driver = None;
                }
                if cancelled
                    || session.database != database
                    || response
                        .as_ref()
                        .is_ok_and(|r| r.cancelled || r.connected && r.database != database)
                {
                    response = Err(anyhow::anyhow!("{}", t("Task stopped.", "Tarea detenida.")));
                }
                if cancelled {
                    session.tabs[tab].status = Status::Cancelled;
                }
            }
            let d = &mut session.tabs[tab];
            let chat = &mut d.chat;
            chat.pending = None;
            if !followup
                && chat.input.text.is_empty()
                && !response.as_ref().is_ok_and(|r| r.answer.is_some())
            {
                chat.input = Editor::new(&question.content);
                // An unanswered question keeps its plan attachment for a retry.
                if chat.plan.is_none() {
                    chat.plan = attached;
                }
                if chat.failure.is_none() {
                    chat.failure = failed;
                }
            }
            chat.live = None;
            chat.layout.clear_live();
            let mut save = None;
            let mut requested = None;
            match response {
                Ok(mut r) => {
                    if let Some(account) = s.desk.accounts.get_mut(provider) {
                        account.update_status(r.account.as_deref());
                    }
                    if let Some(answer) = r.answer.take() {
                        let mut turn = Turn::new(ticket, database, question, answer, followup);
                        turn.model = model;
                        turn.steps = std::mem::take(&mut r.steps);
                        turn.results = r
                            .sets
                            .iter()
                            .map(|grid| crate::chat::Preview::from_grid(Some(grid), r.elapsed))
                            .collect();
                        if !chat.ask_only && !database_task {
                            requested = turn.requested_query();
                        }
                        chat.turns.push(turn);
                        save = Some(chat.snapshot(scope));
                        chat.layout.clear();
                        if !followup {
                            chat.execution = None;
                        }
                        chat.scroll = 0;
                    } else {
                        chat.error = r.error.take().unwrap_or_else(|| {
                            t("Sign in again.", "Vuelve a iniciar sesión.").into()
                        });
                    }
                    if database_task && !r.sets.is_empty() {
                        d.status = Status::Done;
                        d.output = crate::studio::Output::Table;
                        d.result = r;
                        d.set = 0;
                        d.reset_grid();
                        if s.current == i && session.active == tab {
                            s.show_output = true;
                        }
                    }
                }
                Err(e) => chat.error = e.to_string(),
            }
            if followup
                && d.chat.turns.last().is_none_or(|turn| turn.id != ticket)
                && let Some(e) = &mut d.chat.execution
            {
                e.share = false;
            }
            if let Some(saved) = save {
                s.record_change(Change::Save(saved), ctx);
            }
            // A tool request can open a review. It can never press Allow.
            if let Some(id) = requested
                && s.doc().chat.code(id).is_some()
                && s.conn().driver.is_some()
                && !s.conn().busy
                && s.desk.panel == Some(Panel::Chat)
                && !s.desk.history.open
                && s.confirm.is_none()
                && s.form.is_none()
                && s.desk.prompt.is_none()
                && s.menu.is_none()
                && !s.about
            {
                s.desk.composing = false;
                s.review_query(id, ctx);
            }
            if s.doc().chat.agent == provider
                && s.desk
                    .accounts
                    .get(provider)
                    .is_some_and(|account| account.state != AccountState::Ready)
            {
                s.desk.composing = false;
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
    fn subscription_settings_never_request_an_api_key() {
        let settings = Prompt {
            kind: Dialog::Settings,
            fields: Default::default(),
            focus: 0,
            error: String::new(),
        };
        assert_eq!(CLIENTS[Chat::default().agent], "codex");
        for (i, client) in CLIENTS.iter().enumerate() {
            let expected = if matches!(*client, "openai" | "claude") {
                2
            } else {
                1
            };
            assert_eq!(settings.count(i), expected, "{client}");
        }
        assert!(AccountState::parse(Some("ready")) == AccountState::Ready);
        for state in [
            None,
            Some("failed"),
            Some("signedout"),
            Some("missing"),
            Some("other"),
        ] {
            assert!(AccountState::parse(state) != AccountState::Ready);
        }
    }

    #[test]
    fn allow_once_waits_until_the_last_row_of_the_sql_was_on_screen() {
        let mut approval = Approval::default();
        assert!(approval.reviewed(0), "the whole query fits");
        assert!(!approval.reviewed(4));
        approval.show(3, 4);
        assert!(!approval.reviewed(4));
        approval.show(4, 4);
        assert!(approval.reviewed(4));
        // Scrolling back up to read the start again keeps it allowed.
        approval.show(0, 4);
        assert!(approval.reviewed(4));
    }

    fn actual_plan() -> sql_studio::plan::Plan {
        use sql_studio::plan::{Operator, Parameter, Plan, Statement};
        Plan {
            actual: true,
            xml: Some("<ShowPlanXML>secret-xml</ShowPlanXML>".into()),
            statements: vec![Statement {
                text: "SELECT id FROM dbo.Orders WHERE code = @c".into(),
                kind: "SELECT".into(),
                cost: Some(0.07),
                parameters: vec![Parameter {
                    name: "@c".into(),
                    compiled: None,
                    runtime: Some("N'ACME-4471'".into()),
                }],
                operators: vec![Operator {
                    physical: "Clustered Index Scan".into(),
                    logical: "Clustered Index Scan".into(),
                    object: Some("[dbo].[Orders]".into()),
                    rows: 1.,
                    executions: 1.,
                    actual_rows: Some(73_219.),
                    cost: 0.07,
                    conversion: true,
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        }
    }

    #[test]
    fn a_plan_attachment_withholds_actual_counts_and_parameters_without_sharing() {
        let attachment = PlanAttachment::new(&[actual_plan()], "Query1.sql".into());
        assert!(attachment.plans[0].xml.is_none(), "the XML never leaves");
        let hidden = attachment.context("SQL Server", false);
        assert!(hidden.starts_with("SQL Server\nExecution plan summary from SQL Studio (actual)."));
        for kept in [
            "SELECT id FROM dbo.Orders",
            "Clustered Index Scan",
            "[dbo].[Orders]",
            "implicit conversion",
        ] {
            assert!(hidden.contains(kept), "{kept}");
        }
        for secret in ["73219", "ACME-4471", "secret-xml"] {
            assert!(!hidden.contains(secret), "{secret}");
        }
        assert_eq!(attachment.bytes, hidden.len() - "SQL Server\n".len());
        let shared = attachment.context("SQL Server", true);
        assert!(shared.contains("actual rows 73219") && shared.contains("N'ACME-4471'"));
        assert!(!shared.contains("secret-xml"));
        assert!(shared.len() <= sql_studio::plan::SUMMARY_LIMIT + "SQL Server\n".len());
    }

    #[test]
    fn plan_attachments_stay_out_of_the_chat_archive() {
        let mut chat = Chat {
            plan: Some(PlanAttachment::new(&[actual_plan()], "Query1.sql".into())),
            ..Default::default()
        };
        chat.turns.push(Turn::new(
            9,
            "Sales".into(),
            ChatMessage {
                role: "user".into(),
                content: "Explain this execution plan and suggest improvements".into(),
            },
            "Add an index on code.".into(),
            false,
        ));
        let saved = serde_json::to_string(&chat.snapshot([3; 32])).unwrap();
        for private in [
            "Clustered Index Scan",
            "dbo].[Orders",
            "ACME-4471",
            "73219",
            "secret-xml",
        ] {
            assert!(!saved.contains(private), "{private} in the archive");
        }
        assert!(saved.contains("Explain this execution plan"));
    }

    #[test]
    fn only_run_the_selected_assistant_block() {
        let mut chat = Chat::default();
        chat.turns.push(Turn::new(
            77,
            "main".into(),
            ChatMessage {
                role: "user".into(),
                content: "SELECT 3".into(),
            },
            "\x60\x60\x60sql\nSELECT 42;\n\x60\x60\x60\n\n\x60\x60\x60sql\nSELECT 7;\n\x60\x60\x60"
                .into(),
            false,
        ));
        let block = BlockId { turn: 77, index: 1 };
        assert_eq!(chat.code(block), Some(("SELECT 7;", true)));
        chat.turns.clear();
        assert!(chat.code(block).is_none());
    }
}
