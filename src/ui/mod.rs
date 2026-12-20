mod analysis;
mod chart;
mod chrome;
mod compare;
mod completion;
mod edit;
mod export;
mod palette;
// Plan → Compare with baseline. Compare schemas lives in `compare`.
mod plan_compare;
pub(crate) use edit::cell_cols;
use palette::*;
use sql_studio::preferences::{Language, Theme, Translate};
mod ask;
mod explorer;
mod find;
mod guard;
mod history;
mod monitor;
mod parameters;
mod picker;
mod popup;
mod query;
mod results;
mod side;
use crate::catalog::Report;
use crate::workbench::{Dialog, Panel, Tool};
pub(crate) use chrome::menus;
pub(crate) use compare::compare_layout;
pub(crate) use explorer::tree_len;
pub(crate) use find::find_bar;
pub(crate) use popup::items;
mod transcript;
pub(crate) use transcript::{Transcript, approval_scroll, chat_lines};

use crate::{
    Fonts,
    actions::Input,
    studio::{Cmd, Menu, Studio},
};
use warpui::assets::asset_cache::AssetSource;
use warpui::color::ColorU;
use warpui::elements::{CacheOption, CornerRadius, Icon, Image, Point, Radius, Rect, Text};
use warpui::event::DispatchedEvent;
use warpui::fonts::{Properties, Weight};
use warpui::geometry::vector::{Vector2F, vec2f};
use warpui::platform::Cursor;
use warpui::{
    AfterLayoutContext, AppContext, ClipBounds, Element, Event, EventContext, LayoutContext,
    PaintContext, SizeConstraint, WindowId,
};

pub const CODE_SIZE: f32 = 16.;
pub const LINE: f32 = 23.;
pub const ROW: f32 = 27.;
pub const TREE_ROW: f32 = 26.;
pub const TOP: f32 = 83.;
pub const EDIT_Y: f32 = 128.;
pub const BOTTOM: f32 = 26.;
/// The filter and summary row between the result tabs and the grid.
pub const VIEW_BAR: f32 = 34.;
#[derive(Clone, Copy)]
pub struct Metrics {
    pub w: f32,
    pub h: f32,
    pub x: f32,
    pub end: f32,
    pub right: f32,
    pub split: f32,
    pub text_x: f32,
    pub lines: usize,
    pub cols: usize,
    pub rows: usize,
    pub tree_rows: usize,
    pub form_x: f32,
    pub form_w: f32,
    pub form_y: f32,
    pub form_h: f32,
    pub field_chars: usize,
    pub error_cols: usize,
    pub error_rows: usize,
}
impl Metrics {
    pub fn git_rows(&self) -> usize {
        ((self.end - TOP - 256.) / TREE_ROW).max(1.) as usize
    }
    pub fn history_rows(&self) -> usize {
        ((self.end - TOP - 174.) / 62.).max(1.) as usize
    }
    pub fn chat_rows(&self) -> usize {
        ((self.end - TOP - 296.) / 22.).max(1.) as usize
    }
    pub fn json_rows(&self) -> usize {
        ((self.end - self.split - 48.) / LINE).max(1.) as usize
    }
    /// Rows of the Plan view below its column titles.
    pub fn plan_rows(&self) -> usize {
        ((self.end - self.split - 48. - LINE) / LINE).max(1.) as usize
    }

    pub fn new(s: &Studio) -> Self {
        let (w, h) = s.size.get();
        let end = h - BOTTOM;
        let right = if s.desk.panel.is_some() {
            w - s.desk.width.clamp(308., (w - 445.).max(308.)).min(w)
        } else {
            w
        };
        let x = if s.show_tree && right >= 675. {
            s.tree_width.clamp(190., right - 460.)
        } else {
            0.
        };
        let avail = (end - EDIT_Y).max(0.);
        let split = if s.show_output && avail > 180. {
            EDIT_Y + (avail * s.split).clamp(58., avail - 116.).round()
        } else {
            end
        };
        let text_x = x + 65.;
        let lines = ((split - EDIT_Y - 7.) / LINE).max(1.) as usize;
        let cols = ((right - text_x - 20.) / s.fonts.advance).max(1.) as usize;
        let rows = ((end - split - 69. - VIEW_BAR) / ROW).max(1.) as usize;
        let tree_rows = ((end - TOP - 81.) / TREE_ROW).max(1.) as usize;
        let form_w = (w - 24.).min(510.);
        let form_h = (h - 18.).min(512.);
        let padding = if form_h < 443. { 210. } else { 78. };
        let field_chars = ((form_w - padding) / s.fonts.advance).max(1.) as usize;
        Self {
            w,
            right,
            h,
            x,
            end,
            split,
            text_x,
            lines,
            cols,
            rows,
            tree_rows,
            form_x: ((w - form_w) / 2.).round(),
            form_y: ((h - form_h) / 2.).round(),
            form_w,
            form_h,
            field_chars,
            error_cols: ((form_w - 64.) / s.fonts.advance).floor().max(1.) as usize,
            error_rows: ((form_h - 134.) / LINE).floor().max(1.) as usize,
        }
    }
}

#[derive(Clone, Copy)]
struct Area {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}
fn r(x: f32, y: f32, w: f32, h: f32) -> Area {
    Area { x, y, w, h }
}
impl Area {
    fn contains(self, p: Vector2F) -> bool {
        p.x() >= self.x && p.x() < self.x + self.w && p.y() >= self.y && p.y() < self.y + self.h
    }
}

struct Part {
    at: Vector2F,
    size: Vector2F,
    element: Box<dyn Element>,
}

pub struct Surface {
    window: WindowId,
    size: Option<Vector2F>,
    origin: Option<Point>,
    parts: Vec<Part>,
    hits: Vec<(Area, Cmd)>,
    overlay: Option<usize>,
    hover: Cmd,
}

struct Canvas<'a> {
    theme: Theme,
    surface: &'a mut Surface,
    fonts: Fonts,
    m: Metrics,
}

impl Canvas<'_> {
    fn part(&mut self, a: Area, element: Box<dyn Element>) {
        if a.w > 0. && a.h > 0. && a.x < self.m.w && a.y < self.m.h {
            self.surface.parts.push(Part {
                at: vec2f(a.x, a.y),
                size: vec2f(a.w, a.h),
                element,
            });
        }
    }
    fn rect(&mut self, a: Area, c: Tone) {
        self.round(a, c, 0.);
    }
    fn round(&mut self, a: Area, c: Tone, radius: f32) {
        self.part(
            a,
            Rect::new()
                .with_background_color(c.color(self.theme))
                .with_corner_radius(CornerRadius::with_all(Radius::Pixels(radius)))
                .finish(),
        );
    }
    fn app_icon(&mut self, x: f32, y: f32, size: f32) {
        let source = AssetSource::Bundled {
            path: crate::APP_ICON,
        };
        self.part(
            r(x, y, size, size),
            Image::new(source, CacheOption::BySize).finish(),
        );
    }
    fn icon(&mut self, x: f32, y: f32, name: &'static str, c: Tone, size: f32) {
        self.part(
            r(x, y, size, size),
            Icon::new(name, c.color(self.theme)).finish(),
        );
    }
    fn label(&mut self, x: f32, y: f32, w: f32, t: impl Into<String>, c: Tone) {
        self.text(r(x, y, w, 20.), t, c, 14., false);
    }
    fn text(&mut self, a: Area, t: impl Into<String>, c: Tone, size: f32, bold: bool) {
        let mut label = Text::new(
            t.into().replace(['\n', '\r', '\t'], " "),
            self.fonts.ui,
            size,
        )
        .soft_wrap(false)
        .with_color(c.color(self.theme));
        if bold {
            label = label.with_style(Properties::default().weight(Weight::Semibold));
        }
        self.part(a, label.finish());
    }
    fn mono(&mut self, x: f32, y: f32, w: f32, t: impl Into<String>, c: Tone) {
        self.part(
            r(x, y, w, LINE),
            Text::new(t.into(), self.fonts.mono, CODE_SIZE)
                .soft_wrap(false)
                .with_color(c.color(self.theme))
                .finish(),
        );
    }
    fn hit(&mut self, a: Area, cmd: Cmd) {
        self.surface.hits.push((a, cmd));
    }
    fn hot(&self, cmd: Cmd) -> bool {
        self.surface.hover == cmd && cmd != Cmd::Nothing
    }
    fn tool(&mut self, a: Area, icon: &'static str, title: &str, cmd: Cmd, c: Tone) {
        if self.hot(cmd) {
            self.round(a, PALE, 4.);
        }
        let left = if title.is_empty() {
            ((a.w - 16.) / 2.).floor()
        } else {
            8.
        };
        self.icon(a.x + left, a.y + (a.h - 16.) / 2., icon, c, 16.);
        if !title.is_empty() {
            self.label(
                a.x + 30.,
                a.y + (a.h - 18.) / 2.,
                a.w - 32.,
                title,
                if cmd == Cmd::Nothing { GRAY } else { INK },
            );
        }
        self.hit(a, cmd);
    }
}

impl Surface {
    pub fn new(window: WindowId) -> Self {
        Self {
            window,
            size: None,
            origin: None,
            parts: vec![],
            hits: vec![],
            overlay: None,
            hover: Cmd::Nothing,
        }
    }
    fn target(&self, p: Vector2F) -> Cmd {
        self.hits
            .iter()
            .rev()
            .find(|(area, _)| area.contains(p))
            .map_or(Cmd::Nothing, |(_, cmd)| *cmd)
    }
}

impl Element for Surface {
    fn layout(
        &mut self,
        constraint: SizeConstraint,
        ctx: &mut LayoutContext,
        app: &AppContext,
    ) -> Vector2F {
        let size = constraint.max;
        self.size = Some(size);
        self.parts.clear();
        self.hits.clear();
        self.overlay = None;
        if let Some(root) = app.root_view::<Studio>(self.window) {
            let studio = root.as_ref(app);
            studio.size.set((size.x(), size.y()));
            self.hover = studio.hover;
            let mut c = Canvas {
                surface: self,
                theme: studio.preferences.theme,
                fonts: studio.fonts,
                m: studio.metrics(),
            };
            c.rect(r(0., 0., size.x(), size.y()), SURFACE);
            c.chrome(studio);
            c.explorer(studio);
            let width = c.m.w;
            c.m.w = c.m.right;
            c.query(studio);
            c.results(studio);
            c.m.w = width;
            c.side(studio);
            let width = c.m.w;
            c.m.w = c.m.right;
            c.completion(studio);
            c.m.w = width;
            #[cfg(feature = "visual-test")]
            if studio.checking_ui && studio.desk.panel == Some(Panel::Chat) {
                assert_eq!(
                    c.surface.target(vec2f(width - 125., TOP + 17.)),
                    Cmd::Tool(Tool::History)
                );
                if !studio.desk.history.open
                    && !studio.doc().chat.active()
                    && studio
                        .desk
                        .accounts
                        .get(studio.doc().chat.agent)
                        .is_none_or(|a| a.state == crate::workbench::AccountState::Ready)
                {
                    assert_eq!(
                        c.surface.target(vec2f(width - 40., TOP + 62.)),
                        Cmd::OpenMenu(Menu::Model)
                    );
                }
                if studio.doc().chat.live.is_some() && studio.doc().chat.turns.is_empty() {
                    assert!(
                        !c.surface
                            .hits
                            .iter()
                            .any(|(_, cmd)| matches!(cmd, Cmd::Tool(Tool::RunBlock(_))))
                    );
                }
            }
            c.compare(studio);
            c.popup(studio);
        }
        for p in &mut self.parts {
            p.element.layout(
                SizeConstraint {
                    min: Vector2F::zero(),
                    max: p.size,
                },
                ctx,
                app,
            );
        }
        size
    }
    fn after_layout(&mut self, ctx: &mut AfterLayoutContext, app: &AppContext) {
        for p in &mut self.parts {
            p.element.after_layout(ctx, app);
        }
    }
    fn paint(&mut self, origin: Vector2F, ctx: &mut PaintContext, app: &AppContext) {
        self.origin = Some(Point::from_vec2f(origin, ctx.scene.z_index()));
        for (i, p) in self.parts.iter_mut().enumerate() {
            if self.overlay == Some(i) {
                ctx.scene.start_layer(ClipBounds::ActiveLayer);
            }
            p.element.paint(origin + p.at, ctx, app);
        }
        if self.overlay.is_some_and(|i| i < self.parts.len()) {
            ctx.scene.stop_layer();
        }
    }
    fn size(&self) -> Option<Vector2F> {
        self.size
    }
    fn origin(&self) -> Option<Point> {
        self.origin
    }
    fn dispatch_event(
        &mut self,
        e: &DispatchedEvent,
        ctx: &mut EventContext,
        _: &AppContext,
    ) -> bool {
        #[cfg(feature = "visual-test")]
        if crate::visual::ignores_input() {
            return false;
        }
        let input = match e.raw_event() {
            Event::MouseMoved { position, .. } => {
                let target = self.target(*position);
                let cursor = match target {
                    Cmd::Editor
                    | Cmd::Tool(Tool::Field(_) | Tool::Compose)
                    | Cmd::Field(_)
                    | Cmd::FindField(_)
                    | Cmd::GridFilter
                    | Cmd::PaletteQuery
                    | Cmd::Parameters(crate::studio::parameters::Act::Field(..))
                    | Cmd::Ask(crate::studio::ask::Act::Field) => Cursor::IBeam,
                    Cmd::Nothing | Cmd::Dismiss | Cmd::Cell(..) => Cursor::Arrow,
                    Cmd::PanelSplit | Cmd::SplitX => Cursor::ResizeLeftRight,
                    Cmd::SplitY => Cursor::ResizeUpDown,
                    _ => Cursor::PointingHand,
                };
                if let Some(p) = self.origin {
                    ctx.set_cursor(cursor, p.z_index());
                }
                let hover = if matches!(target, Cmd::Cell(..) | Cmd::Editor) {
                    Cmd::Nothing
                } else {
                    target
                };
                if hover == self.hover {
                    return false;
                }
                Input::Hover(hover)
            }
            Event::RightMouseDown { position, .. } => {
                Input::Context(self.target(*position), position.x(), position.y())
            }
            #[cfg(target_os = "macos")]
            Event::LeftMouseDown {
                position,
                modifiers,
                ..
            } if modifiers.ctrl => {
                Input::Context(self.target(*position), position.x(), position.y())
            }
            Event::LeftMouseDown {
                position,
                modifiers,
                click_count,
                ..
            } => {
                let cmd = self.target(*position);
                if cmd == Cmd::Nothing && position.y() < 35. {
                    return false;
                }
                Input::Press(
                    cmd,
                    position.x(),
                    position.y(),
                    modifiers.shift,
                    *click_count,
                )
            }
            Event::LeftMouseDragged { position, .. } => Input::Drag(position.x(), position.y()),
            Event::LeftMouseUp { .. } => Input::Release,
            Event::ScrollWheel {
                position,
                delta,
                modifiers,
                ..
            } => Input::Scroll(
                position.x(),
                position.y(),
                delta.x(),
                delta.y(),
                modifiers.shift,
            ),
            Event::KeyDown {
                keystroke: k,
                is_composing: false,
                ..
            } => {
                if !((k.ctrl || k.cmd) && !k.alt)
                    && !matches!(
                        k.key.as_str(),
                        "left"
                            | "right"
                            | "up"
                            | "down"
                            | "escape"
                            | "enter"
                            | "backspace"
                            | "delete"
                            | "home"
                            | "end"
                            | "tab"
                            | "f2"
                            | "f3"
                            | "f5"
                            | "f8"
                            | "insert"
                            | "pageup"
                            | "pagedown"
                    )
                {
                    return false;
                }
                Input::Key(k.clone())
            }
            Event::TypedCharacters { chars } if !chars.is_empty() => Input::Text(chars.clone()),
            _ => return false,
        };
        ctx.dispatch_typed_action(input);
        true
    }
}
