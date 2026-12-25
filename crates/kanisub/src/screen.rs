//! Pixels drawn straight by Direct2D, those of the video and of the audio
//! display: a bitmap for each that keeps its memory, filled again for each
//! picture.

use std::{cell::RefCell, rc::Rc, sync::Arc};

use kanisub_ui::{
    bench,
    platform::keys::LISTENER,
    platform::media::{Frame, Layer, Screen},
};
use nsh_core::JsonValue as Value;
use nsh_platform_windows::{
    ComponentContext, Components, NativeComponent,
    windows::{
        Win32::Graphics::{
            Direct2D::{
                Common::{
                    D2D_RECT_F, D2D_SIZE_U, D2D1_ALPHA_MODE_IGNORE, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT,
                },
                D2D1_BITMAP_PROPERTIES1, D2D1_INTERPOLATION_MODE, D2D1_INTERPOLATION_MODE_LINEAR,
                D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR, ID2D1Bitmap1, ID2D1DeviceContext,
            },
            Dxgi::Common::DXGI_FORMAT_R8G8B8A8_UNORM,
        },
        core::{Interface, Result},
    },
};

/// Pixels to put in a bitmap: width, height, the rows, and whether they let
/// what is under them through.
struct Pixels<'a> {
    width: usize,
    height: usize,
    rows: &'a [u8],
    over: bool,
}

/// A bitmap that keeps its memory, with the device it is of and its size.
#[derive(Default)]
struct Bitmap(Option<(ID2D1Bitmap1, (usize, usize, usize))>);

impl Bitmap {
    /// Puts these pixels in, making a new one when there is none yet, the
    /// size is another one or the graphics device was lost.
    fn fill(&mut self, dc: &ID2D1DeviceContext, pixels: &Pixels) -> Result<()> {
        // SAFETY: Direct2D calls on the thread and the context nsh draws
        // with; `rows` holds `height` rows of `pitch` bytes.
        unsafe {
            let kind = (dc.GetDevice()?.as_raw() as usize, pixels.width, pixels.height);
            let pitch = pixels.width as u32 * 4;
            let from = pixels.rows.as_ptr().cast();
            if let Some((bitmap, _)) = self.0.as_ref().filter(|(_, of)| *of == kind) {
                return bitmap.CopyFromMemory(None, from, pitch);
            }
            let alpha = if pixels.over { D2D1_ALPHA_MODE_PREMULTIPLIED } else { D2D1_ALPHA_MODE_IGNORE };
            let properties = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT { format: DXGI_FORMAT_R8G8B8A8_UNORM, alphaMode: alpha },
                dpiX: 96.0,
                dpiY: 96.0,
                ..Default::default()
            };
            let size = D2D_SIZE_U { width: pixels.width as u32, height: pixels.height as u32 };
            self.0 = Some((dc.CreateBitmap(size, Some(from), pitch, &raw const properties)?, kind));
        }
        Ok(())
    }

    fn is_of(&self, dc: &ID2D1DeviceContext) -> bool {
        // SAFETY: as in `fill`.
        let device = unsafe { dc.GetDevice() }.map_or(0, |device| device.as_raw() as usize);
        self.0.as_ref().is_some_and(|(_, of)| of.0 == device)
    }

    fn draw(&self, dc: &ID2D1DeviceContext, to: D2D_RECT_F, mode: D2D1_INTERPOLATION_MODE) {
        if let Some((bitmap, _)) = &self.0 {
            // SAFETY: as in `fill`.
            unsafe { dc.DrawBitmap(bitmap, Some(&raw const to), 1.0, mode, None, None) };
        }
    }
}

#[derive(Default)]
struct Shown {
    picture: Bitmap,
    stamp: Option<i64>,
    /// The subtitles over it, and the ones that are in the bitmap.
    layer: Bitmap,
    over: Option<Arc<Layer>>,
}

struct Picture {
    screen: &'static Screen,
    shown: RefCell<Shown>,
}

impl Picture {
    /// Has both bitmaps show `frame`. After an edit only the subtitles are
    /// other ones, and only they go to the graphics card.
    fn fill(&self, dc: &ID2D1DeviceContext, frame: &Frame) -> Result<()> {
        let shown = &mut *self.shown.borrow_mut();
        let mut is_new = false;
        if shown.stamp != Some(frame.stamp) || !shown.picture.is_of(dc) {
            shown.stamp = None;
            let (width, height) = (frame.width, frame.height);
            shown.picture.fill(dc, &Pixels { width, height, rows: &frame.pixels, over: false })?;
            shown.stamp = Some(frame.stamp);
            is_new = true;
        }
        let is_same = shown.over.as_ref().is_some_and(|over| Arc::ptr_eq(over, &frame.over));
        if !is_same || !frame.over.is_empty() && !shown.layer.is_of(dc) {
            shown.over = None;
            if !frame.over.is_empty() {
                let Layer { width, height, .. } = *frame.over;
                shown.layer.fill(dc, &Pixels { width, height, rows: &frame.over.pixels, over: true })?;
            }
            shown.over = Some(frame.over.clone());
            is_new = true;
        }
        if is_new {
            bench::drew_picture(self.screen.name, frame.time);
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
        let shown = self.shown.borrow();
        let (across, down) = (size.0 / frame.width.max(1) as f32, size.1 / frame.height.max(1) as f32);
        // Many pixels on one: with fewer looked at, thin lines come and go.
        let mode =
            if across < 0.5 { D2D1_INTERPOLATION_MODE_MULTI_SAMPLE_LINEAR } else { D2D1_INTERPOLATION_MODE_LINEAR };
        shown.picture.draw(dc, D2D_RECT_F { left: 0.0, top: 0.0, right: size.0, bottom: size.1 }, mode);
        let over = &frame.over;
        if !over.is_empty() {
            let (left, top) = (over.x as f32 * across, over.y as f32 * down);
            let (right, bottom) = (left + over.width as f32 * across, top + over.height as f32 * down);
            shown.layer.draw(dc, D2D_RECT_F { left, top, right, bottom }, mode);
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
    components.register(
        LISTENER,
        Rc::new(|_: ComponentContext| {
            // Components are made on the window's thread, this one with it.
            crate::keys::listen();
            Box::new(Probe(0))
        }),
    );
    if std::env::var_os("KANISUB_PICTURE_AS_IMAGE").is_none() {
        for name in Screen::EACH {
            let screen = Screen::provide(name);
            components.register(
                name,
                Rc::new(move |context: ComponentContext| {
                    screen.on_new(move || context.redraw());
                    Box::new(Picture { screen, shown: RefCell::default() })
                }),
            );
        }
    }
    components
}
