//! Draws every size of KaniSub's icon, each from the vector itself: up to 24
//! pixels from `kanisub-small.svg`, where the frame and the rows of
//! `kanisub.svg` would run together, and from that one above.
//!
//!     cargo run -p kanisub-ui --example icons [-- --small OTHER.svg] [--out FOLDER]
//!
//! `--small` tries another drawing for the small sizes. Without `--out` the files go beside the SVG, where
//! the program, `tools/web.py` and the README take them from.

use std::{env, fs, path::PathBuf};

use resvg::{tiny_skia, usvg};
use tiny_skia::{Pixmap, Transform};

/// What Windows asks for from 100 to 200 %, and what Explorer shows.
const WINDOWS: [u32; 9] = [16, 20, 24, 32, 40, 48, 64, 128, 256];
const SMALL: u32 = 24;
/// What desktops on Linux look for in their theme of icons.
const LINUX: [u32; 9] = [16, 22, 24, 32, 48, 64, 128, 256, 512];
/// Written whole, as Windows expects it of this size only.
const AS_PNG: u32 = 256;
/// The ground of the drawing; what comes after it is the drawing itself.
const GROUND: &str = r#"<rect width="512" height="512" rx="114" fill="url(#indigo)"/>"#;
/// A browser may cut a maskable icon to a circle of 80 % of its width, and
/// to any shape around that. The frame reaches almost to the edge of the
/// icon, so it is drawn smaller there, on a ground without corners.
const MASKABLE: f32 = 0.79;

fn draw(svg: &str, side: u32) -> Pixmap {
    let tree = usvg::Tree::from_str(svg, &usvg::Options::default()).expect("an SVG");
    assert_eq!(tree.size().width(), tree.size().height(), "the icon is square");
    let scale = side as f32 / tree.size().width();
    let mut pixels = Pixmap::new(side, side).unwrap();
    resvg::render(&tree, Transform::from_scale(scale, scale), &mut pixels.as_mut());
    pixels
}

/// The drawing within the part no browser cuts away, and the ground all over.
fn maskable(svg: &str, side: u32) -> Pixmap {
    assert_eq!(svg.matches(GROUND).count(), 1, "the ground of the drawing is another one");
    let of = |ground: &str| {
        let group = format!(r#"{ground}<g transform="translate(256 256) scale({MASKABLE}) translate(-256 -256)">"#);
        svg.replace(GROUND, &group).replace("</svg>", "</g></svg>")
    };
    let alone = draw(&of(""), side);
    let middle = side as f32 / 2.0;
    for (n, pixel) in alone.pixels().iter().enumerate() {
        let (x, y) = ((n as u32 % side) as f32 + 0.5 - middle, (n as u32 / side) as f32 + 0.5 - middle);
        assert!(pixel.alpha() == 0 || x.hypot(y) <= 0.4 * side as f32, "a browser may cut the drawing");
    }
    draw(&of(&GROUND.replace(r#" rx="114""#, "")), side)
}

/// One picture of an `.ico`: rows from the bottom up, blue first, and after
/// them a mask of one bit a pixel for programs that know no transparency.
fn bitmap(pixels: &Pixmap) -> Vec<u8> {
    let side = pixels.width();
    let mut out = Vec::new();
    out.extend(40u32.to_le_bytes());
    out.extend(side.to_le_bytes());
    out.extend((side * 2).to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(32u16.to_le_bytes());
    out.extend([0; 24]);
    let rows = || pixels.pixels().chunks(side as usize).rev();
    for pixel in rows().flatten() {
        let pixel = pixel.demultiply();
        out.extend([pixel.blue(), pixel.green(), pixel.red(), pixel.alpha()]);
    }
    for row in rows() {
        let mut bits = vec![0u8; side.div_ceil(32) as usize * 4];
        for (x, _) in row.iter().enumerate().filter(|(_, pixel)| pixel.alpha() == 0) {
            bits[x / 8] |= 0x80 >> (x % 8);
        }
        out.extend(bits);
    }
    out
}

fn ico(svg: &str, small: &str) -> Vec<u8> {
    let pictures = WINDOWS.map(|side| {
        let pixels = draw(if side <= SMALL { small } else { svg }, side);
        (side, if side >= AS_PNG { pixels.encode_png().unwrap() } else { bitmap(&pixels) })
    });
    let mut out = Vec::new();
    for word in [0, 1, WINDOWS.len() as u16] {
        out.extend(word.to_le_bytes());
    }
    let mut at = 6 + 16 * WINDOWS.len() as u32;
    for (side, data) in &pictures {
        // 256 is written as 0.
        out.extend([*side as u8, *side as u8, 0, 0, 1, 0, 32, 0]);
        out.extend((data.len() as u32).to_le_bytes());
        out.extend(at.to_le_bytes());
        at += data.len() as u32;
    }
    out.extend(pictures.into_iter().flat_map(|(_, data)| data));
    out
}

fn main() {
    let home = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("assets/logo");
    let (mut small, mut out) = (None, home.clone());
    let mut words = env::args().skip(1);
    while let Some(word) = words.next() {
        let path = words.next().map(PathBuf::from);
        match (word.as_str(), path) {
            ("--small", Some(path)) => small = Some(path),
            ("--out", Some(path)) => out = path,
            _ => panic!("only --small SVG and --out FOLDER are known"),
        }
    }
    let read = |path: PathBuf| fs::read_to_string(&path).unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    let svg = read(home.join("kanisub.svg"));
    let small = read(small.unwrap_or_else(|| home.join("kanisub-small.svg")));
    fs::create_dir_all(&out).unwrap();
    let png = |pixels: Pixmap| pixels.encode_png().unwrap();
    for (name, data) in [
        ("kanisub.ico", ico(&svg, &small)),
        ("32.png", png(draw(&svg, 32))),
        ("192.png", png(draw(&svg, 192))),
        ("512.png", png(draw(&svg, 512))),
        ("maskable-512.png", png(maskable(&svg, 512))),
    ] {
        println!("{name}: {} bytes", data.len());
        fs::write(out.join(name), data).unwrap();
    }
    fs::create_dir_all(out.join("linux")).unwrap();
    for side in LINUX {
        let data = png(draw(if side <= SMALL { &small } else { &svg }, side));
        println!("linux/{side}.png: {} bytes", data.len());
        fs::write(out.join(format!("linux/{side}.png")), data).unwrap();
    }
}
