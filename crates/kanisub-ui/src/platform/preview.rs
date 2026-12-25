//! A few lines of subtitles drawn on a plain ground, to show a style. A
//! browser has nothing that draws subtitles yet.

#[cfg(not(target_arch = "wasm32"))]
mod here {
    use std::sync::{Arc, Mutex};

    use kanisub_core::{Document, attachment::Font};
    use kanisub_media::subtitles::{Libass, Stage};

    use crate::platform::work;

    pub const HERE: bool = true;

    /// What draws; it looks through the computer's fonts only once.
    #[derive(Clone, Default)]
    pub struct Preview(Arc<Mutex<Option<Stage>>>);

    impl Preview {
        /// The start of `script` on a picture of this size and colour, as rows
        /// of RGBA, with these fonts besides the computer's. Without libass
        /// there is none.
        pub async fn draw(
            &self,
            script: Document,
            fonts: Arc<Vec<Font>>,
            size: (usize, usize),
            ground: [u8; 3],
        ) -> Option<Vec<u8>> {
            let stage = self.0.clone();
            let draw = move || {
                let mut stage = stage.lock().unwrap_or_else(|e| e.into_inner());
                if stage.is_none() {
                    *stage = Some(Stage::new(Box::new(Libass::new().ok()?)));
                }
                let stage = stage.as_mut()?;
                stage.set_fonts(fonts);
                stage.set_script(script);
                let [red, green, blue] = ground;
                let mut pixels = [red, green, blue, 255].repeat(size.0 * size.1);
                stage.draw(0, size).over(&mut pixels, size.0);
                Some(pixels)
            };
            work::run(draw).await.flatten()
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod here {
    use std::sync::Arc;

    use kanisub_core::{Document, attachment::Font};

    pub const HERE: bool = false;

    #[derive(Clone, Default)]
    pub struct Preview;

    impl Preview {
        pub async fn draw(&self, _: Document, _: Arc<Vec<Font>>, _: (usize, usize), _: [u8; 3]) -> Option<Vec<u8>> {
            None
        }
    }
}

pub use here::{HERE, Preview};
