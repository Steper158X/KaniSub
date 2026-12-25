//! From the pixels in a video to the ones on a screen.
//!
//! One converter for everything a decoder gives, whether it ran on the
//! graphics card or not, so that both show the same colours.

/// How a video keeps its colours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Matrix {
    Bt601,
    Bt709,
    Bt2020,
    Fcc,
    Smpte240,
    YCgCo,
    /// Not split into light and colour at all.
    Rgb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Colours {
    pub matrix: Matrix,
    /// All values are used, and not only 16 to 235.
    pub full: bool,
}

/// Where a pixel format keeps one of its channels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Channel {
    pub plane: usize,
    /// Bytes from one pixel to the next, and to the first.
    pub step: usize,
    pub offset: usize,
    /// Bits below the value, and in it.
    pub shift: u32,
    pub depth: u32,
}

/// Where the colour of several pixels is measured among them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// At the first one.
    First,
    Middle,
    Last,
}

/// A decoded picture where it lies. Colour can have fewer pixels: a power of
/// two, by its exponent.
#[derive(Debug, Clone, Copy)]
pub struct Image {
    pub width: usize,
    pub height: usize,
    /// Of a grey picture the colours are missing.
    pub channels: (Channel, Option<[Channel; 2]>),
    pub narrow: (u32, u32),
    pub places: (Place, Place),
    pub planes: [*const u8; 4],
    /// Bytes from one row to the next, less than zero when it is above.
    pub strides: [isize; 4],
}

/// What a channel is multiplied by, and what is added at the end.
type Factors = [[f32; 4]; 3];

impl Colours {
    /// For values of `depth` bits divided by those that 8 bits do not have.
    fn factors(self, depth: u32) -> Factors {
        let per_step = f64::from(1_u32 << (depth - 8));
        let most = (f64::from(1_u32 << (depth - 1)) * 2.0 - 1.0) / per_step;
        let (dark, light, colour) =
            if self.full { (0.0, 255.0 / most, 255.0 / most) } else { (16.0, 255.0 / 219.0, 255.0 / 224.0) };
        let of = |kr: f64, kb: f64| {
            let kg = 1.0 - kr - kb;
            let (red, blue) = (2.0 * (1.0 - kr), 2.0 * (1.0 - kb));
            [[0.0, red], [-blue * kb / kg, -red * kr / kg], [blue, 0.0]]
        };
        let colours = match self.matrix {
            Matrix::Bt601 => of(0.299, 0.114),
            Matrix::Bt709 => of(0.2126, 0.0722),
            Matrix::Bt2020 => of(0.2627, 0.0593),
            Matrix::Fcc => of(0.30, 0.11),
            Matrix::Smpte240 => of(0.212, 0.087),
            Matrix::YCgCo => [[-1.0, 1.0], [1.0, 0.0], [-1.0, -1.0]],
            // Kept as green, blue, red.
            Matrix::Rgb => {
                let (scale, add) = (light as f32, (-dark * light) as f32);
                return [[0.0, 0.0, scale, add], [scale, 0.0, 0.0, add], [0.0, scale, 0.0, add]];
            }
        };
        colours.map(|[u, v]| {
            let add = -dark * light - 128.0 * colour * (u + v);
            [light as f32, (u * colour) as f32, (v * colour) as f32, add as f32]
        })
    }
}

/// Draws the whole image into `out`: red, green, blue and 255, row by row.
///
/// # Safety
/// The planes hold what the image says.
pub unsafe fn convert(image: &Image, colours: Colours, out: &mut [u8]) {
    let (width, height) = (image.width, image.height);
    assert_eq!(out.len(), width * height * 4);
    if out.is_empty() {
        return;
    }
    let factors = colours.factors(image.channels.0.depth.max(8));
    let part = Part { image, factors };
    // Rows are even in number in a band, as colour often is for two of them.
    let rows = if width * height > 1 << 20 { BAND } else { height };
    let bands = height.div_ceil(rows);
    let to = Pixels(out.as_mut_ptr());
    let draw = |band: usize| {
        let (top, to) = (band * rows, &to);
        let bytes = rows.min(height - top) * width * 4;
        // SAFETY: the bands do not overlap and all lie in `out`; the rest is
        // the caller's promise.
        unsafe { part.draw(top, std::slice::from_raw_parts_mut(to.0.add(top * width * 4), bytes)) }
    };
    share(bands, &draw);
}

/// How many rows one thread takes at a time.
const BAND: usize = 90;

struct Pixels(*mut u8);

// SAFETY: each thread writes to rows of its own.
unsafe impl Sync for Pixels {}

/// Does all of `count` parts, with threads that are there for this. New ones
/// for each picture would start late on a busy machine; here one that comes
/// late finds its share done by the others.
#[cfg(not(target_arch = "wasm32"))]
fn share(count: usize, draw: &(dyn Fn(usize) + Sync)) {
    use std::sync::{Arc, Condvar, Mutex, OnceLock, mpsc};

    struct Work {
        /// Only called for a part that was taken, and whoever gave the work
        /// waits for those.
        draw: *const (dyn Fn(usize) + Sync),
        count: usize,
        /// The next part, how many are done, and whether one panicked.
        state: Mutex<(usize, usize, bool)>,
        done: Condvar,
    }

    // SAFETY: `draw` may be called from any thread, for as long as it lives.
    unsafe impl Send for Work {}
    // SAFETY: as above.
    unsafe impl Sync for Work {}

    impl Work {
        fn help(&self) {
            loop {
                let part = {
                    let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                    if state.0 == self.count {
                        return;
                    }
                    state.0 += 1;
                    state.0 - 1
                };
                let run = std::panic::AssertUnwindSafe(|| {
                    // SAFETY: the part is not done yet, so `share` still
                    // waits and what it lent is there.
                    unsafe { (*self.draw)(part) }
                });
                let failed = std::panic::catch_unwind(run).is_err();
                let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
                state.1 += 1;
                state.2 |= failed;
                if state.1 == self.count {
                    self.done.notify_all();
                }
            }
        }
    }

    const HELPERS: usize = 3;
    static ALL: OnceLock<Vec<mpsc::Sender<Arc<Work>>>> = OnceLock::new();

    if count == 1 {
        return draw(0);
    }
    let helpers = ALL.get_or_init(|| {
        let start = |_| {
            let (give, work) = mpsc::channel::<Arc<Work>>();
            let run = move || {
                crate::priority::step_up();
                work.iter().for_each(|work| work.help());
            };
            let started = std::thread::Builder::new().name("video-convert".into()).spawn(run);
            started.inspect_err(|e| log::error!("no thread to convert pictures: {e}")).ok().map(|_| give)
        };
        (0..HELPERS).filter_map(start).collect()
    });
    // SAFETY: only the lifetime changes, and this waits below until nobody
    // calls it any more.
    let draw = unsafe {
        std::mem::transmute::<*const (dyn Fn(usize) + Sync + '_), *const (dyn Fn(usize) + Sync + 'static)>(draw)
    };
    let work = Arc::new(Work { draw, count, state: Mutex::default(), done: Condvar::new() });
    for helper in helpers {
        // One that is gone is missed by nobody.
        let _ = helper.send(work.clone());
    }
    work.help();
    let mut state = work.state.lock().unwrap_or_else(|e| e.into_inner());
    while state.1 < count {
        state = work.done.wait(state).unwrap_or_else(|e| e.into_inner());
    }
    assert!(!state.2, "a part of a picture could not be converted");
}

#[cfg(target_arch = "wasm32")]
fn share(count: usize, draw: &(dyn Fn(usize) + Sync)) {
    (0..count).for_each(draw);
}

struct Part<'a> {
    image: &'a Image,
    factors: Factors,
}

// SAFETY: the pixels behind the pointers are only read.
unsafe impl Sync for Image {}

impl Part<'_> {
    /// Draws the rows from `top`.
    ///
    /// # Safety
    /// As [`convert`].
    unsafe fn draw(&self, top: usize, out: &mut [u8]) {
        #[cfg(target_arch = "x86_64")]
        if std::arch::is_x86_feature_detected!("avx2") {
            // SAFETY: just checked; the rest is the caller's promise.
            return unsafe { self.draw_avx2(top, out) };
        }
        // SAFETY: the caller's promise.
        unsafe { self.draw_any(top, out) }
    }

    /// # Safety
    /// As [`convert`], on a processor with AVX2.
    #[cfg(target_arch = "x86_64")]
    #[target_feature(enable = "avx2")]
    unsafe fn draw_avx2(&self, top: usize, out: &mut [u8]) {
        // SAFETY: the caller's promise.
        unsafe { self.draw_any(top, out) }
    }

    /// # Safety
    /// As [`convert`].
    #[inline(always)]
    unsafe fn draw_any(&self, top: usize, out: &mut [u8]) {
        let image = self.image;
        let width = image.width;
        let narrow_width = width.div_ceil(1 << image.narrow.0);
        let narrow_height = image.height.div_ceil(1 << image.narrow.1);
        let mut light = vec![0.0; width];
        let mut narrow = vec![0.0; narrow_width + 2];
        // Two rows of each colour, and which rows they are.
        let mut colour = [const { [const { Vec::new() }; 2] }; 2];
        for row in colour.iter_mut().flatten() {
            *row = vec![128.0; width];
        }
        let mut kept = [usize::MAX; 2];
        for (i, out) in out.chunks_exact_mut(width * 4).enumerate() {
            let y = top + i;
            // SAFETY: the caller's promise: there is such a row.
            unsafe { image.read(image.channels.0, y, &mut light) };
            let mut lower = 0.0;
            if let Some(channels) = image.channels.1 {
                let (first, part) = between(y, image.narrow.1, image.places.1);
                lower = part;
                for (slot, y) in [first, first + 1].into_iter().enumerate() {
                    let y = y.clamp(0, narrow_height as isize - 1) as usize;
                    if kept[slot] == y {
                        continue;
                    }
                    // What was the lower row is often the upper one now.
                    if slot == 0 && kept[1] == y {
                        colour.iter_mut().for_each(|rows| rows.swap(0, 1));
                        kept.swap(0, 1);
                        continue;
                    }
                    kept[slot] = y;
                    for (rows, channel) in colour.iter_mut().zip(channels) {
                        // SAFETY: as above.
                        unsafe { image.read(channel, y, &mut narrow[1..=narrow_width]) };
                        narrow[0] = narrow[1];
                        narrow[narrow_width + 1] = narrow[narrow_width];
                        widen(&narrow, &mut rows[slot], image.narrow.0, image.places.0);
                    }
                }
            }
            let [[u0, u1], [v0, v1]] = &colour;
            mix(&light, [u0, u1, v0, v1], lower, &self.factors, out);
        }
    }
}

impl Image {
    /// One row of a channel, in steps of 8 bits.
    ///
    /// # Safety
    /// The planes hold what the image says, and row `y` is in it.
    #[inline(always)]
    unsafe fn read(&self, channel: Channel, y: usize, out: &mut [f32]) {
        let Channel { step, offset, shift, depth, .. } = channel;
        let bytes = if depth + shift > 8 { 2 } else { 1 };
        // SAFETY: the caller's promise.
        let row = unsafe {
            let start = self.planes[channel.plane].offset(y as isize * self.strides[channel.plane]).add(offset);
            std::slice::from_raw_parts(start, (out.len() - 1) * step + bytes)
        };
        let mask = ((1_u32 << depth) - 1) as u16;
        if depth + shift <= 8 {
            let scale = 1.0 / if depth < 8 { f32::from(mask) / 255.0 } else { 1.0 };
            match (step, depth) {
                (1, 8) => out.iter_mut().zip(row).for_each(|(out, &value)| *out = f32::from(value)),
                (2, 8) => out.iter_mut().zip(row.chunks(2)).for_each(|(out, two)| *out = f32::from(two[0])),
                _ => {
                    for (out, value) in out.iter_mut().zip(row.chunks(step)) {
                        *out = f32::from((u16::from(value[0]) >> shift) & mask) * scale;
                    }
                }
            }
            return;
        }
        let scale = if depth < 8 { 255.0 / f32::from(mask) } else { 1.0 / (1_u32 << (depth - 8)) as f32 };
        let value = |two: &[u8]| f32::from((u16::from_le_bytes([two[0], two[1]]) >> shift) & mask) * scale;
        match step {
            2 => out.iter_mut().zip(row.as_chunks::<2>().0).for_each(|(out, two)| *out = value(two)),
            4 => out.iter_mut().zip(row.chunks(4)).for_each(|(out, four)| *out = value(four)),
            _ => out.iter_mut().zip(row.chunks(step)).for_each(|(out, some)| *out = value(some)),
        }
    }
}

/// Which two colour values pixel `at` lies between, and how much of the
/// second it takes.
fn between(at: usize, narrow: u32, place: Place) -> (isize, f32) {
    let size = 1 << narrow;
    let of_first = match place {
        Place::First => 0.0,
        Place::Middle => (size - 1) as f32 / 2.0,
        Place::Last => (size - 1) as f32,
    };
    let at = (at as f32 - of_first) / size as f32;
    (at.floor() as isize, at - at.floor())
}

/// A row of colour for every pixel. `narrow` has one more at each end.
#[inline(always)]
fn widen(narrow: &[f32], out: &mut [f32], by: u32, place: Place) {
    match (by, place) {
        (0, _) => out.copy_from_slice(&narrow[1..=out.len()]),
        (1, Place::First) => {
            for (out, pair) in out.chunks_mut(2).zip(narrow[1..].windows(2)) {
                out[0] = pair[0];
                if let [_, second] = out {
                    *second = (pair[0] + pair[1]) * 0.5;
                }
            }
        }
        _ => {
            for (x, out) in out.iter_mut().enumerate() {
                let (first, part) = between(x, by, place);
                let first = (first + 1) as usize;
                let (a, b) = (narrow[first.min(narrow.len() - 1)], narrow[(first + 1).min(narrow.len() - 1)]);
                *out = a + (b - a) * part;
            }
        }
    }
}

#[inline(always)]
fn mix(light: &[f32], colour: [&[f32]; 4], lower: f32, factors: &Factors, out: &mut [u8]) {
    let width = light.len();
    let [u0, u1, v0, v1] = colour.map(|row| &row[..width]);
    let out = &mut out.as_chunks_mut::<4>().0[..width];
    let upper = 1.0 - lower;
    for x in 0..width {
        let u = u0[x] * upper + u1[x] * lower;
        let v = v0[x] * upper + v1[x] * lower;
        let value = |[a, b, c, d]: [f32; 4]| {
            let value = (light[x] * a + u * b + v * c + d + 0.5).clamp(0.0, 255.0);
            // SAFETY: a number from 0 to 255.
            unsafe { value.to_int_unchecked::<i32>() as u32 }
        };
        let all = value(factors[0]) | value(factors[1]) << 8 | value(factors[2]) << 16 | 0xFF00_0000;
        out[x] = all.to_le_bytes();
    }
}

/// How a picture has to be turned to stand upright: where a step to the
/// right and one down in the video lead on the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Turn {
    pub right: (i8, i8),
    pub down: (i8, i8),
}

impl Turn {
    pub const NONE: Turn = Turn { right: (1, 0), down: (0, 1) };

    /// From a file's display matrix. Only turns by a quarter and mirroring:
    /// nobody films at another angle on purpose.
    pub fn of(matrix: &[i32; 9]) -> Turn {
        let sign = |value: i32| if value.unsigned_abs() < 1 << 15 { 0 } else { value.signum() as i8 };
        let turn = Turn { right: (sign(matrix[0]), sign(matrix[1])), down: (sign(matrix[3]), sign(matrix[4])) };
        match turn {
            Turn { right: (1 | -1, 0), down: (0, 1 | -1) } | Turn { right: (0, 1 | -1), down: (1 | -1, 0) } => turn,
            _ => Turn::NONE,
        }
    }

    pub fn swaps_sides(self) -> bool {
        self.right.0 == 0
    }

    /// Turns `pixels`, whose rows are `width` long.
    pub fn apply(self, pixels: &[u8], width: usize, out: &mut [u8]) {
        let (pixels, out) = (pixels.as_chunks::<4>().0, out.as_chunks_mut::<4>().0);
        let height = pixels.len() / width.max(1);
        let new_width = if self.swaps_sides() { height } else { width } as isize;
        let new_height = if self.swaps_sides() { width } else { height } as isize;
        let step = |(x, y): (i8, i8)| isize::from(x) + isize::from(y) * new_width;
        let least = |(x, y): (i8, i8)| {
            if x < 0 {
                new_width - 1
            } else if y < 0 {
                (new_height - 1) * new_width
            } else {
                0
            }
        };
        let start = least(self.right) + least(self.down);
        for (y, row) in pixels.chunks_exact(width.max(1)).enumerate() {
            let mut at = start + y as isize * step(self.down);
            for &pixel in row {
                out[at as usize] = pixel;
                at += step(self.right);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIMITED: bool = false;

    /// One colour of `depth` bits, with half the colour pixels each way.
    fn flat(y: u16, u: u16, v: u16, depth: u32, colours: Colours) -> [u8; 4] {
        let planes = [vec![y; 36], vec![u; 9], vec![v; 9]].map(|plane| {
            if depth > 8 {
                plane.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<u8>>()
            } else {
                plane.iter().map(|&v| v as u8).collect()
            }
        });
        let step = if depth > 8 { 2 } else { 1 };
        let channel = |plane| Channel { plane, step, offset: 0, shift: 0, depth };
        let image = Image {
            width: 6,
            height: 6,
            channels: (channel(0), Some([channel(1), channel(2)])),
            narrow: (1, 1),
            places: (Place::First, Place::Middle),
            planes: [planes[0].as_ptr(), planes[1].as_ptr(), planes[2].as_ptr(), std::ptr::null()],
            strides: [6 * step as isize, 3 * step as isize, 3 * step as isize, 0],
        };
        let mut out = vec![0; 36 * 4];
        unsafe { convert(&image, colours, &mut out) };
        let pixels = out.as_chunks::<4>().0;
        assert!(pixels.iter().all(|p| p == &pixels[0]));
        pixels[0]
    }

    #[test]
    fn known_colours_come_out_right() {
        // The 100 % bars of the standards: BT.601 and BT.709, 16 to 235.
        let bt601 = Colours { matrix: Matrix::Bt601, full: LIMITED };
        let bt709 = Colours { matrix: Matrix::Bt709, full: LIMITED };
        assert_eq!(flat(235, 128, 128, 8, bt601), [255, 255, 255, 255]);
        assert_eq!(flat(16, 128, 128, 8, bt709), [0, 0, 0, 255]);
        for (yuv, rgb, colours) in [
            ([81, 90, 240], [255, 0, 0], bt601),
            ([145, 54, 34], [0, 255, 0], bt601),
            ([41, 240, 110], [0, 0, 255], bt601),
            ([63, 102, 240], [255, 0, 0], bt709),
            ([173, 42, 26], [0, 255, 0], bt709),
            ([32, 240, 118], [0, 0, 255], bt709),
        ] {
            for depth in [8, 10] {
                let [y, u, v] = yuv.map(|value| value << (depth - 8));
                let found = flat(y, u, v, depth, colours);
                for (found, wanted) in found.iter().zip(rgb) {
                    assert!(found.abs_diff(wanted) <= 2, "{yuv:?} {depth}: {found:?}, not {rgb:?}");
                }
            }
        }
    }

    #[test]
    fn a_shared_picture_is_the_same_as_one_drawn_at_once() {
        // Large enough to be shared, with a last band that is shorter.
        let (width, height) = (1504_usize, 1001_usize);
        let plane = |step: usize, rows: usize| -> Vec<u8> {
            (0..step * rows).map(|at| (at * 31 % 251 + at / step % 5) as u8).collect()
        };
        let planes = [plane(width, height), plane(width / 2, height.div_ceil(2)), plane(width / 2, height.div_ceil(2))];
        let channel = |plane| Channel { plane, step: 1, offset: 0, shift: 0, depth: 8 };
        let image = Image {
            width,
            height,
            channels: (channel(0), Some([channel(1), channel(2)])),
            narrow: (1, 1),
            places: (Place::First, Place::Middle),
            planes: [planes[0].as_ptr(), planes[1].as_ptr(), planes[2].as_ptr(), std::ptr::null()],
            strides: [width as isize, width as isize / 2, width as isize / 2, 0],
        };
        let colours = Colours { matrix: Matrix::Bt709, full: false };
        let mut whole = vec![0; width * height * 4];
        unsafe { Part { image: &image, factors: colours.factors(8) }.draw(0, &mut whole) };
        // From several threads at once, as with two videos.
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..10 {
                        let mut shared = vec![0; whole.len()];
                        unsafe { convert(&image, colours, &mut shared) };
                        assert!(shared == whole);
                    }
                });
            }
        });
    }

    #[test]
    fn full_range_uses_all_values() {
        for (depth, most) in [(8, 255), (10, 1023), (12, 4095)] {
            let full = Colours { matrix: Matrix::Bt709, full: true };
            let middle = 1 << (depth - 1);
            assert_eq!(flat(most, middle, middle, depth, full), [255; 4]);
            assert_eq!(flat(0, middle, middle, depth, full), [0, 0, 0, 255]);
        }
    }

    #[test]
    fn colour_is_blended_between_its_places() {
        let (light, colour) = ([128_u8; 8], [100_u8, 200]);
        let channel = |plane| Channel { plane, step: 1, offset: 0, shift: 0, depth: 8 };
        let even = [128_u8; 2];
        let row = |place, width| {
            let image = Image {
                width,
                height: 1,
                channels: (channel(0), Some([channel(1), channel(2)])),
                narrow: (1, 0),
                places: (place, Place::First),
                planes: [light.as_ptr(), even.as_ptr(), colour.as_ptr(), std::ptr::null()],
                strides: [0; 4],
            };
            let mut out = vec![0; width * 4];
            unsafe { convert(&image, Colours { matrix: Matrix::Bt709, full: true }, &mut out) };
            // Red without the light is 1.5748 times the colour.
            out.as_chunks::<4>()
                .0
                .iter()
                .map(|p| ((f32::from(p[0]) - 128.0) / 1.5748 + 128.0).round() as i32)
                .collect::<Vec<_>>()
        };
        assert_eq!(row(Place::First, 4), [100, 150, 200, 200]);
        assert_eq!(row(Place::Middle, 4), [100, 125, 175, 200]);
        assert_eq!(row(Place::First, 3), [100, 150, 200]);
    }

    #[test]
    fn turning_moves_every_pixel() {
        // 1 2 3
        // 4 5 6
        let pixels: Vec<u8> = (1..=6).flat_map(|n| [n; 4]).collect();
        let turned = |right, down| {
            let mut out = vec![0; 24];
            Turn { right, down }.apply(&pixels, 3, &mut out);
            out.as_chunks::<4>().0.iter().map(|p| p[0]).collect::<Vec<_>>()
        };
        assert_eq!(turned((1, 0), (0, 1)), [1, 2, 3, 4, 5, 6]);
        assert_eq!(turned((-1, 0), (0, -1)), [6, 5, 4, 3, 2, 1]);
        // A quarter to the right, and to the left.
        assert_eq!(turned((0, 1), (-1, 0)), [4, 1, 5, 2, 6, 3]);
        assert_eq!(turned((0, -1), (1, 0)), [3, 6, 2, 5, 1, 4]);
        let one = 1 << 16;
        assert_eq!(Turn::of(&[0, one, 0, -one, 0, 0, 0, 0, 1 << 30]), Turn { right: (0, 1), down: (-1, 0) });
        assert_eq!(Turn::of(&[one / 2, one / 2, 0, -one / 2, one / 2, 0, 0, 0, 1 << 30]), Turn::NONE);
    }
}
