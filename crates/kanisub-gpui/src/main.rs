//! KaniSub drawn by nsh's GPUI backend. It exists to be compared with the
//! default host, not to be shipped.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::{rc::Rc, sync::Arc};

use gpui::{
    AnyElement, App, IntoElement, ObjectFit, ParentElement, RenderImage, Styled, StyledImage, Window, canvas, div, img,
};
use kanisub_ui::{
    bench,
    platform::media::{Layer, Screen},
};
use nsh_core::{JsonValue as Value, element::Root};
use nsh_platform_gpui::{AppOptions, AppSource, ComponentContext, Components, NativeComponent, run_app, set_ui_sets};

/// The video picture as a GPUI image, a new texture for each frame: GPUI has
/// no way to fill one again.
struct Picture {
    screen: &'static Screen,
    shown: Option<(Arc<RenderImage>, i64, Arc<Layer>)>,
}

impl NativeComponent for Picture {
    fn render(&mut self, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
        let frame = self.screen.newest()?;
        if self.shown.as_ref().is_none_or(|(_, stamp, over)| *stamp != frame.stamp || !Arc::ptr_eq(over, &frame.over)) {
            // GPUI takes blue first.
            let mut pixels = frame.flat().to_vec();
            for pixel in pixels.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let buffer = image::RgbaImage::from_raw(frame.width as u32, frame.height as u32, pixels)?;
            let image = Arc::new(RenderImage::new(vec![image::Frame::new(buffer)]));
            if let Some((old, ..)) = self.shown.replace((image, frame.stamp, frame.over.clone())) {
                cx.drop_image(old, Some(window));
            }
            bench::drew_picture(Screen::VIDEO, frame.time);
        }
        let (image, ..) = self.shown.as_ref()?;
        Some(div().size_full().child(img(image.clone()).size_full().object_fit(ObjectFit::Contain)).into_any_element())
    }

    fn takes_pointer(&self) -> bool {
        false
    }

    fn set_prop(&mut self, _: &str, _: Option<&Value>, _: &mut Window, _: &mut App) {}
}

/// Notes the frames the window draws while something is measured.
struct Probe(u32);

impl NativeComponent for Probe {
    fn render(&mut self, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        let rev = self.0;
        Some(canvas(|_, _, _| {}, move |_, (), _, _| bench::drew(rev)).size_full().into_any_element())
    }

    fn takes_pointer(&self) -> bool {
        false
    }

    fn set_prop(&mut self, name: &str, value: Option<&Value>, _: &mut Window, _: &mut App) {
        if name == "rev" {
            self.0 = value.and_then(Value::as_u64).unwrap_or(0) as u32;
        }
    }
}

fn components() -> Components {
    let components = Components::default();
    components.register(bench::PROBE, Rc::new(|_: ComponentContext| Box::new(Probe(0))));
    if std::env::var_os("KANISUB_PICTURE_AS_IMAGE").is_none() {
        let screen = Screen::provide(Screen::VIDEO);
        components.register(
            Screen::VIDEO,
            Rc::new(move |context: ComponentContext| {
                screen.on_new(move || context.redraw());
                Box::new(Picture { screen, shown: None })
            }),
        );
    }
    components
}

fn main() -> impl std::process::Termination {
    env_logger::init();
    set_ui_sets(vec![nsh_base::registry()]);
    let set = |name| std::env::var_os(name);
    // The root's names the folder of its data.
    let id = format!("{}.gpui", kanisub_ui::APP_ID);
    run_app(
        AppSource::Rust(Root::of::<kanisub_ui::App>().translations(kanisub_ui::translations()).app_id(&*id)),
        AppOptions {
            title: kanisub_ui::NAME.to_owned(),
            app_id: id,
            size: (1586, 862),
            components: components(),
            data_dir: set("KANISUB_DATA").map(Into::into),
            background: set("KANISUB_BACKGROUND").is_some(),
            ..AppOptions::default()
        },
    )
}
