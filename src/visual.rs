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
        "connection-menu" => {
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
        _ => unreachable!(),
    }
    Ok(())
}

pub fn start(ctx: &mut Ctx<'_>) {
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
                "query-history",
                "query-history-es",
                "query-history-open",
                "completion",
                "completion-columns",
                "completion-tables",
                "completion-escape",
                "completion-run",
                "completion-ran",
                "connection-menu",
                "database-menu",
                "delete-confirm",
                "empty",
            ] {
                ui.spawn(move |s, ctx| scene(stage, s, ctx)).await??;
                idle().await?;
                ui.spawn(move |s, ctx| capture(s, ctx, stage))
                    .await?
                    .await??;
            }
            ui.spawn(|s, ctx| press(s, ctx, Cmd::Sample)).await?;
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
                    ui.spawn(|s, ctx| -> Result<()> {
                        ensure!(
                            s.conn().database == "tempdb"
                                && s.conn().tabs.len() == 2
                                && s.doc().editor.text.is_empty()
                        );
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
            ctx.terminate_app(TerminationMode::ForceTerminate, Some(result));
        },
    );
}
