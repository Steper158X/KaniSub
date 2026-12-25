//! Pixels drawn straight by Direct2D, those of the video and of the audio
//! display: a bitmap for each that keeps its memory, filled again for each
//! picture.

use std::{cell::RefCell, rc::Rc};

use kanisub_ui::{
    bench,
    platform::media::{Frame, Screen},
};
use nsh_core::JsonValue as Value;
use nsh_platform_windows::{
    ComponentContext, Components, NativeComponent,
    windows::Win32::Graphics::{
        Direct2D::{
            Common::{D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_PIXEL_FORMAT},
            D2D1_BITMAP_PROPERTIES1, D2D1_INTERPOLATION_MODE_LINEAR, ID2D1Bitmap1, ID2D1DeviceContext,
        },
        Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
    },
};

/// The device a bitmap is of, its width and its height.
type Kind = (usize, usize, usize);

struct Picture {
    screen: &'static Screen,
    /// The bitmap, what it can be filled with again, and what it shows.
    shown: RefCell<Option<(ID2D1Bitmap1, Kind, i64)>>,
}

impl Picture {
    /// Puts `frame` in the bitmap, making one when there is none yet or the
    /// graphics device was lost.
    fn fill(&self, dc: &ID2D1DeviceContext, frame: &Frame) -> nsh_platform_windows::windows::core::Result<()> {
        use nsh_platform_windows::windows::core::Interface;
        let mut shown = self.shown.borrow_mut();
        // SAFETY: Direct2D calls on the thread and the context nsh draws
        // with; `pixels` holds `height` rows of `pitch` bytes.
        unsafe {
            let kind = (dc.GetDevice()?.as_raw() as usize, frame.width, frame.height);
            let pitch = frame.width as u32 * 4;
            match &mut *shown {
                Some((bitmap, of, stamp)) if *of == kind => {
                    if *stamp != frame.stamp {
                        bitmap.CopyFromMemory(None, frame.pixels.as_ptr().cast(), pitch)?;
                        *stamp = frame.stamp;
                        bench::drew_picture(self.screen.name);
                    }
                }
                _ => {
                    let properties = D2D1_BITMAP_PROPERTIES1 {
                        pixelFormat: D2D1_PIXEL_FORMAT {
                            format: DXGI_FORMAT_R8G8B8A8_UNORM,
                            alphaMode: D2D1_ALPHA_MODE_IGNORE,
                        },
                        dpiX: 96.0,
                        dpiY: 96.0,
                        ..Default::default()
                    };
                    let size = D2D_SIZE_U { width: frame.width as u32, height: frame.height as u32 };
                    let bitmap =
                        dc.CreateBitmap(size, Some(frame.pixels.as_ptr().cast()), pitch, &raw const properties)?;
                    *shown = Some((bitmap, kind, frame.stamp));
                    bench::drew_picture(self.screen.name);
                }
            }
        }
        Ok(())
    }
}

impl NativeComponent for Picture {
    fn draw(&self, dc: &ID2D1DeviceContext, size: (f32, f32)) {
        let Some(frame) = self.screen.newest() else { return };
        if let Err(error) = self.fill(dc, &frame) {
            log::warn!("the picture could not be drawn: {error}");
            return;
        }
        if let Some((bitmap, ..)) = &*self.shown.borrow() {
            let whole = D2D_RECT_F { left: 0.0, top: 0.0, right: size.0, bottom: size.1 };
            // SAFETY: as in `fill`.
            unsafe { dc.DrawBitmap(bitmap, Some(&raw const whole), 1.0, D2D1_INTERPOLATION_MODE_LINEAR, None, None) };
        }
    }

    fn set_prop(&mut self, _: &str, _: Option<&Value>) {}
}

/// Notes the frames the window draws while something is measured.
struct Probe(u32);

impl NativeComponent for Probe {
    fn draw(&self, _: &ID2D1DeviceContext, _: (f32, f32)) {
        bench::drew(self.0);
    }

    fn set_prop(&mut self, name: &str, value: Option<&Value>) {
        if name == "rev" {
            self.0 = value.and_then(Value::as_u64).unwrap_or(0) as u32;
        }
    }
}

pub fn components() -> Components {
    let components = Components::default();
    components.register(bench::PROBE, Rc::new(|_: ComponentContext| Box::new(Probe(0))));
    if std::env::var_os("KANISUB_PICTURE_AS_IMAGE").is_none() {
        for name in Screen::EACH {
            let screen = Screen::provide(name);
            components.register(
                name,
                Rc::new(move |context: ComponentContext| {
                    // Components are made on the window's thread.
                    crate::keys::listen();
                    crate::numpad::tell_apart();
                    screen.on_new(move || context.redraw());
                    Box::new(Picture { screen, shown: RefCell::default() })
                }),
            );
        }
    }
    components
}
