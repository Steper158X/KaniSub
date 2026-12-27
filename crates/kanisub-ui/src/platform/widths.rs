//! Who finds the lines that are wider than the picture. A browser has no
//! libass, and so no answers: nothing is said there that may be wrong.

/// Whether this machine can tell at all.
pub const HERE: bool = cfg!(not(target_arch = "wasm32"));

pub use here::{Fit, News, Sheet, Widths};

#[cfg(not(target_arch = "wasm32"))]
mod here {
    pub use kanisub_media::subtitles::widths::{Fit, News, Sheet, Widths};
}

#[cfg(target_arch = "wasm32")]
mod here {
    use std::{
        ops::Range,
        sync::{Arc, atomic::AtomicBool},
    };

    use kanisub_core::{Document, Line, attachment::Font, spelling::Speller};
    use kanisub_media::{Missing, subtitles::Fitted};

    type Fits = Vec<(usize, Fitted)>;

    pub struct Sheet {
        pub script: Document,
        pub fonts: Arc<Vec<Font>>,
        pub size: (usize, usize),
        pub is_plain: bool,
    }

    pub struct Fit {
        pub sheet: Sheet,
        pub rows: Option<Vec<Range<usize>>>,
        pub speller: Arc<Speller>,
        pub stop: Arc<AtomicBool>,
        pub done: Box<dyn FnOnce(Fits) + Send>,
    }

    pub enum News {
        Found,
        Over,
        Missing(Missing),
    }

    pub struct Widths;

    impl Widths {
        pub fn start(_: impl Fn(News) + Send + 'static) -> Self {
            Widths
        }

        pub fn set(&self, _: Sheet) {}

        pub fn rest(&self, _: bool) {}

        pub fn leave(&self, _: bool) {}

        pub fn answer(&self, _: &Line) -> Option<bool> {
            None
        }

        pub fn see(&self, _: &Line) {}

        pub fn fit(&self, _: Fit) {}

        pub fn left(&self) -> usize {
            0
        }
    }
}
