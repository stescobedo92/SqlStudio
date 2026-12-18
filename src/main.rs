use std::env::consts::{ARCH, OS};
use std::sync::{Arc, OnceLock};

use warpui::color::ColorU;
use warpui::elements::{
    Container, CornerRadius, Empty, Expanded, Flex, Hoverable, MainAxisAlignment, MainAxisSize,
    MouseStateHandle, ParentElement, Radius, Text,
};
use warpui::fonts::{Cache, FamilyId};
use warpui::geometry::vector::vec2f;
use warpui::keymap::{FixedBinding, macros::id};
use warpui::platform::{
    AppBuilder, AppCallbacks, Cursor, TerminationMode, WindowBounds, app::TerminationResult,
};
use warpui::rendering::{GPUBackend, GPUDeviceInfo};
use warpui::{
    AddWindowOptions, AppContext, Element, Entity, SingletonEntity, TypedActionView, View,
    ViewContext,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tab {
    Gpu,
    Api,
    System,
}

impl Tab {
    fn reading(self, gpu: Option<&GPUDeviceInfo>) -> (&'static str, String) {
        let missing = || "Sin información del adaptador".to_owned();
        match self {
            Self::Gpu => (
                "gpu.device_name",
                gpu.map_or_else(missing, |g| g.device_name.clone()),
            ),
            Self::Api => {
                let name = gpu.map_or_else(missing, |g| match g.backend {
                    GPUBackend::Gl => "OpenGL / OpenGL ES (Gl)".into(),
                    GPUBackend::Dx12 => "Direct3D 12 (Dx12)".into(),
                    GPUBackend::BrowserWebGpu => "WebGPU (BrowserWebGpu)".into(),
                    GPUBackend::Empty => missing(),
                    backend => backend.to_string(),
                });
                ("gpu.backend", name)
            }
            Self::System => (
                "(std::env::consts::OS, std::env::consts::ARCH)",
                format!("{OS} / {ARCH}"),
            ),
        }
    }
}

#[derive(Clone, Copy, Debug)]
enum Action {
    Select(Tab),
    Close,
}

// Los botones y los atajos de teclado envían las mismas acciones.
const CONTROLS: [(&str, &str, Action); 4] = [
    ("1", "1  GPU", Action::Select(Tab::Gpu)),
    ("2", "2  API gráfica", Action::Select(Tab::Api)),
    ("3", "3  Sistema", Action::Select(Tab::System)),
    ("escape", "Esc  Salir", Action::Close),
];

struct Panel {
    tab: Tab,
    gpu: Arc<OnceLock<GPUDeviceInfo>>,
    font: FamilyId,
    // WarpUI necesita conservar el estado del ratón entre fotogramas.
    buttons: [MouseStateHandle; CONTROLS.len()],
}

impl Entity for Panel {
    type Event = ();
}

impl TypedActionView for Panel {
    type Action = Action;

    fn handle_action(&mut self, action: &Action, ctx: &mut ViewContext<Self>) {
        match *action {
            Action::Select(tab) => {
                self.tab = tab;
                ctx.notify();
            }
            Action::Close => ctx.terminate_app(TerminationMode::Cancellable, None),
        }
    }
}

impl View for Panel {
    fn ui_name() -> &'static str {
        "Panel"
    }

    fn render(&self, _: &AppContext) -> Box<dyn Element> {
        let background = ColorU::from_u32(0x10151CFF);
        let accent = ColorU::from_u32(0x72E5C0FF);
        let muted = ColorU::from_u32(0xA6B5C8FF);
        let (expression, value) = self.tab.reading(self.gpu.get());

        let mut controls = Flex::row()
            .with_main_axis_size(MainAxisSize::Max)
            .with_spacing(8.);
        for ((_, label, action), state) in CONTROLS.into_iter().zip(&self.buttons) {
            if matches!(action, Action::Close) {
                controls.add_child(Expanded::new(1., Empty::new().finish()).finish());
            }
            let button = Hoverable::new(state.clone(), |mouse| {
                let (bg, fg) = match action {
                    Action::Select(tab) if tab == self.tab => (accent, background),
                    _ if mouse.is_hovered() => (ColorU::from_u32(0x39485BFF), ColorU::white()),
                    _ => (ColorU::from_u32(0x222C39FF), muted),
                };
                Container::new(Text::new(label, self.font, 14.).with_color(fg).finish())
                    .with_background_color(bg)
                    .with_horizontal_padding(10.)
                    .with_vertical_padding(8.)
                    .with_corner_radius(CornerRadius::with_all(Radius::Pixels(6.)))
                    .finish()
            })
            .with_cursor(Cursor::PointingHand)
            .on_click(move |ctx, _, _| ctx.dispatch_typed_action(action));
            controls.add_child(button.finish());
        }

        let reading = Flex::column()
            .with_spacing(6.)
            .with_child(
                Text::new(expression, self.font, 15.)
                    .with_color(muted)
                    .finish(),
            )
            .with_child(Text::new(value, self.font, 24.).finish());

        let content = Flex::column()
            .with_main_axis_size(MainAxisSize::Max)
            .with_main_axis_alignment(MainAxisAlignment::SpaceBetween)
            .with_child(
                Text::new(">_  Inspector gráfico  /  WarpUI", self.font, 15.)
                    .with_color(accent)
                    .finish(),
            )
            .with_child(reading.finish())
            .with_child(controls.finish());

        Container::new(content.finish())
            .with_uniform_padding(24.)
            .with_background_color(background)
            .finish()
    }
}

fn main() -> TerminationResult {
    AppBuilder::new(AppCallbacks::default(), Box::new(()), None).run(|ctx| {
        ctx.register_fixed_bindings(
            CONTROLS.map(|(key, _, action)| FixedBinding::new(key, action, id!(Panel::ui_name()))),
        );

        let font = Cache::handle(ctx).update(ctx, |cache, _| {
            cache
                .load_system_font("Consolas")
                .or_else(|_| cache.load_system_font("Menlo"))
                .or_else(|_| cache.load_system_font("DejaVu Sans Mono"))
                .or_else(|_| cache.load_system_font("Liberation Mono"))
        });
        let font = match font {
            Ok(font) => font,
            Err(error) => return ctx.terminate_app(TerminationMode::Cancellable, Some(Err(error))),
        };

        // El adaptador lo elige WarpUI al abrir la ventana.
        let gpu = Arc::new(OnceLock::new());
        let initial_gpu = Arc::clone(&gpu);
        let options = AddWindowOptions {
            title: Some("gpu-rs · WarpUI".into()),
            window_bounds: WindowBounds::ExactSize(vec2f(640., 264.)),
            on_gpu_driver_selected: Some(Box::new(move |info| {
                let _ = initial_gpu.set(info);
            })),
            ..Default::default()
        };
        ctx.add_window(options, |_| Panel {
            tab: Tab::Gpu,
            gpu,
            font,
            buttons: Default::default(),
        });
    })
}

#[cfg(test)]
mod tests;
