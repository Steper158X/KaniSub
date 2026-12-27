//! Pixels drawn by GTK's own renderer, those of the video and of the audio
//! display: a texture for each picture, which lends the picture's memory.

use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::Arc,
};

use kanisub_ui::{
    bench,
    platform::keys::LISTENER,
    platform::media::{Frame, Layer, Screen},
};
use nsh_core::JsonValue as Value;
use nsh_platform_linux::{
    ComponentContext, Components, NativeComponent,
    gtk4::{self as gtk, gdk, glib, graphene, gsk, prelude::*, subclass::prelude::*},
};

/// The subtitles over a picture, lent to a texture.
struct Over(Arc<Layer>);

impl AsRef<[u8]> for Over {
    fn as_ref(&self) -> &[u8] {
        &self.0.pixels
    }
}

fn texture(width: usize, height: usize, pixels: glib::Bytes, format: gdk::MemoryFormat) -> gdk::Texture {
    gdk::MemoryTexture::new(width as i32, height as i32, format, &pixels, width * 4).upcast()
}

#[derive(Default)]
pub struct Shown {
    picture: Option<(i64, gdk::Texture)>,
    /// The subtitles over it, and the ones that are in the texture.
    over: Option<(Arc<Layer>, Option<gdk::Texture>)>,
}

impl Shown {
    /// Has both textures show `frame`. After an edit only the subtitles are
    /// other ones, and only they go to the graphics card. Whether anything is
    /// another.
    fn fill(&mut self, frame: &Frame) -> bool {
        let mut is_new = false;
        if self.picture.as_ref().is_none_or(|(stamp, _)| *stamp != frame.stamp) {
            let pixels = glib::Bytes::from_owned(frame.clone());
            // Without an alpha: nothing is drawn under it.
            let made = texture(frame.width, frame.height, pixels, gdk::MemoryFormat::R8g8b8x8);
            self.picture = Some((frame.stamp, made));
            is_new = true;
        }
        if !self.over.as_ref().is_some_and(|(over, _)| Arc::ptr_eq(over, &frame.over)) {
            let made = (!frame.over.is_empty()).then(|| {
                let pixels = glib::Bytes::from_owned(Over(frame.over.clone()));
                texture(frame.over.width, frame.over.height, pixels, gdk::MemoryFormat::R8g8b8a8Premultiplied)
            });
            self.over = Some((frame.over.clone(), made));
            is_new = true;
        }
        is_new
    }
}

mod widgets {
    use super::*;

    #[derive(Default)]
    pub struct Picture {
        pub screen: Cell<Option<&'static Screen>>,
        pub shown: RefCell<Shown>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Picture {
        const NAME: &'static str = "KaniSubPicture";
        type Type = super::Picture;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for Picture {}

    impl WidgetImpl for Picture {
        fn snapshot(&self, snapshot: &gtk::Snapshot) {
            let Some(screen) = self.screen.get() else { return };
            let Some(frame) = screen.newest() else { return };
            let shown = &mut *self.shown.borrow_mut();
            if shown.fill(&frame) {
                bench::drew_picture(screen.name, frame.time);
            }
            let size = (self.obj().width() as f32, self.obj().height() as f32);
            let (across, down) = (size.0 / frame.width.max(1) as f32, size.1 / frame.height.max(1) as f32);
            // Many pixels on one: with fewer looked at, thin lines come and go.
            let filter = if across < 0.5 { gsk::ScalingFilter::Trilinear } else { gsk::ScalingFilter::Linear };
            if let Some((_, picture)) = &shown.picture {
                snapshot.append_scaled_texture(picture, filter, &graphene::Rect::new(0.0, 0.0, size.0, size.1));
            }
            if let Some((over, Some(layer))) = &shown.over {
                let (left, top) = (over.x as f32 * across, over.y as f32 * down);
                let (right, bottom) = (left + over.width as f32 * across, top + over.height as f32 * down);
                // A scaled texture that begins or ends inside a pixel is drawn
                // too wide by GTK 4.14, and its end is cut off. A plain one is
                // not, and is smooth in the same way.
                if across < 0.5 {
                    let (left, top) = (left.round(), top.round());
                    let place = graphene::Rect::new(left, top, right.round() - left, bottom.round() - top);
                    snapshot.append_scaled_texture(layer, filter, &place);
                } else {
                    snapshot.append_texture(layer, &graphene::Rect::new(left, top, right - left, bottom - top));
                }
            }
        }
    }
}

glib::wrapper! {
    pub struct Picture(ObjectSubclass<widgets::Picture>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl Picture {
    fn of(screen: &'static Screen) -> Self {
        let picture: Self = glib::Object::builder().property("can-target", false).build();
        picture.imp().screen.set(Some(screen));
        // Any thread may have a new picture; only this one draws it.
        let widget = glib::SendWeakRef::from(picture.downgrade());
        screen.on_new(move || {
            let widget = widget.clone();
            glib::MainContext::default().invoke_with_priority(glib::Priority::HIGH, move || {
                if let Some(widget) = widget.upgrade() {
                    widget.queue_draw();
                }
            });
        });
        picture
    }
}

impl NativeComponent for Picture {
    fn widget(&self) -> gtk::Widget {
        self.clone().upcast()
    }

    fn set_prop(&mut self, _: &str, _: Option<&Value>) {}
}

/// Notes the frames the window draws while something is measured.
struct Probe {
    widget: gtk::Box,
    rev: Rc<Cell<u32>>,
}

impl Probe {
    fn new() -> Self {
        let widget = gtk::Box::builder().can_target(false).build();
        let rev = Rc::new(Cell::new(0));
        let shown = rev.clone();
        widget.connect_realize(move |widget| {
            let shown = shown.clone();
            if let Some(clock) = widget.frame_clock() {
                clock.connect_after_paint(move |_| bench::drew(shown.get()));
            }
        });
        Probe { widget, rev }
    }
}

impl NativeComponent for Probe {
    fn widget(&self) -> gtk::Widget {
        self.widget.clone().upcast()
    }

    fn set_prop(&mut self, name: &str, value: Option<&Value>) {
        if name == "rev" {
            self.rev.set(value.and_then(Value::as_u64).unwrap_or(0) as u32);
            self.widget.queue_draw();
        }
    }
}

/// Hears of the keys of the window it is in; it shows nothing.
struct Listener(gtk::Box);

impl NativeComponent for Listener {
    fn widget(&self) -> gtk::Widget {
        self.0.clone().upcast()
    }

    fn set_prop(&mut self, _: &str, _: Option<&Value>) {}
}

pub fn components() -> Components {
    let components = Components::default();
    components.register(bench::PROBE, Rc::new(|_: ComponentContext| Box::new(Probe::new())));
    components.register(
        LISTENER,
        Rc::new(|_: ComponentContext| {
            let widget = gtk::Box::builder().can_target(false).build();
            widget.connect_realize(|widget| {
                if let Some(window) = widget.root() {
                    super::keys::listen(window.upcast_ref());
                }
            });
            Box::new(Listener(widget))
        }),
    );
    if std::env::var_os("KANISUB_PICTURE_AS_IMAGE").is_none() {
        for name in Screen::EACH {
            let screen = Screen::provide(name);
            components.register(name, Rc::new(move |_: ComponentContext| Box::new(Picture::of(screen))));
        }
    }
    components
}
