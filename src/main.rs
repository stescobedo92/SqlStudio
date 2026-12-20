#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]

mod actions;
mod catalog;
mod chat;
mod json_view;
mod palette;
mod queries;
mod repository;
mod studio;
mod suggest;
mod ui;
#[cfg(feature = "visual-test")]
mod visual;
mod workbench;

use anyhow::{Result, bail};
use std::borrow::Cow;
use studio::Studio;
use warpui::fonts::{Cache, FamilyId};
use warpui::geometry::vector::vec2f;
use warpui::platform::{
    AppBuilder, AppCallbacks, TerminationMode, WindowBounds,
    app::{ApproveTerminateResult, TerminationRequestSource},
};
use warpui::{AddWindowOptions, AppContext, AssetProvider, SingletonEntity};

const APP_ICON: &str = "sql-studio.png";
#[cfg(any(windows, target_os = "linux"))]
const APP_ID: &str = "com.stescobedo92.sqlstudio";

struct Icons;
impl AssetProvider for Icons {
    fn get(&self, path: &str) -> Result<Cow<'_, [u8]>> {
        macro_rules! icons {
            ($($name:literal),*) => {match path {
                APP_ICON => include_bytes!("../assets/app/sql-studio.png").as_slice(),
                $(concat!($name,".svg") => include_bytes!(concat!("../assets/icons/",$name,".svg")).as_slice(),)*
                _ => bail!("Icono desconocido"),
            }};
        }
        Ok(Cow::Borrowed(icons!(
            "braces",
            "branch",
            "sparkles",
            "filter",
            "activity",
            "chart-column",
            "check",
            "chevron-down",
            "chevron-left",
            "chevron-right",
            "circle-check",
            "clock",
            "copy",
            "database",
            "download",
            "file-code",
            "file-plus",
            "folder-open",
            "folder",
            "git-compare",
            "lock",
            "maximize",
            "minus",
            "panel-left",
            "panels-top-left",
            "play",
            "plug",
            "plus",
            "refresh-cw",
            "rows-3",
            "save",
            "server",
            "square",
            "table-2",
            "terminal",
            "unplug",
            "x",
            "pencil",
            "triangle-alert",
            "undo-2",
            "trash-2"
        )))
    }
}

#[derive(Clone, Copy)]
struct Fonts {
    ui: FamilyId,
    mono: FamilyId,
    advance: f32,
    prose_widths: &'static [f32; 256],
}
impl Fonts {
    fn load(ctx: &mut AppContext) -> Result<Self> {
        // A font error ends the app before it opens, so it reads the saved language here.
        let language = sql_studio::preferences::Preferences::saved().map(|p| p.language);
        Cache::handle(ctx).update(ctx, |cache, _| {
            let (mono, ui) = {
                let mut find = sql_studio::fonts::finder(cache, language)?;
                let mono = find(sql_studio::fonts::MONO)?;
                let ui = find(&[
                    "Segoe UI",
                    "Helvetica Neue",
                    "Noto Sans",
                    "Liberation Sans",
                    "Ubuntu",
                    "DejaVu Sans",
                    "Arial",
                ])
                .unwrap_or(mono);
                (mono, ui)
            };
            let font = cache.select_font(mono, Default::default());
            let advance = cache
                .glyph_for_char(font, '0', false)
                .and_then(|(id, _)| cache.glyph_advance(font, ui::CODE_SIZE, id).ok())
                .map_or(9., |v| v.x());
            static WIDTHS: std::sync::OnceLock<[f32; 256]> = std::sync::OnceLock::new();
            let prose_widths = WIDTHS.get_or_init(|| {
                let font = cache.select_font(ui, Default::default());
                std::array::from_fn(|i| {
                    if i < 32 {
                        return 0.;
                    }
                    cache
                        .glyph_for_char(font, i as u8 as char, false)
                        .and_then(|(id, _)| cache.glyph_advance(font, 14., id).ok())
                        .map_or(9., |v| v.x().max(2.))
                })
            });
            Ok(Self {
                mono,
                ui,
                advance,
                prose_widths,
            })
        })
    }
}

fn confirm_close(app: &mut AppContext) -> ApproveTerminateResult {
    let root = app
        .window_ids()
        .next()
        .and_then(|id| app.root_view::<Studio>(id));
    if root.as_ref().is_some_and(|r| r.as_ref(app).updating_vault) {
        return ApproveTerminateResult::Cancel;
    }
    if let Some(root) = root
        && root.as_ref(app).needs_confirmation()
    {
        root.update(app, |s, ctx| {
            s.confirm = Some(studio::Cmd::Exit);
            ctx.notify();
        });
        return ApproveTerminateResult::Cancel;
    }
    ApproveTerminateResult::Terminate
}

fn main() -> Result<()> {
    if std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--check-package")
    {
        return sql_studio::db::Bridge::check_package();
    }
    let callbacks = AppCallbacks {
        on_should_terminate_app: Some(Box::new(|source, app| match source {
            TerminationRequestSource::User => confirm_close(app),
            TerminationRequestSource::System => ApproveTerminateResult::Terminate,
        })),
        on_should_close_window: Some(Box::new(|_, app| confirm_close(app))),
        ..Default::default()
    };
    let mut app = AppBuilder::new(callbacks, Box::new(Icons), None);
    #[cfg(target_os = "windows")]
    {
        use warpui::platform::windows::AppBuilderExt;
        app.set_app_user_model_id(APP_ID.into());
    }
    #[cfg(target_os = "linux")]
    {
        use warpui::platform::linux::AppBuilderExt;
        app.set_window_class(APP_ID.into());
    }
    #[cfg(target_os = "macos")]
    {
        use warpui::platform::mac::AppExt;
        // Finder loads the bundle icon. Direct launches such as cargo run need one too.
        app.set_dev_icon(Cow::Borrowed(include_bytes!(
            "../assets/app/sql-studio.icns"
        )));
    }
    app.run(|ctx| {
        let fonts = match Fonts::load(ctx) {
            Ok(f) => f,
            Err(e) => return ctx.terminate_app(TerminationMode::Cancellable, Some(Err(e))),
        };
        ctx.add_window(
            AddWindowOptions {
                title: Some("SQL Studio".into()),
                window_bounds: WindowBounds::ExactSize(vec2f(1240., 790.)),
                ..Default::default()
            },
            |ctx| Studio::new(fonts, ctx),
        );
    })
}
