use crate::preferences::{Language, Translate};
use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::{Arc, Mutex};
use std::{env, thread};

use anyhow::{Context, Result, ensure};
use futures::channel::oneshot;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Auth {
    Demo,
    #[default]
    Windows,
    Sql,
    Entra,
    Azure,
}

impl Auth {
    pub fn is_entra(self) -> bool {
        matches!(self, Self::Entra | Self::Azure)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Demo => "SQLite",
            Self::Windows => "Windows",
            Self::Sql => "SQL Server",
            Self::Entra => "Microsoft Entra ID",
            Self::Azure => "Azure SQL",
        }
    }
}

// No derivar Debug para solicitudes con credenciales o SQL.
#[derive(Serialize)]
#[serde(tag = "op", rename_all = "lowercase")]
pub enum Request {
    Connect {
        auth: Auth,
        server: String,
        database: String,
        user: String,
        password: String,
        trust: bool,
    },
    Query {
        batches: Vec<crate::editor::Batch>,
    },
    AgentQuery {
        provider: String,
        database: String,
        batches: Vec<crate::editor::Batch>,
        write: bool,
    },
    Catalog {
        database: String,
    },
    Create {
        database: String,
    },
    Members {
        schema: String,
        name: String,
    },
    /// Column names for autocompletion. Fixed metadata SQL with parameters.
    Columns {
        schema: String,
        name: String,
    },
    Script {
        schema: String,
        name: String,
        action: String,
    },
    Account {
        provider: String,
        action: String,
    },
    Chat {
        agent: bool,
        provider: String,
        model: String,
        key: String,
        messages: Vec<ChatMessage>,
        context: String,
    },
    /// Ask AI in the editor (Ctrl+K): a plain completion with SQL Studio's
    /// fixed edit instructions, through the same provider paths as the chat.
    /// It goes to a worker without a database, and no tools run. Its op is
    /// `rewrite`, apart from the grid's `edit`.
    Rewrite {
        provider: String,
        model: String,
        key: String,
        messages: Vec<ChatMessage>,
        context: String,
    },
    Task {
        database: String,
        schema: Option<String>,
        name: Option<String>,
        action: &'static str,
        agent: bool,
        share: bool,
        provider: String,
        model: String,
        key: String,
        messages: Vec<ChatMessage>,
        context: String,
    },
    /// Parses the batches and reports whether they only read. Never runs them.
    Classify {
        batches: Vec<crate::editor::Batch>,
    },
    /// The estimated plan of the batches. The driver refuses any batch that
    /// does not parse or changes a plan option, then compiles each batch once
    /// under SHOWPLAN_XML, which executes nothing.
    Plan {
        batches: Vec<crate::editor::Batch>,
    },
    /// Parses and lays out the batches. Never runs them.
    Format {
        batches: Vec<crate::editor::Batch>,
    },
    /// Parses the batches and lists the `@variables` they use but never
    /// declare, with what the script tells about their types. Never runs them.
    Variables {
        batches: Vec<crate::editor::Batch>,
    },
    /// Ends the session's open transaction with fixed SQL: `commit` or `rollback`.
    Transaction {
        action: &'static str,
    },
    /// T-SQL analysis of the batches. Parses only, on a worker without a
    /// connection. Never runs them.
    Analyze {
        batches: Vec<crate::editor::Batch>,
    },
    /// Applies the grid's pending changes to one table in one transaction,
    /// as parameterized statements the driver builds from these values.
    Edit {
        database: String,
        schema: String,
        name: String,
        changes: Vec<crate::edit::EditChange>,
    },
    /// The schema model of a database, or of one schema in it, for schema
    /// compare. Fixed catalog SQL with the names as parameters. Reads only.
    SchemaModel {
        database: String,
        schema: Option<String>,
    },
    /// The live Activity Monitor: `sessions` or Query Store's `top` queries,
    /// sorted by `cpu`, `duration` or `reads`. Fixed, read-only SQL.
    Monitor {
        view: &'static str,
        sort: &'static str,
    },
    /// Ends one user session after the user's confirmation. `session` is a
    /// JSON number the driver range-checks; `login` and `since` must still
    /// match that session, so a reused session id is never ended.
    Kill {
        session: i32,
        login: String,
        since: String,
    },
    Cancel,
    #[cfg(feature = "visual-test")]
    CheckWindow,
}

#[derive(Clone, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl Request {
    pub fn demo() -> Self {
        Self::Connect {
            auth: Auth::Demo,
            server: String::new(),
            database: String::new(),
            user: String::new(),
            password: String::new(),
            trust: false,
        }
    }
}

#[derive(Clone, Deserialize, Debug, PartialEq, Eq)]
pub struct DbObject {
    pub schema: String,
    pub name: String,
    pub kind: String,
}

/// A quoted identifier: double quotes on the SQLite sample, brackets on SQL Server.
pub fn quote_name(name: &str, demo: bool) -> String {
    if demo {
        format!("\"{}\"", name.replace('"', "\"\""))
    } else {
        format!("[{}]", name.replace(']', "]]"))
    }
}

impl DbObject {
    pub fn qualified(&self, demo: bool) -> String {
        format!(
            "{}.{}",
            quote_name(&self.schema, demo),
            quote_name(&self.name, demo)
        )
    }

    pub fn preview_sql(&self, demo: bool, rows: usize) -> Option<String> {
        let rows = rows.clamp(1, 1000);
        if !matches!(self.kind.as_str(), "table" | "view") {
            return None;
        }
        let name = self.qualified(demo);
        Some(if demo {
            format!("SELECT *\nFROM {name}\nLIMIT {rows};")
        } else {
            format!("SELECT TOP ({rows}) *\nFROM {name};")
        })
    }
}

#[derive(Clone, Deserialize, Debug)]
pub struct Grid {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<Option<String>>>,
    // One type marker per cell, since SQLite can mix numbers and text in one column.
    #[serde(default)]
    pub kinds: Vec<String>,
    pub truncated: bool,
}

#[derive(Clone, Deserialize, Debug, Default)]
pub struct Activity {
    pub grid: Option<Grid>,
    pub phase: String,
    pub text: Option<String>,
}

#[derive(Deserialize, Debug, Default)]
pub struct Reply {
    pub activity: Option<Activity>,
    #[serde(default)]
    pub steps: Vec<Activity>,
    #[serde(default)]
    pub partial: bool,
    #[serde(default)]
    pub cancelled: bool,
    #[serde(default)]
    pub azure: bool,
    pub script: Option<String>,
    pub answer: Option<String>,
    pub account: Option<String>,
    pub connected: bool,
    pub database: String,
    pub databases: Vec<String>,
    pub objects: Vec<DbObject>,
    pub sets: Vec<Grid>,
    pub messages: Vec<String>,
    pub error: Option<String>,
    pub elapsed: u64,
    pub affected: u64,
    /// Line of a SQL Server error in the executed text, outside any procedure.
    #[serde(default, rename = "errorLine")]
    pub error_line: Option<usize>,
    /// The session's @@TRANCOUNT after a query, when the driver read it.
    #[serde(default)]
    pub transactions: Option<u32>,
    #[serde(default, rename = "readOnly")]
    pub read_only: bool,
    #[serde(default)]
    pub formatted: Vec<Formatted>,
    /// The estimated plan, or the actual plans of an editor run.
    #[serde(default)]
    pub plans: Vec<crate::plan::Plan>,
    /// T-SQL analysis findings.
    #[serde(default)]
    pub problems: Vec<crate::analysis::Problem>,
    /// One entry per result set of an editor run: the table the grid may edit.
    #[serde(default)]
    pub editable: Vec<Option<crate::edit::EditSource>>,
    /// The change that rolled back an apply.
    #[serde(default)]
    pub conflict: Option<crate::edit::Conflict>,
    /// The schema model a SchemaModel request read.
    #[serde(default)]
    pub model: Option<crate::compare::Model>,
    /// Export all rows: progress in partial replies, then the files written.
    #[serde(default)]
    pub exported: Option<Exported>,
    /// The Activity Monitor's sessions or top queries.
    #[serde(default)]
    pub monitor: Option<crate::activity::Snapshot>,
    /// The undeclared variables of a script, for the parameters dialog.
    #[serde(default)]
    pub variables: Vec<crate::params::Variable>,
}

/// The file formats of Query → Export all rows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ExportFormat {
    #[default]
    Csv,
    Xlsx,
    Json,
}

impl ExportFormat {
    pub const ALL: [Self; 3] = [Self::Csv, Self::Xlsx, Self::Json];

    pub fn extension(self) -> &'static str {
        match self {
            Self::Csv => "csv",
            Self::Xlsx => "xlsx",
            Self::Json => "json",
        }
    }
}

/// Where an export writes: the path the save dialog returned and the format.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ExportTarget {
    pub path: String,
    pub format: ExportFormat,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct ExportedFile {
    pub path: String,
    pub rows: u64,
    pub bytes: u64,
}

/// Rows and bytes written so far, and once `done`, the files moved into place.
#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct Exported {
    pub rows: u64,
    pub bytes: u64,
    pub sets: u32,
    pub done: bool,
    pub files: Vec<ExportedFile>,
}

/// What an editor run carries beside its SQL. Each part travels in the
/// request envelope only with a `Query`.
#[derive(Default)]
pub struct Carry {
    /// The values the parameters dialog confirmed for exactly this run.
    pub parameters: Vec<crate::params::Parameter>,
    /// Export all rows to this file.
    pub export: Option<ExportTarget>,
    /// Where the export's progress goes, never to the grid preview.
    pub exported: Option<std::sync::mpsc::Sender<Exported>>,
}

/// The hidden name of a file an export is still writing, next to its target.
/// The driver deletes it after an error or a cancellation. The app deletes it
/// when the driver itself stopped.
pub fn is_partial_export(name: &str, target: &str) -> bool {
    name.strip_prefix('.')
        .and_then(|rest| rest.strip_prefix(target))
        .and_then(|rest| rest.strip_prefix('.'))
        .and_then(|rest| rest.strip_suffix(".sqlstudio-partial"))
        .is_some_and(|id| id.len() == 32 && id.bytes().all(|b| b.is_ascii_hexdigit()))
}

/// How an editor run executes. The flags travel with the Query request.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RunOptions {
    /// Query → Limit simple SELECT *.
    pub limit_simple: bool,
    /// Query → Include actual plan: SET STATISTICS XML around the run.
    pub actual_plan: bool,
    /// Query → I/O and time statistics: SET STATISTICS IO, TIME around the run.
    pub statistics: bool,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            limit_simple: true,
            actual_plan: false,
            statistics: false,
        }
    }
}

/// One formatted batch, or the reason it stays as typed: `comments` or `tokens`.
#[derive(Clone, Deserialize, Debug, Default, PartialEq, Eq)]
pub struct Formatted {
    pub text: Option<String>,
    pub skipped: Option<String>,
}

/// Una sesión admite una consulta a la vez. La escritura de Cancel es independiente de la lectura.
pub struct Bridge {
    child: Option<Child>,
    agent: bool,
    input: Arc<Mutex<ChildStdin>>,
    output: Arc<Mutex<BufReader<ChildStdout>>>,
}

impl Bridge {
    fn command(t: Translate) -> Result<Command> {
        #[cfg(test)]
        let driver = std::path::PathBuf::from(env!("SQL_STUDIO_TEST_DRIVER")).join("SqlBridge.dll");
        #[cfg(not(test))]
        let driver = {
            let exe = env::current_exe()?;
            let root = exe.parent().context(t(
                "Missing application folder",
                "Falta la carpeta de la aplicación",
            ))?;
            // A Finder launch must use the runtime bundled with this exact copy of the app.
            #[cfg(target_os = "macos")]
            if root.ends_with("Contents/MacOS") {
                let helper = root.with_file_name("Resources").join("driver/SqlBridge");
                ensure!(
                    helper.is_file(),
                    "{}",
                    t(
                        "Missing bundled database driver. Reinstall SQL Studio.",
                        "Falta el controlador integrado. Vuelve a instalar SQL Studio."
                    )
                );
                return Ok(Command::new(helper));
            }
            root.join("driver").join("SqlBridge.dll")
        };
        ensure!(
            driver.is_file(),
            "{} {}",
            t("Missing database driver at", "Falta el controlador en"),
            driver.display()
        );
        let mut command = Command::new("dotnet");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000); // CREATE_NO_WINDOW
        }
        command.arg(driver);
        Ok(command)
    }

    /// Run the packaged client-to-driver path without a display, credentials or a server.
    pub fn check_package() -> Result<()> {
        use futures::executor::block_on;

        let t = Language::En.translator();
        ensure!(
            Self::command(t)?.arg("--check-auth").status()?.success(),
            "The packaged authentication providers failed validation"
        );
        let bridge = Self::open(t)?;
        let demo = block_on(bridge.send_localized(Request::demo(), Language::En))?;
        ensure!(
            demo.connected && demo.error.is_none(),
            "Sample database failed: {:?}",
            demo.error
        );
        let query = Request::Query {
            batches: vec!["SELECT COUNT(*) FROM main.Sales;".into()],
        };
        let reply = block_on(bridge.send_localized(query, Language::En))?;
        let count = reply
            .sets
            .first()
            .and_then(|grid| grid.rows.first())
            .and_then(|row| row.first())
            .and_then(Option::as_deref);
        ensure!(
            reply.error.is_none() && count == Some("60"),
            "Packaged sample query failed: {:?}",
            reply.error
        );
        Ok(())
    }

    pub fn open(t: Translate) -> Result<Self> {
        let mut child = Self::command(t)?
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .context(if cfg!(target_os = "macos") {
                t(
                    "Could not start the database driver.",
                    "No se pudo iniciar el controlador de datos.",
                )
            } else {
                t(
                    "Could not start .NET 10 or later",
                    "No se pudo iniciar .NET 10 o superior",
                )
            })?;
        let input = child
            .stdin
            .take()
            .context(t("Could not open driver input", "No se abrió la entrada"))?;
        let output = child
            .stdout
            .take()
            .context(t("Could not open driver output", "No se abrió la salida"))?;
        Ok(Self {
            child: Some(child),
            agent: false,
            input: Arc::new(Mutex::new(input)),
            output: Arc::new(Mutex::new(BufReader::new(output))),
        })
    }

    pub fn assistant(t: Translate) -> Result<Self> {
        let mut process = Self::open(t)?;
        process.agent = true;
        Ok(process)
    }

    #[cfg(any(test, feature = "visual-test"))]
    pub fn send(
        &self,
        request: Request,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_localized(request, Language::En)
    }

    pub fn send_localized(
        &self,
        request: Request,
        language: Language,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_with(
            move || Ok(request),
            language,
            RunOptions::default(),
            None,
            None,
        )
    }

    #[cfg(test)]
    pub fn send_run(
        &self,
        request: Request,
        options: RunOptions,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_with(move || Ok(request), Language::En, options, None, None)
    }

    /// An editor run, as `send_options`, that may also export every row of
    /// every result set. Only a `Query` carries the export. Its progress goes
    /// to `progress`, never to `first`.
    pub fn send_export(
        &self,
        request: Request,
        language: Language,
        options: RunOptions,
        export: Option<ExportTarget>,
        first: oneshot::Sender<Reply>,
        progress: Option<std::sync::mpsc::Sender<Exported>>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        let carry = Carry {
            parameters: Vec::new(),
            export,
            exported: progress,
        };
        self.send_editor_run(request, language, options, carry, first)
    }

    /// An editor run with everything it carries beside its SQL: the values
    /// the parameters dialog confirmed, which the driver binds to the batches
    /// that use them and never puts in the SQL text, and an export of every
    /// row. Only a `Query` carries either.
    pub fn send_editor_run(
        &self,
        request: Request,
        language: Language,
        options: RunOptions,
        carry: Carry,
        first: oneshot::Sender<Reply>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_envelope(
            move || Ok(request),
            language,
            options,
            Some(first),
            None,
            carry,
        )
    }

    #[cfg(test)]
    pub fn send_parameters_for_test(
        &self,
        request: Request,
        parameters: Vec<crate::params::Parameter>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        let carry = Carry {
            parameters,
            ..Carry::default()
        };
        self.send_envelope(
            move || Ok(request),
            Language::En,
            RunOptions::default(),
            None,
            None,
            carry,
        )
    }

    pub fn send_chat(
        &self,
        request: Request,
        language: Language,
        events: std::sync::mpsc::Sender<Activity>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_with(
            move || Ok(request),
            language,
            RunOptions::default(),
            None,
            Some(events),
        )
    }

    pub fn send_progressive(
        &self,
        request: Request,
        language: Language,
        limit_simple: bool,
        first: oneshot::Sender<Reply>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        let options = RunOptions {
            limit_simple,
            ..RunOptions::default()
        };
        self.send_options(request, language, options, first)
    }

    /// Like `send_progressive`, with every option of an editor run.
    pub fn send_options(
        &self,
        request: Request,
        language: Language,
        options: RunOptions,
        first: oneshot::Sender<Reply>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        self.send_with(move || Ok(request), language, options, Some(first), None)
    }

    pub fn reconnect(
        &self,
        profile: crate::profiles::Profile,
        language: Language,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<> {
        let t = language.translator();
        self.send_with(
            move || {
                profile.saved_request().map_err(|_| anyhow::anyhow!("{}", t(
            "Enter your password to reconnect. The saved credential is unavailable.",
            "Escribe tu contraseña para reconectar. La credencial guardada no está disponible."
        )))
            },
            language,
            RunOptions::default(),
            None,
            None,
        )
    }

    fn send_with<F: FnOnce() -> Result<Request> + Send + 'static>(
        &self,
        prepare: F,
        language: Language,
        options: RunOptions,
        first: Option<oneshot::Sender<Reply>>,
        events: Option<std::sync::mpsc::Sender<Activity>>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<F> {
        self.send_envelope(prepare, language, options, first, events, Carry::default())
    }

    fn send_envelope<F: FnOnce() -> Result<Request> + Send + 'static>(
        &self,
        prepare: F,
        language: Language,
        options: RunOptions,
        mut first: Option<oneshot::Sender<Reply>>,
        events: Option<std::sync::mpsc::Sender<Activity>>,
        carry: Carry,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<F> {
        let Carry {
            parameters,
            export,
            exported,
        } = carry;
        #[derive(Serialize)]
        struct Envelope<'a> {
            language: Language,
            progress: bool,
            #[serde(rename = "limitSimple")]
            limit_simple: bool,
            #[serde(rename = "actualPlan")]
            actual_plan: bool,
            statistics: bool,
            #[serde(rename = "ownerPid")]
            owner_pid: u32,
            /// Export all rows. Absent for every other request.
            #[serde(skip_serializing_if = "Option::is_none")]
            export: Option<&'a ExportTarget>,
            /// Values bound as parameters. Absent for every other request.
            #[serde(skip_serializing_if = "<[_]>::is_empty")]
            parameters: &'a [crate::params::Parameter],
            #[serde(flatten)]
            request: &'a Request,
        }
        let t = language.translator();
        let input = self.input.clone();
        let output = self.output.clone();
        let (sender, receiver) = oneshot::channel();
        let task = thread::Builder::new().name("sql-io".into()).spawn(move || {
            let result = (|| -> Result<Reply> {
                let request = prepare()?;
                let mut line = serde_json::to_vec(&Envelope {
                    language,
                    progress: first.is_some() || events.is_some(),
                    limit_simple: options.limit_simple,
                    // Only an editor run carries these. The driver ignores them elsewhere.
                    actual_plan: options.actual_plan && matches!(request, Request::Query { .. }),
                    statistics: options.statistics && matches!(request, Request::Query { .. }),
                    owner_pid: std::process::id(),
                    export: export
                        .as_ref()
                        .filter(|_| matches!(request, Request::Query { .. })),
                    // Only an editor run binds parameters.
                    parameters: if matches!(request, Request::Query { .. }) {
                        &parameters
                    } else {
                        &[]
                    },
                    request: &request,
                })?;
                line.push(b'\n');
                drop(request);
                drop(parameters);
                input
                    .lock()
                    .map_err(|_| {
                        anyhow::anyhow!("{}", t("Driver input closed", "Entrada cerrada"))
                    })?
                    .write_all(&line)?;
                drop(line);
                let mut output = output.lock().map_err(|_| {
                    anyhow::anyhow!("{}", t("Driver output closed", "Salida cerrada"))
                })?;
                loop {
                    let mut response = String::new();
                    let count = output.read_line(&mut response)?;
                    ensure!(
                        count != 0,
                        "{}",
                        if cfg!(target_os = "macos") {
                            t(
                                "The database driver stopped unexpectedly.",
                                "El controlador se detuvo inesperadamente.",
                            )
                        } else {
                            t(
                                "The driver stopped. Check your .NET installation.",
                                "El controlador terminó. Comprueba la instalación de .NET.",
                            )
                        }
                    );
                    let reply: Reply = serde_json::from_str(&response).context(t(
                        "Invalid driver response",
                        "Respuesta no válida del controlador",
                    ))?;
                    if !reply.partial {
                        return Ok(reply);
                    }
                    // Export progress has its own channel: it is never the grid preview.
                    if let Some(progress) = reply.exported {
                        if let Some(exported) = &exported {
                            let _ = exported.send(progress);
                        }
                        continue;
                    }
                    if let Some(sender) = first.take() {
                        let _ = sender.send(reply);
                    } else if let (Some(events), Some(event)) = (&events, reply.activity) {
                        let _ = events.send(event);
                    }
                }
            })();
            let _ = sender.send(result);
        });
        async move {
            task?;
            receiver.await.context(t(
                "The session stopped responding",
                "La sesión dejó de responder",
            ))?
        }
    }

    pub fn cancel(&self, t: Translate) -> Result<()> {
        let mut input = self.input.try_lock().map_err(|_| {
            anyhow::anyhow!(
                "{}",
                t(
                    "Sending a request. Try again.",
                    "Enviando la petición. Vuelve a intentar."
                )
            )
        })?;
        serde_json::to_writer(&mut *input, &Request::Cancel)?;
        input.write_all(b"\n")?;
        Ok(())
    }
}

impl Drop for Bridge {
    fn drop(&mut self) {
        let Some(mut child) = self.child.take() else {
            return;
        };
        if self.agent {
            // Let the worker cancel its own CLI subprocess before it exits.
            // Closing the last stdin handle also cancels an in-flight login.
            let _ = self.cancel(Language::En.translator());
            std::thread::spawn(move || {
                for _ in 0..60 {
                    if child.try_wait().ok().flatten().is_some() {
                        return;
                    }
                    std::thread::sleep(std::time::Duration::from_millis(50));
                }
                let _ = child.kill();
                let _ = child.wait();
            });
        } else {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures::executor::block_on;

    #[test]
    fn published_driver_has_all_authentication_providers() -> Result<()> {
        assert!(
            Bridge::command(Language::En.translator())?
                .arg("--check-auth")
                .status()?
                .success()
        );
        Ok(())
    }

    #[test]
    fn approved_queries_respect_the_active_database_and_reset_sqlite_permissions() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        let db = block_on(session.send(Request::demo()))?.database;
        let query = |sql: &str, write: bool, database: &str| {
            block_on(session.send(Request::AgentQuery {
                provider: "ollama".into(),
                database: database.into(),
                write,
                batches: vec![sql.into()],
            }))
        };
        let count = "SELECT COUNT(*) AS total FROM Sales;";
        let result = query(count, false, &db)?;
        assert!(result.error.is_none(), "{:?}", result.error);
        assert_eq!(result.sets[0].rows[0][0].as_deref(), Some("60"));
        assert!(query(count, false, "other")?.error.is_some());
        for sql in [
            "DELETE FROM Orders;",
            "SELECT 1; UPDATE Orders SET OrderId=2;",
            "ATTACH DATABASE ':memory:' AS extra;",
            "PRAGMA query_only=OFF;",
        ] {
            assert!(query(sql, false, &db)?.error.is_some(), "{sql}");
        }
        assert_eq!(
            query(count, false, &db)?.sets[0].rows[0][0].as_deref(),
            Some("60")
        );
        assert!(
            query("CREATE TEMP TABLE fixture(id INTEGER);", true, &db)?
                .error
                .is_none()
        );
        assert!(
            block_on(session.send(Request::Query {
                batches: vec!["DROP TABLE fixture;".into()]
            }))?
            .error
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn progressive_grid_does_not_lose_later_statements_or_responses() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let (tx, rx) = oneshot::channel();
        let finished = session.send_progressive(
            Request::Query {
                batches: vec!["SELECT * FROM Sales; SELECT 42;".into()],
            },
            Language::En,
            true,
            tx,
        );
        let preview = block_on(rx)?;
        assert!(preview.partial && !preview.sets[0].rows.is_empty());
        let reply = block_on(finished)?;
        assert!(!reply.partial && reply.error.is_none());
        assert_eq!(reply.sets[0].rows.len(), 60);
        assert_eq!(reply.sets[1].rows[0][0].as_deref(), Some("42"));
        let catalog = block_on(session.send(Request::Catalog {
            database: String::new(),
        }))?;
        assert!(!catalog.objects.is_empty());
        Ok(())
    }

    #[test]
    fn script_actions_never_execute_generated_ddl() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        for (name, kind) in [("Sales", "VIEW"), ("Orders", "TABLE")] {
            for action in [
                "select", "create", "drop", "recreate", "insert", "update", "delete",
            ] {
                let result = block_on(session.send(Request::Script {
                    schema: "main".into(),
                    name: name.into(),
                    action: action.into(),
                }))?;
                assert!(result.error.is_none(), "{:?}", result.error);
                let script = result.script.unwrap();
                if action == "recreate" {
                    assert!(script.contains(&format!("DROP {kind}")));
                }
                if matches!(action, "update" | "delete") {
                    assert!(script.contains("WHERE 1 = 0"));
                }
            }
        }
        let reply = block_on(session.send(Request::Query {
            batches: vec!["SELECT COUNT(*) FROM Sales;".into()],
        }))?;
        assert_eq!(reply.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    fn cancellation_keeps_the_sample_database_open() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let wait = session.send(Request::Query {
            batches: vec!["WITH RECURSIVE n(x) AS (VALUES(0) UNION ALL SELECT x+1 FROM n WHERE x < 20000000) SELECT sum(x) FROM n".into()],
        });
        thread::sleep(std::time::Duration::from_millis(200));
        session.cancel(Language::En.translator())?;
        let stopped = block_on(wait)?;
        assert_eq!(stopped.error.as_deref(), Some("Operation cancelled."));
        let reply = block_on(session.send(Request::Query {
            batches: vec!["SELECT COUNT(*) FROM Sales;".into()],
        }))?;
        assert_eq!(reply.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    fn sqlite_preview_quotes_names_and_limits_rows() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let create = r#"CREATE VIEW "items""; DROP TABLE Orders; --" AS
            SELECT o.Id FROM Orders o CROSS JOIN Products;"#;
        let object = DbObject {
            schema: "main".into(),
            name: "items\"; DROP TABLE Orders; --".into(),
            kind: "view".into(),
        };
        let preview = object.preview_sql(true, 100).unwrap();
        let reply = block_on(session.send(Request::Query {
            batches: vec![
                create.into(),
                preview.as_str().into(),
                "SELECT COUNT(*) FROM Orders;".into(),
            ],
        }))?;
        assert_eq!(reply.error, None);
        assert_eq!(reply.sets[0].rows.len(), 100);
        assert_eq!(reply.sets[1].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    fn sample_column_lookup_binds_names_as_parameters() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let columns = |schema: &str, name: &str| {
            block_on(session.send(Request::Columns {
                schema: schema.into(),
                name: name.into(),
            }))
        };
        let sales = columns("main", "Sales")?;
        assert_eq!(sales.error, None);
        let names: Vec<_> = sales.objects.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "OrderID",
                "Customer",
                "City",
                "Product",
                "OrderDate",
                "Status",
                "Total"
            ]
        );
        assert!(sales.objects.iter().all(|c| c.kind == "column"));
        for (schema, name) in [("main", "Sales'); DROP VIEW Sales; --"), ("other", "Sales")] {
            let reply = columns(schema, name)?;
            assert!(reply.error.is_none() && reply.objects.is_empty(), "{name}");
        }
        let count = block_on(session.send(Request::Query {
            batches: vec!["SELECT COUNT(*) FROM Sales;".into()],
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_column_lookup_reads_system_views() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        let server = env::var("SQLSTUDIO_TEST_SERVER")?;
        let reply = block_on(session.send(Request::Connect {
            auth: Auth::Windows,
            trust: server.to_lowercase().starts_with("(localdb)\\"),
            server,
            database: "master".into(),
            user: String::new(),
            password: String::new(),
        }))?;
        assert!(reply.connected && reply.error.is_none(), "{reply:?}");
        let columns = |schema: &str, name: &str| {
            block_on(session.send(Request::Columns {
                schema: schema.into(),
                name: name.into(),
            }))
        };
        let objects = columns("sys", "objects")?;
        assert_eq!(objects.error, None);
        let names: Vec<_> = objects.objects.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names[..3], ["name", "object_id", "principal_id"]);
        assert!(objects.objects.iter().all(|c| c.kind == "column"));
        assert_eq!(objects.objects[1].schema, "int");
        for (schema, name) in [
            ("sys", "objects]; DROP TABLE x; --"),
            ("sys'", "objects"),
            ("", "objects"),
        ] {
            let reply = columns(schema, name)?;
            assert!(reply.error.is_none() && reply.objects.is_empty(), "{name}");
        }
        Ok(())
    }

    #[test]
    fn demo_executes_queries_and_recovers_from_errors() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        let reply = block_on(session.send(Request::demo()))?;
        assert!(reply.connected && reply.objects.len() >= 4, "{reply:?}");
        let query = |sql: &str| {
            block_on(session.send(Request::Query {
                batches: vec![sql.into()],
            }))
        };
        assert!(query("invalid syntax").unwrap().error.is_some());
        let types = query("SELECT 42 AS value UNION ALL SELECT '0042' UNION ALL SELECT 1.25;")?;
        assert_eq!(types.sets[0].kinds, ["n", "s", "n"]);
        let reply = query("SELECT COUNT(*) FROM Sales; SELECT NULL, 'México';")?;
        assert_eq!(reply.sets[0].rows[0][0].as_deref(), Some("60"));
        assert_eq!(reply.sets[1].rows[0], [None, Some("México".into())]);
        let reply = query("SELECT a.Id FROM Customers a, Orders b, Products c")?;
        assert!(reply.sets[0].truncated);
        assert_eq!(reply.sets[0].rows.len(), 1000);
        let reply = query("SELECT printf('%08191d', 1) || '😀' AS texto;")?;
        assert!(reply.sets[0].truncated);
        let text = reply.sets[0].rows[0][0].as_ref().unwrap();
        assert!(text.ends_with("1…"));
        assert!(!text.contains('�'));
        Ok(())
    }

    fn texts(sql: &[&str]) -> Vec<crate::editor::Batch> {
        sql.iter().map(|text| (*text).into()).collect()
    }

    #[test]
    fn production_guard_parses_without_running_or_a_connection() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let classify = |sql: &[&str]| {
            block_on(parser.send(Request::Classify {
                batches: texts(sql),
            }))
        };
        let read = classify(&["SET NOCOUNT ON; SELECT 1;", "DECLARE @n int = 1; PRINT @n;"])?;
        assert!(read.read_only && read.error.is_none(), "{read:?}");
        for sql in [
            "UPDATE dbo.t SET a = 1;",
            "SELECT 1 AS a INTO #copy;",
            "SELECT * FROM OPENQUERY(remote, 'SELECT 1');",
            "SELEC 1;",
            "BEGIN TRAN;",
        ] {
            assert!(!classify(&["SELECT 1;", sql])?.read_only, "{sql}");
        }
        // Classifying a session's script never runs it.
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let delete = block_on(session.send(Request::Classify {
            batches: texts(&["DELETE FROM Orders;"]),
        }))?;
        assert!(!delete.read_only);
        let count = block_on(session.send(Request::Query {
            batches: texts(&["SELECT COUNT(*) FROM Orders;"]),
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    fn format(bridge: &Bridge, sql: &[&str]) -> Result<Reply> {
        block_on(bridge.send(Request::Format {
            batches: texts(sql),
        }))
    }

    #[test]
    fn format_never_executes_anything() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let reply = format(&session, &["delete from Orders", "drop table Orders"])?;
        assert_eq!(reply.error, None);
        assert_eq!(
            reply
                .formatted
                .iter()
                .map(|f| f.text.as_deref())
                .collect::<Vec<_>>(),
            [Some("DELETE FROM Orders"), Some("DROP TABLE Orders")]
        );
        let count = block_on(session.send(Request::Query {
            batches: texts(&["SELECT COUNT(*) FROM Orders;"]),
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    fn format_reports_the_first_parse_error_and_changes_nothing() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let mut batches = crate::editor::batches("select 1\nGO\nselect 2\nGO\nselect\nfrom t")
            .map_err(|line| anyhow::anyhow!("GO on line {line}"))?;
        batches.push("select 4".into());
        let reply = block_on(parser.send(Request::Format { batches }))?;
        assert!(reply.formatted.is_empty());
        assert_eq!(reply.error_line, Some(6));
        assert!(reply.error.unwrap().starts_with("Syntax error · line 6\n"));
        Ok(())
    }

    #[test]
    fn format_leaves_batches_with_comments_unchanged() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let reply = format(
            &parser,
            &["select 1 -- one", "select /* two */ 2", "select 3"],
        )?;
        let skipped: Vec<_> = reply
            .formatted
            .iter()
            .map(|f| f.skipped.as_deref())
            .collect();
        assert_eq!(skipped, [Some("comments"), Some("comments"), None]);
        assert_eq!(reply.formatted[2].text.as_deref(), Some("SELECT 3"));
        Ok(())
    }

    #[test]
    fn format_refuses_a_batch_whose_tokens_would_change() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        // The generator writes `total = 1` as `1 AS total`, which moves tokens.
        let reply = format(
            &parser,
            &[
                "select total = 1 from t",
                "select n'ñ' x, [A b], 1.50 from t",
            ],
        )?;
        assert_eq!(reply.formatted[0].text, None);
        assert_eq!(reply.formatted[0].skipped.as_deref(), Some("tokens"));
        assert_eq!(
            reply.formatted[1].text.as_deref(),
            Some("SELECT n'ñ' x,\n       [A b],\n       1.50\nFROM t")
        );
        Ok(())
    }

    #[test]
    fn parsing_survives_deeply_nested_and_long_batches() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let terms: Vec<String> = (0..32_000).map(|i| format!("a = {i}")).collect();
        let deep = format!("SELECT 1 FROM t WHERE {}", terms.join(" OR "));
        let read = block_on(parser.send(Request::Classify {
            batches: texts(&[&deep]),
        }))?;
        assert!(read.read_only && read.error.is_none(), "{:?}", read.error);
        let long: Vec<String> = (0..5_000).map(|i| format!("select a{i} from t")).collect();
        let reply = format(&parser, &[&long.join("\n")])?;
        let text = reply.formatted[0].text.as_deref().unwrap();
        assert!(
            text.starts_with("SELECT a0\nFROM t\n\nSELECT a1\n")
                && text.ends_with("SELECT a4999\nFROM t")
        );
        Ok(())
    }

    #[test]
    fn analysis_parses_on_a_worker_without_a_connection_and_runs_nothing() -> Result<()> {
        let script = "SELECT 1;\nGO\n\nUPDATE dbo.Orders SET Status = 1;\nGO\nSELECT a FROM t\nWHERE b = NULL;";
        let batches =
            || crate::editor::batches(script).map_err(|line| anyhow::anyhow!("GO {line}"));
        let parser = Bridge::open(Language::En.translator())?;
        let reply = block_on(parser.send(Request::Analyze {
            batches: batches()?,
        }))?;
        assert_eq!(reply.error, None);
        let found = crate::analysis::locate(&batches()?, &reply.problems, 0);
        let rules: Vec<_> = found.iter().map(|f| (f.rule.as_str(), f.line)).collect();
        assert_eq!(rules, [("SQL001", 3), ("SQL006", 5), ("SQL002", 6)]);
        assert_eq!(found[0].target.as_deref(), Some("[dbo].[Orders]"));
        // A syntax error is one problem, at its line.
        let broken = block_on(parser.send(Request::Analyze {
            batches: texts(&["SELECT 1;\nSELEC 2 FROM t;"]),
        }))?;
        assert!(
            matches!(broken.problems.as_slice(), [p] if p.rule == "SQL000" && p.line == 2),
            "{:?}",
            broken.problems
        );
        // Analyzing a session's script never runs it.
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let unfiltered = block_on(session.send(Request::Analyze {
            batches: texts(&["DELETE FROM Orders;"]),
        }))?;
        assert_eq!(unfiltered.problems[0].rule, "SQL001");
        let count = block_on(session.send(Request::Query {
            batches: texts(&["SELECT COUNT(*) FROM Orders;"]),
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        assert!(count.editable.is_empty(), "the sample offers no editing");
        Ok(())
    }

    #[test]
    fn the_sample_has_no_plans_and_keeps_working() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let plan = block_on(session.send(Request::Plan {
            batches: texts(&["DELETE FROM Orders;"]),
        }))?;
        assert!(plan.connected && plan.plans.is_empty(), "{plan:?}");
        assert!(plan.error.unwrap().contains("need SQL Server"));
        let options = RunOptions {
            actual_plan: true,
            statistics: true,
            ..RunOptions::default()
        };
        let count = block_on(session.send_run(
            Request::Query {
                batches: texts(&["SELECT COUNT(*) FROM Orders;"]),
            },
            options,
        ))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        assert!(count.plans.is_empty() && count.error.is_none());
        Ok(())
    }

    #[test]
    fn sample_sessions_always_report_no_open_transaction() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        assert_eq!(block_on(session.send(Request::demo()))?.transactions, None);
        let reply = block_on(session.send(Request::Query {
            batches: texts(&["SELECT 1;"]),
        }))?;
        assert_eq!(reply.transactions, Some(0));
        Ok(())
    }

    /// An editor run that exports every row to `path`.
    fn export(
        session: &Bridge,
        sql: &str,
        path: &std::path::Path,
        format: ExportFormat,
        progress: Option<std::sync::mpsc::Sender<Exported>>,
    ) -> Result<Reply> {
        let (first, _preview) = oneshot::channel();
        block_on(
            session.send_export(
                Request::Query {
                    batches: crate::editor::batches(sql)
                        .map_err(|line| anyhow::anyhow!("GO on line {line}"))?,
                },
                Language::En,
                RunOptions::default(),
                Some(ExportTarget {
                    path: path.to_string_lossy().into_owned(),
                    format,
                }),
                first,
                progress,
            ),
        )
    }

    fn files_in(dir: &std::path::Path) -> Vec<String> {
        let mut names: Vec<_> = std::fs::read_dir(dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The cells of driver/export-vector.json as one SQLite SELECT.
    fn vector_sql(v: &serde_json::Value) -> String {
        let columns = v["columns"].as_array().unwrap();
        let kinds = v["kinds"].as_array().unwrap();
        let rows = v["rows"].as_array().unwrap();
        let selects: Vec<String> = rows
            .iter()
            .enumerate()
            .map(|(r, row)| {
                let kind = kinds[r].as_str().unwrap().as_bytes();
                let cells: Vec<String> = row
                    .as_array()
                    .unwrap()
                    .iter()
                    .enumerate()
                    .map(|(i, cell)| {
                        let literal = match cell.as_str() {
                            None => "NULL".to_string(),
                            Some(text) if kind[i] == b'n' => text.to_string(),
                            Some(text) => format!("'{}'", text.replace('\'', "''")),
                        };
                        if r == 0 {
                            let name = columns[i].as_str().unwrap().replace('"', "\"\"");
                            format!("{literal} AS \"{name}\"")
                        } else {
                            literal
                        }
                    })
                    .collect();
                format!("SELECT {}", cells.join(", "))
            })
            .collect();
        selects.join("\nUNION ALL ")
    }

    #[test]
    fn partial_export_names_are_recognized_exactly() {
        let id = "0123456789abcdef0123456789ABCDEF";
        assert!(is_partial_export(
            &format!(".Orders.csv.{id}.sqlstudio-partial"),
            "Orders.csv"
        ));
        for other in [
            "Orders.csv".to_string(),
            format!("Orders.csv.{id}.sqlstudio-partial"),
            format!(".Other.csv.{id}.sqlstudio-partial"),
            format!(".Orders.csv.{}.sqlstudio-partial", &id[1..]),
            format!(".Orders.csv.{id}.sqlstudio-partial.txt"),
            ".Orders.csv.zzzzzzzzzzzzzzzzzzzzzzzzzzzzzzzz.sqlstudio-partial".into(),
        ] {
            assert!(!is_partial_export(&other, "Orders.csv"), "{other}");
        }
    }

    #[test]
    fn sample_export_matches_the_shared_vector() -> Result<()> {
        let v: serde_json::Value =
            serde_json::from_str(include_str!("../driver/export-vector.json"))?;
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let dir = tempfile::tempdir()?;
        let sql = vector_sql(&v);
        let csv = dir.path().join("vector.csv");
        let reply = export(&session, &sql, &csv, ExportFormat::Csv, None)?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        // The grid holds the very cells the file was written from.
        let rows = v["rows"].as_array().unwrap();
        assert_eq!(reply.sets[0].rows.len(), rows.len());
        assert_eq!(reply.sets[0].rows[3][1].as_deref(), Some("México 😀 ñ"));
        assert_eq!(
            reply.sets[0].kinds,
            v["kinds"]
                .as_array()
                .unwrap()
                .iter()
                .map(|k| k.as_str().unwrap())
                .collect::<Vec<_>>()
        );
        assert_eq!(std::fs::read_to_string(&csv)?, v["csv"].as_str().unwrap());
        let json = dir.path().join("vector.json");
        assert!(
            export(&session, &sql, &json, ExportFormat::Json, None)?
                .error
                .is_none()
        );
        assert_eq!(std::fs::read_to_string(&json)?, v["json"].as_str().unwrap());
        assert_eq!(files_in(dir.path()), ["vector.csv", "vector.json"]);
        Ok(())
    }

    #[test]
    fn sample_export_writes_every_row_while_the_grid_keeps_its_limit() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("rows.csv");
        let (sender, receiver) = std::sync::mpsc::channel();
        let sql = "WITH RECURSIVE n(x) AS (VALUES(1) UNION ALL SELECT x + 1 FROM n WHERE x < 5000)\nSELECT x AS id, printf('=row %d', x) AS label FROM n;\nSELECT COUNT(*) AS total FROM Sales;";
        let reply = export(&session, sql, &path, ExportFormat::Csv, Some(sender))?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        assert_eq!(reply.sets[0].rows.len(), 1000);
        assert!(reply.sets[0].truncated);
        let report = reply.exported.expect("an export report");
        assert!(
            report.done && report.rows == 5001 && report.sets == 2,
            "{report:?}"
        );
        assert_eq!(report.files.len(), 2);
        let text = std::fs::read_to_string(&path)?;
        assert_eq!(text.matches("\r\n").count(), 5001);
        assert!(text.ends_with("\"5000\",\"'=row 5000\"\r\n"));
        assert_eq!(
            std::fs::read_to_string(dir.path().join("rows-2.csv"))?,
            "\"total\"\r\n\"60\"\r\n"
        );
        assert_eq!(report.files[0].rows, 5000);
        assert_eq!(
            report.bytes,
            report.files.iter().map(|f| f.bytes).sum::<u64>()
        );
        // Progress came through its own channel, up to every row of the first set.
        let progress: Vec<Exported> = receiver.try_iter().collect();
        assert!(progress.iter().any(|p| p.rows >= 5000), "{progress:?}");
        assert!(progress.iter().all(|p| !p.done));
        assert!(
            reply
                .messages
                .iter()
                .any(|m| m.starts_with("Exported 5,001 rows to 2 files"))
        );
        // A workbook holds both sets as sheets of one file.
        let book = dir.path().join("rows.xlsx");
        let reply = export(&session, sql, &book, ExportFormat::Xlsx, None)?;
        let report = reply.exported.unwrap();
        assert!(report.done && report.files.len() == 1 && report.files[0].bytes > 0);
        assert_eq!(std::fs::read(&book)?[..2], *b"PK");
        assert_eq!(
            files_in(dir.path()),
            ["rows-2.csv", "rows.csv", "rows.xlsx"]
        );
        Ok(())
    }

    #[test]
    fn a_cancelled_or_failed_export_leaves_no_file() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let dir = tempfile::tempdir()?;
        let path = dir.path().join("huge.csv");
        std::fs::write(&path, "keep me")?;
        let (first, _preview) = oneshot::channel();
        let wait = session.send_export(
            Request::Query {
                batches: vec!["WITH RECURSIVE n(x) AS (VALUES(0) UNION ALL SELECT x+1 FROM n WHERE x < 50000000) SELECT x FROM n".into()],
            },
            Language::En,
            RunOptions::default(),
            Some(ExportTarget {
                path: path.to_string_lossy().into_owned(),
                format: ExportFormat::Csv,
            }),
            first,
            None,
        );
        // A hidden partial file appears next to the target while rows stream in.
        let partial = || {
            files_in(dir.path())
                .iter()
                .any(|name| is_partial_export(name, "huge.csv"))
        };
        for _ in 0..100 {
            if partial() {
                break;
            }
            thread::sleep(std::time::Duration::from_millis(50));
        }
        assert!(partial(), "no partial file appeared");
        session.cancel(Language::En.translator())?;
        let stopped = block_on(wait)?;
        assert!(stopped.cancelled, "{stopped:?}");
        assert!(stopped.exported.is_some_and(|e| !e.done));
        assert_eq!(files_in(dir.path()), ["huge.csv"]);
        assert_eq!(std::fs::read_to_string(&path)?, "keep me");
        // An error after some rows also deletes the partial file.
        let failed = export(
            &session,
            "SELECT 1 AS one;\nSELECT * FROM no_such_table;",
            &path,
            ExportFormat::Json,
            None,
        )?;
        assert!(failed.error.is_some() && failed.exported.is_some_and(|e| !e.done));
        assert_eq!(files_in(dir.path()), ["huge.csv"]);
        // A target the driver refuses runs nothing.
        let refused = export(
            &session,
            "DELETE FROM Orders;",
            std::path::Path::new("relative.csv"),
            ExportFormat::Csv,
            None,
        )?;
        assert!(refused.error.is_some_and(|e| e.contains("Choose a file")));
        let count = block_on(session.send(Request::Query {
            batches: vec!["SELECT COUNT(*) FROM Orders;".into()],
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_exports_5000_rows_from_a_temp_table() -> Result<()> {
        let session = local_server()?;
        let setup = script(
            &session,
            "CREATE TABLE #export (id int NOT NULL PRIMARY KEY, name nvarchar(40) NOT NULL,\n    amount decimal(12, 2) NOT NULL, note nvarchar(max) NULL, created datetime2 NOT NULL);\nINSERT INTO #export (id, name, amount, note, created)\nSELECT value, CONCAT(N'Row ', value), value * 1.25,\n    CASE WHEN value % 100 = 0 THEN N'=HYPERLINK(\"x\")' END, DATEADD(minute, value, '2026-01-01')\nFROM GENERATE_SERIES(1, 5000);",
        )?;
        assert!(setup.error.is_none(), "{:?}", setup.error);
        let dir = tempfile::tempdir()?;
        // A plain SELECT * that Limit simple SELECT * would cut to 1,001 rows.
        let csv = dir.path().join("export.csv");
        let reply = export(
            &session,
            "SELECT * FROM #export;",
            &csv,
            ExportFormat::Csv,
            None,
        )?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        assert!(reply.sets[0].rows.len() == 1000 && reply.sets[0].truncated);
        assert_eq!(reply.exported.as_ref().map(|e| e.rows), Some(5000));
        let text = std::fs::read_to_string(&csv)?;
        assert_eq!(text.lines().count(), 5001);
        assert!(text.contains("\"'=HYPERLINK(\"\"x\"\")\""));
        assert!(text.contains("\"6250.00\""));
        let json = dir.path().join("export.json");
        assert!(
            export(
                &session,
                "SELECT * FROM #export ORDER BY id;",
                &json,
                ExportFormat::Json,
                None
            )?
            .error
            .is_none()
        );
        let rows: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json)?)?;
        assert_eq!(rows.as_array().map(Vec::len), Some(5000));
        assert_eq!(rows[4999]["amount"], serde_json::json!(6250.00));
        assert!(rows[0]["note"].is_null() && rows[99]["note"] == "=HYPERLINK(\"x\")");
        let book = dir.path().join("export.xlsx");
        let reply = export(
            &session,
            "SELECT * FROM #export ORDER BY id;",
            &book,
            ExportFormat::Xlsx,
            None,
        )?;
        assert!(reply.exported.is_some_and(|e| e.done && e.rows == 5000));
        assert_eq!(
            files_in(dir.path()),
            ["export.csv", "export.json", "export.xlsx"]
        );
        assert_eq!(
            script(&session, "SELECT @@TRANCOUNT;")?.transactions,
            Some(0)
        );
        script(&session, "DROP TABLE #export;")?;
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_export_leaves_out_key_info_hidden_columns() -> Result<()> {
        let session = local_server()?;
        let setup = script(
            &session,
            "CREATE TABLE #keyed (Id int NOT NULL PRIMARY KEY, Name nvarchar(20) NOT NULL);\nINSERT INTO #keyed (Id, Name) VALUES (1, N'Ana'), (2, N'=Luis');",
        )?;
        assert!(setup.error.is_none(), "{:?}", setup.error);
        let dir = tempfile::tempdir()?;
        // KeyInfo appends the hidden key column Id to this result. The grid
        // and every file hold only the column the query returns.
        let sql = "SELECT Name FROM #keyed ORDER BY Id;";
        let csv = dir.path().join("keyed.csv");
        let reply = export(&session, sql, &csv, ExportFormat::Csv, None)?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        assert_eq!(reply.sets[0].columns, ["Name"]);
        assert!(reply.sets[0].rows.iter().all(|r| r.len() == 1));
        assert_eq!(
            std::fs::read_to_string(&csv)?,
            "\"Name\"\r\n\"Ana\"\r\n\"'=Luis\"\r\n"
        );
        let json = dir.path().join("keyed.json");
        assert!(
            export(&session, sql, &json, ExportFormat::Json, None)?
                .error
                .is_none()
        );
        let rows: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(&json)?)?;
        let keys: Vec<Vec<&String>> = rows
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_object().unwrap().keys().collect())
            .collect();
        assert_eq!(keys, [vec!["Name"], vec!["Name"]]);
        let book = dir.path().join("keyed.xlsx");
        let reply = export(&session, sql, &book, ExportFormat::Xlsx, None)?;
        assert!(reply.exported.is_some_and(|e| e.done && e.rows == 2));
        // With the key in the query the result stays editable after an export:
        // the export run read it with browse metadata like any editor run.
        let both = dir.path().join("both.csv");
        let reply = export(
            &session,
            "SELECT Id, Name FROM #keyed ORDER BY Id;",
            &both,
            ExportFormat::Csv,
            None,
        )?;
        assert!(
            reply.editable.first().is_some_and(Option::is_some),
            "{:?}",
            reply.editable
        );
        assert_eq!(
            std::fs::read_to_string(&both)?,
            "\"Id\",\"Name\"\r\n\"1\",\"Ana\"\r\n\"2\",\"'=Luis\"\r\n"
        );
        script(&session, "DROP TABLE #keyed;")?;
        Ok(())
    }

    /// A raw request line, as a client other than the app could write it.
    fn raw(session: &Bridge, line: &str) -> Result<Reply> {
        session
            .input
            .lock()
            .unwrap()
            .write_all(format!("{line}\n").as_bytes())?;
        let mut response = String::new();
        session.output.lock().unwrap().read_line(&mut response)?;
        Ok(serde_json::from_str(&response)?)
    }

    #[test]
    fn kill_sends_the_session_as_a_json_number() -> Result<()> {
        let request = Request::Kill {
            session: 64,
            login: "etl_loader".into(),
            since: "2026-12-18T09:00:00.000".into(),
        };
        let json = serde_json::to_value(&request)?;
        assert_eq!(json["op"], "kill");
        assert!(json["session"].is_i64() && json["session"] == 64);
        // The sample has no sessions: monitor and kill explain that SQL Server is needed.
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let reply = block_on(session.send(request))?;
        assert!(reply.error.is_some_and(|e| e.contains("needs SQL Server")));
        Ok(())
    }

    fn monitor(session: &Bridge) -> Result<crate::activity::Snapshot> {
        let reply = block_on(session.send(Request::Monitor {
            view: "sessions",
            sort: "cpu",
        }))?;
        ensure!(reply.error.is_none(), "{:?}", reply.error);
        reply.monitor.context("no snapshot")
    }

    fn spid(session: &Bridge) -> Result<i32> {
        Ok(script(session, "SELECT @@SPID;")?.sets[0].rows[0][0]
            .as_deref()
            .context("no spid")?
            .parse()?)
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_monitor_reports_a_real_blocking_pair() -> Result<()> {
        let holder = local_server()?;
        let waiter = local_server()?;
        let watcher = local_server()?;
        let (holder_id, waiter_id, own) = (spid(&holder)?, spid(&waiter)?, spid(&watcher)?);
        // An application lock in a transaction: no table, temporary or not.
        let resource = format!("sqlstudio-monitor-{}", std::process::id());
        let lock = format!(
            "BEGIN TRANSACTION;\nDECLARE @result int;\nEXEC @result = sys.sp_getapplock @Resource = N'{resource}', @LockMode = 'Exclusive', @LockOwner = 'Transaction', @LockTimeout = 30000;\nSELECT @result AS result;"
        );
        let held = script(&holder, &lock)?;
        assert_eq!(held.sets[0].rows[0][0].as_deref(), Some("0"), "{held:?}");
        let blocked = waiter.send(Request::Query {
            batches: vec![lock.as_str().into()],
        });
        let mut found = None;
        for _ in 0..50 {
            let snapshot = monitor(&watcher)?;
            if snapshot
                .sessions
                .iter()
                .any(|s| s.id == waiter_id && s.blocked_by == holder_id)
            {
                found = Some(snapshot);
                break;
            }
            thread::sleep(std::time::Duration::from_millis(100));
        }
        let snapshot = found.context("the monitor never showed the blocked session")?;
        assert_eq!(snapshot.spid, own);
        assert!(!snapshot.limited);
        // SQL Studio's own session is never listed.
        assert!(snapshot.sessions.iter().all(|s| s.id != own));
        let waiting = snapshot
            .sessions
            .iter()
            .find(|s| s.id == waiter_id)
            .unwrap();
        assert!(waiting.wait_type.starts_with("LCK_M_X"), "{waiting:?}");
        assert!(waiting.sql.contains("sp_getapplock"), "{:?}", waiting.sql);
        assert!(waiting.sql.contains(&resource));
        let head = snapshot
            .sessions
            .iter()
            .find(|s| s.id == holder_id)
            .unwrap();
        assert_eq!(head.open_transactions, 1);
        // A sleeping session shows the last batch its client sent: here the
        // @@TRANCOUNT probe SQL Studio sends after each query.
        assert!(
            head.user_process && head.sql.contains("@@TRANCOUNT"),
            "{head:?}"
        );
        let tree = crate::activity::blocking_tree(&snapshot.sessions);
        assert_eq!(
            tree.iter().map(|n| (n.id, n.depth)).collect::<Vec<_>>(),
            [(holder_id, 0), (waiter_id, 1)]
        );
        // The monitor holds no transaction of its own.
        assert_eq!(script(&watcher, "SELECT 1;")?.transactions, Some(0));
        // Release the lock: the waiter gets it, then both roll back.
        assert_eq!(script(&holder, "ROLLBACK;")?.transactions, Some(0));
        let granted = block_on(blocked)?;
        // 1: granted after waiting for the incompatible lock to be released.
        assert_eq!(
            granted.sets[0].rows[0][0].as_deref(),
            Some("1"),
            "{granted:?}"
        );
        assert_eq!(script(&waiter, "ROLLBACK;")?.transactions, Some(0));
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_kill_takes_only_a_checked_whole_number() -> Result<()> {
        let watcher = local_server()?;
        let victim = local_server()?;
        let (own, victim_id) = (spid(&watcher)?, spid(&victim)?);
        let kill = |session: i32, login: &str, since: &str| {
            block_on(watcher.send(Request::Kill {
                session,
                login: login.into(),
                since: since.into(),
            }))
        };
        let snapshot = monitor(&watcher)?;
        let target = snapshot
            .sessions
            .iter()
            .find(|s| s.id == victim_id)
            .unwrap()
            .clone();
        assert!(
            kill(own, "", "")?
                .error
                .is_some_and(|e| e.contains("its own session"))
        );
        for system in [1, 50] {
            assert!(
                kill(system, "", "")?
                    .error
                    .is_some_and(|e| e.contains("whole number"))
            );
        }
        // The session id alone is not enough: the login time must still match.
        let stale = kill(victim_id, &target.login, "2001-01-01T00:00:00.000")?;
        assert!(
            stale
                .error
                .is_some_and(|e| e.contains("another connection"))
        );
        // Text never reaches KILL: a string, a fraction or a statement is refused.
        for line in [
            r#"{"op":"kill","language":"en","session":"57"}"#,
            r#"{"op":"kill","language":"en","session":"57; SHUTDOWN WITH NOWAIT"}"#,
            r#"{"op":"kill","language":"en","session":57.5}"#,
            r#"{"op":"kill","language":"en","session":[57]}"#,
        ] {
            let reply = raw(&watcher, line)?;
            assert!(
                reply.error.is_some_and(|e| e.contains("whole number")),
                "{line}"
            );
        }
        let login_time = |session: &Bridge| -> Result<String> {
            let reply = script(
                session,
                "SELECT CONVERT(varchar(23), login_time, 126) FROM sys.dm_exec_sessions WHERE session_id = @@SPID;",
            )?;
            Ok(reply.sets[0].rows[0][0].clone().unwrap_or_default())
        };
        assert_eq!(
            login_time(&victim)?,
            target.login_time,
            "nothing was ended yet"
        );
        let ended = kill(victim_id, &target.login, &target.login_time)?;
        assert!(ended.error.is_none(), "{:?}", ended.error);
        assert!(
            ended
                .messages
                .iter()
                .any(|m| m == &format!("Session {victim_id} ended."))
        );
        // SqlClient reconnects a broken idle connection on its own: the
        // session that answers now is a new one.
        let after = script(&victim, "SELECT 1;")?;
        assert!(
            after.error.is_some() || login_time(&victim)? != target.login_time,
            "the session was not ended"
        );
        assert!(script(&watcher, "SELECT 1;")?.error.is_none());
        Ok(())
    }

    /// The grid an export run loads is the grid a plain run of the same SQL
    /// loads, so the Chart tab, which reads only the grid, draws the same.
    fn same_grid_and_chart(plain: &Reply, exported: &Reply) {
        assert!(plain.error.is_none(), "{:?}", plain.error);
        assert!(exported.error.is_none(), "{:?}", exported.error);
        assert!(exported.exported.as_ref().is_some_and(|e| e.done));
        assert_eq!(plain.sets.len(), exported.sets.len());
        for (a, b) in plain.sets.iter().zip(&exported.sets) {
            assert_eq!(a.columns, b.columns);
            assert_eq!(a.rows, b.rows);
            assert_eq!(a.kinds, b.kinds);
            assert_eq!(a.truncated, b.truncated);
            let chart = |g: &Grid| {
                let spec = crate::chart::default_spec(g).expect("a numeric column to chart");
                let rows: Vec<usize> = (0..g.rows.len()).collect();
                crate::chart::extract(g, &rows, &spec, "Other")
            };
            assert_eq!(chart(a), chart(b));
        }
    }

    #[test]
    fn an_export_run_loads_the_grid_and_the_chart_a_plain_run_does() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let dir = tempfile::tempdir()?;
        let sql = "SELECT Customer, City, OrderDate, Total FROM Sales ORDER BY OrderID;";
        let plain = block_on(session.send(Request::Query {
            batches: vec![sql.into()],
        }))?;
        let exported = export(
            &session,
            sql,
            &dir.path().join("sales.csv"),
            ExportFormat::Csv,
            None,
        )?;
        same_grid_and_chart(&plain, &exported);
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_export_runs_load_the_grid_and_the_chart_a_plain_run_does() -> Result<()> {
        let session = local_server()?;
        let setup = script(
            &session,
            "CREATE TABLE #charted (Id int NOT NULL PRIMARY KEY, Region nvarchar(20) NULL, Sold date NOT NULL, Amount decimal(12, 2) NULL, Ratio float NULL, Fee money NOT NULL, Active bit NOT NULL, Note nvarchar(max) NULL);\nINSERT INTO #charted (Id, Region, Sold, Amount, Ratio, Fee, Active, Note)\nSELECT g.value, CHOOSE(1 + g.value % 4, N'North', N'South', NULL, N'=East'), DATEADD(day, g.value % 90, '2026-01-01'), IIF(g.value % 7 = 0, NULL, g.value * 1.25), g.value / 3.0E0, g.value % 50, g.value % 2, IIF(g.value = 3, REPLICATE(CONVERT(nvarchar(max), N'x'), 70000), N'short')\nFROM GENERATE_SERIES(1, 1500) AS g;",
        )?;
        assert!(setup.error.is_none(), "{:?}", setup.error);
        let dir = tempfile::tempdir()?;
        // One table, so KeyInfo browse mode reads it; more rows than the grid keeps;
        // a cell the grid shortens; NULLs and every numeric kind.
        for (sql, format) in [
            (
                "SELECT Id, Region, Sold, Amount, Ratio, Fee, Active, Note FROM #charted ORDER BY Id;",
                ExportFormat::Xlsx,
            ),
            (
                "SELECT Region, SUM(Amount) AS Total, COUNT(*) AS Orders FROM #charted GROUP BY Region ORDER BY Region;",
                ExportFormat::Json,
            ),
        ] {
            let plain = script(&session, sql)?;
            let path = dir.path().join(format!("charted.{}", format.extension()));
            let exported = export(&session, sql, &path, format, None)?;
            same_grid_and_chart(&plain, &exported);
            assert_eq!(plain.editable.len(), exported.editable.len());
        }
        // The cases above happened: the grid kept 1,000 of 1,500 rows, shortened
        // the long note and, through KeyInfo, can edit the table.
        let rows = script(
            &session,
            "SELECT Id, Region, Sold, Amount, Ratio, Fee, Active, Note FROM #charted ORDER BY Id;",
        )?;
        let set = &rows.sets[0];
        assert!(set.truncated && set.rows.len() == 1000);
        assert_eq!(set.kinds[2].as_bytes()[7], b't', "{:?}", set.kinds[2]);
        assert!(rows.editable.first().is_some_and(Option::is_some));
        script(&session, "DROP TABLE #charted;")?;
        Ok(())
    }

    fn parameter(
        name: &str,
        kind: &str,
        value: Option<&str>,
        batches: &[usize],
    ) -> crate::params::Parameter {
        let kind = crate::params::Kind::parse(kind).expect("a known type");
        crate::params::Parameter::new(name, kind, value, batches.to_vec()).expect("a valid value")
    }

    /// An editor run that carries both bound values and an export, as
    /// Export all rows sends a parameterized script.
    fn export_bound(
        session: &Bridge,
        sql: &str,
        path: &std::path::Path,
        parameters: Vec<crate::params::Parameter>,
    ) -> Result<Reply> {
        let (first, _preview) = oneshot::channel();
        let (exported, _progress) = std::sync::mpsc::channel();
        block_on(
            session.send_editor_run(
                Request::Query {
                    batches: crate::editor::batches(sql)
                        .map_err(|line| anyhow::anyhow!("GO on line {line}"))?,
                },
                Language::En,
                RunOptions::default(),
                Carry {
                    parameters,
                    export: Some(ExportTarget {
                        path: path.to_string_lossy().into_owned(),
                        format: ExportFormat::Csv,
                    }),
                    exported: Some(exported),
                },
                first,
            ),
        )
    }

    #[test]
    fn sample_export_writes_only_the_rows_its_bound_values_select() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let dir = tempfile::tempdir()?;
        let sql =
            "SELECT OrderID, Customer FROM Sales WHERE Customer = @customer ORDER BY OrderID;";
        let path = dir.path().join("ana.csv");
        let reply = export_bound(
            &session,
            sql,
            &path,
            vec![parameter(
                "@customer",
                "nvarchar(40)",
                Some("Ana Torres"),
                &[0],
            )],
        )?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        let report = reply.exported.expect("an export report");
        assert!(report.done && report.rows == 6, "{report:?}");
        let text = std::fs::read_to_string(&path)?;
        assert_eq!(text.matches("\r\n").count(), 7, "{text}");
        assert_eq!(text.matches("\"Ana Torres\"").count(), 6, "{text}");
        // Concatenated, this value would select every order. Bound, it is
        // one customer's name that no order has.
        let path = dir.path().join("none.csv");
        let reply = export_bound(
            &session,
            sql,
            &path,
            vec![parameter(
                "@customer",
                "nvarchar(40)",
                Some("Ana Torres' OR '1'='1"),
                &[0],
            )],
        )?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        assert_eq!(reply.exported.map(|r| r.rows), Some(0));
        assert!(reply.sets[0].rows.is_empty());
        Ok(())
    }

    type Found = (String, Option<String>, Option<String>, Vec<usize>);

    fn found(reply: &Reply) -> Vec<Found> {
        reply
            .variables
            .iter()
            .map(|v| {
                (
                    v.name.clone(),
                    v.kind.clone(),
                    v.hint.clone(),
                    v.batches.clone(),
                )
            })
            .collect()
    }

    fn variables(parser: &Bridge, sql: &str) -> Result<Reply> {
        block_on(parser.send(Request::Variables {
            batches:
                crate::editor::batches(sql).map_err(|line| anyhow::anyhow!("GO on line {line}"))?,
        }))
    }

    fn v(name: &str, kind: Option<&str>, hint: Option<&str>, batches: &[usize]) -> Found {
        (
            name.into(),
            kind.map(Into::into),
            hint.map(Into::into),
            batches.to_vec(),
        )
    }

    #[test]
    fn parser_lists_only_variables_the_script_never_declares() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let reply = variables(
            &parser,
            "DECLARE @local int = 1;
SELECT @local, @@ROWCOUNT, '@text', @since -- @comment
FROM #Orders AS o WHERE o.Status = @status AND o.Total > 10.5 AND @min <= o.Total;
GO
SELECT @local /* @hidden */;
GO
CREATE PROCEDURE #p @inside int AS SELECT @inside, @body;
GO
DECLARE @t TABLE (Id int); INSERT INTO @t VALUES (@id); SELECT * FROM @t;
EXEC sys.sp_executesql N'SELECT @x', N'@x int', @x = @value;
SELECT TOP (@top) name FROM sys.objects;
SELECT name FROM sys.objects ORDER BY name OFFSET @skip ROWS FETCH NEXT @take ROWS ONLY;",
        )?;
        assert_eq!(reply.error, None);
        assert_eq!(
            found(&reply),
            [
                v("@since", None, None, &[0]),
                v("@status", None, Some("o.Status"), &[0]),
                v("@min", None, Some("o.Total"), &[0]),
                v("@local", None, None, &[1]),
                v("@id", None, None, &[3]),
                v("@value", None, None, &[3]),
                v("@top", Some("int"), Some("TOP"), &[3]),
                v("@skip", Some("int"), Some("OFFSET"), &[3]),
                v("@take", Some("int"), Some("FETCH"), &[3]),
            ]
        );
        // The column comes back for the app to look up in its catalog.
        let status = &reply.variables[1];
        assert_eq!(
            (status.table.as_deref(), status.column.as_deref()),
            (Some("#Orders"), Some("Status"))
        );
        // Names compare without case, as SQL Server does, and keep their first spelling.
        let same = variables(&parser, "SELECT @Day; SELECT @DAY;")?;
        assert_eq!(found(&same), [v("@Day", None, None, &[0])]);
        // A script without variables, and one that does not parse.
        assert!(variables(&parser, "SELECT 1;")?.variables.is_empty());
        let broken = variables(&parser, "SELECT 1;\nGO\nSELECT @a +")?;
        assert!(broken.variables.is_empty() && broken.error.is_some());
        assert_eq!(broken.error_line, Some(3));
        Ok(())
    }

    #[test]
    fn parser_infers_types_from_columns_the_script_creates_and_from_literals() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let reply = variables(
            &parser,
            "CREATE TABLE #People (Id int, Name nvarchar(40), Born date NULL,
    Code varchar(12), Paid decimal(10,2), Guid uniqueidentifier);
GO
SELECT p.Name FROM #People AS p
WHERE p.Born >= @born AND Id = @person AND p.Code LIKE @code
  AND p.Paid BETWEEN @low AND @high AND Guid = @guid
  AND @when < '2026-12-01T08:00' AND @flag = N'x' AND @big = 3000000000;
UPDATE #People SET Name = @name WHERE Id IN (@a, @b);
INSERT INTO #People (Id, Code) VALUES (@newId, @newCode);",
        )?;
        assert_eq!(reply.error, None);
        assert_eq!(
            found(&reply),
            [
                v("@born", Some("date"), Some("p.Born"), &[1]),
                v("@person", Some("int"), Some("Id"), &[1]),
                v("@code", Some("varchar(8000)"), Some("p.Code"), &[1]),
                v("@low", Some("decimal(10,2)"), Some("p.Paid"), &[1]),
                v("@high", Some("decimal(10,2)"), Some("p.Paid"), &[1]),
                v("@guid", Some("uniqueidentifier"), Some("Guid"), &[1]),
                v("@when", Some("datetime2"), Some("'2026-12-01T08:00'"), &[1]),
                v("@flag", Some("nvarchar(4000)"), Some("N'x'"), &[1]),
                v("@big", Some("bigint"), Some("3000000000"), &[1]),
                v("@name", Some("nvarchar(40)"), Some("Name"), &[1]),
                v("@a", Some("int"), Some("Id"), &[1]),
                v("@b", Some("int"), Some("Id"), &[1]),
                v("@newId", Some("int"), Some("Id"), &[1]),
                v("@newCode", Some("varchar(12)"), Some("Code"), &[1]),
            ]
        );
        Ok(())
    }

    #[test]
    fn sample_binds_parameters_as_data_never_as_sql() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let hostile = "'; DROP TABLE Orders; --";
        let reply = block_on(session.send_parameters_for_test(
            Request::Query {
                batches: texts(&[
                    "SELECT @v AS v, @n + 1 AS n, @none IS NULL AS none, typeof(@d) AS d, @g AS g, @b AS b, @day AS day\nFROM Orders WHERE Id = @id;",
                ]),
            },
            vec![
                parameter("@v", "nvarchar(100)", Some(hostile), &[0]),
                parameter("@n", "int", Some("41"), &[0]),
                parameter("@none", "date", None, &[0]),
                parameter("@d", "decimal(10,2)", Some("1.5"), &[0]),
                parameter(
                    "@g",
                    "uniqueidentifier",
                    Some("{6F9619FF-8B86-D011-B42D-00C04FC964FF}"),
                    &[0],
                ),
                parameter("@b", "bit", Some("true"), &[0]),
                parameter("@day", "datetime2", Some("2026-12-01T08:30"), &[0]),
                parameter("@id", "bigint", Some("1084"), &[0]),
            ],
        ))?;
        assert_eq!(reply.error, None);
        assert_eq!(
            reply.sets[0].rows,
            [[
                Some(hostile.into()),
                Some("42".into()),
                Some("1".into()),
                Some("real".into()),
                Some("6f9619ff-8b86-d011-b42d-00c04fc964ff".into()),
                Some("1".into()),
                Some("2026-12-01 08:30:00".into()),
            ]]
        );
        let count = block_on(session.send(Request::Query {
            batches: texts(&["SELECT COUNT(*) FROM Orders;"]),
        }))?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("60"));
        // SQLite binds names exactly: @City and @city are two parameters.
        let cased = block_on(session.send_parameters_for_test(
            Request::Query {
                batches: texts(&["SELECT @City AS a, @city AS b;"]),
            },
            vec![
                parameter("@City", "int", Some("1"), &[0]),
                parameter("@city", "int", Some("2"), &[0]),
            ],
        ))?;
        assert_eq!(cased.sets[0].rows[0], [Some("1".into()), Some("2".into())]);
        Ok(())
    }

    #[test]
    fn driver_refuses_parameters_that_do_not_fit_before_anything_runs() -> Result<()> {
        use crate::params::Parameter;
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let raw = |name: &str, kind: &str, value: &str| Parameter {
            name: name.into(),
            kind: kind.into(),
            value: Some(value.into()),
            batches: vec![0],
        };
        for (bad, problem) in [
            (raw("@n", "int", "12abc"), "@n"),
            (raw("@n", "int", "2147483648"), "@n"),
            (raw("@d", "date", "2026-02-30"), "@d"),
            (raw("@g", "uniqueidentifier", "not-a-guid"), "@g"),
            (raw("@m", "decimal(5,2)", "1234.5"), "@m"),
            (raw("@s", "nvarchar(3)", "four"), "@s"),
            (raw("@n", "float", "1"), "float"),
            (
                raw("@n; DROP TABLE Orders", "int", "1"),
                "@n; DROP TABLE Orders",
            ),
        ] {
            let reply = block_on(session.send_parameters_for_test(
                Request::Query {
                    batches: texts(&["CREATE TABLE ran (x);", "SELECT @n, @d, @g, @m, @s;"]),
                },
                vec![bad],
            ))?;
            let error = reply.error.unwrap_or_default();
            assert!(error.contains(problem), "{error}");
            assert!(reply.sets.is_empty());
        }
        // Nothing ran, not even the batch without parameters.
        let check = block_on(session.send(Request::Query {
            batches: texts(&["SELECT COUNT(*) FROM sqlite_schema WHERE name = 'ran';"]),
        }))?;
        assert_eq!(check.sets[0].rows[0][0].as_deref(), Some("0"));
        Ok(())
    }

    #[test]
    fn production_guard_reads_only_the_sql_text_of_a_parameterized_run() -> Result<()> {
        let parser = Bridge::open(Language::En.translator())?;
        let classify = |sql: &[&str]| {
            block_on(parser.send(Request::Classify {
                batches: texts(sql),
            }))
        };
        // Parameters never travel with Classify, and they never make SQL read-only.
        assert!(classify(&["SELECT Name FROM dbo.People WHERE Id = @id;"])?.read_only);
        for write in [
            "UPDATE dbo.People SET Name = @name WHERE Id = @id;",
            "EXEC sys.sp_executesql @sql;",
            "DELETE FROM dbo.People WHERE Id = @id;",
        ] {
            assert!(!classify(&["SELECT 1;", write])?.read_only, "{write}");
        }
        Ok(())
    }

    fn rewrite(provider: &str) -> Request {
        Request::Rewrite {
            provider: provider.into(),
            model: "offline-model".into(),
            key: String::new(),
            messages: vec![ChatMessage {
                role: "user".into(),
                content: "Instruction: Add paging".into(),
            }],
            context: String::new(),
        }
    }

    #[test]
    fn a_rewrite_never_reaches_a_database_session() -> Result<()> {
        let json = serde_json::to_value(rewrite("claude"))?;
        assert_eq!(json["op"], "rewrite");
        assert!(json.get("database").is_none() && json.get("batches").is_none());
        // A session with a database refuses it.
        let session = Bridge::open(Language::En.translator())?;
        block_on(session.send(Request::demo()))?;
        let refused = block_on(session.send(rewrite("ollama")))?;
        assert!(refused.error.is_some() && refused.answer.is_none());
        // A worker without a database hands it to the assistant, which knows
        // no such provider. Nothing reaches the network.
        let worker = Bridge::assistant(Language::En.translator())?;
        let reply = block_on(worker.send(rewrite("none")))?;
        assert_eq!(reply.error.as_deref(), Some("Unknown provider."));
        assert!(reply.answer.is_none());
        Ok(())
    }

    fn local_server() -> Result<Bridge> {
        let session = Bridge::open(Language::En.translator())?;
        let server = env::var("SQLSTUDIO_TEST_SERVER")?;
        let reply = block_on(session.send(Request::Connect {
            auth: Auth::Windows,
            trust: server.to_lowercase().starts_with("(localdb)\\"),
            server,
            database: "tempdb".into(),
            user: String::new(),
            password: String::new(),
        }))?;
        ensure!(reply.connected && reply.error.is_none(), "{reply:?}");
        Ok(session)
    }

    fn script(session: &Bridge, sql: &str) -> Result<Reply> {
        block_on(session.send(Request::Query {
            batches:
                crate::editor::batches(sql).map_err(|line| anyhow::anyhow!("GO on line {line}"))?,
        }))
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_reports_error_lines_outside_procedures() -> Result<()> {
        let session = local_server()?;
        // An error in a later batch reports its line in the whole script.
        let failed = script(
            &session,
            "SELECT 1;\nGO\nSELECT 2;\nSELECT CAST('x' AS int);",
        )?;
        assert!(failed.error.is_some());
        assert_eq!(failed.error_line, Some(4));
        // In a selection the line counts from the selection, and the app adds its start.
        let mut editor =
            crate::editor::Editor::new("SELECT 1;\nGO\nSELECT 2;\n\nSELECT CAST('y' AS int);");
        editor.click(2, 0, false);
        editor.click(4, 24, true);
        let selected = script(&session, editor.script())?;
        assert_eq!(selected.error_line, Some(3));
        assert_eq!(crate::editor::source_line(editor.script_line(), 3), 4);
        // A line inside a procedure belongs to its definition.
        script(
            &session,
            "CREATE PROCEDURE #fails AS\nSELECT 1;\nSELECT CAST('z' AS int);",
        )?;
        let inside = script(&session, "EXEC #fails;")?;
        assert!(
            inside.error.is_some() && inside.error_line.is_none(),
            "{inside:?}"
        );
        // So does a line inside dynamic SQL, which SQL Server counts from its own text.
        for dynamic in [
            "SELECT 1;\n\nEXEC('SELECT 1;\nSELECT CAST(''z'' AS int);');",
            "SELECT 1;\nEXECUTE sys.sp_executesql N'SELECT CAST(''z'' AS int);';",
        ] {
            let reply = script(&session, dynamic)?;
            assert!(
                reply.error.is_some() && reply.error_line.is_none(),
                "{reply:?}"
            );
        }
        assert_eq!(script(&session, "DROP PROCEDURE #fails;")?.error, None);
        Ok(())
    }

    fn header(reply: &Reply) -> &str {
        reply
            .error
            .as_deref()
            .and_then(|e| e.lines().next())
            .unwrap_or_default()
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_error_headers_name_the_number_procedure_and_line() -> Result<()> {
        let session = local_server()?;
        // An error in the script: the number and the editor line, one space apart.
        let failed = script(
            &session,
            "CREATE TABLE #headers (id int);\nGO\nSELECT missing FROM #headers;",
        )?;
        assert_eq!(header(&failed), "SQL Server · 207 · line 3", "{failed:?}");
        // An error inside a procedure: its name, then the line of its definition.
        script(
            &session,
            "CREATE PROCEDURE #header_fails AS\nSELECT 1;\nSELECT CAST('z' AS int);",
        )?;
        let inside = script(&session, "EXEC #header_fails;")?;
        let text = header(&inside);
        assert!(
            text.starts_with("SQL Server · 245 · #header_fails") && text.ends_with(" line 3"),
            "{text}"
        );
        assert!(!text.contains("  "), "{text}");
        script(
            &session,
            "DROP PROCEDURE #header_fails;\nDROP TABLE #headers;",
        )?;
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_reports_and_ends_open_transactions() -> Result<()> {
        let session = local_server()?;
        let run = |sql: &str| script(&session, sql);
        let end = |action| block_on(session.send(Request::Transaction { action }));
        // @@TRANCOUNT follows each run, nested and committed.
        assert_eq!(run("SELECT 1;")?.transactions, Some(0));
        run("CREATE TABLE #kept (id int);")?;
        assert_eq!(
            run("BEGIN TRAN; INSERT INTO #kept VALUES (1);")?.transactions,
            Some(1)
        );
        assert_eq!(run("BEGIN TRAN;")?.transactions, Some(2));
        let committed = end("commit")?;
        assert_eq!((committed.error, committed.transactions), (None, Some(0)));
        // Rolling back discards the work, also after a cancelled statement.
        assert_eq!(
            run("BEGIN TRAN; INSERT INTO #kept VALUES (2);")?.transactions,
            Some(1)
        );
        let wait = session.send(Request::Query {
            batches: texts(&["WAITFOR DELAY '00:00:10';"]),
        });
        thread::sleep(std::time::Duration::from_millis(400));
        session.cancel(Language::En.translator())?;
        let cancelled = block_on(wait)?;
        assert!(cancelled.cancelled && cancelled.connected, "{cancelled:?}");
        assert_eq!(cancelled.transactions, Some(1));
        let rolled = end("rollback")?;
        assert_eq!((rolled.error, rolled.transactions), (None, Some(0)));
        assert_eq!(
            run("SELECT COUNT(*) FROM #kept;")?.sets[0].rows[0][0].as_deref(),
            Some("1")
        );
        assert_eq!(end("rollback")?.transactions, Some(0));
        // Classifying a script never runs it.
        let classified = block_on(session.send(Request::Classify {
            batches: texts(&["DROP TABLE #kept;"]),
        }))?;
        assert!(!classified.read_only);
        let exists = run("SELECT OBJECT_ID('tempdb..#kept');")?;
        assert!(exists.sets[0].rows[0][0].is_some());
        run("DROP TABLE #kept;")?;
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_format_never_runs_the_script() -> Result<()> {
        let session = local_server()?;
        let formatted = format(&session, &["create table #fmt (id int)"])?;
        assert_eq!(
            formatted.formatted[0].text.as_deref(),
            Some("CREATE TABLE #fmt (\n    id int\n)")
        );
        let exists = script(&session, "SELECT OBJECT_ID('tempdb..#fmt');")?;
        assert_eq!(exists.sets[0].rows[0][0], None);
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_export_writes_only_the_rows_its_bound_values_select() -> Result<()> {
        let session = local_server()?;
        let hostile = "x'; DROP TABLE #p; --";
        let setup = script(
            &session,
            &format!(
                "CREATE TABLE #p (Id int NOT NULL PRIMARY KEY, Name nvarchar(40) NOT NULL);\nINSERT INTO #p VALUES (1, N'one'), (2, N'two'), (3, N'{}');",
                hostile.replace('\'', "''")
            ),
        )?;
        assert!(setup.error.is_none(), "{:?}", setup.error);
        let dir = tempfile::tempdir()?;
        let sql = "SELECT Id, Name FROM #p WHERE Name = @name ORDER BY Id;";
        let path = dir.path().join("p.csv");
        let reply = export_bound(
            &session,
            sql,
            &path,
            vec![parameter("@name", "nvarchar(40)", Some(hostile), &[0])],
        )?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        // Exactly the row whose name is the value: it went as data, never as SQL.
        assert_eq!(reply.exported.map(|r| r.rows), Some(1));
        assert_eq!(
            std::fs::read_to_string(&path)?,
            format!("\"Id\",\"Name\"\r\n\"3\",\"{hostile}\"\r\n")
        );
        let path = dir.path().join("all.csv");
        let reply = export_bound(
            &session,
            sql,
            &path,
            vec![parameter(
                "@name",
                "nvarchar(40)",
                Some("one' OR '1'='1"),
                &[0],
            )],
        )?;
        assert!(reply.error.is_none(), "{:?}", reply.error);
        assert_eq!(reply.exported.map(|r| r.rows), Some(0));
        let count = script(&session, "SELECT COUNT(*) FROM #p;")?;
        assert_eq!(count.sets[0].rows, [[Some("3".into())]]);
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_binds_parameters_to_the_batches_that_use_them() -> Result<()> {
        let session = local_server()?;
        let parser = Bridge::open(Language::En.translator())?;
        let hostile = "'; DROP TABLE #people; --";
        let sql = "CREATE TABLE #people (Id int, Name nvarchar(40), Born date NULL);
INSERT INTO #people VALUES (1, N'Ana', '1990-05-01'), (2, N'Luis', NULL);
GO
SELECT COUNT(*) AS n FROM #people WHERE Id >= @min;
GO
SELECT Name FROM #people WHERE (@born IS NULL AND Born IS NULL) OR Born = @born;
GO
DECLARE @min int = 99; SELECT @min AS own;
GO
INSERT INTO #people (Id, Name) VALUES (3, @name);
SELECT Name FROM #people WHERE Id = 3;
SELECT t.text FROM sys.dm_exec_requests AS r
CROSS APPLY sys.dm_exec_sql_text(r.sql_handle) AS t
WHERE r.session_id = @@SPID AND @name IS NOT NULL;";
        let batches = crate::editor::batches(sql).map_err(|l| anyhow::anyhow!("GO {l}"))?;
        // The parser decides which batch gets each parameter, and the types.
        let found = variables(&parser, sql)?;
        assert_eq!(
            found
                .variables
                .iter()
                .map(|v| (v.name.as_str(), v.kind.as_deref(), v.batches.clone()))
                .collect::<Vec<_>>(),
            [
                ("@min", Some("int"), vec![1]),
                ("@born", Some("date"), vec![2]),
                ("@name", Some("nvarchar(40)"), vec![4]),
            ]
        );
        let value = |name: &str| match name {
            "@min" => Some("2"),
            "@name" => Some(hostile),
            _ => None,
        };
        let bound = found
            .variables
            .iter()
            .map(|v| {
                parameter(
                    &v.name,
                    v.kind.as_deref().unwrap(),
                    value(&v.name),
                    &v.batches,
                )
            })
            .collect();
        let reply = block_on(session.send_parameters_for_test(Request::Query { batches }, bound))?;
        assert_eq!(reply.error, None, "{reply:?}");
        let cell = |set: usize| reply.sets[set].rows[0][0].clone();
        assert_eq!(cell(0).as_deref(), Some("1"), "Id >= 2");
        assert_eq!(cell(1).as_deref(), Some("Luis"), "NULL matched NULL");
        assert_eq!(cell(2).as_deref(), Some("99"), "a batch that declares @min");
        assert_eq!(cell(3).as_deref(), Some(hostile), "the value is data");
        // SqlClient sent the batch through sp_executesql: the text that ran
        // declares the parameter and never holds its value.
        let text = cell(4).unwrap_or_default();
        assert!(text.starts_with("(@name nvarchar(40))"), "{text}");
        assert!(!text.contains("DROP TABLE"), "{text}");
        let count = script(
            &session,
            "SELECT COUNT(*) FROM #people;\nDROP TABLE #people;",
        )?;
        assert_eq!(count.sets[0].rows[0][0].as_deref(), Some("3"));
        Ok(())
    }

    fn estimate(session: &Bridge, sql: &str) -> Result<Reply> {
        block_on(session.send(Request::Plan {
            batches:
                crate::editor::batches(sql).map_err(|line| anyhow::anyhow!("GO on line {line}"))?,
        }))
    }

    fn exists(session: &Bridge, table: &str) -> Result<bool> {
        let sql = format!("SELECT OBJECT_ID('tempdb..{table}');");
        Ok(script(session, &sql)?.sets[0].rows[0][0].is_some())
    }

    fn showplan_is_off(session: &Bridge) -> Result<()> {
        let one = script(session, "SELECT 1 AS one;")?;
        ensure!(one.error.is_none() && one.plans.is_empty(), "{one:?}");
        ensure!(one.sets[0].rows[0][0].as_deref() == Some("1"), "{one:?}");
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_estimated_plan_executes_nothing() -> Result<()> {
        let session = local_server()?;
        let reply = estimate(&session, "CREATE TABLE #p (i int); INSERT #p VALUES (1);")?;
        assert!(reply.connected && reply.sets.is_empty(), "{reply:?}");
        assert!(!exists(&session, "#p")?, "the estimated plan created #p");
        // Dynamic SQL and USE do not run under SHOWPLAN either.
        let reply = estimate(
            &session,
            "EXEC('CREATE TABLE #d (i int)');\nGO\nUSE master;\nGO\nSELECT 1;",
        )?;
        assert!(reply.error.is_none() && reply.plans.len() == 3, "{reply:?}");
        assert_eq!(reply.database, "tempdb");
        assert!(!exists(&session, "#d")?);
        // An estimated plan is never in the reply's results and reads @@TRANCOUNT after OFF.
        assert_eq!(reply.transactions, Some(0));
        showplan_is_off(&session)
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_estimated_plan_refuses_scripts_that_turn_showplan_off() -> Result<()> {
        let session = local_server()?;
        let refused = estimate(
            &session,
            "SELECT 1;\nGO\nSET SHOWPLAN_XML OFF\nGO\nCREATE TABLE #q (i int);",
        )?;
        assert!(refused.connected && refused.plans.is_empty(), "{refused:?}");
        assert_eq!(refused.error_line, Some(3));
        let error = refused.error.unwrap();
        assert!(
            error.starts_with("Estimated plan refused · line 3\n"),
            "{error}"
        );
        assert!(error.contains("SHOWPLAN_XML"));
        assert!(!exists(&session, "#q")?, "a refused plan ran its script");
        for sql in [
            "SET NOEXEC ON;\nSELECT 1;",
            "SET STATISTICS XML ON;",
            "IF 1 = 1\n    SET FMTONLY OFF;",
        ] {
            assert!(estimate(&session, sql)?.error.is_some(), "{sql}");
        }
        let syntax = estimate(&session, "SELECT 1;\nGO\nSELECT 2 +")?;
        assert_eq!(syntax.error_line, Some(3));
        assert!(syntax.error.unwrap().starts_with("Syntax error · line 3\n"));
        showplan_is_off(&session)
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_showplan_is_off_after_good_and_failed_plans() -> Result<()> {
        let session = local_server()?;
        let good = estimate(&session, "SELECT name FROM sys.objects;")?;
        assert!(good.error.is_none() && good.plans.len() == 1, "{good:?}");
        showplan_is_off(&session)?;
        let failed = estimate(
            &session,
            "SELECT 1;\nGO\nSELECT * FROM dbo.no_such_table_for_plans;",
        )?;
        assert!(failed.error.is_some() && failed.connected, "{failed:?}");
        assert_eq!(failed.error_line, Some(3));
        showplan_is_off(&session)?;
        // A cancelled plan turns SHOWPLAN off as well.
        let wait = session.send(Request::Plan {
            batches: (0..400)
                .map(|i| crate::editor::Batch {
                    text: format!("SELECT COUNT(*) FROM sys.all_columns a CROSS JOIN sys.all_columns b WHERE a.column_id = {i};"),
                    count: 1,
                    line: i + 1,
                })
                .collect(),
        });
        thread::sleep(std::time::Duration::from_millis(150));
        session.cancel(Language::En.translator())?;
        let cancelled = block_on(wait)?;
        assert!(cancelled.connected, "{cancelled:?}");
        showplan_is_off(&session)
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_estimated_join_has_a_tree_with_costs() -> Result<()> {
        let session = local_server()?;
        let reply = estimate(
            &session,
            "SELECT o.name, c.name\nFROM sys.objects AS o\nJOIN sys.columns AS c ON c.object_id = o.object_id;",
        )?;
        assert!(reply.error.is_none(), "{reply:?}");
        let plan = &reply.plans[0];
        assert!(!plan.actual && plan.error.is_none() && !plan.too_large);
        assert!(plan.xml.as_deref().unwrap().starts_with("<ShowPlanXML"));
        let statement = &plan.statements[0];
        assert_eq!(statement.kind, "SELECT");
        assert!(statement.cost.unwrap() > 0.);
        let root = &statement.operators[0];
        assert!(
            root.depth == 0 && root.cost > 0. && !root.physical.is_empty(),
            "{root:?}"
        );
        assert!(
            statement
                .operators
                .iter()
                .any(|o| o.depth > 0 && o.object.is_some())
        );
        assert!(statement.operators.iter().all(|o| o.actual_rows.is_none()));
        let rows = crate::plan::rows(&reply.plans, Language::En.translator());
        assert!(rows.iter().any(|r| r.cost.is_some_and(|c| c > 0.)));
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_actual_plan_returns_rows_and_counts() -> Result<()> {
        let session = local_server()?;
        let run = |sql: &str, options: RunOptions| {
            block_on(session.send_run(
                Request::Query {
                    batches: texts(&[sql]),
                },
                options,
            ))
        };
        let traced = RunOptions {
            actual_plan: true,
            statistics: true,
            ..RunOptions::default()
        };
        let reply = run(
            "SELECT TOP (3) name FROM sys.objects ORDER BY object_id;\nSELECT 42 AS answer FROM sys.databases WHERE name = 'master';",
            traced,
        )?;
        assert!(reply.error.is_none(), "{reply:?}");
        assert_eq!(reply.sets.len(), 2, "plans stay out of the results");
        assert_eq!(reply.sets[0].rows.len(), 3);
        assert_eq!(reply.sets[1].rows[0][0].as_deref(), Some("42"));
        assert!(reply.plans.len() == 2 && reply.plans.iter().all(|p| p.actual));
        let top = &reply.plans[0].statements[0].operators[0];
        assert_eq!(top.actual_rows, Some(3.), "{top:?}");
        assert!(
            reply.messages.iter().any(|m| m.contains("CPU time")),
            "{:?}",
            reply.messages
        );
        assert_eq!(reply.transactions, Some(0));
        let plain = run("SELECT 1 AS one;", RunOptions::default())?;
        assert!(
            plain.plans.is_empty() && plain.messages.is_empty(),
            "{plain:?}"
        );
        assert_eq!(plain.sets[0].rows[0][0].as_deref(), Some("1"));
        Ok(())
    }

    fn apply(
        session: &Bridge,
        source: &crate::edit::EditSource,
        changes: Vec<crate::edit::EditChange>,
    ) -> Result<Reply> {
        block_on(session.send(Request::Edit {
            database: source.database.clone(),
            schema: source.schema.clone(),
            name: source.table.clone(),
            changes,
        }))
    }

    fn values(reply: &Reply) -> Vec<Vec<Option<String>>> {
        reply.sets[0].rows.clone()
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_offers_editing_only_for_one_keyed_table() -> Result<()> {
        let session = local_server()?;
        script(
            &session,
            "CREATE TABLE #keyed (Id int NOT NULL PRIMARY KEY, [a]]b] nvarchar(20) NULL,\n  Code varchar(10) NOT NULL, Seq int IDENTITY, Total AS Id * 2);\nINSERT INTO #keyed (Id, [a]]b], Code) VALUES (1, N'Ann', 'A'), (2, NULL, 'B'), (3, N'Cy', 'A');\nCREATE TABLE #loose (Id int NULL, Name nvarchar(10) NULL);\nINSERT INTO #loose VALUES (1, N'x');",
        )?;
        let loaded = script(
            &session,
            "SELECT Id, [a]]b], Code, Seq, Total FROM #keyed ORDER BY Id;",
        )?;
        let source = loaded.editable[0].clone().expect("one keyed table");
        assert!(source.temporary && source.table == "#keyed" && source.fits(&loaded.sets[0]));
        let column = |i: usize| source.columns[i].as_ref().unwrap();
        assert!(column(0).key && !column(1).key && column(1).writable && column(1).nullable);
        assert!(
            !column(3).writable && !column(4).writable,
            "identity and computed"
        );
        // An expression stays read-only, the rest of the set stays editable.
        let partly = script(&session, "SELECT Id, Code, Id * 2 AS Twice FROM #keyed;")?;
        let partly = partly.editable[0]
            .clone()
            .expect("a keyed table with an expression");
        assert!(partly.columns[2].is_none() && partly.columns[1].is_some());
        for sql in [
            "SELECT e.Id, e.Code FROM #keyed AS e JOIN #keyed AS f ON f.Id = e.Id;",
            "SELECT Code, COUNT(*) AS n FROM #keyed GROUP BY Code;",
            "SELECT [a]]b], Code FROM #keyed;",
            "SELECT Id FROM #keyed UNION ALL SELECT 4;",
            "SELECT Id, Name FROM #loose;",
            "SELECT 1 AS one;",
            "SELECT name FROM sys.objects WHERE object_id < 5;",
        ] {
            let reply = script(&session, sql)?;
            assert!(reply.error.is_none(), "{sql}: {:?}", reply.error);
            assert_eq!(reply.editable.len(), reply.sets.len(), "{sql}");
            assert!(reply.editable[0].is_none(), "{sql}");
        }
        // Browse metadata never adds columns or rows to what the user sees.
        let distinct = script(&session, "SELECT DISTINCT Code FROM #keyed ORDER BY Code;")?;
        assert_eq!(values(&distinct), [[Some("A".into())], [Some("B".into())]]);
        let joined = script(
            &session,
            "SELECT e.Code FROM #keyed AS e JOIN #loose AS l ON l.Id = e.Id;\nSELECT 2 AS two;",
        )?;
        assert_eq!(joined.sets[0].columns, ["Code"]);
        assert_eq!(values(&joined), [[Some("A".into())]]);
        assert_eq!(joined.editable, [None, None]);
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_applies_grid_edits_in_one_transaction_and_rolls_back_conflicts() -> Result<()> {
        use crate::edit::{Conflict, Pending, Row};
        let session = local_server()?;
        script(
            &session,
            "CREATE TABLE #edit (Id int NOT NULL PRIMARY KEY, [a]]b] nvarchar(20) NULL, Code varchar(10) NOT NULL);\nINSERT INTO #edit VALUES (1, N'Ann', 'A'), (2, NULL, 'B'), (3, N'Cy', 'C');",
        )?;
        let select = "SELECT Id, [a]]b], Code FROM #edit ORDER BY Id;";
        let loaded = script(&session, select)?;
        let (source, grid) = (loaded.editable[0].clone().unwrap(), &loaded.sets[0]);
        let mut p = Pending::default();
        assert!(p.set(
            &source,
            grid,
            Row::Loaded(0),
            1,
            Some("O'Brien]; --".into())
        ));
        assert!(p.set(&source, grid, Row::Loaded(1), 2, Some("B2".into())));
        p.toggle_delete(2);
        let new = p.insert();
        p.set(&source, grid, Row::New(new), 0, Some("4".into()));
        p.set(&source, grid, Row::New(new), 2, Some("D".into()));
        let done = apply(&session, &source, p.changes(&source, grid))?;
        assert!(done.error.is_none(), "{:?}", done.error);
        assert_eq!((done.affected, done.transactions), (4, Some(0)));
        let text = done.script.unwrap_or_default();
        assert!(
            text.contains("UPDATE [#edit] SET [a]]b] = @v1 WHERE [Id] = @k1 AND [a]]b] = @o1;"),
            "{text}"
        );
        assert!(
            !text
                .lines()
                .filter(|l| !l.starts_with("--"))
                .any(|l| l.contains("Brien")),
            "{text}"
        );
        let row = |id: &str, name: Option<&str>, code: &str| {
            vec![
                Some(id.to_owned()),
                name.map(str::to_owned),
                Some(code.to_owned()),
            ]
        };
        assert_eq!(
            values(&script(&session, select)?),
            [
                row("1", Some("O'Brien]; --"), "A"),
                row("2", None, "B2"),
                row("4", None, "D")
            ]
        );
        // Someone else changes row 2 after it loaded: the second update matches
        // no row, so the first one rolls back too.
        let loaded = script(&session, select)?;
        let (source, grid) = (loaded.editable[0].clone().unwrap(), &loaded.sets[0]);
        let mut p = Pending::default();
        p.set(&source, grid, Row::Loaded(0), 2, Some("Z".into()));
        p.set(&source, grid, Row::Loaded(1), 1, Some("Bea".into()));
        script(&session, "UPDATE #edit SET [a]]b] = N'Other' WHERE Id = 2;")?;
        let conflict = apply(&session, &source, p.changes(&source, grid))?;
        assert_eq!(
            conflict.conflict,
            Some(Conflict {
                change: 1,
                row: 1,
                affected: 0
            })
        );
        assert!(
            conflict
                .error
                .unwrap()
                .starts_with("Row 2 changed or was deleted")
        );
        assert_eq!(conflict.transactions, Some(0));
        let after = values(&script(&session, select)?);
        assert_eq!(after[0], row("1", Some("O'Brien]; --"), "A"), "rolled back");
        // A delete of a row that is already gone matches no row either.
        let mut gone = Pending::default();
        gone.toggle_delete(2);
        script(&session, "DELETE FROM #edit WHERE Id = 4;")?;
        let missing = apply(&session, &source, gone.changes(&source, grid))?;
        assert_eq!(
            missing.conflict.map(|c| (c.change, c.affected)),
            Some((0, 0))
        );
        // A value the column can't hold rolls back with the row it came from.
        let mut wrong = Pending::default();
        let new = wrong.insert();
        wrong.set(&source, grid, Row::New(new), 0, Some("5".into()));
        let failed = apply(&session, &source, wrong.changes(&source, grid))?;
        assert!(
            failed.error.is_some() && failed.conflict.is_some(),
            "Code is NOT NULL"
        );
        // With an open transaction the changes are refused, never joined.
        script(&session, "BEGIN TRANSACTION;")?;
        let mut later = Pending::default();
        later.set(&source, grid, Row::Loaded(0), 2, Some("Y".into()));
        let refused = apply(&session, &source, later.changes(&source, grid))?;
        assert!(refused.error.unwrap().contains("open transaction"));
        assert_eq!(refused.transactions, Some(1));
        script(&session, "ROLLBACK;")?;
        assert_eq!(values(&script(&session, select)?).len(), 2);
        Ok(())
    }

    #[test]
    #[ignore = "requiere SQLSTUDIO_TEST_SERVER con autenticación integrada"]
    fn sql_server_integrated() -> Result<()> {
        let session = Bridge::open(Language::En.translator())?;
        let server = env::var("SQLSTUDIO_TEST_SERVER")?;
        let reply = block_on(session.send(Request::Connect {
            auth: Auth::Windows,
            trust: server.to_lowercase().starts_with("(localdb)\\"),
            server,
            database: "master".into(),
            user: String::new(),
            password: String::new(),
        }))?;
        assert!(reply.connected && reply.error.is_none(), "{reply:?}");
        assert!(reply.databases.iter().any(|name| name == "master"));
        let approved = |sql: &str| {
            block_on(session.send(Request::AgentQuery {
                provider: "ollama".into(),
                database: "master".into(),
                batches: vec![sql.into()],
                write: false,
            }))
        };
        let rows = approved("SELECT COUNT_BIG(*) AS total FROM [sys].[objects];")?;
        assert_eq!(rows.error, None);
        assert!(rows.sets[0].rows[0][0].as_ref().unwrap().parse::<usize>()? > 0);
        for sql in [
            "SELECT 1; SELECT 2;",
            "SELECT 1 AS a INTO #example;",
            "EXEC sp_help;",
        ] {
            assert!(approved(sql)?.error.is_some());
        }
        let view = DbObject {
            schema: "sys".into(),
            name: "objects".into(),
            kind: "view".into(),
        };
        let preview = view.preview_sql(false, 100).unwrap();
        let result = block_on(session.send(Request::Query {
            batches: vec![preview.as_str().into()],
        }))?;
        assert_eq!(result.error, None);
        assert!(result.sets[0].rows.len() <= 100);
        assert!(
            result.sets[0]
                .columns
                .iter()
                .any(|column| column == "object_id")
        );
        let reply = block_on(session.send(Request::Query {
            batches: vec![
                "SELECT N'México', NULL, 10.12, 0xABCD; PRINT 'OK';".into(),
                "SELECT DB_NAME();".into(),
            ],
        }))?;
        assert_eq!(reply.error, None);
        assert_eq!(
            reply.sets[0].rows[0],
            [
                Some("México".into()),
                None,
                Some("10.12".into()),
                Some("0xABCD".into())
            ]
        );
        assert_eq!(reply.sets[1].rows[0][0].as_deref(), Some("master"));
        assert!(reply.messages.iter().any(|m| m == "OK"));
        let typed = block_on(session.send(Request::Query {
            batches: vec!["SELECT CAST(1 AS bit), '0042', 123.4500, 42, NULL;".into()],
        }))?;
        assert_eq!(typed.sets[0].kinds, ["bsnns"]);
        let script = r#"SET NOCOUNT ON;
CREATE TABLE #orders (id int IDENTITY, amount decimal(10,2));
GO
INSERT INTO #orders (amount) VALUES (100);
GO 3
ALTER TABLE #orders ADD notes nvarchar(60);
GO
BEGIN TRANSACTION;
UPDATE #orders SET amount=10;
DELETE FROM #orders WHERE id = 1;
ROLLBACK;
BEGIN TRANSACTION;
MERGE #orders AS dest USING (SELECT 1 AS id) AS src ON src.id=dest.id
WHEN MATCHED THEN UPDATE SET amount=125;
COMMIT;
WITH totals AS (SELECT SUM(amount) AS total FROM #orders)
SELECT total FROM totals;
EXEC sys.sp_executesql N'SELECT COUNT(*) FROM #orders;';
SELECT CAST('<item>ABC</item>' AS xml);
TRUNCATE TABLE #orders;
DROP TABLE #orders;"#;
        let result = block_on(session.send(Request::Query {
            batches: crate::editor::batches(script).unwrap(),
        }))?;
        assert_eq!(result.error, None);
        assert_eq!(result.sets[0].rows[0][0].as_deref(), Some("325.00"));
        assert_eq!(result.sets[1].rows[0][0].as_deref(), Some("3"));
        assert_eq!(
            result.sets[2].rows[0][0].as_deref(),
            Some("<item>ABC</item>")
        );
        let wait = session.send(Request::Query {
            batches: vec!["WAITFOR DELAY '00:00:10';".into()],
        });
        thread::sleep(std::time::Duration::from_millis(400));
        session.cancel(Language::En.translator())?;
        let stopped = block_on(wait)?;
        assert!(
            stopped.error.is_some() && stopped.elapsed < 9000,
            "{stopped:?}"
        );
        let other = block_on(session.send(Request::Catalog {
            database: "tempdb".into(),
        }))?;
        assert_eq!(other.database, "tempdb");
        assert!(other.connected);
        Ok(())
    }
}
