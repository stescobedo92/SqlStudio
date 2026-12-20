use crate::catalog::{self, Report};
use crate::json_view::JsonView;
use crate::workbench::{Chat, Desk, Tool};
use sql_studio::db::{Auth, Bridge, DbObject, Grid, Reply, Request};
use sql_studio::editor::{DEMO_QUERY, Editor, FIRST_QUERY, batches};
use sql_studio::preferences::{Language, Preferences, Theme, Translate};
use sql_studio::profiles::{self, Environment, Profile};
use std::{
    cell::Cell,
    collections::VecDeque,
    sync::atomic::{AtomicU64, Ordering},
};
mod analysis;
pub mod ask;
mod chart;
pub mod compare;
mod connections;
mod edit;
pub mod export;
mod find;
mod format;
mod gate;
mod lookup;
pub mod monitor;
pub mod parameters;
mod plan;
mod safety;
pub mod snippets;
mod view;
pub use analysis::{Checked, Lint, Skip};
pub use chart::ChartState;
pub use edit::{Applying, Editing};
pub use find::Find;
pub use plan::{COMPARE_SUMMARY, PlanView, sample_has_no_plans};
pub use safety::{Guarded, transaction_count};
pub use view::GridView;
use warpui::{AppContext, Element, Entity, View, ViewContext, WindowId};

use crate::{
    Fonts,
    ui::{Metrics, Surface},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Menu {
    File,
    Edit,
    View,
    Query,
    Connection,
    Help,
    Databases,
    Tabs,
    Explorer,
    Git,
    Object,
    Scripts,
    Destination,
    Agent,
    Model,
    Environment,
    /// The chart type, the X column, the Y columns and the aggregation of the Chart tab.
    ChartKind,
    ChartX,
    ChartY,
    ChartAggregate,
    /// The connection or the database of a side of Compare schemas: 0 source, 1 target.
    CompareConnection(usize),
    CompareDatabase(usize),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmd {
    Nothing,
    Tool(Tool),
    Report(Report),
    Script(&'static str),
    Destination(catalog::Destination),
    Inspect(usize),
    Expand(usize),
    PanelSplit,
    #[cfg(not(target_os = "macos"))]
    Minimize,
    #[cfg(not(target_os = "macos"))]
    Maximize,
    Exit,
    Dismiss,
    Confirm,
    OpenMenu(Menu),
    About,
    Connect,
    AnotherDatabase,
    ShowError,
    CopyError,
    Submit,
    Auth(Auth),
    Trust,
    RememberPassword,
    Reconnect,
    Remove,
    Sample,
    NewHere,
    Field(usize),
    Disconnect,
    Refresh,
    Session(usize),
    Databases,
    Database(usize),
    Folder(usize),
    Object(usize),
    New,
    Open,
    Save,
    Close(usize),
    Tab(usize),
    Undo,
    Redo,
    Cut,
    Copy,
    Paste,
    SelectAll,
    Editor,
    Run,
    Stop,
    Results,
    Json,
    JsonBody,
    Messages,
    Set(usize),
    Cell(usize, usize),
    CopyGrid,
    Export,
    PreviewRows(usize),
    ToggleLimit,
    SetTheme(Theme),
    SetLanguage(Language),
    ToggleTree,
    ToggleOutput,
    SplitX,
    SplitY,
    NextCols,
    PrevCols,
    /// Opens the find bar, with the replace field when true.
    Find(bool),
    FindField(usize),
    /// Next match when true, previous otherwise.
    FindNext(bool),
    FindCase,
    FindWord,
    ReplaceOne,
    ReplaceAll,
    CloseFind,
    GoToError,
    /// Tags the connection in the form, or the current one.
    Environment(Environment),
    /// Commit when true, roll back otherwise, from a transaction dialog.
    Transaction(bool),
    /// Opens the dialog for the current session's open transaction.
    Transactions,
    /// Confirmation before SQL runs on a Production connection.
    RunProduction,
    FormatSql,
    ToggleComment,
    /// Sort the loaded rows by this column. Never re-queries the server.
    Sort(usize),
    GridFilter,
    Queries(crate::queries::Act),
    SaveHistory,
    /// Ctrl+Space in the editor.
    Suggest,
    Complete(usize),
    /// Query → Display estimated plan (Ctrl+L). Executes nothing.
    EstimatePlan,
    /// Query → Include actual plan (Ctrl+M), for the current tab.
    ActualPlan,
    /// Query → I/O and time statistics, for the current tab.
    Statistics,
    /// The Plan output tab.
    Plan,
    PlanBody,
    PlanRow(usize),
    /// Inserts the suggested index on this Plan row into a new tab. Never runs it.
    PlanIndex(usize),
    CopyPlan,
    SavePlan,
    /// View → Command palette (Ctrl+Shift+P).
    Palette,
    /// A row of the command palette.
    PaletteItem(usize),
    /// The search field of the command palette.
    PaletteQuery,
    /// Edit → Insert snippet… (Ctrl+J): the snippet picker.
    Snippets,
    /// Edit → Save selection as snippet…
    SaveSnippet,
    /// Edit, in the snippet picker, for this user snippet.
    EditSnippet(usize),
    /// Delete, in the snippet picker. It asks first.
    DeleteSnippet(usize),
    /// View → Problems (Ctrl+Shift+M): the T-SQL analysis of the current tab.
    Problems,
    /// Goes to the line of this finding of the Problems panel.
    Problem(usize),
    /// Turns an analysis rule on or off, by its index in `analysis::RULES`.
    ToggleRule(usize),
    /// Confirmation before a script with an UPDATE or DELETE without WHERE runs.
    RunUnfiltered,
    /// Starts or ends editing the current result set.
    EditMode,
    /// F2: edits the selected cell.
    EditCell,
    SetNull,
    InsertRow,
    DeleteRow,
    RevertCell,
    RevertRow,
    RevertAll,
    /// Shows the pending statements instead of the grid, or the grid again.
    ReviewChanges,
    /// Applies the pending changes (Ctrl+Shift+Enter).
    ApplyEdits,
    /// Confirmation before pending changes apply on a Production connection.
    ApplyProduction,
    /// Reruns the query that loaded an edited grid. Only on request.
    RefreshGrid,
    /// The Chart output tab. It draws loaded rows and never queries again.
    Chart,
    ChartKind(sql_studio::chart::Kind),
    ChartX(usize),
    /// Adds or removes a Y column.
    ChartY(usize),
    ChartAggregate(sql_studio::chart::Aggregate),
    /// A point of the chart: hover shows its values, a click keeps them shown.
    ChartPoint(usize),
    /// Connection → Compare schemas… and its dialog.
    Compare(compare::Act),
    /// Plan → Pin as baseline: the current plan, kept in memory only.
    PlanPin,
    /// Plan → Compare with baseline. Runs nothing.
    PlanCompare,
    /// Plan → Clear baseline.
    PlanClearBaseline,
    /// Query → Export all rows… (Ctrl+Shift+E): format, file, then an editor run.
    ExportAll,
    /// A format in the Export all rows dialog.
    ExportFormat(sql_studio::db::ExportFormat),
    /// Connection → Live Activity Monitor (Ctrl+Shift+A) and its controls.
    Monitor(monitor::Mon),
    /// The query parameters dialog, before a run whose script uses
    /// variables it never declares.
    Parameters(parameters::Act),
    /// Edit → Ask AI to edit… (Ctrl+K), its prompt and its review.
    Ask(ask::Act),
}

#[derive(Default)]
pub struct Form {
    pub auth: Auth,
    pub forget_password: bool,
    pub fields: [Editor; 4],
    pub focus: usize,
    pub trust: bool,
    pub error: String,
    pub details: bool,
    pub error_row: usize,
    pub copied: bool,
    pub environment: Environment,
}

const AZURE_SUFFIXES: [&str; 4] = [
    ".database.windows.net",
    ".database.usgovcloudapi.net",
    ".database.chinacloudapi.cn",
    ".database.cloudapi.de",
];

fn azure_host(server: &str) -> bool {
    let host = server
        .split(',')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    AZURE_SUFFIXES.iter().any(|suffix| host.ends_with(suffix))
}

fn azure_endpoint(input: &str) -> Option<String> {
    let input = input.to_ascii_lowercase();
    let raw = input.strip_prefix("tcp:").unwrap_or(&input);
    let (host, port) = raw.split_once(',').unwrap_or((raw, "1433"));
    let port = port.trim().parse::<u16>().ok().filter(|p| *p != 0)?;
    let host = if host.contains('.') {
        host.to_string()
    } else {
        format!("{host}.database.windows.net")
    };
    if !azure_host(&host)
        || host.len() > 253
        || !host.split('.').all(|part| {
            !part.is_empty()
                && part.len() <= 63
                && !part.starts_with('-')
                && !part.ends_with('-')
                && part.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return None;
    }
    Some(format!("tcp:{host},{port}"))
}

impl Form {
    pub fn error_lines(&self, width: usize) -> Vec<String> {
        let mut lines = vec![];
        for line in self.error.lines() {
            if line.is_empty() {
                lines.push(String::new());
            }
            let chars: Vec<_> = line.chars().collect();
            lines.extend(
                chars
                    .chunks(width.max(1))
                    .map(|s| s.iter().collect::<String>()),
            );
        }
        lines
    }

    pub fn fields_count(&self) -> usize {
        match self.auth {
            Auth::Sql => 4,
            Auth::Entra | Auth::Azure => 3,
            _ => 2,
        }
    }
    fn login(&mut self, t: Translate) -> Result<(Profile, String), &'static str> {
        self.error.clear();
        self.details = false;
        self.copied = false;
        let mut server = self.fields[0].text.trim().to_string();
        if server.is_empty() {
            self.focus = 0;
            return Err(t(
                "Enter the server name.",
                "Escribe el nombre del servidor.",
            ));
        }
        if self.auth == Auth::Azure || self.auth == Auth::Entra && azure_host(&server) {
            self.auth = Auth::Azure;
            self.focus = 0;
            server = azure_endpoint(&server).ok_or(t(
                "Use an Azure SQL server name or its full DNS name.",
                "Usa el nombre del servidor Azure SQL o su DNS completo.",
            ))?;
            if self.fields[1].text.trim().is_empty() {
                self.focus = 1;
                return Err(t(
                    "Enter the target database or master.",
                    "Indica la base de datos de destino o master.",
                ));
            }
        }
        let user = if self.auth == Auth::Windows {
            String::new()
        } else {
            self.fields[2].text.trim().to_string()
        };
        if self.auth == Auth::Sql && user.is_empty() {
            self.focus = 2;
            return Err(t(
                "Enter your SQL Server username.",
                "Escribe el usuario de SQL Server.",
            ));
        }
        let profile = Profile {
            server,
            auth: self.auth,
            database: self.fields[1].text.trim().into(),
            user,
            trust: self.trust && !self.auth.is_entra(),
            remember_password: self.auth == Auth::Sql && !self.forget_password,
            environment: self.environment,
        };
        Ok((profile, std::mem::take(&mut self.fields[3]).text))
    }
}

#[derive(Clone, Copy)]
pub enum Status {
    Ready,
    Connected,
    Disconnected,
    Empty,
    Executing,
    Done,
    Failed,
    Cancelled,
    Cancelling,
    Saved,
    Copied,
    Affected,
    /// An estimated plan arrived. Nothing ran.
    Estimated,
}

impl Status {
    pub fn label(self, t: Translate, rows: u64) -> String {
        match self {
            Self::Ready => t("Ready", "Listo"),
            Self::Connected => t("Connected", "Conexión establecida"),
            Self::Disconnected => t("Disconnected", "Desconectado"),
            Self::Empty => t("No SQL to execute", "No hay SQL para ejecutar"),
            Self::Executing => t("Executing query…", "Ejecutando consulta…"),
            Self::Done => t(
                "Query executed successfully",
                "Consulta ejecutada correctamente",
            ),
            Self::Failed => t("Operation failed", "Error en la operación"),
            Self::Cancelled => t("Query cancelled", "Consulta cancelada"),
            Self::Cancelling => t("Cancelling…", "Cancelando…"),
            Self::Saved => t("File saved", "Archivo guardado"),
            Self::Copied => t("Copied to clipboard", "Copiado al portapapeles"),
            Self::Estimated => t(
                "Estimated plan ready · nothing was executed",
                "Plan estimado listo · no se ejecutó nada",
            ),
            Self::Affected => {
                return format!(
                    "{} · {} {}",
                    t("Query completed", "Consulta completada"),
                    rows,
                    if rows == 1 {
                        t("row affected", "fila afectada")
                    } else {
                        t("rows affected", "filas afectadas")
                    }
                );
            }
        }
        .into()
    }
}

pub enum Output {
    Table,
    Messages,
    Json(JsonView),
    Plan(PlanView),
    /// The T-SQL analysis findings of the tab's editor.
    Problems,
    /// A quick chart of the current result set, as the Results view shows it.
    Chart,
}

pub struct Document {
    pub chat: Chat,
    pub path: Option<std::path::PathBuf>,
    pub name: String,
    pub editor: Editor,
    pub dirty: bool,
    preview: Option<(String, DbObject)>,
    pub result: Reply,
    pub set: usize,
    pub output: Output,
    pub row: usize,
    pub col: usize,
    /// The active cell as a view position and a column.
    pub selected: Option<(usize, usize)>,
    /// The other corner of a Shift selection.
    pub anchor: Option<(usize, usize)>,
    /// One view per result set, created when the user sorts or filters it.
    pub views: Vec<GridView>,
    /// The filter box has the keyboard while the grid has focus.
    pub filtering: bool,
    pub status: Status,
    /// Editor line where the last run's SQL started, for its error line.
    pub origin: usize,
    /// Query → Include actual plan, for this tab's runs (Ctrl+M).
    pub actual_plan: bool,
    /// Query → I/O and time statistics, for this tab's runs.
    pub statistics: bool,
    /// The last run's error with the SQL that ran, for Explain with assistant.
    pub failure: Option<crate::workbench::Failure>,
    /// T-SQL analysis of the editor text.
    pub problems: Checked,
    /// Editing of one result set, with its pending changes. The rows stay as loaded.
    pub edit: Option<Box<Editing>>,
    /// The batches that loaded the current result, for Refresh after editing.
    pub(crate) ran: Option<Vec<sql_studio::editor::Batch>>,
    /// The choices of the Chart tab.
    pub chart: ChartState,
    /// Export all rows chosen for this tab's next run of exactly these batches.
    pub export: Option<export::Pending>,
    /// The export of the last run: rows written so far, or its files.
    pub exporting: Option<export::Progress>,
    /// Set for the Activity Monitor's tab, which has no editor of its own.
    pub monitor: Option<Box<monitor::Monitor>>,
    /// Parameter types and values given in this tab, until SQL Studio closes.
    /// Never saved.
    pub parameters: std::collections::HashMap<String, parameters::Remembered>,
}

impl Document {
    pub fn new(name: String, sql: &str) -> Self {
        Self {
            parameters: Default::default(),
            name,
            chat: Chat::default(),
            path: None,
            editor: Editor::new(sql),
            dirty: false,
            preview: None,
            result: Reply::default(),
            set: 0,
            output: Output::Table,
            row: 0,
            col: 0,
            selected: None,
            anchor: None,
            views: Vec::new(),
            filtering: false,
            status: Status::Ready,
            origin: 0,
            actual_plan: false,
            statistics: false,
            failure: None,
            problems: Checked::default(),
            edit: None,
            ran: None,
            chart: ChartState::default(),
            export: None,
            exporting: None,
            monitor: None,
        }
    }
    pub fn grid(&self) -> Option<&Grid> {
        self.result.sets.get(self.set)
    }
    pub fn set_dirty(&mut self, dirty: bool) {
        // Editing or saving makes this a regular script that a preview must not reuse.
        self.preview = None;
        self.dirty = dirty;
    }
    pub fn preview_object(&self) -> Option<&DbObject> {
        self.preview.as_ref().map(|(_, object)| object)
    }
    pub fn tab_label(&self) -> String {
        if let Some(object) = self.preview_object() {
            format!("{}.{}", object.schema, object.name)
        } else if self.dirty {
            format!("{} *", self.name)
        } else {
            self.name.clone()
        }
    }
    pub fn previews(&self, database: &str, object: &DbObject) -> bool {
        // A preview with pending grid edits keeps its tab: another preview opens a new one.
        !self.dirty
            && self.edit.as_ref().is_none_or(|e| e.pending.is_empty())
            && self
                .preview
                .as_ref()
                .is_some_and(|(db, item)| db == database && item == object)
    }
    /// Called after a new result arrives: its sets start in their loaded order.
    pub fn reset_grid(&mut self) {
        self.reset_scroll();
        self.views.clear();
    }
    /// Called when switching sets or panes: each set keeps its own view.
    pub fn reset_scroll(&mut self) {
        self.row = 0;
        self.col = 0;
        self.selected = None;
        self.anchor = None;
        self.filtering = false;
    }
    pub fn json(&self) -> Option<&JsonView> {
        match &self.output {
            Output::Json(view) => Some(view),
            _ => None,
        }
    }

    pub fn result_messages(&self, t: Translate) -> String {
        let mut lines = self.result.messages.clone();
        if !self.result.cancelled
            && let Some(msg) = &self.result.error
        {
            lines.push(msg.clone());
        }
        lines.push(self.status.label(t, self.result.affected));
        lines.join("\n")
    }
}

pub struct Connection {
    pub id: u64,
    pub profile: Profile,
    pub opening: Option<(u64, Bridge)>,
    pub driver: Option<Bridge>,
    pub database: String,
    pub databases: Vec<String>,
    pub objects: Vec<DbObject>,
    pub members: Option<(usize, Vec<DbObject>)>,
    pub groups: [Vec<usize>; 7],
    pub azure: bool,
    pub filter: String,
    before_filter: Option<[bool; 16]>,
    pub expanded: bool,
    pub databases_open: bool,
    pub folders: [bool; 16],
    pub tabs: Vec<Document>,
    pub active: usize,
    pub busy: bool,
    pub cancelling: bool,
    /// @@TRANCOUNT of the session after its last query.
    pub transactions: u32,
    running_preview: bool,
    generation: u64,
    pending_preview: Option<(usize, DbObject)>,
    /// The editor run `Studio::run` announced, to record in the query history.
    pub(crate) run: Option<sql_studio::history::queries::Entry>,
    /// Column lists for autocompletion, by database, schema and name.
    pub(crate) columns:
        std::collections::HashMap<crate::suggest::Key, Vec<sql_studio::completion::Column>>,
    /// A column lookup in flight. It holds `busy` like any other request.
    pub(crate) lookup: Option<(u64, crate::suggest::Key)>,
    /// A request that arrived during a lookup. It starts right after it.
    deferred: Option<Deferred>,
    /// Values the parameters dialog confirmed, for exactly one editor run.
    pub(crate) bound: Option<parameters::Bound>,
}

struct Deferred {
    tab: usize,
    request: Request,
    new_query: Option<String>,
    run: Option<sql_studio::history::queries::Entry>,
}
impl Connection {
    pub(crate) fn new(profile: Profile, t: Translate) -> Self {
        static NEXT_ID: AtomicU64 = AtomicU64::new(1);
        let demo = profile.auth == Auth::Demo;
        let profile_is_azure = profile.auth == Auth::Azure || azure_host(&profile.server);
        let doc = if demo {
            Document::new("Sales.sql".into(), DEMO_QUERY)
        } else {
            Document::new(t("Query1.sql", "Consulta1.sql").into(), FIRST_QUERY)
        };
        Self {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            database: profile.database.clone(),
            profile,
            opening: None,
            driver: None,
            databases: vec![],
            objects: vec![],
            members: None,
            groups: Default::default(),
            expanded: true,
            databases_open: true,
            azure: profile_is_azure,
            filter: String::new(),
            before_filter: None,
            folders: std::array::from_fn(|i| demo && i < 2),
            tabs: vec![doc],
            active: 0,
            busy: false,
            cancelling: false,
            transactions: 0,
            running_preview: false,
            generation: 0,
            pending_preview: None,
            run: None,
            columns: Default::default(),
            lookup: None,
            deferred: None,
            bound: None,
        }
    }
    pub fn demo(&self) -> bool {
        self.profile.auth == Auth::Demo
    }
    pub fn scratch(&self) -> bool {
        self.profile.server.is_empty()
    }
    fn empty(t: Translate) -> Self {
        let mut c = Self::new(
            Profile {
                auth: Auth::Windows,
                server: String::new(),
                ..Profile::demo()
            },
            t,
        );
        c.tabs[0].editor = Editor::default();
        c
    }
    pub(crate) fn set_catalog(&mut self, databases: Vec<String>, objects: Vec<DbObject>) {
        self.databases = databases;
        self.objects = objects;
        self.members = None;
        // Refresh catalog, a database switch and a reconnect start over.
        self.columns.clear();
        self.apply_filter();
    }

    pub fn filter_objects(&mut self, text: String) {
        self.filter = text;
        self.apply_filter();
        if self.filter.is_empty() {
            if let Some(before) = self.before_filter.take() {
                self.folders = before;
            }
        } else {
            self.before_filter.get_or_insert(self.folders);
            for (i, group) in self.groups.iter().enumerate() {
                self.folders[i] = !group.is_empty();
            }
            self.folders[7] = [2, 4, 5, 6].iter().any(|i| self.folders[*i]);
        }
    }

    fn apply_filter(&mut self) {
        self.groups = Default::default();
        let pattern = self.filter.trim().to_lowercase();
        for (i, item) in self.objects.iter().enumerate() {
            if !pattern.is_empty()
                && !format!("{}.{}", item.schema, item.name)
                    .to_lowercase()
                    .contains(&pattern)
            {
                continue;
            }
            let group = match item.kind.as_str() {
                "table" => 0,
                "view" => 1,
                "proc" => 2,
                "synonym" => 3,
                "function" => 4,
                "sequence" => 5,
                "trigger" => 6,
                _ => continue,
            };
            self.groups[group].push(i);
        }
    }
    pub fn doc(&self) -> &Document {
        &self.tabs[self.active]
    }
    pub fn doc_mut(&mut self) -> &mut Document {
        &mut self.tabs[self.active]
    }
    pub fn add_tab(&mut self, mut doc: Document) {
        doc.chat.agent = self.doc().chat.agent;
        doc.chat.model = self.doc().chat.model.clone();
        doc.chat.ask_only = self.doc().chat.ask_only;
        self.active = self.tabs.len();
        self.tabs.push(doc);
    }
    pub fn clear_pending_preview(&mut self) {
        self.pending_preview = None;
    }

    pub(crate) fn open_object(
        &mut self,
        index: usize,
        t: Translate,
        rows: usize,
    ) -> Option<Request> {
        let object = self.objects.get(index)?;
        self.pending_preview = None;
        let title = format!("{}.sql", object.name);
        if object.kind == "proc" {
            let note = t(
                "Review parameters before executing",
                "Revisar los parámetros antes de ejecutar",
            );
            let sql = format!("-- {note}\nEXEC {};", object.qualified(false));
            self.add_tab(Document::new(title, &sql));
            return None;
        }
        let sql = object.preview_sql(self.demo(), rows)?;
        if self.busy {
            // One reader per session. Keep only the last click, never interrupt a running script.
            if !self.cancelling
                && !(self.doc().previews(&self.database, object)
                    && matches!(self.doc().status, Status::Executing))
            {
                self.pending_preview = Some((self.active, object.clone()));
            }
            return None;
        }

        let mut doc = Document::new(title, &sql);
        doc.preview = Some((self.database.clone(), object.clone()));
        if let Some(tab) = self
            .tabs
            .iter()
            .position(|d| d.previews(&self.database, object))
        {
            doc.chat = std::mem::take(&mut self.tabs[tab].chat);
            self.tabs[tab] = doc;
            self.active = tab;
        } else {
            self.add_tab(doc);
        }
        // Only the generated SELECT may run automatically, never an editor selection.
        Some(Request::Query {
            batches: vec![sql.as_str().into()],
        })
    }
}

pub struct Studio {
    pub desk: Desk,
    pub preferences: Preferences,
    pub checking_ui: bool,
    store: profiles::Store,
    pub updating_vault: bool,
    pub window: WindowId,
    pub fonts: Fonts,
    pub size: Cell<(f32, f32)>,
    pub connections: Vec<Connection>,
    pub current: usize,
    restore: VecDeque<u64>,
    pub last_session_click: Option<(u64, f32, f32)>,
    pub context_at: (f32, f32),
    pub context_database: Option<String>,
    pub pending: Option<Bridge>,
    pub attempt: u64,
    pub form: Option<Form>,
    pub menu: Option<Menu>,
    pub confirm: Option<Cmd>,
    pub about: bool,
    pub hover: Cmd,
    pub drag: Cmd,
    pub tree_width: f32,
    pub split: f32,
    pub show_tree: bool,
    pub show_output: bool,
    pub tree_top: usize,
    pub menu_top: usize,
    pub next_tab: usize,
    pub grid_focus: bool,
    pub find: Option<Find>,
    /// A short message in the status bar until the next input. True marks an error.
    pub notice: Option<(String, bool)>,
    parser: Option<Bridge>,
    parsing: bool,
    guarded: Option<Guarded>,
    exiting: usize,
    /// Query → History.
    pub queries: crate::queries::Queries,
    /// Autocompletion in the editor.
    pub completion: Option<crate::suggest::Popup>,
    /// Where Esc last closed the popup, so typing there does not reopen it.
    pub dismissed: Option<((u64, usize), usize)>,
    /// View → Command palette.
    pub palette: Option<crate::palette::Palette>,
    /// Palette items chosen in this session, newest first. Never saved.
    pub recent: Vec<String>,
    /// The user's snippets and the placeholders of an inserted snippet.
    pub snippets: snippets::Snippets,
    /// T-SQL analysis and the run gate, on a worker without a connection.
    pub lint: Lint,
    /// Grid changes that wait for the Production confirmation.
    pub applying: Option<Applying>,
    /// Connection → Compare schemas…, while its dialog is open.
    pub compare: Option<Box<compare::Compare>>,
    /// The format chosen last in Export all rows, for this session.
    pub export_format: sql_studio::db::ExportFormat,
    /// The plan pinned for Compare with baseline. Memory only, never saved.
    pub baseline: Option<sql_studio::plan::compare::Baseline>,
    /// The query parameters dialog and the parser check before it.
    pub params: parameters::Parameters,
    /// Ask AI in the editor: the prompt, the request and the review.
    pub ask: Option<ask::Ask>,
}

pub type Ctx<'a> = ViewContext<'a, Studio>;

impl Studio {
    pub fn new(fonts: Fonts, ctx: &mut Ctx<'_>) -> Self {
        let checking_ui =
            cfg!(feature = "visual-test") && std::env::args().any(|a| a == "--check-ui");
        let preferences = if checking_ui {
            Preferences::default()
        } else {
            Preferences::load()
        };
        let store = profiles::Store::Local;
        #[cfg(feature = "visual-test")]
        let store = if checking_ui {
            profiles::Store::Sandbox(tempfile::tempdir().expect("isolated UI test storage"))
        } else {
            store
        };
        let mut s = Self {
            desk: Desk::default(),
            preferences,
            checking_ui,
            store,
            updating_vault: false,
            window: ctx.window_id(),
            fonts,
            size: Cell::new((1240., 790.)),
            current: 0,
            connections: Vec::new(),
            restore: VecDeque::new(),
            last_session_click: None,
            context_at: (0., 0.),
            context_database: None,
            pending: None,
            attempt: 0,
            form: None,
            menu: None,
            confirm: None,
            about: false,
            hover: Cmd::Nothing,
            drag: Cmd::Nothing,
            tree_width: 316.,
            split: 0.45,
            show_tree: true,
            show_output: true,
            tree_top: 0,
            menu_top: 0,
            next_tab: 2,
            grid_focus: false,
            find: None,
            notice: None,
            parser: None,
            parsing: false,
            guarded: None,
            exiting: 0,
            queries: Default::default(),
            completion: None,
            dismissed: None,
            palette: None,
            recent: Vec::new(),
            snippets: Default::default(),
            lint: Lint::default(),
            applying: None,
            compare: None,
            export_format: Default::default(),
            baseline: None,
            params: Default::default(),
            ask: None,
        };
        s.load_connections(ctx);
        #[cfg(feature = "visual-test")]
        if checking_ui {
            crate::visual::start(ctx);
        }
        s
    }
    pub fn t(&self) -> Translate {
        self.preferences.language.translator()
    }

    pub fn conn(&self) -> &Connection {
        &self.connections[self.current]
    }
    pub fn conn_mut(&mut self) -> &mut Connection {
        &mut self.connections[self.current]
    }
    pub fn doc(&self) -> &Document {
        self.conn().doc()
    }
    pub fn doc_mut(&mut self) -> &mut Document {
        self.conn_mut().doc_mut()
    }
    pub fn metrics(&self) -> Metrics {
        Metrics::new(self)
    }
    pub fn needs_confirmation(&self) -> bool {
        self.desk.history.dirty
            || self.queries.dirty
            || self
                .connections
                .iter()
                .any(|s| s.busy || s.tabs.iter().any(|d| d.dirty || d.chat.active()))
            || self.open_transactions() > 0
    }
    pub fn error(&mut self, msg: impl Into<String>) {
        let msg = msg.into();
        if let Some(f) = self.form.as_mut() {
            f.error = msg;
            f.error_row = 0;
            f.copied = false;
        } else {
            self.show_output = true;
            let d = self.doc_mut();
            d.status = Status::Failed;
            d.result.error = Some(msg);
            d.output = Output::Messages;
            d.row = 0;
        }
    }

    pub fn open_object(&mut self, index: usize, ctx: &mut Ctx<'_>) {
        self.grid_focus = false;
        let t = self.t();
        let rows = self.preferences.preview_rows;
        if let Some(request) = self.conn_mut().open_object(index, t, rows) {
            self.show_output = true;
            self.conn_mut().running_preview = true;
            self.request(request, ctx);
        } else if self.conn().running_preview
            && self.conn().pending_preview.is_some()
            && let Some(driver) = self.conn().driver.as_ref()
        {
            // Only replace an automatically generated SELECT, never a user's batch.
            let _ = driver.cancel(t);
        }
    }

    pub fn run(&mut self, ctx: &mut Ctx<'_>) {
        // Execute never exports: an export chosen earlier and not started ends here.
        self.doc_mut().export = None;
        self.run_script(true, ctx);
    }

    /// `record` is false only for the sample's automatic first query.
    pub fn run_script(&mut self, record: bool, ctx: &mut Ctx<'_>) {
        // A new result would replace the grid that pending edits refer to.
        if self.keeps_edits() {
            return;
        }
        let sql = self.doc().editor.script();
        if sql.trim().is_empty() {
            self.doc_mut().status = Status::Empty;
            return;
        }
        let entry = crate::queries::editor_run(
            self.conn(),
            sql,
            record && self.preferences.save_history,
            chrono::Utc::now().timestamp_millis(),
        );
        let batches = if self.conn().demo() {
            vec![sql.into()]
        } else {
            match batches(sql) {
                Ok(parts) => parts,
                Err(line) => {
                    let t = self.t();
                    return self.error(format!(
                        "{} {line}. {}",
                        t("Invalid GO on line", "GO incorrecto en la línea"),
                        t(
                            "Use GO or GO followed by a positive integer.",
                            "Usa GO o GO seguido de un entero positivo."
                        )
                    ));
                }
            }
        };
        if batches.is_empty() {
            return;
        }
        let origin = self.doc().editor.script_line();
        self.start_run(origin, batches, entry, ctx);
    }

    /// Every editor run of the current tab starts here, a grid Refresh
    /// included. When its SQL names an `@variable`, the parameters dialog
    /// comes first, and the values it confirms go with exactly these batches.
    /// A Refresh asks again: values never carry over to a run by themselves.
    fn start_run(
        &mut self,
        origin: usize,
        batches: Vec<sql_studio::editor::Batch>,
        entry: Option<sql_studio::history::queries::Entry>,
        ctx: &mut Ctx<'_>,
    ) {
        // A pending export rides only the run Export all rows starts, through
        // the parameters dialog too.
        self.doc_mut().claim_export();
        if batches
            .iter()
            .any(|b| !sql_studio::params::uses(&b.text).is_empty())
        {
            return self.check_parameters(origin, batches, entry, ctx);
        }
        self.run_checked(origin, batches, entry, None, ctx);
    }

    /// The checks every editor run passes on the current tab, in order: the
    /// run gate on SQL Server connections, then the Production guard. Each
    /// hands on exactly the batches it checked. `bound` holds the values of
    /// the parameters dialog for exactly these batches. Every run replaces
    /// what an earlier run left, so values never outlive their run, even one
    /// that the gate or the guard dropped without asking.
    pub(crate) fn run_checked(
        &mut self,
        origin: usize,
        batches: Vec<sql_studio::editor::Batch>,
        entry: Option<sql_studio::history::queries::Entry>,
        bound: Option<parameters::Bound>,
        ctx: &mut Ctx<'_>,
    ) {
        // A run the session can't take now is dropped below. It leaves the
        // values of a run that waits behind a column lookup alone.
        if self.conn().accepts() {
            self.conn_mut().bound = bound;
        }
        if self.conn().driver.is_some() && self.conn().gates_run() {
            return self.gate(origin, batches, entry, ctx);
        }
        if self.conn().driver.is_some() && self.conn().guards_run() {
            return self.guard(origin, batches, entry, ctx);
        }
        self.show_output = true;
        if self.conn().accepts() {
            self.doc_mut().origin = origin;
        }
        self.conn_mut().run = entry;
        self.request(Request::Query { batches }, ctx);
    }

    pub fn request(&mut self, request: Request, ctx: &mut Ctx<'_>) {
        self.request_at(self.current, self.conn().active, request, None, ctx);
    }

    fn request_at(
        &mut self,
        i: usize,
        tab: usize,
        request: Request,
        new_query: Option<String>,
        ctx: &mut Ctx<'_>,
    ) {
        let recorded = self.connections[i].take_run(&request);
        let creating = matches!(request, Request::Create { .. });
        let estimate = matches!(request, Request::Plan { .. });
        let catalog = matches!(request, Request::Catalog { .. });
        let members = if let Request::Members {
            ref schema,
            ref name,
        } = request
        {
            self.connections[i]
                .objects
                .iter()
                .position(|o| &o.schema == schema && &o.name == name)
        } else {
            None
        };
        let script = if let Request::Script {
            ref name,
            ref action,
            ..
        } = request
        {
            Some((format!("{name}-{action}.sql"), self.desk.destination))
        } else {
            None
        };
        let agent_query = match &request {
            Request::AgentQuery { .. } => self.connections[i].tabs[tab]
                .chat
                .execution
                .as_ref()
                .map(|e| e.id),
            _ => None,
        };
        let query =
            creating || matches!(request, Request::Query { .. } | Request::AgentQuery { .. });
        // The batches of an editor run, a preview or an estimated plan, for an
        // error that Explain with assistant may attach.
        let sent: Option<Vec<(usize, String)>> = match &request {
            Request::Query { batches } | Request::Plan { batches } => {
                Some(batches.iter().map(|b| (b.line, b.text.clone())).collect())
            }
            _ => None,
        };
        // Refresh after grid edits reruns exactly what loaded the grid.
        let rerun = match &request {
            Request::Query { batches } => Some(edit::copy(batches)),
            _ => None,
        };
        let t = self.t();
        let options = self.connections[i].run_options(tab, self.preferences.limit_simple);
        // Export all rows rides only on the run of the batches it was chosen for.
        let export_to = self.connections[i].export_for(tab, &request);
        let editor_run = matches!(request, Request::Query { .. });
        let session = &mut self.connections[i];
        if session.busy {
            // An autocompletion lookup only reads metadata. Stop it and start
            // this request as soon as it returns, so a Run never fails or waits.
            if session.lookup.is_some() && session.deferred.is_none() {
                if let Some(driver) = &session.driver {
                    let _ = driver.cancel(t);
                }
                session.deferred = Some(Deferred {
                    tab,
                    request,
                    new_query,
                    run: recorded,
                });
            }
            return;
        }
        // Only the run that the parameters dialog confirmed gets its values.
        let parameters = session.bound_for(tab, &request);
        let Some(driver) = &session.driver else {
            return self.error(self.t()(
                "Connect to a server to continue.",
                "Abre una conexión para continuar.",
            ));
        };
        let id = session.id;
        session.generation += 1;
        let generation = session.generation;
        let (first, preview) = futures::channel::oneshot::channel();
        let (exported, progress) = std::sync::mpsc::channel();
        let carry = sql_studio::db::Carry {
            parameters,
            export: export_to.clone(),
            exported: export_to.is_some().then_some(exported),
        };
        let task =
            driver.send_editor_run(request, self.preferences.language, options, carry, first);
        session.busy = true;
        if editor_run && let Some(d) = session.tabs.get_mut(tab) {
            // The next editor run of this tab consumes a pending export, used or not.
            d.export = None;
            d.exporting = None;
        }
        if let Some(target) = &export_to {
            export::begin(session, tab, target);
            Self::watch_export(id, generation, tab, progress, ctx);
        }
        if query || estimate {
            session.tabs[tab].status = Status::Executing;
            session.tabs[tab].result = Reply::default();
            session.tabs[tab].output = Output::Table;
            session.tabs[tab].failure = None;
            // Pending edits referred to the rows this result replaces.
            session.tabs[tab].edit = None;
            session.tabs[tab].ran = rerun;
        }
        if query {
            ctx.spawn(preview, move |s, reply, ctx| {
                if let Ok(reply) = reply
                    && let Some(i) = s.index_of(id)
                {
                    let c = &mut s.connections[i];
                    if c.busy && c.generation == generation && !c.cancelling {
                        let d = &mut c.tabs[tab];
                        d.result = reply;
                        d.set = 0;
                        d.reset_grid();
                        ctx.notify();
                    }
                }
            });
        }
        ctx.spawn(task, move |s, result, ctx| {
            let Some(i) = s.index_of(id) else {
                return;
            };
            let session = &mut s.connections[i];
            session.busy = false;
            session.running_preview = false;
            session.cancelling = false;
            let pending = session.pending_preview.take();
            let mut reply = result.unwrap_or_else(|e| Reply {
                error: Some(e.to_string()),
                ..Default::default()
            });
            let exported = reply.exported.take();
            let connected = reply.connected;
            let recorded = recorded.map(|mut entry| {
                entry.finish(&reply);
                entry
            });
            if !reply.connected {
                session.driver = None;
            }
            session.track(&reply);
            let changed = reply.connected && reply.database != session.database;
            if changed {
                session.database = reply.database.clone();
                session.members = None;
                session.objects.clear();
                session.groups = Default::default();
            }
            if let Some(index) = members
                && !changed
                && reply.error.is_none()
            {
                session.members = Some((index, std::mem::take(&mut reply.objects)));
            }
            if let Some((filename, dest)) = script
                && let Some(text) = reply.script.take()
            {
                s.script_ready(i, filename, text, dest, ctx);
                ctx.notify();
                return;
            }
            if catalog && reply.error.is_none() {
                session.azure = reply.azure;
                session.set_catalog(
                    std::mem::take(&mut reply.databases),
                    std::mem::take(&mut reply.objects),
                );
            }
            if let Some(name) = &new_query
                && reply.error.is_none()
                && (!reply.connected || &session.database != name)
            {
                reply.error = Some(
                    s.preferences.language.translator()(
                        "Could not select the requested database.",
                        "No se pudo seleccionar la base solicitada.",
                    )
                    .into(),
                );
            }
            let selected = reply.error.is_none();
            let d = &mut session.tabs[tab];
            let mut share = false;
            if let Some(id) = agent_query
                && let Some(execution) = &mut d.chat.execution
                && execution.id == id
            {
                if let Some(account) = s.desk.accounts.get_mut(d.chat.agent) {
                    account.update_status(reply.account.as_deref());
                }
                execution.result = Some(crate::chat::Preview::new(&reply));
                d.chat.layout.clear();
                d.chat.scroll = 0;
                share = std::mem::take(&mut execution.share)
                    && reply.error.is_none()
                    && !changed
                    && s.current == i
                    && session.active == tab
                    && s.desk.panel == Some(crate::workbench::Panel::Chat);
            }
            if query || estimate || reply.error.is_some() {
                d.status = if reply.cancelled {
                    Status::Cancelled
                } else if reply.error.is_some() {
                    Status::Failed
                } else if estimate {
                    Status::Estimated
                } else if reply.sets.is_empty() {
                    Status::Affected
                } else {
                    Status::Done
                };
                let plans =
                    reply.error.is_none() && reply.sets.is_empty() && !reply.plans.is_empty();
                d.output = if reply.error.is_some() || reply.sets.is_empty() {
                    Output::Messages
                } else {
                    Output::Table
                };
                d.failure = sent
                    .as_deref()
                    .and_then(|sent| crate::workbench::Failure::from_reply(&reply, sent));
                d.result = reply;
                d.set = 0;
                d.reset_grid();
                if plans {
                    d.show_plan(s.preferences.language.translator());
                }
                if s.current == i && session.active == tab {
                    s.show_output = true;
                }
            }
            if share {
                s.explain_result(ctx);
            } else if new_query.is_some() {
                if selected {
                    s.new_tab(i);
                }
            } else if query
                && (changed || creating && selected && !session.azure)
                && session.driver.is_some()
            {
                s.request_at(
                    i,
                    tab,
                    Request::Catalog {
                        database: String::new(),
                    },
                    None,
                    ctx,
                );
            } else if !changed
                && s.desk.prompt.is_none()
                && !s.desk.composing
                && s.current == i
                && s.form.is_none()
                && s.confirm.is_none()
                && session.driver.is_some()
                && let Some((active, object)) = pending
                && session.active == active
                && let Some(index) = session.objects.iter().position(|item| *item == object)
            {
                s.open_object(index, ctx);
            }
            if let Some(entry) = recorded {
                s.record_query(entry, ctx);
            }
            if let Some(target) = &export_to
                && let Some(i) = s.index_of(id)
            {
                s.finish_export(i, tab, target, exported, connected);
            }
            ctx.notify();
        });
    }

    /// After a column lookup, start what the user asked for in the meantime.
    pub(crate) fn after_lookup(&mut self, i: usize, ctx: &mut Ctx<'_>) {
        let c = &mut self.connections[i];
        if let Some(Deferred {
            tab,
            request,
            new_query,
            run,
        }) = c.deferred.take()
        {
            c.run = run;
            self.request_at(i, tab, request, new_query, ctx);
            return;
        }
        let ready = self.current == i
            && self.desk.prompt.is_none()
            && !self.desk.composing
            && self.form.is_none()
            && self.confirm.is_none();
        let c = &mut self.connections[i];
        if ready
            && c.driver.is_some()
            && let Some((active, object)) = c.pending_preview.take()
            && c.active == active
            && let Some(index) = c.objects.iter().position(|item| *item == object)
        {
            self.open_object(index, ctx);
        }
        // The slot is free again: column types an open dialog still wants.
        if self.current == i {
            self.fetch_columns(ctx);
        }
    }

    /// Stop a column lookup without touching the tab's status. A request that
    /// waited for it is dropped too.
    pub(crate) fn cancel_lookup(&mut self) {
        let t = self.t();
        let c = self.conn_mut();
        c.deferred = None;
        if c.lookup.is_some()
            && let Some(driver) = &c.driver
        {
            let _ = driver.cancel(t);
        }
    }
}
impl Entity for Studio {
    type Event = ();
}
impl View for Studio {
    fn ui_name() -> &'static str {
        "SQL Studio"
    }
    fn render(&self, _: &AppContext) -> Box<dyn Element> {
        Surface::new(self.window).finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_azure_endpoints_and_reject_malformed_hosts() {
        for value in [
            "example",
            "EXAMPLE.database.windows.net",
            "tcp:example.database.windows.net,1433",
        ] {
            assert_eq!(
                azure_endpoint(value).as_deref(),
                Some("tcp:example.database.windows.net,1433")
            );
        }
        assert_eq!(
            azure_endpoint("example.database.usgovcloudapi.net,3342").as_deref(),
            Some("tcp:example.database.usgovcloudapi.net,3342")
        );
        for bad in [
            "",
            "-invalid",
            "tcp:",
            "server;Encrypt=false",
            "example,0",
            "example,65536",
            "host.example.org",
        ] {
            assert!(azure_endpoint(bad).is_none(), "{bad}");
        }
    }

    #[test]
    fn existing_entra_form_routes_azure_sql_to_encrypted_database() {
        let t = Language::En.translator();
        let mut f = Form {
            auth: Auth::Entra,
            trust: true,
            ..Form::default()
        };
        f.fields[0] = Editor::new("example.database.windows.net");
        assert!(f.login(t).is_err());
        assert_eq!(f.focus, 1);
        f.fields[1] = Editor::new("Reporting");
        f.fields[2] = Editor::new("user@example.com");
        let Ok(Request::Connect {
            auth,
            server,
            database,
            user,
            password,
            trust,
        }) = f
            .login(t)
            .map(|(profile, password)| profile.request(password))
        else {
            panic!("Expected a valid request");
        };
        assert_eq!(auth, Auth::Azure);
        assert_eq!(server, "tcp:example.database.windows.net,1433");
        assert_eq!(database, "Reporting");
        assert_eq!(user, "user@example.com");
        assert!(password.is_empty() && !trust);
    }

    #[test]
    fn sql_login_validates_user_and_clears_password_on_submit() {
        let t = Language::En.translator();
        let mut f = Form {
            auth: Auth::Sql,
            ..Form::default()
        };
        assert!(f.login(t).is_err());
        assert_eq!(f.focus, 0);
        f.fields[0] = Editor::new("  localhost  ");
        assert!(f.login(t).is_err());
        assert_eq!(f.focus, 2);
        f.fields[2] = Editor::new("usuario");
        f.fields[3] = Editor::new(" prueba ;= # ");
        let Ok(Request::Connect {
            server,
            user,
            password,
            trust,
            ..
        }) = f
            .login(t)
            .map(|(profile, password)| profile.request(password))
        else {
            panic!("Fallo al construir la conexión");
        };
        assert_eq!(server, "localhost");
        assert_eq!(user, "usuario");
        assert_eq!(password, " prueba ;= # ");
        assert!(!trust);
        assert!(f.fields[3].text.is_empty());
    }

    #[test]
    fn object_previews_only_run_generated_selects_and_keep_edits() {
        let t = Language::En.translator();
        let mut session = Connection::new(
            Profile {
                server: "example".into(),
                auth: Auth::Azure,
                ..Profile::demo()
            },
            t,
        );
        let objects = ["table", "view", "proc", "other"].map(|kind| DbObject {
            schema: "sales]".into(),
            name: "items]; DROP TABLE x;--".into(),
            kind: kind.into(),
        });
        session.set_catalog(Vec::new(), objects.into());
        session.database = "one".into();
        for index in [0, 0, 1] {
            let Some(Request::Query { batches }) = session.open_object(index, t, 100) else {
                panic!("expected an automatic preview");
            };
            assert_eq!(batches.len(), 1);
            assert_eq!(
                batches[0].text,
                "SELECT TOP (100) *\nFROM [sales]]].[items]]; DROP TABLE x;--];"
            );
            assert_eq!(session.doc().editor.text, batches[0].text);
        }
        assert_eq!(session.tabs.len(), 3);
        let edited = session.active;
        session.doc_mut().editor = Editor::new("DELETE FROM important;");
        session.doc_mut().set_dirty(true);
        assert!(session.open_object(1, t, 100).is_some());
        assert_ne!(session.active, edited);
        assert_eq!(session.tabs[edited].editor.text, "DELETE FROM important;");
        assert!(session.tabs[edited].dirty);
        session.database = "two".into();
        assert!(session.open_object(0, t, 100).is_some());
        assert_eq!(session.tabs.len(), 5);
        assert!(session.open_object(2, t, 100).is_none());
        assert!(
            session
                .doc()
                .editor
                .text
                .starts_with("-- Review parameters")
        );
        assert!(session.open_object(3, t, 100).is_none());
        assert!(session.open_object(999, t, 100).is_none());
        assert_eq!(session.tabs.len(), 6);
    }

    #[test]
    fn catalog_keeps_identifiers_quoted_and_groups_by_type() {
        let mut session = Connection::new(
            Profile {
                server: "localhost".into(),
                auth: Auth::Windows,
                ..Profile::demo()
            },
            Language::En.translator(),
        );
        let items = ["view", "table", "proc", "table"].map(|kind| DbObject {
            schema: "ventas]".into(),
            name: "Precios ] 2026".into(),
            kind: kind.into(),
        });
        session.set_catalog(vec!["ejemplo".into()], items.into());
        let initial = session.folders;
        session.filter_objects("xyz".into());
        assert!(session.groups.iter().all(Vec::is_empty));
        session.filter_objects("VENTAS".into());
        assert!(session.folders[0] && session.folders[7]);
        session.filter_objects(String::new());
        assert_eq!(session.folders, initial);
        assert_eq!(session.groups[..3], [vec![1, 3], vec![0], vec![2]]);
        assert_eq!(
            session.objects[0].qualified(false),
            "[ventas]]].[Precios ]] 2026]"
        );
    }
}
