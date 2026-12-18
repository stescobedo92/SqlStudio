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

pub fn start(ctx: &mut Ctx<'_>) {
    let ui = ctx.spawner();
    ctx.spawn(
        async move {
            let idle = || async {
                for _ in 0..200 {
                    Timer::after(Duration::from_millis(100)).await;
                    if ui
                        .spawn(|s, _| s.pending.is_none() && !s.conn().busy)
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
                let reply = ui.spawn(|s,_| s.conn().driver.as_ref().unwrap().send(
                    sql_studio::db::Request::CheckWindow)).await?.await?;
                ensure!(reply.error.is_none(), "Windows sign-in parent: {:?}", reply.error);
            }
            for stage in [
                "studio", "dark", "spanish", "menu", "about", "sql", "entra", "azure", "diagnostic", "windows",
                "table", "view", "preview-after-edit", "editor", "result",
            ] {
                ui.spawn(move |s, ctx| -> Result<()> {
                    match stage {
                        "studio" => ensure!(
                            s.doc().grid().is_some_and(|g| g.rows.len() == 60),
                            "Fallo en la consulta inicial"
                        ),
                        "dark" => press(s, ctx, Cmd::SetTheme(Theme::Dark)),
                        "spanish" => {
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
                            press(s,ctx,Cmd::ShowError);
                        }
                        "windows" => {
                            press(s,ctx,Cmd::Dismiss);
                            press(s, ctx, Cmd::Auth(Auth::Windows));
                        }
                        "table" => {
                            press(s, ctx, Cmd::Dismiss);
                            press(s, ctx, Cmd::ToggleOutput);
                            ensure!(!s.show_output);
                            select_object(s, ctx, "Customers")?;
                        }
                        "view" => {
                            ensure!(s.show_output && !s.doc().messages);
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
                                &Input::Text(
                                    "SELECT 'México' AS Ciudad, 42 AS Valor; SELECT NULL;".into(),
                                ),
                                ctx,
                            );
                            execute(s, ctx);
                        }
                        _ => {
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
                    }
                    Ok(())
                })
                .await??;
                idle().await?;
                ui.spawn(move |s, ctx| capture(s, ctx, stage))
                    .await?
                    .await??;
            }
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
                                && s.conn().auth == method
                                && s.conn().driver.is_some(),
                            "Error al conectar desde el formulario de {}",
                            method.label()
                        );
                        ensure!(
                            s.doc().grid().is_none(),
                            "No ejecutar SQL automáticamente en el servidor"
                        );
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
                        press(s, ctx, Cmd::Disconnect);
                        press(s, ctx, Cmd::Confirm);
                        ensure!(
                            s.conn().driver.is_none() && s.doc().grid().is_some(),
                            "Se perdieron los resultados al desconectar"
                        );
                        Ok(())
                    })
                    .await??;
                }
            }
            Ok(())
        },
        |_, result: Result<()>, ctx| {
            ctx.terminate_app(TerminationMode::ForceTerminate, Some(result));
        },
    );
}
