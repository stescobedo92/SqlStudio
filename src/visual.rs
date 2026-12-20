//! Prueba optativa sobre el renderizador real. Solo se capturan los datos de ejemplo.
use crate::{
    actions::Input,
    studio::{Cmd, Ctx, Menu, Studio},
};
use anyhow::{Result, ensure};
use futures::channel::oneshot;
use sql_studio::db::Auth;
use sql_studio::preferences::{Language, Theme};
use std::{path::Path, time::Duration};
use warpui::{
    TypedActionView, r#async::Timer, integration::save_captured_frame_as_png, keymap::Keystroke,
    platform::TerminationMode,
};

/// A plan as the driver reports it, with each warning the Plan view highlights.
const SAMPLE_PLAN: &str = r#"[{"actual":true,"xml":"<ShowPlanXML/>","statements":[{
  "text":"SELECT o.Id, c.Name FROM dbo.Orders AS o JOIN dbo.Customers AS c ON c.Code = o.CustomerCode WHERE o.CustomerId = @id",
  "type":"SELECT","cost":2.41,"rows":120,
  "parameters":[{"name":"@id","compiled":"(7)","runtime":"(7)"}],
  "conversions":["Seek Plan: CONVERT_IMPLICIT(nvarchar(20),[o].[CustomerCode],0)=[c].[Code]"],
  "missing":[{"impact":87.4,"database":"[Sales]","schema":"[dbo]","table":"[Orders]",
    "equality":["[CustomerId]"],"inequality":[],"include":["[CustomerCode]"]}],
  "operators":[
    {"depth":0,"physical":"Hash Match","logical":"Inner Join","rows":120,"executions":1,"actualRows":118,"actualExecutions":1,"cost":2.41,"spill":true},
    {"depth":1,"physical":"Clustered Index Scan","logical":"Clustered Index Scan","object":"[dbo].[Orders]","index":"[PK_Orders]","alias":"[o]","rows":12,"executions":1,"actualRows":4800,"actualExecutions":1,"cost":1.9,"conversion":true},
    {"depth":1,"physical":"Nested Loops","logical":"Inner Join","rows":900,"executions":1,"actualRows":900,"actualExecutions":1,"cost":0.4,"noJoinPredicate":true},
    {"depth":2,"physical":"Index Seek","logical":"Index Seek","object":"[dbo].[Customers]","index":"[IX_Code]","alias":"[c]","rows":30,"executions":1,"actualRows":30,"actualExecutions":1,"cost":0.1},
    {"depth":2,"physical":"Constant Scan","logical":"Constant Scan","rows":30,"executions":1,"actualRows":30,"actualExecutions":1,"cost":0.05}
  ]}]}]"#;

/// One finding per line: a table without schema and `= NULL`, NOLOCK and a
/// leading `%`, YEAR() on a column, then an UPDATE without WHERE.
const ANALYSIS_CHECK: &str = "SELECT Name FROM Customers WHERE City = NULL;\nSELECT Name FROM #c WITH (NOLOCK) WHERE Name LIKE '%ez';\nSELECT COUNT(*) FROM #o WHERE YEAR(OrderDate) = 2026;\n\nUPDATE #o SET Status = 'Archived';";

/// Two small models: a column added, one removed and one narrower, an
/// index, a table on each side only and a view whose body changed.
fn compare_fixture() -> (sql_studio::compare::Model, sql_studio::compare::Model) {
    use sql_studio::compare::{Column, Index, IndexColumn, Key, Model, Module, ModuleKind, Table};
    let column = |name: &str, type_name: &str, length: i32, nullable: bool| Column {
        name: name.into(),
        type_name: type_name.into(),
        length,
        nullable,
        ..Default::default()
    };
    let key = Key {
        name: "PK_Customers".into(),
        primary: true,
        clustered: true,
        columns: vec![IndexColumn {
            name: "Id".into(),
            descending: false,
        }],
        ..Default::default()
    };
    let customers = |extra: Column, name: i32| Table {
        schema: "dbo".into(),
        name: "Customers".into(),
        columns: vec![
            column("Id", "int", 0, false),
            column("Name", "nvarchar", name, false),
            column("City", "nvarchar", 40, true),
            extra,
        ],
        keys: vec![key.clone()],
        ..Default::default()
    };
    let mut source_orders = Table {
        schema: "dbo".into(),
        name: "Orders".into(),
        columns: vec![
            column("Id", "int", 0, false),
            column("Total", "int", 0, false),
        ],
        ..Default::default()
    };
    let target_orders = source_orders.clone();
    source_orders.indexes.push(Index {
        name: "IX_Orders_Total".into(),
        kind: "NONCLUSTERED".into(),
        columns: vec![IndexColumn {
            name: "Total".into(),
            descending: true,
        }],
        ..Default::default()
    });
    let view = |body: &str| Module {
        schema: "dbo".into(),
        name: "TopCustomers".into(),
        kind: ModuleKind::View,
        definition: Some(format!("CREATE VIEW dbo.TopCustomers AS\n{body}")),
        ..Default::default()
    };
    let table = |name: &str| Table {
        schema: "dbo".into(),
        name: name.into(),
        columns: vec![column("Id", "int", 0, false)],
        ..Default::default()
    };
    let source = Model {
        schemas: vec![],
        tables: vec![
            customers(column("Email", "nvarchar", 256, true), 100),
            source_orders,
            table("Products"),
        ],
        modules: vec![view(
            "SELECT TOP (5) Id, Name FROM dbo.Customers ORDER BY Name;",
        )],
    };
    let target = Model {
        schemas: vec![],
        tables: vec![
            customers(column("Phone", "varchar", 20, true), 200),
            target_orders,
            table("Legacy"),
        ],
        modules: vec![view(
            "SELECT TOP (10) Id, Name FROM dbo.Customers ORDER BY Name;",
        )],
    };
    (source, target)
}

/// Every sale with its quantity: ten customers, ten cities and sixty days.
/// A parameterized script that the run gate stops: an UPDATE without WHERE.
const PARAMS_GATED: &str =
    "UPDATE #p SET Name = Name;\nSELECT Id, Name FROM #p WHERE Name = @name ORDER BY Id;";
/// A value that would drop the table if it ever became SQL.
const HOSTILE: &str = "x'; DROP TABLE #p; --";
/// The sample's export of one customer's orders, with a bound name.
const PARAMS_EXPORT: &str =
    "SELECT OrderID, Customer FROM Sales WHERE Customer = @customer ORDER BY OrderID;";

const CHART_CHECK: &str = "SELECT s.Customer, s.City, s.OrderDate, o.Quantity, s.Total\nFROM Sales AS s JOIN Orders AS o ON o.Id = s.OrderID;";

/// Fictitious sessions for the Activity Monitor's pictures and checks. They
/// go through the same code as a driver reply, never through a real server,
/// so no real login, host or program ever appears.
fn sample_activity() -> sql_studio::activity::Snapshot {
    use sql_studio::activity::{Session, Snapshot};
    let session =
        |id: i32, who: (&str, &str, &str), database: &str, state: (&str, &str), sql: &str| {
            Session {
                id,
                login: who.0.into(),
                host: who.1.into(),
                program: who.2.into(),
                database: database.into(),
                status: state.0.into(),
                command: state.1.into(),
                user_process: true,
                login_time: format!("2026-12-18T08:{:02}:11.000", id % 60),
                sql: sql.into(),
                ..Default::default()
            }
        };
    let reporting = ("app_reporting", "app-server-01", "SalesApp");
    let etl = ("etl_loader", "etl-server-02", "Nightly ETL");
    let api = ("sales_api", "api-server-03", "Sales API");
    let bi = ("report_reader", "bi-server-01", "Power BI");
    Snapshot {
        spid: 58,
        sessions: vec![
            Session {
                wait_type: "LCK_M_U".into(),
                wait_ms: 48_210,
                blocked_by: 61,
                cpu_ms: 15,
                reads: 120,
                elapsed_ms: Some(48_230),
                open_transactions: 1,
                ..session(
                    64,
                    etl,
                    "Sales",
                    ("suspended", "UPDATE"),
                    "UPDATE dbo.Orders\nSET Total = Total * 1.16\nWHERE OrderDate < '2026-12-01';",
                )
            },
            Session {
                wait_type: "LCK_M_S".into(),
                wait_ms: 31_400,
                blocked_by: 64,
                cpu_ms: 4,
                reads: 36,
                elapsed_ms: Some(31_420),
                ..session(
                    67,
                    reporting,
                    "Sales",
                    ("suspended", "SELECT"),
                    "SELECT Id, Total FROM dbo.Orders WHERE CustomerId = @customer;",
                )
            },
            Session {
                wait_type: "LCK_M_S".into(),
                wait_ms: 12_050,
                blocked_by: 64,
                cpu_ms: 2,
                reads: 18,
                elapsed_ms: Some(12_060),
                ..session(
                    70,
                    reporting,
                    "Sales",
                    ("suspended", "SELECT"),
                    "SELECT Status, COUNT(*) FROM dbo.Orders GROUP BY Status;",
                )
            },
            Session {
                cpu_ms: 2_380,
                reads: 184_220,
                elapsed_ms: Some(2_410),
                ..session(
                    72,
                    api,
                    "Sales",
                    ("running", "SELECT"),
                    "SELECT c.Name, SUM(o.Total) AS Revenue\nFROM dbo.Orders AS o JOIN dbo.Customers AS c ON c.Id = o.CustomerId\nGROUP BY c.Name;",
                )
            },
            Session {
                cpu_ms: 31,
                reads: 410,
                open_transactions: 1,
                ..session(
                    61,
                    reporting,
                    "Sales",
                    ("sleeping", ""),
                    "BEGIN TRANSACTION;\nUPDATE dbo.Orders SET Status = 'Shipped' WHERE Id = 4096;",
                )
            },
            Session {
                cpu_ms: 905,
                reads: 22_480,
                ..session(
                    75,
                    etl,
                    "Staging",
                    ("sleeping", ""),
                    "EXEC staging.LoadDailyOrders @day = '2026-12-18';",
                )
            },
            Session {
                cpu_ms: 140,
                reads: 9_870,
                ..session(
                    80,
                    bi,
                    "Sales",
                    ("sleeping", ""),
                    "SELECT * FROM reporting.MonthlyRevenue;",
                )
            },
        ],
        ..Default::default()
    }
}

fn capture(view: &Studio, ctx: &mut Ctx<'_>, name: &'static str) -> oneshot::Receiver<Result<()>> {
    let (done, result) = oneshot::channel();
    if let Some(window) = ctx.windows().platform_window(view.window) {
        window
            .as_ctx()
            .request_frame_capture(Box::new(move |frame| {
                let path = Path::new("target/frames").join(format!("{name}.png"));
                let _ = done.send(save_captured_frame_as_png(&frame, &path));
            }));
        ctx.notify();
    }
    result
}

/// The UI check and the documentation pass drive the window themselves. Keys
/// and pointer moves from whoever uses the machine meanwhile would change their
/// scenes, so the window ignores them.
pub fn ignores_input() -> bool {
    static CHECKING: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *CHECKING.get_or_init(|| std::env::args().any(|a| a == "--check-ui"))
}

fn press(s: &mut Studio, ctx: &mut Ctx<'_>, cmd: Cmd) {
    s.handle_action(&Input::Press(cmd, 0., 0., false, 1), ctx);
    s.handle_action(&Input::Release, ctx);
}

fn select_object(s: &mut Studio, ctx: &mut Ctx<'_>, name: &str) -> Result<()> {
    let i = s
        .conn()
        .objects
        .iter()
        .position(|obj| obj.name == name)
        .ok_or_else(|| anyhow::anyhow!("Missing sample object {name}"))?;
    press(s, ctx, Cmd::Object(i));
    Ok(())
}

fn execute(s: &mut Studio, ctx: &mut Ctx<'_>) {
    s.handle_action(
        &Input::Key(Keystroke {
            key: "f5".into(),
            ..Default::default()
        }),
        ctx,
    );
}

fn plain(key: &str) -> Keystroke {
    Keystroke {
        key: key.into(),
        ..Default::default()
    }
}

fn ctrl(key: &str) -> Keystroke {
    Keystroke {
        key: key.into(),
        ctrl: true,
        ..Default::default()
    }
}

fn shift(key: &str) -> Keystroke {
    Keystroke {
        key: key.into(),
        shift: true,
        ..Default::default()
    }
}

/// Ctrl+Shift+P.
fn palette_key() -> Keystroke {
    Keystroke {
        key: "p".into(),
        ctrl: true,
        shift: true,
        ..Default::default()
    }
}

fn scene(stage: &str, s: &mut Studio, ctx: &mut Ctx<'_>) -> Result<()> {
    use crate::workbench::{Dialog, Panel, Tool};
    let column = |s: &Studio, name: &str| {
        s.doc()
            .grid()
            .and_then(|g| g.columns.iter().position(|c| c == name))
            .ok_or_else(|| anyhow::anyhow!("Missing column {name}"))
    };
    match stage {
        "grid-view" => {
            // Sort, filter and select loaded rows. The result itself never changes.
            let total = column(s, "Total")?;
            press(s, ctx, Cmd::Sort(total));
            press(s, ctx, Cmd::Sort(total));
            press(s, ctx, Cmd::GridFilter);
            s.handle_action(&Input::Text("mon".into()), ctx);
            let shown = s.doc().visible();
            ensure!(shown > 1 && shown < 60, "{shown} rows");
            press(s, ctx, Cmd::Cell(0, total));
            s.handle_action(&Input::Press(Cmd::Cell(3, total), 0., 0., true, 1), ctx);
            s.handle_action(&Input::Release, ctx);
            let summary = s.doc().summary().unwrap();
            ensure!(summary.numbers == 4 && summary.sum.is_some());
            ensure!(s.doc().grid().unwrap().rows[0][0].as_deref() == Some("1084"));
        }
        "grid-view-es" => {
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
        }
        "grid-reset" => {
            s.handle_action(
                &Input::Key(Keystroke {
                    key: "escape".into(),
                    ..Default::default()
                }),
                ctx,
            );
            ensure!(s.doc().filter_text().is_empty() && s.doc().visible() == 60);
            press(s, ctx, Cmd::Sort(column(s, "Total")?));
            ensure!(s.doc().row_at(0) == Some(0));
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
        }
        "assistant" => {
            press(s, ctx, Cmd::Tool(Tool::Toggle(Panel::Chat)));
            press(s, ctx, Cmd::Tool(Tool::Agent(2)));
            press(s, ctx, Cmd::Tool(Tool::Context));
            press(s, ctx, Cmd::Tool(Tool::Compose));
            s.handle_action(&Input::Text("Explain this SELECT".into()), ctx);
            ensure!(s.doc().chat.input.text == "Explain this SELECT" && s.doc().chat.context);
            ensure!(s.doc().editor.text == sql_studio::editor::DEMO_QUERY);
        }
        "agent-menu" => press(s, ctx, Cmd::OpenMenu(Menu::Agent)),
        "sign-in" => {
            press(s, ctx, Cmd::Tool(Tool::Agent(1)));
            ensure!(!s.doc().chat.context);
        }
        "agent-settings" => {
            press(s, ctx, Cmd::Tool(Tool::Agent(1)));
            ensure!(!s.doc().chat.context);
            s.desk.accounts[1].state = crate::workbench::AccountState::Ready;
            press(s, ctx, Cmd::Tool(Tool::Prompt(Dialog::Settings)));
            ensure!(s.desk.prompt.as_ref().unwrap().count(1) == 1);
        }
        "model-menu" => {
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Tool(Tool::Agent(0)));
            s.desk.accounts[0].state = crate::workbench::AccountState::Ready;
            press(s, ctx, Cmd::OpenMenu(Menu::Model));
            ensure!(crate::ui::items(s, Menu::Model).len() >= 5);
        }
        "task-permission" => {
            press(s, ctx, Cmd::Tool(Tool::Model(2)));
            ensure!(s.model() == "gpt-6.2-sol");
            press(s, ctx, Cmd::Tool(Tool::Mode(true)));
            press(s, ctx, Cmd::Tool(Tool::Send));
            ensure!(
                s.confirm == Some(Cmd::Tool(Tool::Task))
                    && !s.desk.approval.reads
                    && !s.desk.approval.share
            );
            press(s, ctx, Cmd::Tool(Tool::TaskMode(true)));
            press(s, ctx, Cmd::Tool(Tool::SharePreview));
            ensure!(s.desk.approval.reads && s.desk.approval.share);
        }
        "task-schema" => {
            press(s, ctx, Cmd::Tool(Tool::TaskMode(false)));
            ensure!(!s.desk.approval.share);
        }
        "task-activity" => {
            press(s, ctx, Cmd::Dismiss);
            ensure!(!s.conn().busy && s.doc().chat.pending.is_none());
            press(s, ctx, Cmd::Tool(Tool::Agent(1)));
            s.desk.accounts[1].state = crate::workbench::AccountState::Ready;
            press(s, ctx, Cmd::Tool(Tool::Model(1)));
            ensure!(s.model() == "sonnet");
            press(s, ctx, Cmd::Tool(Tool::Mode(false)));
            press(s, ctx, Cmd::Tool(Tool::Clear));
            s.desk.width = 460.;
            let sql = "SELECT COUNT(*) AS total FROM main.Orders o\nJOIN main.Customers c ON c.Id = o.CustomerId;";
            let mut turn = crate::chat::Turn::new(
                400,
                "main".into(),
                sql_studio::db::ChatMessage {
                    role: "user".into(),
                    content: "How many orders have a matching customer?".into(),
                },
                format!("**60 orders** have a matching customer.\n\n```sql\n{sql}\n```"),
                false,
            );
            turn.model = "sonnet".into();
            turn.steps = [
                ("catalog", "main"),
                ("columns", "main.Orders"),
                ("columns", "main.Customers"),
                ("keys", "Orders.CustomerId → Customers.Id"),
                ("round", "1/12 · sonnet"),
                ("validate", "SELECT COUNT(*) AS total"),
                ("query", sql),
                ("rows", "1"),
                ("round", "2/12 · sonnet"),
            ]
            .into_iter()
            .map(|(phase, text)| sql_studio::db::Activity {
                phase: phase.into(),
                text: Some(text.into()),
                grid: None,
            })
            .collect();
            let total = sql_studio::db::Grid {
                columns: vec!["total".into()],
                rows: vec![vec![Some("60".into())]],
                kinds: vec!["n".into()],
                truncated: false,
            };
            turn.results
                .push(crate::chat::Preview::from_grid(Some(&total), 6));
            let doc = s.doc_mut();
            doc.result.sets.push(total);
            doc.set = doc.result.sets.len() - 1;
            let chat = &mut doc.chat;
            chat.turns.push(turn);
            press(s, ctx, Cmd::Tool(Tool::Trace(400)));
            ensure!(s.doc().chat.turns[0].expanded && s.model() == "sonnet");
            s.doc_mut().chat.scroll = 999;
        }
        "task-model-es" => {
            press(s, ctx, Cmd::Tool(Tool::Trace(400)));
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
            s.desk.width = 308.;
            press(s, ctx, Cmd::OpenMenu(Menu::Model));
        }
        "chat-markdown" => {
            s.doc_mut().set = 0;
            s.doc_mut().result.sets.pop();
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Tool(Tool::Agent(2)));
            press(s, ctx, Cmd::Tool(Tool::Clear));
            s.desk.width = 423.;
            let db = s.conn().database.clone();
            let turn=crate::chat::Turn::new(401,db,sql_studio::db::ChatMessage{
                role:"user".into(),content:"How many rows does the Sales view contain?".into()
            },"### Row count\n\nUse **COUNT(*)** to count every row in `Sales`.\n\n```sql\nSELECT COUNT(*) AS total_rows\nFROM Sales;\n```\n\n- Includes rows with missing values.\n- Ignores the preview limit.".into(),false);
            s.doc_mut().chat.turns.push(turn);
            s.doc_mut().chat.layout.clear();
            press(s, ctx, Cmd::Tool(Tool::Mode(true)));
            press(
                s,
                ctx,
                Cmd::Tool(Tool::RunBlock(crate::chat::BlockId {
                    turn: 401,
                    index: 2,
                })),
            );
            ensure!(s.confirm.is_some());
            press(s, ctx, Cmd::Tool(Tool::AllowWrite));
            ensure!(!s.desk.approval.write);
            press(s, ctx, Cmd::Dismiss);
            ensure!(s.doc().grid().unwrap().rows.len() == 60);
            press(s, ctx, Cmd::Tool(Tool::Mode(false)));
        }
        "chat-approval" => {
            press(
                s,
                ctx,
                Cmd::Tool(Tool::RunBlock(crate::chat::BlockId {
                    turn: 401,
                    index: 2,
                })),
            );
            ensure!(s.confirm.is_some() && !s.desk.approval.write && !s.desk.approval.share);
        }
        "chat-run" => {
            press(s, ctx, Cmd::Confirm);
            ensure!(s.conn().busy);
        }
        "chat-result" | "chat-result-es" => {
            ensure!(s.doc().editor.text == sql_studio::editor::DEMO_QUERY && !s.doc().dirty);
            ensure!(s.doc().grid().unwrap().rows[0][0].as_deref() == Some("60"));
            let p = s
                .doc()
                .chat
                .execution
                .as_ref()
                .unwrap()
                .result
                .as_ref()
                .unwrap();
            ensure!(p.rows[0][0].as_deref() == Some("60") && s.doc().chat.pending.is_none());
            if stage == "chat-result-es" {
                press(s, ctx, Cmd::SetTheme(Theme::Dark));
                press(s, ctx, Cmd::SetLanguage(Language::Es));
            }
        }
        "task-repair" => {
            let chat = &mut s.doc_mut().chat;
            chat.execution
                .as_mut()
                .unwrap()
                .result
                .as_mut()
                .unwrap()
                .error = Some("SQL Server 207".into());
            chat.layout.clear();
            ensure!(chat.failed_read("main").is_some() && chat.failed_read("other").is_none());
            press(s, ctx, Cmd::Tool(Tool::Repair));
            ensure!(
                s.confirm == Some(Cmd::Tool(Tool::Task))
                    && s.desk.approval.reads
                    && !s.desk.approval.share
                    && !s.desk.approval.write
                    && s.doc().chat.input.text.contains("SELECT COUNT")
                    && !s.conn().busy
            );
        }
        "history" => {
            use sql_studio::history::{Change, new_id};
            press(s, ctx, Cmd::Dismiss);
            let chat = &mut s.doc_mut().chat;
            chat.execution
                .as_mut()
                .unwrap()
                .result
                .as_mut()
                .unwrap()
                .error = None;
            chat.input = Default::default();
            chat.layout.clear();
            let scope = s.chat_scope();
            let current = s.doc_mut().chat.snapshot(scope);
            for (minutes, title, provider) in [
                (75, "Show daily revenue by category", "claude-code"),
                (33, "Explain the Sales view", "codex"),
                (15, "Find the five best-selling products", "ollama"),
            ] {
                let mut saved = current.clone();
                saved.id = new_id();
                saved.updated -= minutes * 60_000;
                saved.turns[0].question = title.into();
                saved.ask_only = minutes == 33;
                saved.provider = provider.into();
                s.record_change(Change::Save(saved), ctx);
            }
            s.record_change(Change::Save(current), ctx);
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            press(s, ctx, Cmd::Tool(Tool::History));
            ensure!(s.desk.history.open && s.sessions().count() == 4);
        }
        "history-es" => {
            s.desk.width = 308.;
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
            press(s, ctx, Cmd::SetLanguage(Language::Es));
        }
        "history-restored" => {
            let id = s.sessions().next().unwrap().id;
            press(s, ctx, Cmd::Tool(Tool::Clear));
            ensure!(s.doc().chat.turns.is_empty() && !s.desk.history.open);
            press(s, ctx, Cmd::Tool(Tool::History));
            press(s, ctx, Cmd::Tool(Tool::LoadChat(id)));
            let chat = &s.doc().chat;
            ensure!(
                chat.turns.len() == 1
                    && chat.turns[0].id != 401
                    && chat.execution.is_none()
                    && !chat.context
                    && !chat.active()
                    && !s.desk.history.open
            );
            ensure!(
                !s.conn().busy && s.confirm.is_none() && s.doc().grid().unwrap().rows.len() == 1
            );
        }
        "history-delete" => {
            let id = s.sessions().nth(1).unwrap().id;
            press(s, ctx, Cmd::Tool(Tool::History));
            press(s, ctx, Cmd::Tool(Tool::Forget(id)));
            ensure!(s.confirm.is_some());
        }
        "chat-thinking" => {
            use crate::workbench::Live;
            press(s, ctx, Cmd::Confirm);
            ensure!(s.sessions().count() == 3);
            press(s, ctx, Cmd::Tool(Tool::History));
            press(s, ctx, Cmd::Tool(Tool::Clear));
            s.desk.width = 400.;
            let mut live = Live::new(
                sql_studio::db::ChatMessage {
                    role: "user".into(),
                    content: "¿Cuántas ventas hay en total?".into(),
                },
                false,
            );
            live.started -= Duration::from_secs(6);
            s.doc_mut().chat.agent = 1;
            s.desk.accounts[1].state = crate::workbench::AccountState::Ready;
            live.advance(
                [
                    "checking",
                    "starting",
                    "connected",
                    "processing",
                    "thinking",
                ]
                .into_iter()
                .map(|phase| sql_studio::db::Activity {
                    phase: phase.into(),
                    grid: None,
                    text: None,
                })
                .collect(),
            );
            s.doc_mut().chat.live = Some(live);
        }
        "chat-live" => {
            let chat = &mut s.doc_mut().chat;
            let live = chat.live.as_mut().unwrap();
            live.advance(vec![sql_studio::db::Activity { phase:"writing".into(), grid:None,
                text:Some("### Total de ventas\n\nPara contar **todas las ventas**, usa esta consulta.\n\n```sql\nSELECT COUNT(*) AS total\nFROM Sales;\n```".into()) }]);
            chat.layout.clear_live();
            ensure!(s.doc().chat.turns.is_empty() && !s.conn().busy && s.confirm.is_none());
        }
        "chat-locked" => {
            press(s, ctx, Cmd::Tool(Tool::Steps));
            ensure!(s.doc().chat.live.as_ref().unwrap().show_steps());
            press(s, ctx, Cmd::Tool(Tool::Cancel));
            ensure!(
                !s.doc().chat.active()
                    && s.doc().chat.input.text == "¿Cuántas ventas hay en total?"
            );
            let id = s.sessions().next().unwrap().id;
            press(s, ctx, Cmd::Tool(Tool::LoadChat(id)));
            let restored = s.doc().chat.turns[0].id;
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            s.desk.width = 348.;
            s.doc_mut().chat.agent = 1;
            s.desk.accounts[1].state = crate::workbench::AccountState::SignedOut;
            press(
                s,
                ctx,
                Cmd::Tool(Tool::RunBlock(crate::chat::BlockId {
                    turn: restored,
                    index: 2,
                })),
            );
            ensure!(s.confirm.is_none() && !s.conn().busy);
            press(s, ctx, Cmd::Tool(Tool::Clear));
            execute(s, ctx);
        }
        "git-panel" => {
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Tool(Tool::Toggle(Panel::Git)));
        }
        "object-menu" => {
            press(s, ctx, Cmd::Tool(Tool::ClosePanel));
            let i = s
                .conn()
                .objects
                .iter()
                .position(|o| o.name == "Sales")
                .unwrap();
            s.handle_action(&Input::Context(Cmd::Object(i), 140., 350.), ctx);
            ensure!(s.menu == Some(Menu::Object));
        }
        "scripts" => {
            press(s, ctx, Cmd::OpenMenu(Menu::Scripts));
            ensure!(crate::ui::items(s, Menu::Scripts).len() >= 7);
        }
        "dest" => {
            press(s, ctx, Cmd::Script("create"));
            ensure!(s.menu == Some(Menu::Destination));
        }
        "view-script" => press(
            s,
            ctx,
            Cmd::Destination(crate::catalog::Destination::Editor),
        ),
        "filtered" => {
            ensure!(
                s.doc().editor.text.to_uppercase().contains("CREATE VIEW")
                    && s.doc().grid().is_none()
            );
            press(s, ctx, Cmd::Close(s.conn().active));
            press(s, ctx, Cmd::Tool(Tool::Prompt(Dialog::Filter)));
            s.handle_action(&Input::Text("sale".into()), ctx);
            press(s, ctx, Cmd::Tool(Tool::Accept));
            ensure!(s.conn().groups[1].len() == 1 && s.conn().groups[0].is_empty());
        }
        "clear-filter" => press(s, ctx, Cmd::Tool(Tool::ClearFilter)),
        "columns" => {
            press(s, ctx, Cmd::Expand(s.conn().groups[0][0]));
        }
        "close-columns" => {
            let (n, columns) = s.conn().members.as_ref().unwrap();
            ensure!(columns.len() >= 2);
            press(s, ctx, Cmd::Expand(*n));
        }
        "studio" => ensure!(
            s.doc().grid().is_some_and(|g| g.rows.len() == 60),
            "Fallo en la consulta inicial"
        ),
        "json" | "json-dark" => {
            press(s, ctx, Cmd::Json);
            let rows: serde_json::Value = serde_json::from_str(&s.doc().json().unwrap().text)?;
            ensure!(rows.as_array().unwrap().len() == 60 && rows[0]["OrderID"].is_number());
        }
        "dark" => {
            press(s, ctx, Cmd::Results);
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
        }
        "spanish" => {
            press(s, ctx, Cmd::Results);
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            ensure!(s.t()("File", "Archivo") == "Archivo");
            press(s, ctx, Cmd::OpenMenu(Menu::View));
        }
        "menu" => {
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::OpenMenu(Menu::File));
        }
        "about" => press(s, ctx, Cmd::About),
        "sql" => {
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Connect);
            press(s, ctx, Cmd::Auth(Auth::Sql));
        }
        "entra" => press(s, ctx, Cmd::Auth(Auth::Entra)),
        "azure" => press(s, ctx, Cmd::Auth(Auth::Azure)),
        "diagnostic" => {
            s.error("Connection failed\nExample provider error with more information than a single line can display.\nThe full error is available here.");
            press(s, ctx, Cmd::ShowError);
        }
        "windows" => {
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Auth(Auth::Windows));
        }
        "table" => {
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::ToggleOutput);
            ensure!(!s.show_output);
            select_object(s, ctx, "Customers")?;
        }
        "view" => {
            ensure!(s.show_output && matches!(s.doc().output, crate::studio::Output::Table));
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 10));
            // Three clicks within one UI event exercise the busy-session path.
            select_object(s, ctx, "Customers")?;
            select_object(s, ctx, "Products")?;
            select_object(s, ctx, "Sales")?;
        }
        "preview-after-edit" => {
            ensure!(s.conn().tabs.len() == 3 && s.doc().tab_label() == "main.Sales");
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 60));
            ensure!(s.doc().editor.text.contains("LIMIT 100"));
            press(s, ctx, Cmd::SelectAll);
            s.handle_action(&Input::Text("SELECT 42;".into()), ctx);
            select_object(s, ctx, "Sales")?;
        }
        "editor" => {
            ensure!(s.conn().tabs.len() == 4 && s.conn().tabs[2].dirty);
            ensure!(s.conn().tabs[2].editor.text == "SELECT 42;");
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 60));
            press(s, ctx, Cmd::New);
            s.handle_action(
                &Input::Text("SELECT 'México' AS Ciudad, 42 AS Valor; SELECT NULL;".into()),
                ctx,
            );
            execute(s, ctx);
        }
        "result" => {
            ensure!(
                s.doc().result.sets.len() == 2,
                "Fallo en la ejecución con F5"
            );
            press(s, ctx, Cmd::Set(1));
            ensure!(
                s.doc().grid().is_some_and(|g| g.rows[0][0].is_none()),
                "Valor NULL incorrecto"
            );
        }
        "json-set" => {
            press(s, ctx, Cmd::Json);
            ensure!(s.doc().json().unwrap().text.contains(": null"));
            press(s, ctx, Cmd::Set(0));
            let rows: serde_json::Value = serde_json::from_str(&s.doc().json().unwrap().text)?;
            ensure!(rows[0]["Ciudad"] == "México" && rows[0]["Valor"] == 42);
        }
        "plan-sample" => {
            // The sample has no SHOWPLAN: Ctrl+L explains why and sends nothing.
            let tabs = s.conn().tabs.len();
            s.handle_action(
                &Input::Key(Keystroke {
                    key: "l".into(),
                    ctrl: true,
                    ..Default::default()
                }),
                ctx,
            );
            ensure!(s.doc().plan_view().is_some_and(|v| v.rows.is_empty()));
            ensure!(!s.conn().busy && s.conn().tabs.len() == tabs);
            ensure!(s.doc().result.sets.len() == 2, "the results stay");
            ensure!(
                s.notice
                    .as_ref()
                    .is_some_and(|(n, error)| !*error && n.contains("SQL Server"))
            );
        }
        "plan-view" | "plan-view-es" => {
            if stage == "plan-view-es" {
                press(s, ctx, Cmd::SetLanguage(Language::Es));
                press(s, ctx, Cmd::SetTheme(Theme::Dark));
            } else {
                s.doc_mut().result.plans = serde_json::from_str(SAMPLE_PLAN)?;
                press(s, ctx, Cmd::Plan);
            }
            let view = s.doc().plan_view().unwrap();
            ensure!(view.rows.len() == 9, "{} rows", view.rows.len());
            ensure!(view.rows.iter().filter(|r| !r.warnings.is_empty()).count() == 5);
            press(s, ctx, Cmd::PlanRow(5));
            ensure!(s.doc().plan_view().unwrap().selected == 5 && s.grid_focus);
            ensure!(
                s.doc()
                    .plan_xml()
                    .is_some_and(|x| x.starts_with("<ShowPlanXML"))
            );
        }
        "plan-index" => {
            let tabs = s.conn().tabs.len();
            let row = s
                .doc()
                .plan_view()
                .and_then(|v| v.rows.iter().position(|r| r.index.is_some()))
                .ok_or_else(|| anyhow::anyhow!("No missing index row"))?;
            press(s, ctx, Cmd::PlanIndex(row));
            ensure!(s.conn().tabs.len() == tabs + 1 && !s.conn().busy);
            ensure!(
                s.doc()
                    .editor
                    .text
                    .contains("CREATE NONCLUSTERED INDEX [IX_Orders_CustomerId]")
            );
            ensure!(s.doc().result.sets.is_empty() && s.conn().run.is_none());
            press(s, ctx, Cmd::Close(s.conn().active));
            press(s, ctx, Cmd::Tab(tabs - 1));
            ensure!(s.doc().plan_view().is_some());
        }
        "plan-explain" | "plan-explain-es" => {
            use crate::workbench::{Panel, Tool};
            if stage == "plan-explain" {
                press(s, ctx, Cmd::SetLanguage(Language::En));
                press(s, ctx, Cmd::SetTheme(Theme::Light));
            } else {
                press(s, ctx, Cmd::SetLanguage(Language::Es));
                press(s, ctx, Cmd::SetTheme(Theme::Dark));
            }
            press(s, ctx, Cmd::Tool(Tool::Agent(2)));
            let turns = s.doc().chat.turns.len();
            press(s, ctx, Cmd::Tool(Tool::ExplainPlan));
            let chat = &s.doc().chat;
            ensure!(s.desk.panel == Some(Panel::Chat) && s.desk.composing);
            ensure!(chat.plan.as_ref().is_some_and(|p| p.plans[0].xml.is_none()));
            ensure!(chat.input.text.starts_with(if stage == "plan-explain" {
                "Explain this execution plan"
            } else {
                "Explica este plan de ejecución"
            }));
            // Nothing is sent until the user presses Send.
            ensure!(!chat.active() && chat.turns.len() == turns && !chat.context);
        }
        "plan-closed" => {
            use crate::workbench::{Panel, Tool};
            press(s, ctx, Cmd::Tool(Tool::DropPlan));
            ensure!(s.doc().chat.plan.is_none());
            s.doc_mut().chat.input = Default::default();
            press(s, ctx, Cmd::Tool(Tool::Toggle(Panel::Chat)));
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            press(s, ctx, Cmd::Results);
            ensure!(s.desk.panel.is_none() && s.doc().grid().is_some());
        }
        "plan-compare" => {
            use sql_studio::plan::compare::{Change, Flag};
            // Pin the sample plan, then compare a changed plan with it. Nothing runs.
            press(s, ctx, Cmd::Plan);
            press(s, ctx, Cmd::PlanPin);
            ensure!(
                s.baseline
                    .as_ref()
                    .is_some_and(|b| b.actual && b.plans[0].xml.is_none())
            );
            let mut plans: Vec<sql_studio::plan::Plan> = serde_json::from_str(SAMPLE_PLAN)?;
            let statement = &mut plans[0].statements[0];
            statement.cost = Some(0.85);
            statement.conversions.clear();
            statement.missing.clear();
            let ops = &mut statement.operators;
            ops[0].cost = 0.85;
            ops[0].spill = false;
            ops[1].physical = "Index Seek".into();
            ops[1].logical = "Index Seek".into();
            ops[1].index = Some("[IX_CustomerId]".into());
            ops[1].rows = 120.;
            ops[1].actual_rows = Some(118.);
            ops[1].cost = 0.3;
            ops[1].conversion = false;
            s.doc_mut().result.plans = plans;
            // The Query menu and the palette offer all three baseline actions,
            // so a results bar too narrow for its toolbar never hides them.
            let query = crate::ui::items(s, Menu::Query);
            for cmd in [Cmd::PlanPin, Cmd::PlanCompare, Cmd::PlanClearBaseline] {
                ensure!(
                    query.iter().any(|item| item.2 == cmd),
                    "{cmd:?} not in the Query menu"
                );
            }
            press(s, ctx, Cmd::Plan);
            press(s, ctx, Cmd::PlanCompare);
            let view = s
                .doc()
                .plan_view()
                .ok_or_else(|| anyhow::anyhow!("No plan view"))?;
            let c = view
                .compare
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No comparison"))?;
            ensure!(
                c.rows[2].change == Change::Changed
                    && c.rows[2].after.as_deref() == Some("Index Seek")
            );
            ensure!(c.rows[0].removed == [Flag::ImplicitConversion, Flag::MissingIndex]);
            ensure!(c.rows[1].removed.contains(&Flag::Spill));
            ensure!(c.before.cost == Some(2.41) && c.after.cost == Some(0.85));
            ensure!(!s.conn().busy && s.conn().run.is_none());
        }
        "plan-compare-cleared" => {
            press(s, ctx, Cmd::PlanClearBaseline);
            ensure!(s.baseline.is_none());
            ensure!(s.doc().plan_view().is_some_and(|v| v.compare.is_none()));
            // Without a baseline only Pin stays available.
            let query = crate::ui::items(s, Menu::Query);
            ensure!(query.iter().any(|item| item.2 == Cmd::PlanPin));
            ensure!(
                !query
                    .iter()
                    .any(|item| matches!(item.2, Cmd::PlanCompare | Cmd::PlanClearBaseline))
            );
            press(s, ctx, Cmd::Results);
        }
        "query-history" => {
            use crate::queries::Act;
            // Only the two editor runs are recorded: not the sample's automatic
            // first query, explorer previews or the approved chat query.
            press(s, ctx, Cmd::Queries(Act::Toggle));
            let runs = &s.queries.entries;
            ensure!(s.queries.open && runs.len() == 2, "{} entries", runs.len());
            ensure!(runs[0].sql.contains("México") && runs[0].rows == [1, 1]);
            ensure!(runs[1].sql == sql_studio::editor::DEMO_QUERY && runs[1].error.is_none());
        }
        "query-history-es" => {
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
            s.handle_action(&Input::Text("méxico".into()), ctx);
            ensure!(s.queries.shown().len() == 1);
        }
        "query-history-open" => {
            let tabs = s.conn().tabs.len();
            s.handle_action(
                &Input::Key(Keystroke {
                    key: "enter".into(),
                    ..Default::default()
                }),
                ctx,
            );
            ensure!(!s.queries.open && s.conn().tabs.len() == tabs + 1);
            ensure!(s.doc().editor.text.contains("México") && !s.conn().busy);
            ensure!(s.doc().result.sets.is_empty() && s.conn().run.is_none());
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
        }
        "completion" => {
            press(s, ctx, Cmd::New);
            s.handle_action(
                &Input::Text("SELECT s.Total FROM Sales AS s WHERE s".into()),
                ctx,
            );
            s.handle_action(&Input::Text(".".into()), ctx);
            // The column list loads with a metadata request while the session is idle.
            ensure!(s.completion.as_ref().is_some_and(|p| p.waiting));
            ensure!(s.conn().lookup.is_some() && s.doc().result.sets.is_empty());
        }
        "completion-columns" => {
            let popup = s.completion.as_ref().unwrap();
            ensure!(!popup.waiting && popup.items.iter().any(|i| i.name == "Customer"));
            for typed in ["C", "u"] {
                s.handle_action(&Input::Text(typed.into()), ctx);
            }
            ensure!(s.completion.as_ref().unwrap().items[0].name == "Customer");
        }
        "completion-tables" => {
            let enter = Keystroke {
                key: "enter".into(),
                ..Default::default()
            };
            s.handle_action(&Input::Key(enter.clone()), ctx);
            ensure!(s.doc().editor.text.ends_with("WHERE s.Customer") && s.completion.is_none());
            ensure!(s.doc().result.sets.is_empty() && !s.conn().busy);
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
            s.handle_action(&Input::Text(" = 'x'".into()), ctx);
            // With the popup closed, Enter keeps its usual meaning.
            s.handle_action(&Input::Key(enter), ctx);
            ensure!(s.doc().editor.text.ends_with("'x'\n"));
            s.handle_action(&Input::Text("JOIN ".into()), ctx);
            s.handle_action(&Input::Text("O".into()), ctx);
            let popup = s.completion.as_ref().unwrap();
            ensure!(popup.items.iter().any(|i| i.name == "Orders"));
        }
        "completion-escape" => {
            let escape = Keystroke {
                key: "escape".into(),
                ..Default::default()
            };
            s.handle_action(&Input::Key(escape), ctx);
            ensure!(s.completion.is_none() && !s.conn().busy && s.doc().result.sets.is_empty());
            s.handle_action(&Input::Text("r".into()), ctx);
            ensure!(
                s.completion.is_none(),
                "Esc keeps the popup closed for this name"
            );
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::SetTheme(Theme::Light));
        }
        "completion-run" => {
            // F5 during a column lookup starts right after it instead of failing.
            press(s, ctx, Cmd::New);
            s.conn_mut().columns.clear();
            s.handle_action(
                &Input::Text("SELECT COUNT(*) AS n FROM Sales x ".into()),
                ctx,
            );
            let suggest = Keystroke {
                key: " ".into(),
                ctrl: true,
                ..Default::default()
            };
            s.handle_action(&Input::Key(suggest), ctx);
            ensure!(s.conn().lookup.is_some() && s.completion.is_some());
            execute(s, ctx);
            ensure!(s.conn().busy && s.doc().result.sets.is_empty());
        }
        "completion-ran" => {
            ensure!(
                s.doc()
                    .grid()
                    .is_some_and(|g| g.rows[0][0].as_deref() == Some("60")),
                "The deferred run did not finish"
            );
            ensure!(s.queries.entries[0].sql.starts_with("SELECT COUNT(*) AS n"));
        }
        "palette" => {
            // An edited tab, so File → Close tab asks first.
            s.handle_action(&Input::Text(" -- edited".into()), ctx);
            ensure!(s.doc().dirty);
            s.handle_action(&Input::Key(palette_key()), ctx);
            ensure!(s.palette.is_some() && s.completion.is_none());
            s.handle_action(&Input::Text("close tab".into()), ctx);
            let first = &s.palette.as_ref().unwrap().items[0];
            ensure!(first.label == "Close tab" && first.hint == "Ctrl+W");
        }
        "palette-confirm" => {
            let tabs = s.conn().tabs.len();
            s.handle_action(&Input::Key(plain("enter")), ctx);
            // The same confirmation as the menu item: nothing closed yet.
            ensure!(s.palette.is_none() && s.confirm == Some(Cmd::Close(s.conn().active)));
            ensure!(s.conn().tabs.len() == tabs);
        }
        "palette-history" => {
            press(s, ctx, Cmd::Dismiss);
            ensure!(s.confirm.is_none() && s.doc().dirty);
            let tabs = s.conn().tabs.len();
            s.handle_action(&Input::Key(palette_key()), ctx);
            s.handle_action(&Input::Text("count".into()), ctx);
            let index = s
                .palette
                .as_ref()
                .and_then(|p| {
                    p.items
                        .iter()
                        .position(|i| i.kind == crate::palette::Kind::History)
                })
                .ok_or_else(|| anyhow::anyhow!("No history in the palette"))?;
            for _ in 0..index {
                s.handle_action(&Input::Key(plain("down")), ctx);
            }
            s.handle_action(&Input::Key(plain("enter")), ctx);
            // The entry opens in a new tab and never runs.
            ensure!(s.palette.is_none() && s.conn().tabs.len() == tabs + 1);
            ensure!(s.doc().editor.text.starts_with("SELECT COUNT(*) AS n"));
            ensure!(!s.conn().busy && s.conn().run.is_none() && s.doc().result.sets.is_empty());
        }
        "snippet-picker" => {
            press(s, ctx, Cmd::New);
            s.handle_action(&Input::Key(ctrl("j")), ctx);
            s.handle_action(&Input::Text("upd".into()), ctx);
            let p = s.palette.as_ref().unwrap();
            ensure!(p.mode == crate::palette::Mode::Snippets);
            ensure!(p.items[0].label == "Update rows in a transaction");
        }
        "snippet-insert" => {
            s.handle_action(&Input::Key(plain("enter")), ctx);
            // The sample gets the SQLite variant. Inserting runs nothing.
            ensure!(s.palette.is_none() && s.doc().editor.text.contains("changes()"));
            ensure!(s.doc().editor.selected() == "table_name" && s.snippets.stops.is_some());
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty() && s.conn().run.is_none());
            // Typing replaces the placeholder. The suggestion list gets Tab first.
            for typed in ["S", "a", "l"] {
                s.handle_action(&Input::Text(typed.into()), ctx);
            }
            ensure!(
                s.completion
                    .as_ref()
                    .is_some_and(|p| p.items[0].name == "Sales")
            );
            s.handle_action(&Input::Key(plain("tab")), ctx);
            ensure!(s.completion.is_none() && s.doc().editor.text.contains("UPDATE Sales\n"));
            s.handle_action(&Input::Key(plain("tab")), ctx);
            ensure!(s.doc().editor.selected() == "column_name");
        }
        "snippet-tab" => {
            s.handle_action(&Input::Key(shift("tab")), ctx);
            ensure!(s.doc().editor.selected() == "Sales");
            for _ in 0..3 {
                s.handle_action(&Input::Key(plain("tab")), ctx);
            }
            ensure!(s.doc().editor.selected() == "id = 0");
            let text = s.doc().editor.text.clone();
            // Enter on the last placeholder ends the snippet without a new line.
            s.handle_action(&Input::Key(plain("enter")), ctx);
            ensure!(s.snippets.stops.is_none() && s.doc().editor.text == text);
            ensure!(s.doc().editor.cursor == text.len());
            // Tab indents again once the snippet has ended.
            s.handle_action(&Input::Key(plain("tab")), ctx);
            ensure!(s.doc().editor.text == format!("{text}    "));
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
        }
        "snippet-completion" => {
            press(s, ctx, Cmd::New);
            for typed in ["s", "e", "l"] {
                s.handle_action(&Input::Text(typed.into()), ctx);
            }
            s.handle_action(&Input::Key(ctrl(" ")), ctx);
            let index = s
                .completion
                .as_ref()
                .and_then(|p| {
                    p.items
                        .iter()
                        .position(|i| i.kind == sql_studio::completion::ItemKind::Snippet)
                })
                .ok_or_else(|| anyhow::anyhow!("No snippet in the suggestions"))?;
            ensure!(s.completion.as_ref().unwrap().items[0].name == "SELECT");
            for _ in 0..index {
                s.handle_action(&Input::Key(plain("down")), ctx);
            }
        }
        "snippet-completed" => {
            s.handle_action(&Input::Key(plain("enter")), ctx);
            ensure!(
                s.doc()
                    .editor
                    .text
                    .starts_with("SELECT *\nFROM table_name\n")
            );
            ensure!(s.doc().editor.selected() == "*" && s.snippets.stops.is_some());
            // Esc ends the placeholders and keeps the text.
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.snippets.stops.is_none() && s.doc().editor.selected() == "*");
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
        }
        "snippet-save" => {
            s.handle_action(&Input::Key(ctrl("a")), ctx);
            press(s, ctx, Cmd::SaveSnippet);
            ensure!(s.desk.prompt.as_ref().is_some_and(|p| p.count(0) == 2));
            s.handle_action(&Input::Text("Latest sales".into()), ctx);
            s.handle_action(&Input::Key(plain("tab")), ctx);
            s.handle_action(&Input::Text("latest".into()), ctx);
        }
        "snippet-mine" => {
            press(s, ctx, Cmd::Tool(crate::workbench::Tool::Accept));
            ensure!(s.desk.prompt.is_none() && s.snippets.user.len() == 1);
            ensure!(
                s.snippets.user[0]
                    .body
                    .starts_with("SELECT *\nFROM table_name")
            );
            s.handle_action(&Input::Key(ctrl("j")), ctx);
            s.handle_action(&Input::Text("latest".into()), ctx);
            let first = &s.palette.as_ref().unwrap().items[0];
            ensure!(first.label == "Latest sales" && first.tag == "my snippet");
        }
        "snippet-delete" => {
            press(s, ctx, Cmd::DeleteSnippet(0));
            ensure!(s.confirm == Some(Cmd::DeleteSnippet(0)) && s.palette.is_some());
        }
        "snippet-deleted" => {
            press(s, ctx, Cmd::Confirm);
            ensure!(s.snippets.user.is_empty() && s.confirm.is_none());
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.palette.is_none());
        }
        "explain-error-run" => {
            press(s, ctx, Cmd::New);
            s.handle_action(&Input::Text("SELECT Nope FROM Sales;".into()), ctx);
            execute(s, ctx);
        }
        "explain-error" => {
            use crate::workbench::{AccountState, Panel, Tool};
            let failure = s
                .explainable()
                .ok_or_else(|| anyhow::anyhow!("No failure"))?;
            ensure!(failure.sql == "SELECT Nope FROM Sales;" && !failure.batch);
            ensure!(matches!(s.doc().output, crate::studio::Output::Messages));
            // Claude is signed out here: the panel shows how to sign in.
            press(s, ctx, Cmd::Tool(Tool::Agent(1)));
            press(s, ctx, Cmd::Tool(Tool::ExplainError));
            let chat = &s.doc().chat;
            ensure!(s.desk.panel == Some(Panel::Chat));
            ensure!(s.desk.accounts[1].state == AccountState::SignedOut);
            ensure!(chat.input.text == "Explain this error and how to fix it");
            ensure!(
                chat.failure
                    .as_ref()
                    .is_some_and(|f| f.sql.contains("Nope"))
            );
            // Nothing was sent.
            ensure!(!chat.active() && chat.turns.is_empty());
        }
        "explain-error-ready" => {
            use crate::workbench::Tool;
            // Ollama needs no sign-in. The attachment stays with the new provider.
            press(s, ctx, Cmd::Tool(Tool::Agent(2)));
            let chat = &s.doc().chat;
            ensure!(chat.failure.is_some() && !chat.active() && chat.turns.is_empty());
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
        }
        "explain-error-closed" => {
            use crate::workbench::{Panel, Tool};
            press(s, ctx, Cmd::Tool(Tool::DropError));
            ensure!(s.doc().chat.failure.is_none());
            s.doc_mut().chat.input = Default::default();
            press(s, ctx, Cmd::Tool(Tool::Toggle(Panel::Chat)));
            ensure!(s.desk.panel.is_none());
        }
        "chart-run" => {
            press(s, ctx, Cmd::New);
            s.insert(CHART_CHECK);
            execute(s, ctx);
        }
        "chart-bar" => {
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 60));
            press(s, ctx, Cmd::Chart);
            ensure!(matches!(s.doc().output, crate::studio::Output::Chart));
            // The first chart sums the first numeric column by the first text one.
            let first = s.doc().chart_spec().unwrap();
            ensure!(first.x == column(s, "Customer")? && first.ys == [column(s, "Quantity")?]);
            press(s, ctx, Cmd::ChartX(column(s, "City")?));
            let data = s.doc().chart_data(s.t()).unwrap();
            ensure!(data.labels.len() == 10 && data.skipped == 0 && data.rows == 60);
            // Sorting the grid reorders the bars: the chart follows the view.
            let total = column(s, "Total")?;
            press(s, ctx, Cmd::Sort(total));
            press(s, ctx, Cmd::Sort(total));
            press(s, ctx, Cmd::Chart);
            let sorted = s.doc().chart_data(s.t()).unwrap();
            ensure!(sorted.labels != data.labels);
            for (label, value) in sorted.labels.iter().zip(&sorted.series[0].values) {
                let i = data.labels.iter().position(|d| d == label).unwrap();
                ensure!(data.series[0].values[i] == *value, "{label} changed");
            }
            press(s, ctx, Cmd::ChartPoint(0));
            ensure!(s.doc().chart.selected == Some(0));
            // The Y menu stays open while choosing columns.
            press(s, ctx, Cmd::OpenMenu(Menu::ChartY));
            ensure!(crate::ui::items(s, Menu::ChartY).len() == 2);
            press(s, ctx, Cmd::ChartY(column(s, "Total")?));
            ensure!(s.menu == Some(Menu::ChartY));
            ensure!(s.doc().chart_spec().unwrap().ys.len() == 2);
            press(s, ctx, Cmd::ChartY(column(s, "Quantity")?));
            ensure!(s.doc().chart_spec().unwrap().ys == [column(s, "Total")?]);
            press(s, ctx, Cmd::ChartPoint(0));
            press(s, ctx, Cmd::Dismiss);
            ensure!(s.menu.is_none());
        }
        "chart-pie-dark" => {
            press(s, ctx, Cmd::SetTheme(Theme::Dark));
            press(s, ctx, Cmd::ChartKind(sql_studio::chart::Kind::Pie));
            press(s, ctx, Cmd::ChartX(column(s, "Customer")?));
            let data = s.doc().chart_data(s.t()).unwrap();
            ensure!(data.series.len() == 1 && data.folded == 3 && data.labels.len() == 8);
            press(s, ctx, Cmd::ChartPoint(7));
        }
        "chart-line-es" => {
            press(s, ctx, Cmd::SetTheme(Theme::Light));
            press(s, ctx, Cmd::SetLanguage(Language::Es));
            press(s, ctx, Cmd::ChartKind(sql_studio::chart::Kind::Line));
            press(s, ctx, Cmd::ChartX(column(s, "OrderDate")?));
            press(
                s,
                ctx,
                Cmd::ChartAggregate(sql_studio::chart::Aggregate::None),
            );
            let data = s.doc().chart_data(s.t()).unwrap();
            ensure!(data.axis == sql_studio::chart::Axis::Date && data.labels.len() == 60);
            ensure!(data.positions.windows(2).all(|p| p[0] < p[1]));
            s.handle_action(&Input::Key(plain("end")), ctx);
            ensure!(s.doc().chart.selected == Some(59));
        }
        "chart-closed" => {
            press(s, ctx, Cmd::SetLanguage(Language::En));
            press(s, ctx, Cmd::Results);
            ensure!(matches!(s.doc().output, crate::studio::Output::Table));
            press(s, ctx, Cmd::Close(s.conn().active));
            press(s, ctx, Cmd::Confirm);
        }
        "schema-compare-empty" => {
            use crate::studio::compare::Act;
            press(s, ctx, Cmd::OpenMenu(Menu::Connection));
            ensure!(
                crate::ui::items(s, Menu::Connection)
                    .iter()
                    .any(|(_, _, cmd)| *cmd == Cmd::Compare(Act::Open))
            );
            press(s, ctx, Cmd::Compare(Act::Open));
            let c = s
                .compare
                .as_deref()
                .ok_or_else(|| anyhow::anyhow!("No dialog"))?;
            // The sample cannot compare: no side is chosen and nothing reads.
            ensure!(c.sides.iter().all(|side| side.connection.is_none()));
            press(s, ctx, Cmd::Compare(Act::Run));
            let c = s.compare.as_deref().unwrap();
            ensure!(c.running.is_none() && c.error.is_some() && !s.conn().busy);
            // Typing goes to the schema field, never to the editor.
            let before = s.doc().editor.text.clone();
            press(s, ctx, Cmd::Compare(Act::Schema(0)));
            s.handle_action(&Input::Text("sales".into()), ctx);
            ensure!(s.doc().editor.text == before && s.completion.is_none());
            ensure!(s.compare.as_deref().unwrap().sides[0].schema.text == "sales");
        }
        "schema-compare-result" => {
            let (source, target) = compare_fixture();
            let mapping = sql_studio::compare::Mapping::default();
            let comparison = sql_studio::compare::compare(&source, &target, &mapping);
            ensure!(
                comparison.counts() == [1, 1, 3, 0],
                "{:?}",
                comparison.counts()
            );
            let c = s.compare.as_deref_mut().unwrap();
            c.error = None;
            c.outcome = Some(crate::studio::compare::Outcome {
                source,
                target,
                mapping,
                comparison,
            });
            c.step(true);
            ensure!(c.selected.is_some() && !c.diff.is_empty());
            s.handle_action(&Input::Key(plain("down")), ctx);
            ensure!(s.compare.as_deref().unwrap().selected.is_some());
            s.handle_action(&Input::Key(plain("up")), ctx);
        }
        "schema-compare-closed" => {
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.compare.is_none() && !s.conn().busy);
        }
        "export-dialog" => {
            press(s, ctx, Cmd::New);
            s.handle_action(
                &Input::Text("SELECT OrderID, Customer, Total FROM Sales;".into()),
                ctx,
            );
            // Unsent grid edits refuse an export as they refuse any run.
            let mut pending = sql_studio::edit::Pending::default();
            pending.insert();
            s.doc_mut().edit = Some(Box::new(crate::studio::Editing {
                set: 0,
                source: sql_studio::edit::EditSource {
                    database: "main".into(),
                    schema: "main".into(),
                    table: "Sales".into(),
                    temporary: false,
                    columns: vec![],
                },
                pending,
                cell: None,
                review: false,
                top: 0,
                applied: None,
                conflict: None,
                failed: None,
                applying: false,
            }));
            let export = |s: &mut Studio, ctx: &mut Ctx<'_>| {
                s.handle_action(
                    &Input::Key(Keystroke {
                        key: "e".into(),
                        ctrl: true,
                        shift: true,
                        ..Default::default()
                    }),
                    ctx,
                )
            };
            export(s, ctx);
            ensure!(s.confirm.is_none());
            ensure!(
                s.notice
                    .as_ref()
                    .is_some_and(|(n, error)| *error && n.starts_with("Apply or revert"))
            );
            // Also when the file is already chosen: nothing runs or waits.
            let folder = std::env::current_dir()?.join("target").join("check-export");
            s.start_export(
                sql_studio::db::ExportTarget {
                    path: folder.join("Refused.csv").to_string_lossy().into_owned(),
                    format: sql_studio::db::ExportFormat::Csv,
                },
                ctx,
            );
            ensure!(!s.conn().busy && s.doc().export.is_none() && s.doc().exporting.is_none());
            s.doc_mut().edit = None;
            export(s, ctx);
            ensure!(s.confirm == Some(Cmd::ExportAll));
            press(
                s,
                ctx,
                Cmd::ExportFormat(sql_studio::db::ExportFormat::Xlsx),
            );
            ensure!(s.confirm == Some(Cmd::ExportAll));
            press(s, ctx, Cmd::ExportFormat(sql_studio::db::ExportFormat::Csv));
            ensure!(s.export_format == sql_studio::db::ExportFormat::Csv);
            // Nothing runs before a file is chosen.
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
        }
        "export-run" => {
            press(s, ctx, Cmd::Dismiss);
            ensure!(s.confirm.is_none() && s.doc().export.is_none());
            let folder = std::env::current_dir()?.join("target").join("check-export");
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder)?;
            // What the save dialog's callback does with the chosen file.
            s.start_export(
                sql_studio::db::ExportTarget {
                    path: folder.join("Sales.csv").to_string_lossy().into_owned(),
                    format: sql_studio::db::ExportFormat::Csv,
                },
                ctx,
            );
            ensure!(s.conn().busy && s.doc().exporting.is_some() && s.doc().export.is_none());
        }
        "export-done" => {
            let progress = s
                .doc()
                .exporting
                .clone()
                .ok_or_else(|| anyhow::anyhow!("No export report"))?;
            ensure!(progress.done && progress.rows == 60 && progress.files == 1);
            let folder = std::env::current_dir()?.join("target").join("check-export");
            let text = std::fs::read_to_string(folder.join("Sales.csv"))?;
            ensure!(text.starts_with("\"OrderID\",\"Customer\",\"Total\"\r\n"));
            ensure!(text.matches("\r\n").count() == 61);
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 60));
            // Recorded in the query history like any editor run.
            ensure!(
                s.queries
                    .entries
                    .first()
                    .is_some_and(|e| e.sql.contains("OrderID, Customer"))
            );
            press(s, ctx, Cmd::Messages);
            ensure!(
                s.doc()
                    .result
                    .messages
                    .iter()
                    .any(|m| m.starts_with("Exported 60 rows"))
            );
            // Execute afterwards never exports again.
            let _ = std::fs::remove_file(folder.join("Sales.csv"));
            execute(s, ctx);
        }
        "activity-sample" => {
            let tabs = s.conn().tabs.len();
            s.handle_action(
                &Input::Key(Keystroke {
                    key: "a".into(),
                    ctrl: true,
                    shift: true,
                    ..Default::default()
                }),
                ctx,
            );
            ensure!(s.conn().tabs.len() == tabs && s.conn().monitor_tab().is_none());
            ensure!(
                s.notice
                    .as_ref()
                    .is_some_and(|(n, error)| *error && n.contains("needs SQL Server"))
            );
        }
        "activity-monitor" => {
            use crate::studio::monitor::View;
            // A paused monitor never refreshes: its rows are the fictitious ones.
            let ticket = s.add_monitor(true, ctx);
            let mut snapshot = sample_activity();
            snapshot.sessions.push(sql_studio::activity::Session {
                id: 12,
                login: "sa".into(),
                database: "master".into(),
                status: "background".into(),
                command: "TASK MANAGER".into(),
                ..Default::default()
            });
            s.monitor_loaded(
                ticket,
                View::Sessions,
                sql_studio::db::Reply {
                    connected: true,
                    monitor: Some(snapshot),
                    ..Default::default()
                },
            );
            let m = s
                .doc()
                .monitor
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No monitor"))?;
            ensure!(m.paused && m.len() == 8 && m.refreshed.is_some());
            ensure!(s.doc().tab_label() == "Activity Monitor" && !s.conn().busy);
        }
        "activity-blocking" => {
            use crate::studio::monitor::{Mon, View};
            press(s, ctx, Cmd::Monitor(Mon::View(View::Blocking)));
            let m = s.doc().monitor.as_ref().unwrap();
            let tree: Vec<_> = m.tree().iter().map(|n| (n.id, n.depth)).collect();
            ensure!(tree == [(61, 0), (64, 1), (67, 2), (70, 2)], "{tree:?}");
            // The tab has no editor: editor commands do nothing on it.
            let find = s.find.is_some();
            press(s, ctx, Cmd::Snippets);
            press(s, ctx, Cmd::Find(false));
            s.handle_action(&Input::Text("x".into()), ctx);
            ensure!(s.palette.is_none() && s.find.is_some() == find);
            ensure!(s.doc().editor.text.is_empty() && !s.doc().dirty);
            press(s, ctx, Cmd::Monitor(Mon::Row(0)));
        }
        "activity-kill" => {
            use crate::studio::monitor::Mon;
            press(s, ctx, Cmd::Monitor(Mon::Kill));
            ensure!(s.confirm == Some(Cmd::Monitor(Mon::Kill)));
            let m = s.doc().monitor.as_ref().unwrap();
            ensure!(
                m.kill
                    .as_ref()
                    .is_some_and(|k| k.id == 61 && k.login == "app_reporting")
            );
            ensure!(!s.conn().busy, "nothing is sent before the confirmation");
        }
        "activity-refused" => {
            use crate::studio::monitor::{Mon, View};
            press(s, ctx, Cmd::Dismiss);
            press(s, ctx, Cmd::Monitor(Mon::View(View::Sessions)));
            press(s, ctx, Cmd::Monitor(Mon::Row(7)));
            ensure!(
                s.doc()
                    .monitor
                    .as_ref()
                    .is_some_and(|m| m.session().is_some_and(|x| x.id == 12))
            );
            press(s, ctx, Cmd::Monitor(Mon::Kill));
            ensure!(s.confirm.is_none());
            ensure!(
                s.notice
                    .as_ref()
                    .is_some_and(|(n, error)| *error && n.contains("System sessions"))
            );
        }
        "activity-open-sql" => {
            use crate::studio::monitor::Mon;
            press(s, ctx, Cmd::Monitor(Mon::Row(0)));
            let tabs = s.conn().tabs.len();
            press(s, ctx, Cmd::Monitor(Mon::OpenSql));
            ensure!(s.conn().tabs.len() == tabs + 1);
            ensure!(
                s.doc()
                    .editor
                    .text
                    .starts_with("UPDATE dbo.Orders\nSET Total")
            );
            // Inserted, never run.
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty() && s.conn().run.is_none());
            press(s, ctx, Cmd::Close(s.conn().active));
            let monitor = s
                .conn()
                .monitor_tab()
                .ok_or_else(|| anyhow::anyhow!("No monitor tab"))?;
            press(s, ctx, Cmd::Close(monitor));
            ensure!(s.conn().monitor_tab().is_none());
        }
        "parameters-dialog" => {
            use crate::studio::parameters::Act;
            press(s, ctx, Cmd::New);
            s.handle_action(&Input::Text("SELECT Customer, City, Total FROM Sales WHERE City = @city AND Total >= @min ORDER BY Total DESC LIMIT @n;".into()), ctx);
            execute(s, ctx);
            let d = s
                .params
                .dialog
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No parameters dialog"))?;
            let names: Vec<_> = d.rows.iter().map(|r| r.name.as_str()).collect();
            ensure!(names == ["@city", "@min", "@n"], "{names:?}");
            ensure!(d.rows[2].kind.text == "int" && d.rows[2].hint.as_deref() == Some("LIMIT"));
            // Nothing runs before Run.
            ensure!(!s.conn().busy && s.doc().result.sets.is_empty() && s.conn().run.is_none());
            s.handle_action(&Input::Text("Monterrey".into()), ctx);
            press(s, ctx, Cmd::Parameters(Act::Types(1)));
            press(s, ctx, Cmd::Parameters(Act::Pick(2)));
            press(s, ctx, Cmd::Parameters(Act::Field(1, 1)));
            s.handle_action(&Input::Text("1000".into()), ctx);
            press(s, ctx, Cmd::Parameters(Act::Field(2, 1)));
            s.handle_action(&Input::Text("5".into()), ctx);
            let d = s.params.dialog.as_ref().unwrap();
            ensure!(d.rows[1].kind.text == "decimal(18,2)" && d.rows[0].value.text == "Monterrey");
        }
        "parameters-ran" => {
            use crate::studio::parameters::Act;
            press(s, ctx, Cmd::Parameters(Act::Run));
            ensure!(s.params.dialog.is_none() && s.conn().busy);
        }
        "parameters-remembered" => {
            let grid = s
                .doc()
                .grid()
                .ok_or_else(|| anyhow::anyhow!("No result: {:?}", s.doc().result.error))?;
            ensure!(!grid.rows.is_empty() && grid.rows.len() <= 5);
            ensure!(
                grid.rows
                    .iter()
                    .all(|r| r[1].as_deref() == Some("Monterrey"))
            );
            ensure!(grid.rows.iter().all(|r| {
                r[2].as_deref()
                    .and_then(|v| v.parse::<f64>().ok())
                    .is_some_and(|v| v >= 1000.)
            }));
            // The history keeps the SQL as written, never the values.
            let recorded = &s.queries.entries[0].sql;
            ensure!(recorded.contains("@city") && !recorded.contains("Monterrey"));
            let rows = grid.rows.len();
            execute(s, ctx);
            let d = s
                .params
                .dialog
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No parameters dialog"))?;
            ensure!(d.rows[0].value.text == "Monterrey" && d.rows[1].kind.text == "decimal(18,2)");
            // A value that does not fit stops Run with a reason.
            s.handle_action(
                &Input::Press(
                    Cmd::Parameters(crate::studio::parameters::Act::Field(2, 1)),
                    0.,
                    0.,
                    false,
                    1,
                ),
                ctx,
            );
            s.handle_action(&Input::Key(ctrl("a")), ctx);
            s.handle_action(&Input::Text("five".into()), ctx);
            s.handle_action(&Input::Key(plain("enter")), ctx);
            let d = s.params.dialog.as_ref().unwrap();
            ensure!(
                d.error
                    .as_ref()
                    .is_some_and(|(row, e)| *row == 2 && e.starts_with("@n:"))
            );
            ensure!(!s.conn().busy && s.doc().grid().is_some_and(|g| g.rows.len() == rows));
        }
        "parameters-cancelled" => {
            let rows = s.doc().grid().map_or(0, |g| g.rows.len());
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.params.dialog.is_none() && !s.conn().busy);
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == rows));
        }
        "parameters-export" => {
            use crate::studio::parameters::Act;
            press(s, ctx, Cmd::New);
            s.insert(PARAMS_EXPORT);
            let folder = std::env::current_dir()?.join("target").join("check-params");
            let _ = std::fs::remove_dir_all(&folder);
            std::fs::create_dir_all(&folder)?;
            let target = |name: &str| sql_studio::db::ExportTarget {
                path: folder.join(name).to_string_lossy().into_owned(),
                format: sql_studio::db::ExportFormat::Csv,
            };
            // The export waits with its run for the values. Cancel ends both.
            s.start_export(target("cancelled.csv"), ctx);
            ensure!(
                s.params.dialog.is_some() && s.doc().export.is_some(),
                "The export did not wait for the parameters"
            );
            // Ctrl+K waits while the export waits.
            press(s, ctx, Cmd::Ask(crate::studio::ask::Act::Open));
            ensure!(s.ask.is_none(), "Ask AI opened while an export waited");
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.params.dialog.is_none() && s.doc().export.is_none() && !s.conn().busy);
            s.start_export(target("ana.csv"), ctx);
            s.handle_action(&Input::Text("Ana Torres".into()), ctx);
            press(s, ctx, Cmd::Parameters(Act::Run));
            ensure!(s.conn().busy && s.doc().exporting.is_some() && s.doc().export.is_none());
        }
        "parameters-exported" => {
            let progress = s
                .doc()
                .exporting
                .clone()
                .ok_or_else(|| anyhow::anyhow!("No export report"))?;
            ensure!(
                progress.done && progress.rows == 6 && progress.files == 1,
                "{progress:?}"
            );
            let folder = std::env::current_dir()?.join("target").join("check-params");
            ensure!(!folder.join("cancelled.csv").exists());
            // Only the rows the bound name selects.
            let text = std::fs::read_to_string(folder.join("ana.csv"))?;
            ensure!(text.matches("\r\n").count() == 7, "{text}");
            ensure!(text.matches("\"Ana Torres\"").count() == 6, "{text}");
            ensure!(s.doc().grid().is_some_and(|g| g.rows.len() == 6));
            let _ = std::fs::remove_dir_all(&folder);
        }
        "ask-ai-prompt" => {
            use crate::studio::ask::{Act, Stage};
            press(s, ctx, Cmd::New);
            s.insert(
                "SELECT City, COUNT(*) AS Orders\nFROM Sales\nGROUP BY City\nORDER BY Orders DESC;",
            );
            // Ollama needs no sign-in.
            press(s, ctx, Cmd::Tool(Tool::Agent(2)));
            s.handle_action(&Input::Key(ctrl("a")), ctx);
            s.handle_action(&Input::Key(ctrl("k")), ctx);
            let a = s
                .ask
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("No Ask AI prompt"))?;
            ensure!(a.selected && a.original.ends_with("ORDER BY Orders DESC;"));
            ensure!(a.tables == [("main".to_string(), "Sales".to_string())]);
            s.handle_action(&Input::Text("Add paging".into()), ctx);
            press(s, ctx, Cmd::Ask(Act::Request));
            let a = s.ask.as_ref().unwrap();
            ensure!(a.instruction.text == "Add paging" && a.show);
            // Nothing was sent: no worker, no request, nothing running.
            ensure!(matches!(a.stage, Stage::Compose) && !s.conn().busy);
        }
        "ask-ai-diff" => {
            use crate::studio::ask::Stage;
            s.handle_action(&Input::Key(plain("enter")), ctx);
            let Some(Stage::Waiting {
                ticket,
                worker: None,
            }) = s.ask.as_ref().map(|a| &a.stage)
            else {
                anyhow::bail!("Enter did not wait for a reply");
            };
            let ticket = *ticket;
            // A simulated reply. The test never calls a provider.
            s.ask_answered(
                ticket,
                Ok(sql_studio::db::Reply {
                    answer: Some("```sql\nSELECT City, COUNT(*) AS Orders\nFROM Sales\nGROUP BY City\nORDER BY Orders DESC\nLIMIT 10 OFFSET 0;\n```\nAdded LIMIT and OFFSET.".into()),
                    ..Default::default()
                }),
            );
            let Some(Stage::Review(r)) = s.ask.as_ref().map(|a| &a.stage) else {
                anyhow::bail!("No review");
            };
            ensure!(r.displayable && r.added == 2 && r.removed == 1);
            ensure!(!s.conn().busy && s.conn().run.is_none());
        }
        "ask-ai-accepted" => {
            let before = s.doc().editor.text.clone();
            s.handle_action(&Input::Key(plain("enter")), ctx);
            ensure!(s.ask.is_none() && s.doc().editor.text.ends_with("LIMIT 10 OFFSET 0;"));
            // Accepting only edits the text: the tab is changed and nothing ran.
            ensure!(s.doc().dirty && !s.conn().busy && s.conn().run.is_none());
            ensure!(s.doc().result.sets.is_empty());
            s.handle_action(&Input::Key(ctrl("z")), ctx);
            ensure!(s.doc().editor.text == before, "one undo step");
            s.handle_action(&Input::Key(ctrl("y")), ctx);
            ensure!(s.doc().editor.text.ends_with("LIMIT 10 OFFSET 0;"));
        }
        "ask-ai-hidden" => {
            use crate::studio::ask::{Act, Stage};
            s.handle_action(&Input::Key(ctrl("a")), ctx);
            s.handle_action(&Input::Key(ctrl("k")), ctx);
            s.handle_action(&Input::Text("Rename the column".into()), ctx);
            s.handle_action(&Input::Key(plain("enter")), ctx);
            let Some(Stage::Waiting { ticket, .. }) = s.ask.as_ref().map(|a| &a.stage) else {
                anyhow::bail!("Enter did not wait for a reply");
            };
            let ticket = *ticket;
            // A right-to-left override hides what the SQL says.
            s.ask_answered(
                ticket,
                Ok(sql_studio::db::Reply {
                    answer: Some("```sql\nSELECT City /* \u{202E} */ FROM Sales;\n```".into()),
                    ..Default::default()
                }),
            );
            let text = s.doc().editor.text.clone();
            s.handle_action(&Input::Key(plain("enter")), ctx);
            press(s, ctx, Cmd::Ask(Act::Accept));
            let a = s
                .ask
                .as_ref()
                .ok_or_else(|| anyhow::anyhow!("The review closed"))?;
            ensure!(matches!(&a.stage, Stage::Review(r) if !r.displayable
                && r.lines.iter().any(|l| l.text.contains("<U+202E>"))));
            ensure!(s.doc().editor.text == text);
        }
        "ask-ai-rejected" => {
            let text = s.doc().editor.text.clone();
            s.handle_action(&Input::Key(plain("escape")), ctx);
            ensure!(s.ask.is_none() && s.doc().editor.text == text);
            ensure!(!s.conn().busy && s.conn().run.is_none());
        }
        "connection-menu" => {
            ensure!(
                !std::env::current_dir()?
                    .join("target")
                    .join("check-export")
                    .join("Sales.csv")
                    .exists(),
                "Execute exported again"
            );
            s.handle_action(&Input::Context(Cmd::Session(0), 122., 175.), ctx);
            ensure!(s.menu == Some(Menu::Explorer));
        }
        "database-menu" => {
            press(s, ctx, Cmd::NewHere);
            ensure!(s.doc().editor.text.is_empty());
            s.handle_action(&Input::Context(Cmd::Database(0), 97., 222.), ctx);
            ensure!(s.context_database.as_deref() == Some("main"));
        }
        "delete-confirm" => {
            let count = s.conn().tabs.len();
            press(s, ctx, Cmd::NewHere);
            ensure!(s.conn().tabs.len() == count + 1 && s.doc().editor.text.is_empty());
            press(s, ctx, Cmd::Remove);
            press(s, ctx, Cmd::Dismiss);
            ensure!(s.conn().driver.is_some());
            press(s, ctx, Cmd::Remove);
        }
        "empty" => {
            press(s, ctx, Cmd::Confirm);
            s.load_connections(ctx);
            ensure!(s.conn().scratch() && crate::ui::tree_len(s) == 0);
        }
        "analysis-scratch" => {
            // T-SQL analysis needs no server: the scratch editor gets it too.
            ensure!(!s.conn().demo() && s.conn().driver.is_none());
            s.insert(ANALYSIS_CHECK);
            s.analyze_now(ctx);
            ensure!(s.analysis_busy(), "the analysis did not start");
        }
        "problems" => {
            let rules: Vec<_> = s.problems().iter().map(|f| f.rule.clone()).collect();
            ensure!(
                rules == ["SQL006", "SQL002", "SQL004", "SQL007", "SQL003", "SQL001"],
                "{rules:?}"
            );
            s.handle_action(
                &Input::Key(Keystroke {
                    key: "m".into(),
                    ctrl: true,
                    shift: true,
                    ..Default::default()
                }),
                ctx,
            );
            ensure!(matches!(s.doc().output, crate::studio::Output::Problems));
            // SQL006 off: its finding leaves the list and the markers.
            press(s, ctx, Cmd::ToggleRule(5));
            ensure!(s.problems().len() == 5 && !s.preferences.disabled_rules.enabled("SQL006"));
            press(s, ctx, Cmd::Problem(4));
            ensure!(!s.grid_focus && s.doc().editor.location() == (4, 0));
        }
        _ => unreachable!(),
    }
    Ok(())
}

pub fn start(ctx: &mut Ctx<'_>) {
    // `--check-ui --docs-screenshots en|es` renders the documentation scenes instead.
    if let Some(language) = docs::requested() {
        return docs::start(language, ctx);
    }
    let ui = ctx.spawner();
    ctx.spawn(
        async move {
            let idle = || async {
                for _ in 0..200 {
                    Timer::after(Duration::from_millis(100)).await;
                    if ui
                        .spawn(|s, _| {
                            s.pending.is_none()
                                && !s.updating_vault
                                && !s.gate_pending()
                                && !s.analysis_busy()
                                && !s.params.checking()
                                && s.connections.iter().all(|c| c.opening.is_none() && !c.busy)
                        })
                        .await?
                    {
                        return Ok(());
                    }
                }
                anyhow::bail!("La interfaz tardó más de 20 s en responder")
            };
            idle().await?;
            // Validate the actual GUI process handle without reaching a tenant
            // or requesting credentials from the person running the test.
            #[cfg(windows)]
            {
                let reply = ui
                    .spawn(|s, _| {
                        s.conn()
                            .driver
                            .as_ref()
                            .unwrap()
                            .send(sql_studio::db::Request::CheckWindow)
                    })
                    .await?
                    .await?;
                ensure!(
                    reply.error.is_none(),
                    "Windows sign-in parent: {:?}",
                    reply.error
                );
            }
            for stage in [
                "studio",
                "grid-view",
                "grid-view-es",
                "grid-reset",
                "assistant",
                "agent-menu",
                "sign-in",
                "agent-settings",
                "model-menu",
                "task-permission",
                "task-schema",
                "task-activity",
                "task-model-es",
                "chat-markdown",
                "chat-approval",
                "chat-run",
                "chat-result",
                "chat-result-es",
                "task-repair",
                "history",
                "history-es",
                "history-restored",
                "history-delete",
                "chat-thinking",
                "chat-live",
                "chat-locked",
                "git-panel",
                "object-menu",
                "scripts",
                "dest",
                "view-script",
                "filtered",
                "clear-filter",
                "columns",
                "close-columns",
                "json",
                "dark",
                "json-dark",
                "spanish",
                "menu",
                "about",
                "sql",
                "entra",
                "azure",
                "diagnostic",
                "windows",
                "table",
                "view",
                "preview-after-edit",
                "editor",
                "result",
                "json-set",
                "plan-sample",
                "plan-view",
                "plan-view-es",
                "plan-index",
                "plan-explain",
                "plan-explain-es",
                "plan-closed",
                "plan-compare",
                "plan-compare-cleared",
                "query-history",
                "query-history-es",
                "query-history-open",
                "completion",
                "completion-columns",
                "completion-tables",
                "completion-escape",
                "completion-run",
                "completion-ran",
                "palette",
                "palette-confirm",
                "palette-history",
                "snippet-picker",
                "snippet-insert",
                "snippet-tab",
                "snippet-completion",
                "snippet-completed",
                "snippet-save",
                "snippet-mine",
                "snippet-delete",
                "snippet-deleted",
                "explain-error-run",
                "explain-error",
                "explain-error-ready",
                "explain-error-closed",
                "chart-run",
                "chart-bar",
                "chart-pie-dark",
                "chart-line-es",
                "chart-closed",
                "schema-compare-empty",
                "schema-compare-result",
                "schema-compare-closed",
                "export-dialog",
                "export-run",
                "export-done",
                "activity-sample",
                "activity-monitor",
                "activity-blocking",
                "activity-kill",
                "activity-refused",
                "activity-open-sql",
                "parameters-dialog",
                "parameters-ran",
                "parameters-remembered",
                "parameters-cancelled",
                "parameters-export",
                "parameters-exported",
                "ask-ai-prompt",
                "ask-ai-diff",
                "ask-ai-accepted",
                "ask-ai-hidden",
                "ask-ai-rejected",
                "connection-menu",
                "database-menu",
                "delete-confirm",
                "empty",
                "analysis-scratch",
                "problems",
            ] {
                ui.spawn(move |s, ctx| scene(stage, s, ctx)).await??;
                idle().await?;
                ui.spawn(move |s, ctx| capture(s, ctx, stage))
                    .await?
                    .await??;
            }
            ui.spawn(|s, ctx| {
                // The sample takes over the scratch tab: leave it as it was.
                s.doc_mut().editor = sql_studio::editor::Editor::default();
                s.doc_mut().set_dirty(false);
                s.doc_mut().output = crate::studio::Output::Table;
                s.preferences.disabled_rules = Default::default();
                press(s, ctx, Cmd::Sample)
            })
            .await?;
            idle().await?;
            ui.spawn(|s, ctx| -> Result<()> {
                ensure!(s.conn().driver.is_some() && s.conn().demo());
                press(s, ctx, Cmd::Disconnect);
                press(s, ctx, Cmd::Confirm);
                press(s, ctx, Cmd::Session(0));
                ensure!(s.form.is_none() && s.conn().opening.is_none());
                s.handle_action(&Input::Press(Cmd::Session(0), 0., 0., false, 2), ctx);
                Ok(())
            })
            .await??;
            idle().await?;
            ui.spawn(|s, _| -> Result<()> {
                ensure!(s.conn().driver.is_some() && s.connections.len() == 1);
                Ok(())
            })
            .await??;
            if let Ok(server) = std::env::var("SQLSTUDIO_TEST_SERVER")
                && server.to_ascii_lowercase().starts_with("(localdb)\\")
            {
                let mut accounts = vec![(Auth::Windows, String::new(), String::new())];
                if let (Ok(user), Ok(password)) = (
                    std::env::var("SQLSTUDIO_TEST_LOCAL_USER"),
                    std::env::var("SQLSTUDIO_TEST_LOCAL_PASSWORD"),
                ) {
                    accounts.push((Auth::Sql, user, password));
                }
                for (method, user, password) in accounts {
                    let host = server.clone();
                    ui.spawn(move |s, ctx| {
                        press(s, ctx, Cmd::Connect);
                        press(s, ctx, Cmd::Auth(method));
                        s.handle_action(&Input::Text(host), ctx);
                        press(s, ctx, Cmd::Field(1));
                        s.handle_action(&Input::Text("master".into()), ctx);
                        if method == Auth::Sql {
                            press(s, ctx, Cmd::Field(2));
                            s.handle_action(&Input::Text(user), ctx);
                            press(s, ctx, Cmd::Field(3));
                            s.handle_action(&Input::Text(password), ctx);
                        }
                        press(s, ctx, Cmd::Trust);
                        press(s, ctx, Cmd::Submit);
                    })
                    .await?;
                    idle().await?;
                    ui.spawn(move |s, ctx| -> Result<()> {
                        ensure!(
                            s.form.is_none()
                                && s.conn().profile.auth == method
                                && s.conn().driver.is_some(),
                            "Error al conectar desde el formulario de {}",
                            method.label()
                        );
                        ensure!(
                            s.doc().grid().is_none(),
                            "No ejecutar SQL automáticamente en el servidor"
                        );
                        s.handle_action(&Input::Context(Cmd::Databases, 100., 185.), ctx);
                        ensure!(
                            crate::ui::items(s, Menu::Explorer)
                                .iter()
                                .any(|(label, _, _)| label == "New Database")
                        );
                        press(
                            s,
                            ctx,
                            Cmd::Tool(crate::workbench::Tool::Prompt(
                                crate::workbench::Dialog::Database,
                            )),
                        );
                        ensure!(s.desk.prompt.is_some());
                        press(s, ctx, Cmd::Dismiss);
                        execute(s, ctx);
                        Ok(())
                    })
                    .await??;
                    idle().await?;
                    ui.spawn(|s, ctx| -> Result<()> {
                        ensure!(
                            s.doc()
                                .grid()
                                .is_some_and(|g| g.rows[0][1].as_deref() == Some("master")),
                            "No se obtuvo la base de LocalDB"
                        );
                        let index = s
                            .conn()
                            .databases
                            .iter()
                            .position(|db| db == "tempdb")
                            .unwrap();
                        s.handle_action(&Input::Context(Cmd::Database(index), 104., 277.), ctx);
                        press(s, ctx, Cmd::NewHere);
                        Ok(())
                    })
                    .await??;
                    idle().await?;
                    ui.spawn(|s, _| -> Result<()> {
                        ensure!(
                            s.conn().database == "tempdb"
                                && s.conn().tabs.len() == 2
                                && s.doc().editor.text.is_empty()
                        );
                        Ok(())
                    })
                    .await??;
                    if method == Auth::Windows {
                        // The run gate and grid editing, on a table of this session only.
                        ui.spawn(|s, ctx| {
                            s.insert("CREATE TABLE #gate (Id int NOT NULL PRIMARY KEY, Name nvarchar(20) NULL);\nINSERT INTO #gate VALUES (1, N'one'), (2, N'two');");
                            execute(s, ctx);
                        })
                        .await?;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(s.doc().result.error.is_none(), "{:?}", s.doc().result.error);
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("DELETE FROM #gate;");
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.confirm == Some(Cmd::RunUnfiltered),
                                "A DELETE without WHERE ran without asking"
                            );
                            press(s, ctx, Cmd::Dismiss);
                            ensure!(s.gated().is_none() && !s.conn().busy);
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("SELECT Id, Name FROM #gate ORDER BY Id;");
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.doc().grid().is_some_and(|g| g.rows.len() == 2),
                                "The cancelled DELETE ran"
                            );
                            ensure!(s.doc().editable().is_some(), "#gate has a key");
                            press(s, ctx, Cmd::EditMode);
                            press(s, ctx, Cmd::Cell(0, 1));
                            s.handle_action(
                                &Input::Key(Keystroke {
                                    key: "f2".into(),
                                    ..Default::default()
                                }),
                                ctx,
                            );
                            s.handle_action(&Input::Text("uno".into()), ctx);
                            s.handle_action(
                                &Input::Key(Keystroke {
                                    key: "enter".into(),
                                    ..Default::default()
                                }),
                                ctx,
                            );
                            ensure!(s.doc().editing().is_some_and(|e| e.pending.count() == 1));
                            s.handle_action(
                                &Input::Key(Keystroke {
                                    key: "enter".into(),
                                    ctrl: true,
                                    shift: true,
                                    ..Default::default()
                                }),
                                ctx,
                            );
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.doc().editing().is_some_and(|e| e.applied == Some(1)),
                                "Apply failed: {:?}",
                                s.notice
                            );
                            press(s, ctx, Cmd::RefreshGrid);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.doc().editing().is_none()
                                    && s.doc()
                                        .grid()
                                        .is_some_and(|g| g.rows[0][1].as_deref() == Some("uno")),
                                "Refresh did not show the applied value"
                            );
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("");
                            Ok(())
                        })
                        .await??;
                    }
                    if method == Auth::Windows {
                        // Parameters through the run gate and the Production
                        // guard, on a table of this session only.
                        ui.spawn(|s, ctx| {
                            s.insert("CREATE TABLE #p (Id int NOT NULL PRIMARY KEY, Name nvarchar(40) NOT NULL);\nINSERT INTO #p VALUES (1, N'one'), (2, N'two'), (3, N'x''; DROP TABLE #p; --');");
                            execute(s, ctx);
                        })
                        .await?;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(s.doc().result.error.is_none(), "{:?}", s.doc().result.error);
                            press(s, ctx, Cmd::SelectAll);
                            s.insert(PARAMS_GATED);
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            use crate::studio::parameters::Act;
                            ensure!(s.params.dialog.is_some(), "No parameters dialog");
                            s.handle_action(&Input::Text(HOSTILE.into()), ctx);
                            press(s, ctx, Cmd::Parameters(Act::Run));
                            ensure!(s.conn().bound.is_some() && s.gate_pending());
                            // Ctrl+K waits while the run gate reads the script.
                            s.handle_action(&Input::Key(ctrl("k")), ctx);
                            ensure!(s.ask.is_none(), "Ask AI opened while the gate was pending");
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.confirm == Some(Cmd::RunUnfiltered),
                                "An UPDATE without WHERE ran without asking"
                            );
                            ensure!(s.conn().bound.is_some(), "The gated run lost its values");
                            // Cancel at the gate: the run and its values end.
                            press(s, ctx, Cmd::Dismiss);
                            ensure!(s.gated().is_none() && s.conn().bound.is_none());
                            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
                            // On Production the same run asks twice, gate first.
                            s.conn_mut().profile.environment =
                                sql_studio::profiles::Environment::Production;
                            ensure!(s.conn().production());
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            use crate::studio::parameters::Act;
                            let d = s.params.dialog.as_ref().ok_or_else(|| anyhow::anyhow!("No dialog"))?;
                            ensure!(d.rows[0].value.text == HOSTILE, "The value was not remembered");
                            press(s, ctx, Cmd::Parameters(Act::Run));
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(s.confirm == Some(Cmd::RunUnfiltered), "The gate did not ask first");
                            press(s, ctx, Cmd::Confirm);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.confirm == Some(Cmd::RunProduction),
                                "The guard did not ask after the gate"
                            );
                            ensure!(s.conn().bound.is_some(), "The guarded run lost its values");
                            ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
                            press(s, ctx, Cmd::Ask(crate::studio::ask::Act::Open));
                            ensure!(s.ask.is_none(), "Ask AI opened while the guard was pending");
                            press(s, ctx, Cmd::Confirm);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(s.doc().result.error.is_none(), "{:?}", s.doc().result.error);
                            // The value selected its own row: bound as data, never as SQL.
                            ensure!(
                                s.doc().grid().is_some_and(|g| g.rows
                                    == [[Some("3".to_string()), Some(HOSTILE.to_string())]]),
                                "{:?}",
                                s.doc().grid().map(|g| &g.rows)
                            );
                            ensure!(s.conn().bound.is_none());
                            // Refresh asks for the values again: none carry over.
                            press(s, ctx, Cmd::RefreshGrid);
                            ensure!(!s.conn().busy && s.conn().bound.is_none());
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(s.params.dialog.is_some(), "Refresh ran without asking");
                            press(s, ctx, Cmd::Ask(crate::studio::ask::Act::Open));
                            ensure!(s.ask.is_none(), "Ask AI opened over the parameters dialog");
                            s.handle_action(&Input::Key(plain("escape")), ctx);
                            ensure!(s.params.dialog.is_none() && !s.conn().busy);
                            s.conn_mut().profile.environment = sql_studio::profiles::Environment::None;
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("SELECT COUNT(*) FROM #p;");
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.doc().grid().is_some_and(|g| g.rows[0][0].as_deref() == Some("3")),
                                "{:?}",
                                s.doc().result.error
                            );
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("SELECT Id, Name FROM #p ORDER BY Id;");
                            execute(s, ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            use crate::studio::ask::Act;
                            ensure!(s.doc().editable().is_some(), "#p has a key");
                            press(s, ctx, Cmd::EditMode);
                            press(s, ctx, Cmd::Cell(0, 1));
                            s.handle_action(&Input::Key(plain("f2")), ctx);
                            ensure!(s.cell_editing());
                            // Ctrl+K never fires in the cell editor, which stays open.
                            s.handle_action(&Input::Key(ctrl("k")), ctx);
                            ensure!(s.ask.is_none(), "Ctrl+K opened Ask AI from the cell editor");
                            ensure!(s.cell_editing(), "Ctrl+K left the cell editor");
                            s.handle_action(&Input::Text("uno".into()), ctx);
                            // The menu's click keeps the value, as Enter would,
                            // and the change now waits to be applied.
                            press(s, ctx, Cmd::Ask(Act::Open));
                            ensure!(s.ask.is_none(), "Ask AI opened over unsent grid changes");
                            ensure!(s.doc().editing().is_some_and(|e| e.pending.count() == 1));
                            s.grid_focus = false;
                            s.handle_action(&Input::Key(ctrl("k")), ctx);
                            ensure!(s.ask.is_none(), "Ask AI opened over unsent grid changes");
                            press(s, ctx, Cmd::RevertAll);
                            press(s, ctx, Cmd::EditMode);
                            ensure!(s.doc().editing().is_none());
                            press(s, ctx, Cmd::SelectAll);
                            s.insert("");
                            Ok(())
                        })
                        .await??;
                    }
                    ui.spawn(|s, ctx| -> Result<()> {
                        press(s, ctx, Cmd::Tab(0));
                        press(s, ctx, Cmd::Disconnect);
                        press(s, ctx, Cmd::Confirm);
                        ensure!(
                            s.conn().driver.is_none() && s.doc().grid().is_some(),
                            "Se perdieron los resultados al desconectar"
                        );
                        Ok(())
                    })
                    .await??;
                    if method == Auth::Windows {
                        ui.spawn(|s, ctx| {
                            let index = s.current;
                            press(s, ctx, Cmd::Session(index));
                            s.handle_action(
                                &Input::Press(Cmd::Session(index), 0., 0., false, 2),
                                ctx,
                            );
                        })
                        .await?;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.connections.len() == 2
                                    && s.conn().driver.is_some()
                                    && s.conn().database == "master"
                            );
                            // Drop both workers, reload the isolated profile file and reconnect from scratch.
                            s.load_connections(ctx);
                            Ok(())
                        })
                        .await??;
                        idle().await?;
                        ui.spawn(|s, ctx| -> Result<()> {
                            ensure!(
                                s.connections.len() == 2
                                    && s.connections.iter().all(|c| c.driver.is_some())
                            );
                            ensure!(
                                s.conn().profile.auth == Auth::Windows
                                    && s.conn().database == "master"
                            );
                            ensure!(s.doc().grid().is_none());
                            press(s, ctx, Cmd::Remove);
                            press(s, ctx, Cmd::Confirm);
                            s.load_connections(ctx);
                            ensure!(s.connections.len() == 1 && s.conn().demo());
                            Ok(())
                        })
                        .await??;
                    }
                }
            }
            Ok(())
        },
        |_, result: Result<()>, ctx| {
            // The window exits with 0 either way: leave the reason beside the frames.
            let marker = Path::new("target/frames").join("check-ui.error.txt");
            let _ = match &result {
                Ok(()) => std::fs::remove_file(&marker),
                Err(e) => std::fs::create_dir_all("target/frames")
                    .and_then(|()| std::fs::write(&marker, format!("{e:#}"))),
            };
            ctx.terminate_app(TerminationMode::ForceTerminate, Some(result));
        },
    );
}

/// Screenshots for the documentation site, one language per run:
/// `cargo run --locked --features visual-test -- --check-ui --docs-screenshots es`.
///
/// Every scene is the real window: the SQLite sample, a LocalDB session that
/// only creates `#temp` tables, assistant replies simulated as in the UI test
/// above and a temporary Git repository. Profiles stay in the UI test's
/// sandbox. Frames go to `target/docs-frames/<language>/<scene>.png`.
mod docs {
    use super::{execute, press, sample_activity};
    use crate::studio::monitor::{Mon, View};
    use crate::{
        actions::Input,
        catalog::{Destination, Report},
        chat::{BlockId, Preview, Turn},
        palette::{Action as PaletteAction, Kind as PaletteKind},
        queries::Act,
        repository::{Operation, Outcome, Repo},
        studio::{Cmd, Ctx, Menu, Output, Studio},
        workbench::{AccountState, Dialog, Panel, Tool},
    };
    use anyhow::{Result, anyhow, bail, ensure};
    use futures::channel::oneshot;
    use sql_studio::db::{Activity, Auth, ChatMessage, ExportFormat, ExportTarget, Reply, Request};
    use sql_studio::editor::Editor;
    use sql_studio::history::{Change, new_id};
    use sql_studio::plan::Warning;
    use sql_studio::preferences::{Language, Theme, Translate};
    use sql_studio::profiles::Environment;
    use std::{
        collections::HashSet,
        path::{Path, PathBuf},
        process::{Command, Stdio},
        time::Duration,
    };
    use warpui::{
        TypedActionView, r#async::Timer, integration::save_captured_frame_as_png,
        keymap::Keystroke, platform::TerminationMode,
    };

    /// The language after `--docs-screenshots`, English by default.
    pub fn requested() -> Option<Language> {
        let args: Vec<String> = std::env::args().collect();
        let at = args.iter().position(|a| a == "--docs-screenshots")?;
        Some(match args.get(at + 1).map(String::as_str) {
            Some("es") => Language::Es,
            _ => Language::En,
        })
    }

    const LOCALDB: &str = "(localdb)\\MSSQLLocalDB";
    /// The databases of a fresh LocalDB instance. Screenshots never list others,
    /// so databases on the machine that takes them stay out of the pictures.
    const SYSTEM_DATABASES: [&str; 4] = ["master", "model", "msdb", "tempdb"];
    const ASK_TURN: u64 = 501;
    const AGENT_TURN: u64 = 502;

    /// The scenes in order. A name starting with `~` is a step without a picture.
    const SCENES: &[&str] = &[
        "~language",
        "~sample-ready",
        "overview",
        "overview-dark",
        "~light",
        "grid-sort-filter",
        "grid-summary",
        "~grid-reset",
        "sample-query",
        "json-view",
        "~results-tab",
        "chart-bar",
        "chart-options",
        "~chart-line-run",
        "chart-line",
        "~chart-close",
        "~sets-run",
        "results-sets",
        "find-bar",
        "replace-bar",
        "~close-find",
        "completion-tables",
        "~completion-accept",
        "completion-columns",
        "~completion-close",
        "palette",
        "palette-objects",
        "~palette-close",
        "~ask-ai-open",
        "ask-ai-prompt",
        "ask-ai-diff",
        "~ask-ai-close",
        "object-menu",
        "~script-create",
        "script-as",
        "~ai-tab",
        "ai-sign-in",
        "ai-ask",
        "ai-run-block",
        "ai-approval",
        "~ai-agent-read",
        "ai-agent-task",
        "ai-chat-history",
        "~ai-close",
        "connect-sql",
        "connect-entra",
        "~connect-localdb",
        "explorer-connections",
        "editor-batches",
        "~setup-run",
        "go-to-line",
        "~go-to-line-accept",
        "format-before",
        "format-after",
        "snippets-picker",
        "snippet-placeholders",
        "snippet-save",
        "~snippet-close",
        "error-go-to-line",
        "explain-error-messages",
        "explain-error",
        "~explain-error-close",
        "~parameters-open",
        "parameters-dialog",
        "parameters-result",
        "~parameters-checked",
        "plan-estimated",
        "~plan-run",
        "plan-actual",
        "plan-explain",
        "~plan-explain-close",
        "~compare-baseline",
        "plan-baseline",
        "~compare-run",
        "plan-compare",
        "~compare-close",
        "reports",
        "messages",
        "open-transaction",
        "transaction-dialog",
        "~rollback",
        "~analysis-script",
        "analysis-markers",
        "problems-panel",
        "no-where-confirm",
        "~no-where-cancel",
        "~edit-load",
        "grid-edit",
        "grid-pending-changes",
        "~conflict-setup",
        "~conflict-apply",
        "grid-edit-conflict",
        "~edit-cleanup",
        "~compare-setup",
        "schema-compare",
        "schema-compare-diff",
        "~compare-script",
        "schema-sync-script",
        "~compare-cleanup",
        "~compare-closed",
        "~export-setup",
        "export-dialog",
        "export-progress",
        "export-done",
        "~export-close",
        "~export-no-where",
        "~export-no-where-cancel",
        "environment-menu",
        "production-badge",
        "production-confirm",
        "~production-cancel",
        "~palette-guard",
        "~palette-guard-cancel",
        "~parameters-production",
        "~parameters-production-run",
        "~parameters-production-confirm",
        "~parameters-production-read",
        "~parameters-production-read-run",
        "~parameters-production-checked",
        "query-history",
        "~activity-open",
        "activity-monitor",
        "activity-blocking",
        "activity-kill-confirm",
        "activity-kill-production",
        "~activity-close",
        "~to-sample",
        "git-trust",
        "~git-trusted",
        "git-panel",
    ];

    const TRY_QUERY: &str = "SELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY City\nORDER BY Revenue DESC;";

    /// Daily revenue and its 7-day average, two series on one scale.
    const DAILY: [&str; 2] = [
        "-- Revenue by day, with a 7-day moving average\n",
        "-- Ingresos por día, con un promedio móvil de 7 días\n",
    ];
    const DAILY_SQL: &str = "SELECT OrderDate, ROUND(SUM(Total), 2) AS Revenue,\n       ROUND(AVG(SUM(Total)) OVER (ORDER BY OrderDate ROWS 6 PRECEDING), 2) AS \"7-day average\"\nFROM Sales\nGROUP BY OrderDate\nORDER BY OrderDate;";

    /// Fictitious development and test copies of a schema, in tempdb only.
    /// The pass drops both schemas once their scenes are taken.
    const COMPARE_DROP: &str = "USE tempdb;
GO
DROP VIEW IF EXISTS docs_dev.ActiveCustomers, docs_test.ActiveCustomers;
DROP PROCEDURE IF EXISTS docs_dev.AddOrder, docs_test.AddOrder;
DROP TABLE IF EXISTS docs_dev.Orders, docs_test.Orders, docs_dev.Products,
    docs_test.Legacy, docs_dev.Customers, docs_test.Customers;
DROP SCHEMA IF EXISTS docs_dev;
DROP SCHEMA IF EXISTS docs_test;
GO
";
    const COMPARE_SETUP: &str = "CREATE SCHEMA docs_dev;
GO
CREATE SCHEMA docs_test;
GO
CREATE TABLE docs_dev.Customers (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name nvarchar(100) NOT NULL, City nvarchar(40) NULL CONSTRAINT DF_Customers_City DEFAULT (N'Monterrey'),
    Email nvarchar(256) NULL);
CREATE TABLE docs_dev.Orders (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES docs_dev.Customers (Id),
    OrderDate date NOT NULL, Status varchar(12) NOT NULL,
    Total decimal(10, 2) NOT NULL CONSTRAINT CK_Orders_Total CHECK (Total >= 0));
CREATE INDEX IX_Orders_Customer ON docs_dev.Orders (CustomerId) INCLUDE (Total);
CREATE TABLE docs_dev.Products (Id int NOT NULL CONSTRAINT PK_Products PRIMARY KEY,
    Name nvarchar(80) NOT NULL, Price decimal(10, 2) NOT NULL);
GO
CREATE VIEW docs_dev.ActiveCustomers AS
SELECT c.Id, c.Name, c.City
FROM docs_dev.Customers AS c
WHERE EXISTS (SELECT 1 FROM docs_dev.Orders AS o
              WHERE o.CustomerId = c.Id AND o.Status <> 'Cancelled');
GO
CREATE PROCEDURE docs_dev.AddOrder @customer int, @total decimal(10, 2) AS
INSERT INTO docs_dev.Orders (CustomerId, OrderDate, Status, Total)
VALUES (@customer, CAST(GETDATE() AS date), 'New', @total);
GO
CREATE TABLE docs_test.Customers (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Customers PRIMARY KEY,
    Name nvarchar(200) NOT NULL, City nvarchar(40) NULL CONSTRAINT DF_Customers_City DEFAULT (N'Lima'),
    Phone varchar(20) NULL);
CREATE TABLE docs_test.Orders (Id int IDENTITY(1, 1) NOT NULL CONSTRAINT PK_Orders PRIMARY KEY,
    CustomerId int NOT NULL CONSTRAINT FK_Orders_Customers REFERENCES docs_test.Customers (Id),
    OrderDate date NOT NULL, Status varchar(12) NOT NULL, Total decimal(10, 2) NOT NULL);
CREATE TABLE docs_test.Legacy (Id int NOT NULL, Note nvarchar(100) NULL);
GO
CREATE VIEW docs_test.ActiveCustomers AS
SELECT c.Id, c.Name
FROM docs_test.Customers AS c;
GO
USE master;";
    const COMPARE: [&str; 2] = [
        "-- Development and test copies of a schema, in tempdb only\n",
        "-- Copias de desarrollo y de prueba de un esquema, solo en tempdb\n",
    ];

    const SETS: [&str; 2] = [
        "-- Orders by status, product and city\n",
        "-- Pedidos por estado, producto y ciudad\n",
    ];
    const SETS_SQL: &str = "SELECT Status, COUNT(*) AS Orders FROM Sales GROUP BY Status;\nSELECT Product, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales GROUP BY Product ORDER BY Revenue DESC;\nSELECT City, MAX(OrderDate) AS LastOrder FROM Sales GROUP BY City;";

    const FIND: [&str; 2] = ["-- Sales in Monterrey\n", "-- Ventas en Monterrey\n"];
    const FIND_SQL: &str = "SELECT Customer, Product, Total\nFROM Sales\nWHERE City = 'Monterrey'\nORDER BY Total DESC;\n\nSELECT COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nWHERE City = 'Monterrey';";

    const ASK: [&str; 2] = [
        "Which cities bring in the most revenue?",
        "¿Qué ciudades generan más ingresos?",
    ];
    const ASK_ANSWER: [&str; 2] = [
        "### Revenue by city\n\nGroup the rows of **Sales** by **City** and add up **Total**. The city with the most revenue comes first.\n\n```sql\nSELECT City, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY City\nORDER BY Revenue DESC\nLIMIT 5;\n```\n\n- `LIMIT 5` keeps the five cities with the most revenue.\n- Choose **Run** to review the query before it runs.",
        "### Ingresos por ciudad\n\nAgrupa las filas de **Sales** por **City** y suma **Total**. La ciudad con más ingresos aparece primero.\n\n```sql\nSELECT City, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY City\nORDER BY Revenue DESC\nLIMIT 5;\n```\n\n- `LIMIT 5` conserva las cinco ciudades con más ingresos.\n- Elige **Ejecutar** para revisar la consulta antes de ejecutarla.",
    ];

    const TASK: [&str; 2] = [
        "Who are our five best customers by revenue?",
        "¿Quiénes son nuestros cinco mejores clientes por ingresos?",
    ];
    const TASK_SQL: &str = "SELECT Customer, City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY Customer, City\nORDER BY Revenue DESC\nLIMIT 5;";
    const TASK_ANSWER: [&str; 2] = [
        "Your five best customers by revenue are in **Results**, highest first, with their city and number of orders.",
        "Tus cinco mejores clientes por ingresos están en **Resultados**, de mayor a menor, con su ciudad y su número de pedidos.",
    ];
    const SAVED_CHATS: [[&str; 3]; 2] = [
        [
            "Show daily revenue by city",
            "Explain the Sales view",
            "Compare monthly sales by product",
        ],
        [
            "Muestra los ingresos diarios por ciudad",
            "Explica la vista Sales",
            "Compara las ventas mensuales por producto",
        ],
    ];

    const SETUP: [&str; 2] = [
        "-- Sample data for this session only: temporary tables vanish when it ends\n",
        "-- Datos de ejemplo solo para esta sesión: las tablas temporales desaparecen al cerrarla\n",
    ];
    const SETUP_SQL: &str = "CREATE TABLE #Customers (Id int NOT NULL, Name nvarchar(60) NOT NULL,
    City nvarchar(40) NOT NULL, INDEX CX_Customers UNIQUE CLUSTERED (Id));
CREATE TABLE #Orders (Id int IDENTITY NOT NULL, CustomerId int NOT NULL,
    OrderDate date NOT NULL, Status varchar(12) NOT NULL,
    Total decimal(10, 2) NOT NULL, INDEX CX_Orders UNIQUE CLUSTERED (Id));
CREATE INDEX IX_Orders_OrderDate ON #Orders (OrderDate)
    INCLUDE (CustomerId, Status, Total);
GO
INSERT INTO #Customers (Id, Name, City)
VALUES (1, N'Ana Torres', N'Monterrey'), (2, N'Luis Herrera', N'Guadalajara'),
    (3, N'Sofía Vargas', N'Puebla'), (4, N'Diego Castro', N'Querétaro'),
    (5, N'Valeria Mendoza', N'Mexico City'), (6, N'Emilio Ramos', N'Mérida'),
    (7, N'Mariana Silva', N'Toluca'), (8, N'Daniel Cruz', N'León'),
    (9, N'Andrea Luna', N'Chihuahua'), (10, N'Raúl Flores', N'Tijuana');
GO
INSERT INTO #Orders (CustomerId, OrderDate, Status, Total)
SELECT 1 + value % 10, DATEADD(day, -(value % 365), '2026-12-18'),
    CASE WHEN value % 47 = 0 THEN 'Returned'
         WHEN value % 4 = 0 THEN 'Shipped' ELSE 'Delivered' END,
    10 + value % 990
FROM GENERATE_SERIES(1, 50000);
GO
SELECT COUNT(*) AS Customers FROM #Customers;
SELECT Status, COUNT(*) AS Orders FROM #Orders GROUP BY Status;";

    /// One batch without comments, so Format SQL lays it out.
    const MESSY: &str = "select c.Name,c.City,count(*) as Orders,sum(o.Total) as Revenue
from #Orders o join #Customers c on c.Id=o.CustomerId
   where o.Status='Shipped' and o.OrderDate>='2026-07-01'
group by c.Name,c.City having sum(o.Total)>100000 order by Revenue desc";

    /// SQL Server reports the unknown column on line 5.
    const MISTAKE: &str = "SELECT c.Name, c.City, SUM(o.Total) AS Revenue
FROM #Orders AS o
JOIN #Customers AS c ON c.Id = o.CustomerId
WHERE o.Status = 'Shipped'
GROUP BY c.Name, c.Cty
ORDER BY Revenue DESC;";

    /// A local variable hides the date from the optimizer, which guesses far
    /// too many rows, and comparing varchar with nvarchar converts the column.
    const PLAN_SQL: &str = "DECLARE @since date = '2026-12-01', @status nvarchar(12) = N'Returned';
SELECT c.Name, c.City, COUNT(*) AS Orders, SUM(o.Total) AS Revenue
FROM #Orders AS o
JOIN #Customers AS c ON c.Id = o.CustomerId
WHERE o.OrderDate >= @since AND o.Status = @status
GROUP BY c.Name, c.City
ORDER BY Revenue DESC;";

    /// The same report with a varchar status and the date known when it compiles.
    const PLAN_FIX: [&str; 2] = [
        "-- The same report: a varchar status and OPTION (RECOMPILE)\n",
        "-- El mismo informe: estado varchar y OPTION (RECOMPILE)\n",
    ];
    const PLAN_FIX_SQL: &str =
        "DECLARE @since date = '2026-12-01', @status varchar(12) = 'Returned';
SELECT c.Name, c.City, COUNT(*) AS Orders, SUM(o.Total) AS Revenue
FROM #Orders AS o
JOIN #Customers AS c ON c.Id = o.CustomerId
WHERE o.OrderDate >= @since AND o.Status = @status
GROUP BY c.Name, c.City
ORDER BY Revenue DESC
OPTION (RECOMPILE);";

    /// Eight lines per order, 400,000 in all, for Export all rows. Session only.
    const EXPORT_SETUP: &str = "CREATE TABLE #OrderLines (OrderId int NOT NULL, Line int NOT NULL,
    Product nvarchar(40) NOT NULL, Quantity int NOT NULL, Price decimal(10, 2) NOT NULL,
    PRIMARY KEY (OrderId, Line));
INSERT INTO #OrderLines (OrderId, Line, Product, Quantity, Price)
SELECT o.Id, l.value,
    CHOOSE(1 + (o.Id + l.value) % 6, N'Laptop', N'Monitor', N'Keyboard', N'Mouse', N'Headset', N'Webcam'),
    1 + (o.Id * l.value) % 5, 5 + (o.Id + 7 * l.value) % 400
FROM #Orders AS o CROSS JOIN GENERATE_SERIES(1, 8) AS l;";
    const EXPORT: [&str; 2] = [
        "-- Every order line of the year, for the auditors\n",
        "-- Todas las líneas de pedido del año, para los auditores\n",
    ];
    const EXPORT_SQL: &str = "SELECT l.OrderId, l.Line, c.Name AS Customer, c.City, o.OrderDate,
       l.Product, l.Quantity, l.Price, l.Quantity * l.Price AS Amount
FROM #OrderLines AS l
JOIN #Orders AS o ON o.Id = l.OrderId
JOIN #Customers AS c ON c.Id = o.CustomerId
ORDER BY l.OrderId, l.Line;";

    const ASK_EDIT: [&str; 2] = [
        "Add paging with parameters",
        "Añade paginación con parámetros",
    ];
    const ASK_EDIT_ANSWER: [&str; 2] = [
        "```sql\nSELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY City\nORDER BY Revenue DESC\nLIMIT @page_size OFFSET @offset;\n```\n\nAdded `LIMIT` and `OFFSET` with two parameters, so you can page through the cities.",
        "```sql\nSELECT City, COUNT(*) AS Orders, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY City\nORDER BY Revenue DESC\nLIMIT @page_size OFFSET @offset;\n```\n\nAñadí `LIMIT` y `OFFSET` con dos parámetros para recorrer las ciudades por páginas.",
    ];

    const PARAMS: [&str; 2] = [
        "-- Best customers for one order status since a date\n",
        "-- Mejores clientes para un estado de pedido desde una fecha\n",
    ];
    /// Variables the script never declares, for the parameters dialog.
    const PARAMS_SQL: &str =
        "SELECT TOP (@top) c.Name, c.City, COUNT(*) AS Orders, SUM(o.Total) AS Revenue
FROM #Orders AS o
JOIN #Customers AS c ON c.Id = o.CustomerId
WHERE o.Status = @status
  AND o.OrderDate >= @since
  AND (@city IS NULL OR c.City = @city)
GROUP BY c.Name, c.City
ORDER BY Revenue DESC;";

    const TRANSACTION: [&str; 2] = [
        "BEGIN TRANSACTION;\nUPDATE #Orders SET Status = 'Shipped'\nWHERE Status = 'Delivered' AND OrderDate >= '2026-12-15';\nPRINT CONCAT(@@ROWCOUNT, ' orders marked as shipped. Commit or roll back to finish.');",
        "BEGIN TRANSACTION;\nUPDATE #Orders SET Status = 'Shipped'\nWHERE Status = 'Delivered' AND OrderDate >= '2026-12-15';\nPRINT CONCAT(@@ROWCOUNT, ' pedidos marcados como enviados. Confirma o revierte.');",
    ];

    /// Every analysis rule fires once. Analyzed only: the scenes never run it.
    const ANALYSIS: [&str; 2] = [
        "-- Monthly clean-up script, as a colleague left it\n",
        "-- Script de limpieza mensual, tal como lo dejó un colega\n",
    ];
    const ANALYSIS_SQL: &str = "SELECT Name FROM Customers WHERE City = NULL;
SELECT Name FROM #Customers WITH (NOLOCK) WHERE Name LIKE '%ez';
SELECT COUNT(*) AS Orders FROM #Orders WHERE YEAR(OrderDate) = 2026;
UPDATE #Orders SET Status = 'Archived';
GO
CREATE VIEW dbo.LateOrders AS SELECT * FROM dbo.Orders WHERE Status = 'Late';
GO
SET ROWCOUNT 500;
DELETE FROM #Orders WHERE Status = 'Archived';";

    /// Two statements without WHERE. The scene cancels, so neither runs.
    const NO_WHERE: [&str; 2] = [
        "-- Reset the test data before the demo\n",
        "-- Restablecer los datos de prueba antes de la demostración\n",
    ];
    const NO_WHERE_SQL: &str = "UPDATE #Orders SET Status = 'Delivered';\nDELETE FROM #Customers;";

    const EDIT: [&str; 2] = [
        "-- Customers of this session\n",
        "-- Clientes de esta sesión\n",
    ];
    const EDIT_SQL: &str = "SELECT Id, Name, City\nFROM #Customers\nORDER BY Id;";

    /// Another script changes a row the grid edits, before Apply.
    const CONFLICT: [&str; 2] = [
        "-- Meanwhile, another script renames customer 3\n",
        "-- Mientras tanto, otro script cambia el nombre del cliente 3\n",
    ];
    const CONFLICT_SQL: &str = "UPDATE #Customers SET Name = N'Sofía Vargas Peña' WHERE Id = 3;";

    /// Scripts of the Git fixture, which run on the SQLite sample.
    const REPO_FILES: [(&str, [&str; 2], &str); 4] = [
        (
            "checks/pending-orders.sql",
            [
                "-- Orders that still wait for shipping\n",
                "-- Pedidos que aún esperan envío\n",
            ],
            "SELECT OrderID, Customer, OrderDate\nFROM Sales\nWHERE Status = 'Pending'\nORDER BY OrderDate;\n",
        ),
        (
            "reports/monthly-revenue.sql",
            ["-- Revenue by month\n", "-- Ingresos por mes\n"],
            "SELECT substr(OrderDate, 1, 7) AS Month, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY Month\nORDER BY Month;\n",
        ),
        (
            "reports/sales-by-status.sql",
            ["-- Orders by status\n", "-- Pedidos por estado\n"],
            "SELECT Status, COUNT(*) AS Orders\nFROM Sales\nGROUP BY Status;\n",
        ),
        (
            "reports/top-customers.sql",
            [
                "-- Best customers by revenue\n",
                "-- Mejores clientes por ingresos\n",
            ],
            "SELECT Customer, ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY Customer\nORDER BY Revenue DESC\nLIMIT 10;\n",
        ),
    ];
    const TOP_CUSTOMERS_EDIT: [&str; 2] = [
        "-- Best customers with city and orders\n",
        "-- Mejores clientes con ciudad y pedidos\n",
    ];
    const TOP_CUSTOMERS_SQL: &str = "SELECT Customer, City, COUNT(*) AS Orders,\n       ROUND(SUM(Total), 2) AS Revenue\nFROM Sales\nGROUP BY Customer, City\nORDER BY Revenue DESC\nLIMIT 10;\n";
    const NEW_FILE: (&str, [&str; 2], &str) = (
        "reports/products-by-city.sql",
        [
            "-- Products sold in each city\n",
            "-- Productos vendidos en cada ciudad\n",
        ],
        "SELECT City, Product, COUNT(*) AS Orders\nFROM Sales\nGROUP BY City, Product\nORDER BY City, Orders DESC;\n",
    );

    /// What a scene waits for before its frame is captured.
    enum Wait {
        Idle,
        Until(fn(&Studio) -> bool),
    }

    fn pick(language: Language, pair: [&'static str; 2]) -> &'static str {
        language.translator()(pair[0], pair[1])
    }

    fn key(s: &mut Studio, ctx: &mut Ctx<'_>, key: &str, ctrl: bool) {
        let keystroke = Keystroke {
            key: key.into(),
            ctrl,
            ..Default::default()
        };
        s.handle_action(&Input::Key(keystroke), ctx);
    }

    /// Typed characters. Like the keyboard, this never inserts a line break.
    fn typing(s: &mut Studio, ctx: &mut Ctx<'_>, text: &str) {
        s.handle_action(&Input::Text(text.into()), ctx);
    }

    /// Ctrl+Shift+P.
    fn palette(s: &mut Studio, ctx: &mut Ctx<'_>) {
        s.handle_action(&Input::Key(super::palette_key()), ctx);
    }

    /// Text from the clipboard, which may span lines.
    fn paste(s: &mut Studio, ctx: &mut Ctx<'_>, text: &str) {
        s.insert(text);
        ctx.notify();
    }

    /// A new query tab with `sql` pasted in.
    fn new_script(s: &mut Studio, ctx: &mut Ctx<'_>, sql: &str) {
        press(s, ctx, Cmd::New);
        paste(s, ctx, sql);
    }

    fn column(s: &Studio, name: &str) -> Result<usize> {
        s.doc()
            .grid()
            .and_then(|g| g.columns.iter().position(|c| c == name))
            .ok_or_else(|| anyhow!("Missing column {name}"))
    }

    /// The middle of an Object Explorer row, for a right-click there.
    fn tree_row(row: usize) -> f32 {
        crate::ui::TOP + 78. + row as f32 * crate::ui::TREE_ROW + 13.
    }

    fn question(text: &str) -> ChatMessage {
        ChatMessage {
            role: "user".into(),
            content: text.into(),
        }
    }

    /// The first SQL block of a reply.
    fn sql_block(s: &Studio, turn: u64) -> Result<BlockId> {
        (0..16)
            .map(|index| BlockId { turn, index })
            .find(|&id| matches!(s.doc().chat.code(id), Some((_, true))))
            .ok_or_else(|| anyhow!("No SQL block in turn {turn}"))
    }

    /// The transaction script comes back for the Production scenes, which run it.
    fn transaction_tab(s: &mut Studio, ctx: &mut Ctx<'_>) -> Result<()> {
        let tab = s
            .conn()
            .tabs
            .iter()
            .position(|d| d.editor.text.starts_with("BEGIN TRANSACTION"))
            .ok_or_else(|| anyhow!("No transaction script"))?;
        press(s, ctx, Cmd::Tab(tab));
        Ok(())
    }

    fn scene(
        stage: &str,
        language: Language,
        repo: Option<&Path>,
        s: &mut Studio,
        ctx: &mut Ctx<'_>,
    ) -> Result<Wait> {
        let t: Translate = language.translator();
        s.hover = Cmd::Nothing;
        match stage {
            "~language" => {
                press(s, ctx, Cmd::SetLanguage(language));
                press(s, ctx, Cmd::SetTheme(Theme::Light));
                // A driver that was just rebuilt can miss the first start. Open the sample again.
                if s.conn().driver.is_none() {
                    press(s, ctx, Cmd::Reconnect);
                    return Ok(Wait::Until(|s| {
                        s.conn().driver.is_some() && s.conn().opening.is_none() && !s.conn().busy
                    }));
                }
            }
            "~sample-ready" => {
                // The query the sample runs on its own at startup, never recorded in the history.
                if !s.doc().grid().is_some_and(|g| g.rows.len() == 60) {
                    s.run_script(false, ctx);
                }
            }
            "overview" => ensure!(
                s.doc().grid().is_some_and(|g| g.rows.len() == 60),
                "The sample query did not run: {:?} {:?} {}",
                s.doc().result.error,
                s.conn().driver.is_some(),
                s.doc().status.label(t, 0)
            ),
            "overview-dark" => press(s, ctx, Cmd::SetTheme(Theme::Dark)),
            "~light" => press(s, ctx, Cmd::SetTheme(Theme::Light)),
            "grid-sort-filter" => {
                let total = column(s, "Total")?;
                press(s, ctx, Cmd::Sort(total));
                press(s, ctx, Cmd::Sort(total));
                press(s, ctx, Cmd::GridFilter);
                typing(s, ctx, "mon");
                let shown = s.doc().visible();
                ensure!(shown > 1 && shown < 60, "{shown} rows");
            }
            "grid-summary" => {
                let total = column(s, "Total")?;
                press(s, ctx, Cmd::Cell(2, total));
                s.handle_action(&Input::Press(Cmd::Cell(8, total), 0., 0., true, 1), ctx);
                s.handle_action(&Input::Release, ctx);
                ensure!(s.doc().summary().is_some_and(|sum| sum.numbers == 7));
            }
            "~grid-reset" => {
                key(s, ctx, "escape", false);
                press(s, ctx, Cmd::Sort(column(s, "Total")?));
                ensure!(s.doc().filter_text().is_empty() && s.doc().row_at(0) == Some(0));
                s.grid_focus = false;
            }
            "sample-query" => {
                new_script(s, ctx, TRY_QUERY);
                execute(s, ctx);
            }
            "json-view" => {
                ensure!(
                    s.doc()
                        .grid()
                        .is_some_and(|g| g.columns == ["City", "Orders", "Revenue"]),
                    "The README query did not run"
                );
                press(s, ctx, Cmd::Json);
            }
            "~results-tab" => press(s, ctx, Cmd::Results),
            "chart-bar" => {
                ensure!(
                    s.doc()
                        .grid()
                        .is_some_and(|g| g.columns == ["City", "Orders", "Revenue"]),
                    "The README query is not the current result"
                );
                // Room for the chart under a short editor.
                s.split = 0.3;
                press(s, ctx, Cmd::Chart);
                press(s, ctx, Cmd::ChartY(column(s, "Revenue")?));
                press(s, ctx, Cmd::ChartY(column(s, "Orders")?));
                press(s, ctx, Cmd::Dismiss);
                let spec = s.doc().chart_spec().ok_or_else(|| anyhow!("No chart"))?;
                ensure!(spec.ys == [column(s, "Revenue")?] && spec.x == column(s, "City")?);
                press(s, ctx, Cmd::ChartPoint(0));
            }
            "chart-options" => {
                press(s, ctx, Cmd::OpenMenu(Menu::ChartKind));
                ensure!(s.menu == Some(Menu::ChartKind));
            }
            "~chart-line-run" => {
                press(s, ctx, Cmd::Dismiss);
                press(s, ctx, Cmd::Results);
                new_script(s, ctx, &format!("{}{DAILY_SQL}", pick(language, DAILY)));
                execute(s, ctx);
            }
            "chart-line" => {
                ensure!(
                    s.doc().grid().is_some_and(|g| g.rows.len() == 60),
                    "The daily revenue query failed: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::Chart);
                press(s, ctx, Cmd::ChartY(column(s, "7-day average")?));
                let data = s.doc().chart_data(t).ok_or_else(|| anyhow!("No chart"))?;
                ensure!(
                    data.series.len() == 2 && data.axis == sql_studio::chart::Axis::Date,
                    "{:?}",
                    s.doc().chart_spec()
                );
                key(s, ctx, "end", false);
                ensure!(s.doc().chart.selected == Some(59));
            }
            "~chart-close" => {
                press(s, ctx, Cmd::Results);
                press(s, ctx, Cmd::Close(s.conn().active));
                press(s, ctx, Cmd::Confirm);
                s.split = 0.45;
            }
            "~sets-run" => {
                new_script(s, ctx, &format!("{}{SETS_SQL}", pick(language, SETS)));
                execute(s, ctx);
            }
            "results-sets" => {
                ensure!(s.doc().result.sets.len() == 3, "Expected three result sets");
                press(s, ctx, Cmd::Set(1));
            }
            "find-bar" => {
                new_script(s, ctx, &format!("{}{FIND_SQL}", pick(language, FIND)));
                key(s, ctx, "home", true);
                press(s, ctx, Cmd::Find(false));
                typing(s, ctx, "Monterrey");
                ensure!(s.find.as_ref().is_some_and(|f| f.matches.len() == 3));
            }
            "replace-bar" => {
                press(s, ctx, Cmd::Find(true));
                typing(s, ctx, "Puebla");
                ensure!(s.find.as_ref().is_some_and(|f| f.replacing));
            }
            "~close-find" => press(s, ctx, Cmd::CloseFind),
            "completion-tables" => {
                new_script(s, ctx, "SELECT s.Customer, s.Product, s.Total\nFROM ");
                typing(s, ctx, "S");
                ensure!(
                    s.completion
                        .as_ref()
                        .is_some_and(|p| p.items.iter().any(|i| i.name == "Sales")),
                    "No table suggestions after FROM"
                );
            }
            "~completion-accept" => {
                let index = s
                    .completion
                    .as_ref()
                    .and_then(|p| p.items.iter().position(|i| i.name == "Sales"))
                    .ok_or_else(|| anyhow!("Sales is not suggested"))?;
                press(s, ctx, Cmd::Complete(index));
                paste(s, ctx, " AS s\nWHERE s");
                typing(s, ctx, ".");
            }
            "completion-columns" => {
                let text = &s.doc().editor.text;
                ensure!(text.contains("FROM Sales") && text.ends_with(" AS s\nWHERE s."));
                ensure!(
                    s.completion
                        .as_ref()
                        .is_some_and(|p| !p.waiting && p.items.iter().any(|i| i.name == "Customer")),
                    "No column suggestions after the alias"
                );
            }
            "~completion-close" => key(s, ctx, "escape", false),
            "palette" => {
                palette(s, ctx);
                let p = s.palette.as_ref().ok_or_else(|| anyhow!("No palette"))?;
                ensure!(p.items.first().is_some_and(|i| i.hint == "Ctrl+N"));
            }
            "palette-objects" => {
                typing(s, ctx, "sal");
                let p = s.palette.as_ref().ok_or_else(|| anyhow!("No palette"))?;
                // Spanish also lists File → Salir, which starts with the same letters.
                ensure!(p.items.iter().take(2).any(|i| i.label == "Sales"));
                for kind in [PaletteKind::Object, PaletteKind::Tab, PaletteKind::History] {
                    ensure!(p.items.iter().any(|i| i.kind == kind), "No {kind:?}");
                }
            }
            "~palette-close" => {
                key(s, ctx, "escape", false);
                ensure!(s.palette.is_none());
            }
            "~ask-ai-open" => {
                use crate::studio::ask::Act;
                new_script(s, ctx, TRY_QUERY);
                // Claude through its subscription client, signed in as in the AI scenes.
                press(s, ctx, Cmd::Tool(Tool::Agent(1)));
                s.desk.accounts[1].state = AccountState::Ready;
                press(s, ctx, Cmd::Tool(Tool::Model(1)));
                ensure!(s.model() == "sonnet");
                key(s, ctx, "a", true);
                key(s, ctx, "k", true);
                ensure!(s.ask.is_some(), "Ctrl+K opened nothing");
                typing(s, ctx, pick(language, ASK_EDIT));
                press(s, ctx, Cmd::Ask(Act::Schema));
                press(s, ctx, Cmd::Ask(Act::Request));
                // The schema waits for the Sales columns, read like autocompletion's.
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.conn().cached_columns("main", "Sales").is_some()
                }));
            }
            "ask-ai-prompt" => {
                let a = s.ask.as_ref().ok_or_else(|| anyhow!("No Ask AI prompt"))?;
                ensure!(a.schema && a.show && a.tables.len() == 1);
                ensure!(matches!(a.stage, crate::studio::ask::Stage::Compose));
            }
            "ask-ai-diff" => {
                use crate::studio::ask::Stage;
                key(s, ctx, "enter", false);
                let Some(Stage::Waiting { ticket, .. }) = s.ask.as_ref().map(|a| &a.stage) else {
                    bail!("Enter did not wait for a reply");
                };
                let ticket = *ticket;
                // A simulated reply, as the other assistant scenes use.
                s.ask_answered(
                    ticket,
                    Ok(sql_studio::db::Reply {
                        answer: Some(pick(language, ASK_EDIT_ANSWER).into()),
                        ..Default::default()
                    }),
                );
                ensure!(matches!(
                    s.ask.as_ref().map(|a| &a.stage),
                    Some(Stage::Review(r)) if r.displayable && r.added == 2
                ));
            }
            "~ask-ai-close" => {
                key(s, ctx, "enter", false);
                ensure!(s.ask.is_none() && s.doc().editor.text.contains("@page_size"));
                ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
            }
            "object-menu" => {
                let i = s
                    .conn()
                    .objects
                    .iter()
                    .position(|o| o.name == "Customers")
                    .ok_or_else(|| anyhow!("Missing sample table"))?;
                // Server, Databases, main and Tables come first. Click past the name.
                s.handle_action(&Input::Context(Cmd::Object(i), 230., tree_row(4)), ctx);
                ensure!(s.menu == Some(Menu::Object));
            }
            "~script-create" => {
                press(s, ctx, Cmd::OpenMenu(Menu::Scripts));
                press(s, ctx, Cmd::Script("create"));
                press(s, ctx, Cmd::Destination(Destination::Editor));
            }
            "script-as" => ensure!(
                s.doc().editor.text.to_uppercase().contains("CREATE TABLE"),
                "No CREATE TABLE script"
            ),
            "~ai-tab" => {
                press(s, ctx, Cmd::Tab(0));
                s.desk.width = 440.;
            }
            "ai-sign-in" => {
                press(s, ctx, Cmd::Tool(Tool::Toggle(Panel::Chat)));
                press(s, ctx, Cmd::Tool(Tool::Agent(1)));
                ensure!(s.desk.accounts[1].state == AccountState::SignedOut);
                press(s, ctx, Cmd::OpenMenu(Menu::Agent));
            }
            "ai-ask" => {
                press(s, ctx, Cmd::Dismiss);
                // Ollama runs locally and has no sign-in.
                press(s, ctx, Cmd::Tool(Tool::Agent(2)));
                press(s, ctx, Cmd::Tool(Tool::Mode(true)));
                press(s, ctx, Cmd::Tool(Tool::Clear));
                let mut turn = Turn::new(
                    ASK_TURN,
                    s.conn().database.clone(),
                    question(pick(language, ASK)),
                    pick(language, ASK_ANSWER).into(),
                    false,
                );
                turn.model = s.model().to_owned();
                let chat = &mut s.doc_mut().chat;
                chat.turns.push(turn);
                chat.layout.clear();
            }
            "ai-run-block" => {
                let block = sql_block(s, ASK_TURN)?;
                press(s, ctx, Cmd::Tool(Tool::RunBlock(block)));
                ensure!(s.confirm == Some(Cmd::Tool(Tool::RunBlock(block))));
            }
            "ai-approval" => {
                press(s, ctx, Cmd::Dismiss);
                press(s, ctx, Cmd::Tool(Tool::Agent(0)));
                s.desk.accounts[0].state = AccountState::Ready;
                press(s, ctx, Cmd::Tool(Tool::Mode(false)));
                s.doc_mut().chat.input = Editor::new(pick(language, TASK));
                press(s, ctx, Cmd::Tool(Tool::Send));
                ensure!(s.confirm == Some(Cmd::Tool(Tool::Task)));
                press(s, ctx, Cmd::Tool(Tool::TaskMode(true)));
                press(s, ctx, Cmd::Tool(Tool::SharePreview));
                ensure!(s.desk.approval.reads && s.desk.approval.share);
            }
            "~ai-agent-read" => {
                // The agent's read runs on the sample. Its grid replaces the tab's results.
                press(s, ctx, Cmd::Dismiss);
                s.doc_mut().chat.input = Editor::default();
                s.request(
                    Request::Query {
                        batches: vec![TASK_SQL.into()],
                    },
                    ctx,
                );
            }
            "ai-agent-task" => {
                let rows = s.doc().grid().map_or(0, |g| g.rows.len());
                ensure!(rows == 5, "The agent read returned {rows} rows");
                let preview = Preview::from_grid(s.doc().grid(), s.doc().result.elapsed);
                press(s, ctx, Cmd::Tool(Tool::Agent(1)));
                s.desk.accounts[1].state = AccountState::Ready;
                press(s, ctx, Cmd::Tool(Tool::Model(1)));
                ensure!(s.model() == "sonnet");
                press(s, ctx, Cmd::Tool(Tool::Mode(false)));
                let mut turn = Turn::new(
                    AGENT_TURN,
                    s.conn().database.clone(),
                    question(pick(language, TASK)),
                    format!("{}\n\n```sql\n{TASK_SQL}\n```", pick(language, TASK_ANSWER)),
                    false,
                );
                turn.model = "sonnet".into();
                turn.steps = [
                    ("catalog", "main"),
                    ("columns", "main.Sales"),
                    ("round", "1/12 · sonnet"),
                    ("validate", "SELECT Customer, City, COUNT(*) AS Orders"),
                    ("query", TASK_SQL),
                    ("rows", "5"),
                    ("round", "2/12 · sonnet"),
                ]
                .into_iter()
                .map(|(phase, text)| Activity {
                    phase: phase.into(),
                    text: Some(text.into()),
                    grid: None,
                })
                .collect();
                turn.results.push(preview);
                s.doc_mut().chat.turns.push(turn);
                press(s, ctx, Cmd::Tool(Tool::Trace(AGENT_TURN)));
                ensure!(s.doc().chat.turns[0].expanded);
                s.doc_mut().chat.scroll = 999;
            }
            "ai-chat-history" => {
                let scope = s.chat_scope();
                let current = s.doc_mut().chat.snapshot(scope);
                let titles = SAVED_CHATS[usize::from(language == Language::Es)];
                for ((minutes, provider), title) in
                    [(75, "claude-code"), (33, "codex"), (15, "ollama")]
                        .into_iter()
                        .zip(titles)
                {
                    let mut saved = current.clone();
                    saved.id = new_id();
                    saved.updated -= minutes * 60_000;
                    saved.turns[0].question = title.into();
                    saved.ask_only = minutes == 33;
                    saved.provider = provider.into();
                    s.record_change(Change::Save(saved), ctx);
                }
                s.record_change(Change::Save(current), ctx);
                press(s, ctx, Cmd::Tool(Tool::History));
                ensure!(s.desk.history.open && s.sessions().count() == 4);
            }
            "~ai-close" => {
                press(s, ctx, Cmd::Tool(Tool::History));
                press(s, ctx, Cmd::Tool(Tool::ClosePanel));
                s.desk.width = 348.;
            }
            "connect-sql" => {
                press(s, ctx, Cmd::Connect);
                press(s, ctx, Cmd::Auth(Auth::Sql));
                for (field, text) in [
                    (0, "sql-dev01"),
                    (1, "Sales"),
                    (2, "app_reader"),
                    (3, "not-a-real-password"),
                ] {
                    press(s, ctx, Cmd::Field(field));
                    typing(s, ctx, text);
                }
                press(s, ctx, Cmd::Environment(Environment::Development));
            }
            "connect-entra" => {
                press(s, ctx, Cmd::Auth(Auth::Azure));
                let form = s.form.as_mut().ok_or_else(|| anyhow!("No form"))?;
                form.fields[0] = Editor::new("sales-example.database.windows.net");
                form.fields[1] = Editor::new("Sales");
                form.fields[2] = Editor::default();
                form.focus = 1;
                press(s, ctx, Cmd::Environment(Environment::Production));
            }
            "~connect-localdb" => {
                press(s, ctx, Cmd::Dismiss);
                press(s, ctx, Cmd::Connect);
                press(s, ctx, Cmd::Auth(Auth::Windows));
                typing(s, ctx, LOCALDB);
                press(s, ctx, Cmd::Field(1));
                typing(s, ctx, "master");
                // LocalDB uses a self-signed certificate.
                press(s, ctx, Cmd::Trust);
                press(s, ctx, Cmd::Submit);
            }
            "explorer-connections" => ensure!(
                s.form.is_none()
                    && s.connections.len() == 2
                    && !s.conn().demo()
                    && s.conn().driver.is_some()
                    && s.conn().database == "master",
                "LocalDB did not connect: {:?}",
                s.form.as_ref().map(|f| f.error.clone())
            ),
            "editor-batches" => {
                s.split = 0.78;
                press(s, ctx, Cmd::SelectAll);
                paste(s, ctx, &format!("{}{SETUP_SQL}", pick(language, SETUP)));
                key(s, ctx, "home", true);
            }
            "~setup-run" => execute(s, ctx),
            "go-to-line" => {
                ensure!(
                    s.doc().result.error.is_none() && s.doc().result.sets.len() == 2,
                    "The setup script failed: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::Tool(Tool::Prompt(Dialog::GoToLine)));
                typing(s, ctx, "17");
            }
            "~go-to-line-accept" => {
                press(s, ctx, Cmd::Tool(Tool::Accept));
                ensure!(s.doc().editor.location().0 == 16);
                s.split = 0.45;
            }
            "format-before" => {
                // Room for every line of the formatted query.
                s.split = 0.55;
                new_script(s, ctx, MESSY);
            }
            "format-after" => {
                press(s, ctx, Cmd::FormatSql);
                return Ok(Wait::Until(|s| s.doc().editor.text != MESSY));
            }
            "snippets-picker" => {
                press(s, ctx, Cmd::New);
                key(s, ctx, "j", true);
                let p = s
                    .palette
                    .as_ref()
                    .ok_or_else(|| anyhow!("No snippet picker"))?;
                // The built-in T-SQL library on a SQL Server connection.
                ensure!(p.items.len() == sql_studio::snippets::BUILTIN.len());
            }
            "snippet-placeholders" => {
                typing(s, ctx, "upd");
                key(s, ctx, "enter", false);
                ensure!(s.doc().editor.selected() == "dbo.TableName");
                // Typing replaces the placeholder and Tab selects the next one.
                typing(s, ctx, "#Orders");
                key(s, ctx, "tab", false);
                ensure!(s.doc().editor.selected() == "ColumnName");
                ensure!(s.doc().editor.text.contains("UPDATE #Orders\n"));
                ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
            }
            "snippet-save" => {
                key(s, ctx, "a", true);
                press(s, ctx, Cmd::SaveSnippet);
                typing(
                    s,
                    ctx,
                    t("Mark orders as shipped", "Marcar pedidos como enviados"),
                );
                key(s, ctx, "tab", false);
                typing(s, ctx, "ship");
                ensure!(s.desk.prompt.is_some() && s.snippets.stops.is_none());
            }
            "~snippet-close" => press(s, ctx, Cmd::Dismiss),
            "error-go-to-line" => {
                s.split = 0.45;
                new_script(s, ctx, MISTAKE);
                execute(s, ctx);
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.error_target() == Some(4)
                }));
            }
            "explain-error-messages" => {
                let failure = s
                    .explainable()
                    .ok_or_else(|| anyhow!("No error to explain"))?;
                ensure!(failure.sql == MISTAKE && failure.error.contains("Cty"));
            }
            "explain-error" => {
                s.desk.width = 400.;
                press(s, ctx, Cmd::Tool(Tool::Agent(2)));
                let turns = s.doc().chat.turns.len();
                press(s, ctx, Cmd::Tool(Tool::ExplainError));
                let chat = &s.doc().chat;
                ensure!(s.desk.panel == Some(Panel::Chat) && s.desk.composing);
                ensure!(chat.failure.as_ref().is_some_and(|f| f.sql == MISTAKE));
                ensure!(
                    chat.input.text
                        == t(
                            "Explain this error and how to fix it",
                            "Explica este error y cómo corregirlo"
                        )
                );
                // Nothing is sent until the user presses Send.
                ensure!(!chat.active() && chat.turns.len() == turns);
            }
            "~explain-error-close" => {
                press(s, ctx, Cmd::Tool(Tool::DropError));
                ensure!(s.doc().chat.failure.is_none());
                s.doc_mut().chat.input = Editor::default();
                press(s, ctx, Cmd::Tool(Tool::ClosePanel));
                s.desk.width = 348.;
            }
            "~parameters-open" => {
                new_script(s, ctx, &format!("{}{PARAMS_SQL}", pick(language, PARAMS)));
                key(s, ctx, "home", true);
                execute(s, ctx);
                return Ok(Wait::Until(|s| s.params.dialog.is_some()));
            }
            "parameters-dialog" => {
                use crate::studio::parameters::Act;
                let d = s
                    .params
                    .dialog
                    .as_ref()
                    .ok_or_else(|| anyhow!("No parameters dialog"))?;
                let names: Vec<_> = d.rows.iter().map(|r| r.name.as_str()).collect();
                ensure!(names == ["@top", "@status", "@since", "@city"], "{names:?}");
                ensure!(d.rows[0].kind.text == "int" && d.rows[0].hint.as_deref() == Some("TOP"));
                // Nothing ran yet.
                ensure!(!s.conn().busy && s.conn().run.is_none());
                let field = |s: &mut Studio, ctx: &mut Ctx<'_>, row, part, text: &str| {
                    press(s, ctx, Cmd::Parameters(Act::Field(row, part)));
                    key(s, ctx, "a", true);
                    typing(s, ctx, text);
                };
                field(s, ctx, 0, 1, "5");
                field(s, ctx, 1, 0, "varchar(12)");
                field(s, ctx, 1, 1, "Shipped");
                press(s, ctx, Cmd::Parameters(Act::Types(2)));
                press(s, ctx, Cmd::Parameters(Act::Pick(5)));
                field(s, ctx, 2, 1, "2026-10-01");
                field(s, ctx, 3, 0, "nvarchar(40)");
                press(s, ctx, Cmd::Parameters(Act::Null(3)));
                press(s, ctx, Cmd::Parameters(Act::Field(2, 1)));
                key(s, ctx, "end", false);
                let d = s.params.dialog.as_ref().unwrap();
                ensure!(d.rows[2].kind.text == "date" && d.rows[3].null);
            }
            "parameters-result" => {
                press(s, ctx, Cmd::Parameters(crate::studio::parameters::Act::Run));
                // On LocalDB the run gate reads the script first.
                ensure!(s.params.dialog.is_none() && s.conn().bound.is_some());
                ensure!(s.conn().busy || s.gate_pending());
            }
            "~parameters-checked" => {
                ensure!(
                    s.doc().result.error.is_none()
                        && s.doc().grid().is_some_and(|g| g.rows.len() == 5),
                    "The parameterized run failed: {:?}",
                    s.doc().result.error
                );
            }
            "~parameters-production" => {
                ensure!(s.conn().production());
                new_script(
                    s,
                    ctx,
                    "UPDATE #Orders SET Status = @status WHERE Id = @id;\nSELECT Id, Status FROM #Orders WHERE Id = @id;",
                );
                execute(s, ctx);
                return Ok(Wait::Until(|s| s.params.dialog.is_some()));
            }
            "~parameters-production-run" => {
                use crate::studio::parameters::Act;
                for (row, part, text) in [
                    (0, 0, "varchar(12)"),
                    (0, 1, "Returned"),
                    (1, 0, "int"),
                    (1, 1, "7"),
                ] {
                    press(s, ctx, Cmd::Parameters(Act::Field(row, part)));
                    key(s, ctx, "a", true);
                    typing(s, ctx, text);
                }
                press(s, ctx, Cmd::Parameters(Act::Run));
                // The guard reads the SQL. A write still asks on Production.
                return Ok(Wait::Until(|s| s.confirm == Some(Cmd::RunProduction)));
            }
            "~parameters-production-confirm" => {
                ensure!(s.conn().bound.is_some(), "The guarded run lost its values");
                press(s, ctx, Cmd::Confirm);
            }
            "~parameters-production-read" => {
                let grid = s
                    .doc()
                    .grid()
                    .ok_or_else(|| anyhow!("No result: {:?}", s.doc().result.error))?;
                ensure!(
                    grid.rows == [[Some("7".to_string()), Some("Returned".to_string())]],
                    "{:?}",
                    grid.rows
                );
                ensure!(s.conn().bound.is_none());
                // A read with parameters runs on Production without asking.
                new_script(
                    s,
                    ctx,
                    "SELECT COUNT(*) AS Returned FROM #Orders WHERE Status = @status;",
                );
                execute(s, ctx);
                return Ok(Wait::Until(|s| s.params.dialog.is_some()));
            }
            "~parameters-production-read-run" => {
                use crate::studio::parameters::Act;
                press(s, ctx, Cmd::Parameters(Act::Field(0, 0)));
                key(s, ctx, "a", true);
                typing(s, ctx, "varchar(12)");
                press(s, ctx, Cmd::Parameters(Act::Field(0, 1)));
                typing(s, ctx, "Returned");
                press(s, ctx, Cmd::Parameters(Act::Run));
            }
            "~parameters-production-checked" => {
                ensure!(s.confirm.is_none(), "A read asked on Production");
                ensure!(
                    s.doc()
                        .grid()
                        .and_then(|g| g.rows[0][0].as_deref())
                        .and_then(|n| n.parse::<u32>().ok())
                        .is_some_and(|n| n >= 1),
                    "{:?}",
                    s.doc().result.error
                );
            }
            "plan-estimated" => {
                // F8 hides Object Explorer, so the Plan columns fit.
                press(s, ctx, Cmd::ToggleTree);
                ensure!(!s.show_tree);
                new_script(s, ctx, PLAN_SQL);
                press(s, ctx, Cmd::EstimatePlan);
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.doc().plan_view().is_some_and(|v| !v.rows.is_empty())
                }));
            }
            "~plan-run" => {
                press(s, ctx, Cmd::ActualPlan);
                ensure!(s.doc().actual_plan);
                execute(s, ctx);
            }
            "plan-actual" => {
                ensure!(
                    s.doc().result.error.is_none() && s.doc().result.plans.iter().any(|p| p.actual),
                    "No actual plan: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::Plan);
                let row = s
                    .doc()
                    .plan_view()
                    .and_then(|v| {
                        v.rows.iter().position(|r| {
                            r.warnings
                                .iter()
                                .any(|w| matches!(w, Warning::Misestimate { .. }))
                        })
                    })
                    .ok_or_else(|| anyhow!("The actual plan has no misestimate"))?;
                press(s, ctx, Cmd::PlanRow(row));
            }
            "plan-explain" => {
                s.desk.width = 400.;
                press(s, ctx, Cmd::Tool(Tool::Agent(2)));
                press(s, ctx, Cmd::Tool(Tool::ExplainPlan));
                ensure!(s.desk.panel == Some(Panel::Chat) && s.doc().chat.plan.is_some());
            }
            "~plan-explain-close" => {
                press(s, ctx, Cmd::Tool(Tool::DropPlan));
                s.doc_mut().chat.input = Editor::default();
                press(s, ctx, Cmd::Tool(Tool::ClosePanel));
                press(s, ctx, Cmd::ToggleTree);
                ensure!(s.show_tree);
                s.desk.width = 348.;
            }
            "~compare-baseline" => {
                // The query above again, now with I/O and time statistics too.
                press(s, ctx, Cmd::ToggleTree);
                press(s, ctx, Cmd::Statistics);
                ensure!(s.doc().statistics && s.doc().actual_plan);
                execute(s, ctx);
            }
            "plan-baseline" => {
                ensure!(
                    s.doc().result.error.is_none() && s.doc().result.plans.iter().any(|p| p.actual),
                    "No actual plan: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::Plan);
                press(s, ctx, Cmd::PlanPin);
                ensure!(
                    s.baseline
                        .as_ref()
                        .is_some_and(|b| b.actual && b.statistics.logical_reads.is_some()),
                    "The baseline has no statistics"
                );
            }
            "~compare-run" => {
                new_script(
                    s,
                    ctx,
                    &format!("{}{PLAN_FIX_SQL}", pick(language, PLAN_FIX)),
                );
                press(s, ctx, Cmd::ActualPlan);
                press(s, ctx, Cmd::Statistics);
                execute(s, ctx);
            }
            "plan-compare" => {
                use sql_studio::plan::compare::Change;
                ensure!(
                    s.doc().result.error.is_none() && s.doc().result.plans.iter().any(|p| p.actual),
                    "The fixed query failed: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::Plan);
                press(s, ctx, Cmd::PlanCompare);
                let c = s
                    .doc()
                    .plan_view()
                    .and_then(|v| v.compare.as_ref())
                    .ok_or_else(|| anyhow!("No comparison"))?;
                ensure!(
                    c.rows.iter().any(|r| r.change != Change::Same
                        || !r.added.is_empty()
                        || !r.removed.is_empty()),
                    "The plans did not differ"
                );
                ensure!(c.after.logical_reads.is_some() && !s.conn().busy);
            }
            "~compare-close" => {
                press(s, ctx, Cmd::PlanClearBaseline);
                press(s, ctx, Cmd::Close(s.conn().active));
                press(s, ctx, Cmd::Confirm);
                press(s, ctx, Cmd::ToggleTree);
                ensure!(s.show_tree && s.baseline.is_none());
            }
            "reports" => {
                press(s, ctx, Cmd::Folder(13));
                press(s, ctx, Cmd::Report(Report::Files));
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.doc().grid().is_some_and(|g| !g.rows.is_empty())
                }));
            }
            "messages" => {
                new_script(s, ctx, pick(language, TRANSACTION));
                // Back to the first column, so long lines start in view.
                key(s, ctx, "home", true);
                execute(s, ctx);
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.conn().transactions == 1
                }));
            }
            "open-transaction" => ensure!(matches!(s.doc().output, Output::Messages)),
            "transaction-dialog" => {
                press(s, ctx, Cmd::Transactions);
                ensure!(s.confirm == Some(Cmd::Transactions));
            }
            "~rollback" => {
                press(s, ctx, Cmd::Transaction(false));
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.conn().transactions == 0
                }));
            }
            "~analysis-script" => {
                // Room for every line of the script.
                s.split = 0.6;
                new_script(
                    s,
                    ctx,
                    &format!("{}{ANALYSIS_SQL}", pick(language, ANALYSIS)),
                );
                key(s, ctx, "home", true);
                s.analyze_now(ctx);
                return Ok(Wait::Until(|s| {
                    !s.analysis_busy()
                        && s.doc().problems.revision == s.doc().editor.revision()
                        && s.problems().len() == 8
                }));
            }
            "analysis-markers" => ensure!(
                s.problems()
                    .iter()
                    .any(|f| f.rule == "SQL001" && f.line == 4),
                "No marker for the UPDATE without WHERE"
            ),
            "problems-panel" => {
                press(s, ctx, Cmd::Problems);
                ensure!(matches!(s.doc().output, Output::Problems));
            }
            "no-where-confirm" => {
                s.split = 0.45;
                new_script(
                    s,
                    ctx,
                    &format!("{}{NO_WHERE_SQL}", pick(language, NO_WHERE)),
                );
                execute(s, ctx);
                return Ok(Wait::Until(|s| s.confirm == Some(Cmd::RunUnfiltered)));
            }
            "~no-where-cancel" => {
                press(s, ctx, Cmd::Dismiss);
                ensure!(s.gated().is_none() && !s.conn().busy && s.doc().grid().is_none());
                transaction_tab(s, ctx)?;
            }
            "~edit-load" => {
                // Room for every customer and a new row.
                s.split = 0.3;
                new_script(s, ctx, &format!("{}{EDIT_SQL}", pick(language, EDIT)));
                execute(s, ctx);
            }
            "grid-edit" => {
                ensure!(
                    s.doc().grid().is_some_and(|g| g.rows.len() == 10)
                        && s.doc().editable().is_some(),
                    "#Customers is not editable: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::EditMode);
                let edit = |s: &mut Studio, ctx: &mut Ctx<'_>, pos, col, text: &str| {
                    press(s, ctx, Cmd::Cell(pos, col));
                    key(s, ctx, "f2", false);
                    typing(s, ctx, text);
                    key(s, ctx, "enter", false);
                };
                edit(s, ctx, 0, 2, "San Pedro Garza García");
                edit(s, ctx, 2, 1, "Sofía Vargas Ruiz");
                press(s, ctx, Cmd::Cell(4, 0));
                press(s, ctx, Cmd::DeleteRow);
                press(s, ctx, Cmd::InsertRow);
                key(s, ctx, "f2", false);
                typing(s, ctx, "11");
                key(s, ctx, "enter", false);
                edit(s, ctx, 10, 1, "Paola Núñez");
                edit(s, ctx, 10, 2, "Oaxaca");
                // A cell editor open, as while typing.
                press(s, ctx, Cmd::Cell(3, 2));
                key(s, ctx, "f2", false);
                typing(s, ctx, "Querétaro, Qro.");
                ensure!(
                    s.doc()
                        .editing()
                        .is_some_and(|e| e.pending.count() == 4 && e.cell.is_some()),
                    "{:?}",
                    s.notice
                );
            }
            "grid-pending-changes" => {
                key(s, ctx, "escape", false);
                press(s, ctx, Cmd::ReviewChanges);
                ensure!(
                    s.doc()
                        .editing()
                        .is_some_and(|e| e.review && e.cell.is_none())
                );
            }
            "~conflict-setup" => {
                press(s, ctx, Cmd::ReviewChanges);
                new_script(
                    s,
                    ctx,
                    &format!("{}{CONFLICT_SQL}", pick(language, CONFLICT)),
                );
                execute(s, ctx);
            }
            "~conflict-apply" => {
                ensure!(s.doc().result.error.is_none() && s.doc().result.affected == 1);
                let tab = s
                    .conn()
                    .tabs
                    .iter()
                    .position(|d| d.edit.is_some())
                    .ok_or_else(|| anyhow!("The edited tab is gone"))?;
                press(s, ctx, Cmd::Tab(tab));
                press(s, ctx, Cmd::ApplyEdits);
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.doc().editing().is_some_and(|e| e.failed.is_some())
                }));
            }
            "grid-edit-conflict" => ensure!(
                s.doc()
                    .editing()
                    .and_then(|e| e.conflict)
                    .is_some_and(|c| c.row == 2 && c.affected == 0),
                "{:?}",
                s.notice
            ),
            "~edit-cleanup" => {
                press(s, ctx, Cmd::RevertAll);
                press(s, ctx, Cmd::EditMode);
                ensure!(s.doc().edit.is_none());
                transaction_tab(s, ctx)?;
                s.split = 0.45;
                ensure!(s.conn().transactions == 0 && !s.conn().busy);
            }
            "~compare-setup" => {
                new_script(
                    s,
                    ctx,
                    &format!("{}{COMPARE_DROP}{COMPARE_SETUP}", pick(language, COMPARE)),
                );
                execute(s, ctx);
            }
            "schema-compare" => {
                use crate::studio::compare::Act;
                ensure!(
                    s.doc().result.error.is_none() && s.conn().database == "master",
                    "The compare setup failed: {:?}",
                    s.doc().result.error
                );
                press(s, ctx, Cmd::OpenMenu(Menu::Connection));
                press(s, ctx, Cmd::Compare(Act::Open));
                let current = s.current;
                let tempdb = s
                    .conn()
                    .databases
                    .iter()
                    .position(|d| d == "tempdb")
                    .ok_or_else(|| anyhow!("No tempdb"))?;
                for (side, schema) in [(0, "docs_dev"), (1, "docs_test")] {
                    press(s, ctx, Cmd::Compare(Act::PickConnection(side, current)));
                    press(s, ctx, Cmd::Compare(Act::PickDatabase(side, tempdb)));
                    press(s, ctx, Cmd::Compare(Act::Schema(side)));
                    typing(s, ctx, schema);
                }
                press(s, ctx, Cmd::Compare(Act::Run));
                return Ok(Wait::Until(|s| {
                    s.compare.as_deref().is_some_and(|c| {
                        c.running.is_none() && (c.outcome.is_some() || c.error.is_some())
                    })
                }));
            }
            "schema-compare-diff" => {
                use crate::studio::compare::Act;
                let c = s.compare.as_deref().ok_or_else(|| anyhow!("No dialog"))?;
                ensure!(c.error.is_none(), "{:?}", c.error);
                let items = &c.outcome.as_ref().unwrap().comparison.items;
                ensure!(
                    c.outcome.as_ref().unwrap().comparison.counts() == [2, 1, 3, 0],
                    "{:?}",
                    c.outcome.as_ref().unwrap().comparison.counts()
                );
                let view = items
                    .iter()
                    .position(|d| d.name == "ActiveCustomers")
                    .ok_or_else(|| anyhow!("No view"))?;
                press(s, ctx, Cmd::Compare(Act::Select(view)));
            }
            "~compare-script" => {
                use crate::studio::compare::Act;
                let tabs = s.conn().tabs.len();
                press(s, ctx, Cmd::Compare(Act::Script));
                ensure!(s.compare.is_none() && s.conn().tabs.len() == tabs + 1);
                // Room for the header and the first statements.
                s.split = 0.78;
            }
            "schema-sync-script" => {
                let text = &s.doc().editor.text;
                ensure!(
                    text.starts_with(t(
                        "-- Schema sync script from SQL Studio. It has not been run.",
                        "-- Script de sincronización de esquemas de SQL Studio. No se ha ejecutado."
                    )) && text.contains("-- DROP TABLE [docs_test].[Legacy];"),
                    "{text}"
                );
                ensure!(!s.conn().busy && s.doc().result.sets.is_empty());
            }
            "~compare-cleanup" => {
                s.split = 0.45;
                new_script(s, ctx, &format!("{COMPARE_DROP}USE master;"));
                execute(s, ctx);
            }
            "~compare-closed" => {
                ensure!(
                    s.doc().result.error.is_none() && s.conn().database == "master",
                    "The compare cleanup failed: {:?}",
                    s.doc().result.error
                );
                // Close the tabs of the comparison: setup, script and cleanup.
                for _ in 0..3 {
                    press(s, ctx, Cmd::Close(s.conn().active));
                    press(s, ctx, Cmd::Confirm);
                }
                transaction_tab(s, ctx)?;
            }
            "~export-setup" => {
                // A new tab, so the transaction script keeps its messages. Not recorded.
                press(s, ctx, Cmd::New);
                s.request(
                    Request::Query {
                        batches: sql_studio::editor::batches(EXPORT_SETUP)
                            .map_err(|line| anyhow!("GO on line {line}"))?,
                    },
                    ctx,
                );
            }
            "export-dialog" => {
                ensure!(
                    s.doc().result.error.is_none() && s.doc().result.affected == 400_000,
                    "The export setup failed: {:?}",
                    s.doc().result.error
                );
                paste(s, ctx, &format!("{}{EXPORT_SQL}", pick(language, EXPORT)));
                key(s, ctx, "home", true);
                s.handle_action(
                    &Input::Key(Keystroke {
                        key: "e".into(),
                        ctrl: true,
                        shift: true,
                        ..Default::default()
                    }),
                    ctx,
                );
                press(s, ctx, Cmd::ExportFormat(ExportFormat::Xlsx));
                ensure!(s.confirm == Some(Cmd::ExportAll) && !s.conn().busy);
            }
            "export-progress" => {
                press(s, ctx, Cmd::Dismiss);
                let folder = repo
                    .and_then(Path::parent)
                    .ok_or_else(|| anyhow!("No export folder"))?;
                // What the save dialog's callback does with the chosen file.
                s.start_export(
                    ExportTarget {
                        path: folder
                            .join(t("OrderLines.xlsx", "LineasDePedido.xlsx"))
                            .to_string_lossy()
                            .into_owned(),
                        format: ExportFormat::Xlsx,
                    },
                    ctx,
                );
                // On SQL Server the run gate reads the script first: the export
                // waits with its run, then leaves with it.
                ensure!(
                    s.doc().export.is_some() || s.doc().exporting.is_some(),
                    "The export did not start: {:?}",
                    s.notice
                );
                return Ok(Wait::Until(|s| {
                    s.doc()
                        .exporting
                        .as_ref()
                        .is_some_and(|p| p.done || p.rows >= 60_000)
                }));
            }
            "export-done" => {
                return Ok(Wait::Until(|s| {
                    !s.conn().busy && s.doc().exporting.as_ref().is_some_and(|p| p.done)
                }));
            }
            "~export-close" => {
                let progress = s
                    .doc()
                    .exporting
                    .clone()
                    .ok_or_else(|| anyhow!("No export report"))?;
                ensure!(
                    progress.done && progress.rows == 400_000 && progress.files == 1,
                    "{progress:?}"
                );
                press(s, ctx, Cmd::Close(s.conn().active));
                press(s, ctx, Cmd::Confirm);
                ensure!(s.confirm.is_none() && s.doc().exporting.is_none());
            }
            "~export-no-where" => {
                // An export of a DELETE without WHERE waits for the run gate's question.
                new_script(s, ctx, "DELETE FROM #OrderLines;");
                let folder = repo
                    .and_then(Path::parent)
                    .ok_or_else(|| anyhow!("No export folder"))?;
                s.start_export(
                    ExportTarget {
                        path: folder.join("NoWhere.csv").to_string_lossy().into_owned(),
                        format: ExportFormat::Csv,
                    },
                    ctx,
                );
                return Ok(Wait::Until(|s| s.confirm == Some(Cmd::RunUnfiltered)));
            }
            "~export-no-where-cancel" => {
                ensure!(s.doc().export.is_some(), "the export waits with its run");
                press(s, ctx, Cmd::Dismiss);
                // Cancel drops the run and its export: nothing runs or stays armed.
                ensure!(s.gated().is_none() && s.doc().export.is_none());
                ensure!(!s.conn().busy && s.doc().exporting.is_none());
                let folder = repo
                    .and_then(Path::parent)
                    .ok_or_else(|| anyhow!("No export folder"))?;
                ensure!(!folder.join("NoWhere.csv").exists());
                press(s, ctx, Cmd::Close(s.conn().active));
                press(s, ctx, Cmd::Confirm);
                ensure!(s.confirm.is_none());
            }
            "environment-menu" => {
                // The sample comes first, then the LocalDB server. Click past its name.
                s.handle_action(&Input::Context(Cmd::Session(1), 285., tree_row(1)), ctx);
                press(s, ctx, Cmd::OpenMenu(Menu::Environment));
                ensure!(s.menu == Some(Menu::Environment) && !s.conn().demo());
            }
            "production-badge" => {
                press(s, ctx, Cmd::Environment(Environment::Production));
                ensure!(s.conn().production());
            }
            "production-confirm" => {
                execute(s, ctx);
                return Ok(Wait::Until(|s| s.confirm == Some(Cmd::RunProduction)));
            }
            "~production-cancel" => {
                press(s, ctx, Cmd::Dismiss);
                ensure!(s.conn().transactions == 0 && !s.conn().busy);
            }
            "~palette-guard" => {
                // Execute from the palette takes the same path as Query → Execute.
                palette(s, ctx);
                typing(s, ctx, t("Execute", "Ejecutar"));
                ensure!(
                    s.palette
                        .as_ref()
                        .and_then(|p| p.items.first())
                        .is_some_and(|i| i.action == PaletteAction::Press(Cmd::Run))
                );
                key(s, ctx, "enter", false);
                return Ok(Wait::Until(|s| s.confirm == Some(Cmd::RunProduction)));
            }
            "~palette-guard-cancel" => {
                press(s, ctx, Cmd::Dismiss);
                ensure!(s.conn().transactions == 0 && !s.conn().busy && s.palette.is_none());
            }
            "query-history" => {
                press(s, ctx, Cmd::Queries(Act::Toggle));
                ensure!(s.queries.open && s.queries.entries.len() >= 5);
            }
            "~activity-open" => {
                press(s, ctx, Cmd::Dismiss);
                press(s, ctx, Cmd::ToggleTree);
                press(s, ctx, Cmd::Monitor(Mon::Open));
                // Paused at once: the pictures never show the sessions of the
                // machine that takes them, only the fictitious ones below.
                press(s, ctx, Cmd::Monitor(Mon::Pause));
                let m = s
                    .doc()
                    .monitor
                    .as_ref()
                    .ok_or_else(|| anyhow!("No monitor"))?;
                ensure!(m.paused && !m.loading && m.snapshot.is_none());
            }
            "activity-monitor" => {
                let ticket = s
                    .doc()
                    .monitor
                    .as_ref()
                    .map(|m| m.ticket)
                    .ok_or_else(|| anyhow!("No monitor"))?;
                // The same path as a driver reply, with made-up sessions.
                s.monitor_loaded(
                    ticket,
                    View::Sessions,
                    Reply {
                        connected: true,
                        monitor: Some(sample_activity()),
                        ..Default::default()
                    },
                );
                press(s, ctx, Cmd::Monitor(Mon::Row(3)));
                let m = s.doc().monitor.as_ref().unwrap();
                ensure!(m.len() == 7 && m.session().is_some_and(|x| x.login == "sales_api"));
            }
            "activity-blocking" => {
                press(s, ctx, Cmd::Monitor(Mon::View(View::Blocking)));
                press(s, ctx, Cmd::Monitor(Mon::Row(0)));
                let m = s.doc().monitor.as_ref().unwrap();
                ensure!(m.session().is_some_and(|x| x.id == 61) && m.tree().len() == 4);
            }
            "activity-kill-confirm" => {
                press(s, ctx, Cmd::Monitor(Mon::Kill));
                ensure!(s.confirm == Some(Cmd::Monitor(Mon::Kill)) && !s.conn().busy);
            }
            "activity-kill-production" => {
                // Production asks once more. Nothing has been sent.
                press(s, ctx, Cmd::Confirm);
                ensure!(s.conn().production());
                ensure!(s.confirm == Some(Cmd::Monitor(Mon::KillProduction)) && !s.conn().busy);
            }
            "~activity-close" => {
                press(s, ctx, Cmd::Dismiss);
                ensure!(s.confirm.is_none() && !s.conn().busy);
                let tab = s
                    .conn()
                    .monitor_tab()
                    .ok_or_else(|| anyhow!("No monitor tab"))?;
                press(s, ctx, Cmd::Close(tab));
                press(s, ctx, Cmd::ToggleTree);
                ensure!(s.conn().monitor_tab().is_none() && s.show_tree);
            }
            "~to-sample" => {
                press(s, ctx, Cmd::Dismiss);
                press(s, ctx, Cmd::Session(0));
                press(s, ctx, Cmd::Tab(0));
                ensure!(s.conn().demo());
            }
            "git-trust" => {
                let dir = repo.ok_or_else(|| anyhow!("No Git fixture"))?;
                let Outcome::Review(review) =
                    Repo::run(dir.to_owned(), Operation::Open, &HashSet::new())?
                else {
                    bail!("The repository opened without a review");
                };
                ensure!(review.findings.iter().any(|f| f == "hooks/pre-commit"));
                // Wide enough for the notice on one line.
                s.desk.width = 420.;
                // As workbench::review_repo leaves the panel while Git waits.
                s.desk.panel = Some(Panel::Git);
                s.desk.notice = t(
                    "Waiting for your decision about this repository.",
                    "Esperando tu decisión sobre este repositorio.",
                )
                .into();
                s.desk.review = Some(review);
                s.confirm = Some(Cmd::Tool(Tool::TrustRepo));
            }
            "~git-trusted" => {
                press(s, ctx, Cmd::Confirm);
                return Ok(Wait::Until(|s| !s.desk.git_busy && s.desk.repo.is_some()));
            }
            "git-panel" => {
                let index = s
                    .desk
                    .repo
                    .as_ref()
                    .and_then(|r| {
                        r.files
                            .iter()
                            .position(|(name, _)| name.ends_with("top-customers.sql"))
                    })
                    .ok_or_else(|| anyhow!("The repository lists no scripts"))?;
                press(s, ctx, Cmd::Tool(Tool::OpenSql(index)));
            }
            _ => bail!("Unknown scene {stage}"),
        }
        Ok(Wait::Idle)
    }

    fn git(dir: &Path, args: &[&str]) -> Result<()> {
        let mut command = Command::new("git");
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        let output = command
            .arg("-C")
            .arg(dir)
            .args([
                "-c",
                "user.name=Fixture",
                "-c",
                "user.email=fixture@example.invalid",
                "-c",
                "init.defaultBranch=main",
            ])
            .args(args)
            .env("GIT_TERMINAL_PROMPT", "0")
            .stdin(Stdio::null())
            .output()?;
        ensure!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(())
    }

    /// A checkout as a colleague might share it: committed scripts, a local
    /// edit, a new file and a hook, which SQL Studio names before Git runs.
    fn fixture(parent: &Path, language: Language) -> Result<PathBuf> {
        let dir = parent.join("sales-scripts");
        std::fs::create_dir_all(&dir)?;
        git(&dir, &["init", "--quiet"])?;
        let write = |name: &str, text: String| -> Result<()> {
            let path = dir.join(name);
            std::fs::create_dir_all(path.parent().unwrap_or(&dir))?;
            std::fs::write(path, text)?;
            Ok(())
        };
        for (name, comment, sql) in REPO_FILES {
            write(name, format!("{}{sql}", pick(language, comment)))?;
        }
        git(&dir, &["add", "--all"])?;
        git(&dir, &["commit", "--quiet", "-m", "Add sales scripts"])?;
        write(
            "reports/top-customers.sql",
            format!("{}{TOP_CUSTOMERS_SQL}", pick(language, TOP_CUSTOMERS_EDIT)),
        )?;
        let (name, comment, sql) = NEW_FILE;
        write(name, format!("{}{sql}", pick(language, comment)))?;
        write(".git/hooks/pre-commit", "#!/bin/sh\nexit 0\n".into())?;
        Ok(dir)
    }

    fn shoot(view: &Studio, ctx: &mut Ctx<'_>, path: PathBuf) -> oneshot::Receiver<Result<()>> {
        let (done, result) = oneshot::channel();
        if let Some(window) = ctx.windows().platform_window(view.window) {
            window
                .as_ctx()
                .request_frame_capture(Box::new(move |frame| {
                    let _ = done.send(save_captured_frame_as_png(&frame, &path));
                }));
            ctx.notify();
        }
        result
    }

    pub fn start(language: Language, ctx: &mut Ctx<'_>) {
        let spawner = ctx.spawner();
        let folder = match language {
            Language::En => "en",
            Language::Es => "es",
        };
        ctx.spawn(
            async move {
                let ui = &spawner;
                let until = move |ready: fn(&Studio) -> bool| async move {
                    for _ in 0..300 {
                        Timer::after(Duration::from_millis(100)).await;
                        if ui.spawn(move |s, _| ready(s)).await? {
                            return Ok(());
                        }
                    }
                    bail!("A scene took more than 30 s")
                };
                let idle = |s: &Studio| {
                    s.pending.is_none()
                        && !s.updating_vault
                        && !s.gate_pending()
                        && !s.analysis_busy()
                        && !s.params.checking()
                        && s.connections.iter().all(|c| c.opening.is_none() && !c.busy)
                };
                ensure!(
                    std::env::var("SQLSTUDIO_TEST_SERVER")
                        .is_ok_and(|v| v.eq_ignore_ascii_case(LOCALDB)),
                    "Set SQLSTUDIO_TEST_SERVER to {LOCALDB}"
                );
                let temp = tempfile::tempdir()?;
                let repo = fixture(temp.path(), language)?;
                until(idle).await?;
                for &stage in SCENES {
                    let at = repo.clone();
                    let wait = ui
                        .spawn(move |s, ctx| scene(stage, language, Some(at.as_path()), s, ctx))
                        .await?
                        .map_err(|e| anyhow!("{stage}: {e}"))?;
                    match wait {
                        Wait::Idle => until(idle).await?,
                        Wait::Until(ready) => until(ready).await?,
                    }
                    ui.spawn(|s, _| {
                        for c in &mut s.connections {
                            if !c.demo() {
                                c.databases
                                    .retain(|d| SYSTEM_DATABASES.contains(&d.as_str()));
                            }
                        }
                        // Wherever the pointer rests, nothing looks hovered.
                        s.hover = Cmd::Nothing;
                    })
                    .await?;
                    if stage.starts_with('~') {
                        continue;
                    }
                    let path = Path::new("target/docs-frames")
                        .join(folder)
                        .join(format!("{stage}.png"));
                    // The pointer of the machine that takes the pictures never shows in them.
                    ui.spawn(move |s, ctx| {
                        s.hover = Cmd::Nothing;
                        shoot(s, ctx, path)
                    })
                    .await?
                    .await??;
                }
                drop(temp);
                Ok(())
            },
            move |_, result: Result<()>, ctx| {
                // A windowed app exits with 0 either way: leave the reason for the script.
                let marker = Path::new("target/docs-frames").join(format!("{folder}.error.txt"));
                let _ = match &result {
                    Ok(()) => std::fs::remove_file(&marker),
                    Err(e) => std::fs::create_dir_all("target/docs-frames")
                        .and_then(|()| std::fs::write(&marker, format!("{e:#}"))),
                };
                ctx.terminate_app(TerminationMode::ForceTerminate, Some(result));
            },
        );
    }
}
