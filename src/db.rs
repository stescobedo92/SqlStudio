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
        mut first: Option<oneshot::Sender<Reply>>,
        events: Option<std::sync::mpsc::Sender<Activity>>,
    ) -> impl Future<Output = Result<Reply>> + Send + 'static + use<F> {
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
                    request: &request,
                })?;
                line.push(b'\n');
                drop(request);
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
