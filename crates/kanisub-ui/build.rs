//! Puts every language of `locales` into the program: a new file there is a
//! new language, and nothing else names them.

use std::{env, fs, path::Path};

fn main() {
    println!("cargo:rerun-if-changed=locales");
    let folder = Path::new(&env::var("CARGO_MANIFEST_DIR").unwrap()).join("locales");
    let files = fs::read_dir(&folder).unwrap().map(|file| file.unwrap().path());
    let mut files: Vec<_> = files.filter(|path| path.extension().is_some_and(|e| e == "json")).collect();
    files.sort();
    let entry = |path: &Path| {
        let tag = path.file_stem().unwrap().to_str().expect("a language tag");
        format!("({tag:?}, include_str!({:?}))", path.to_str().expect("a path in Unicode"))
    };
    let list: Vec<String> = files.iter().map(|path| entry(path)).collect();
    let out = Path::new(&env::var("OUT_DIR").unwrap()).join("locales.rs");
    fs::write(out, format!("&[{}]", list.join(", "))).unwrap();
}
