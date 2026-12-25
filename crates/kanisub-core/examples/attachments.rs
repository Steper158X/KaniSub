// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Puts files into a script and takes them out, for
//! tools/bench/compare_attachments.py.
//!
//!     attachments pack <script> <file>...
//!     attachments unpack <script> <folder>    in the order of the script, as 0, 1, 2...

use std::{env, error::Error, fs, path::Path};

use kanisub_core::{
    ass,
    attachment::{Kind, encoded},
};

fn main() -> Result<(), Box<dyn Error>> {
    let given: Vec<String> = env::args().skip(1).collect();
    let [what, script, rest @ ..] = &given[..] else { return Err("pack or unpack, and a script".into()) };
    if what == "pack" {
        let mut document = ass::template();
        for file in rest {
            let name = Path::new(file).file_name().unwrap_or_default().to_string_lossy();
            let kind = if name.ends_with(".png") { Kind::Graphic } else { Kind::Font };
            document.embed(kind, &encoded(kind, &name, &fs::read(file)?));
        }
        fs::write(script, ass::write(&document))?;
    } else {
        let text = fs::read_to_string(script)?;
        let document = ass::read(&text).map_err(|_| "no script")?.document;
        for (number, file) in document.embedded().iter().enumerate() {
            println!("{number}\t{}\t{}\t{}", file.file_name(), file.size, file.is_damaged);
            fs::write(Path::new(&rest[0]).join(number.to_string()), document.embedded_bytes(file))?;
        }
    }
    Ok(())
}
