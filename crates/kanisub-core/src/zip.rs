// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! Files in one archive, as every system opens it. Only written.

use std::io::{self, Write};

use miniz_oxide::deflate::compress_to_vec;

/// How hard to press; more takes much longer for little.
const LEVEL: u8 = 6;
/// The first day the format knows, 1 January 1980: nobody needs to know when
/// it was made.
const DATE: u16 = 1 << 5 | 1;
/// Names are UTF-8.
const UTF8: u16 = 1 << 11;

const TABLE: [u32; 256] = {
    let mut table = [0; 256];
    let mut at = 0;
    while at < 256 {
        let (mut value, mut bit) = (at as u32, 0);
        while bit < 8 {
            value = if value & 1 == 0 { value >> 1 } else { value >> 1 ^ 0xEDB8_8320 };
            bit += 1;
        }
        table[at] = value;
        at += 1;
    }
    table
};

fn checksum(data: &[u8]) -> u32 {
    !data.iter().fold(!0, |sum, byte| sum >> 8 ^ TABLE[(sum as u8 ^ byte) as usize])
}

/// An archive that is being written.
pub struct Zip<W> {
    out: W,
    at: u32,
    /// The list of what is in it, which goes to its end.
    list: Vec<u8>,
    count: u16,
}

fn too_large() -> io::Error {
    io::ErrorKind::FileTooLarge.into()
}

fn small<T, N: TryFrom<T>>(number: T) -> io::Result<N> {
    N::try_from(number).map_err(|_| too_large())
}

impl<W: Write> Zip<W> {
    pub fn new(out: W) -> Self {
        Zip { out, at: 0, list: Vec::new(), count: 0 }
    }

    fn put(&mut self, bytes: &[u8]) -> io::Result<()> {
        self.at = small::<usize, u32>(bytes.len())?.checked_add(self.at).ok_or_else(too_large)?;
        self.out.write_all(bytes)
    }

    pub fn add(&mut self, name: &str, data: &[u8]) -> io::Result<()> {
        let pressed = compress_to_vec(data, LEVEL);
        let (method, stored) = if pressed.len() < data.len() { (8_u16, &pressed[..]) } else { (0, data) };
        let mut about = Vec::with_capacity(26);
        for part in [20, UTF8, method, 0, DATE] {
            about.extend(part.to_le_bytes());
        }
        for part in [checksum(data), small(stored.len())?, small(data.len())?] {
            about.extend(part.to_le_bytes());
        }
        about.extend(small::<_, u16>(name.len())?.to_le_bytes());
        // Nothing extra.
        about.extend([0, 0]);
        let start = self.at;
        self.count = self.count.checked_add(1).ok_or_else(too_large)?;
        self.put(&[b"PK\x03\x04", &about[..], name.as_bytes()].concat())?;
        self.put(stored)?;
        // Made by a program that knows 2.0; no remark, first disk, no
        // attributes.
        self.list.extend([b"PK\x01\x02\x14\x00", &about[..], &[0; 10]].concat());
        self.list.extend(start.to_le_bytes());
        self.list.extend(name.as_bytes());
        Ok(())
    }

    pub fn finish(mut self) -> io::Result<W> {
        let (list, start) = (std::mem::take(&mut self.list), self.at);
        self.put(&list)?;
        let mut end = b"PK\x05\x06\0\0\0\0".to_vec();
        for _ in 0..2 {
            end.extend(self.count.to_le_bytes());
        }
        for part in [small(list.len())?, start] {
            end.extend(part.to_le_bytes());
        }
        end.extend([0, 0]);
        self.put(&end)?;
        Ok(self.out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums() {
        assert_eq!(checksum(b"123456789"), 0xCBF4_3926);
        assert_eq!(checksum(b""), 0);
    }

    #[test]
    fn what_is_where() {
        let mut zip = Zip::new(Vec::new());
        zip.add("ก.ttf", &[7; 1000]).unwrap();
        zip.add("b", b"xy").unwrap();
        let all = zip.finish().unwrap();
        let end = &all[all.len() - 22..];
        assert_eq!((&end[..4], end[8], end[10]), (&b"PK\x05\x06"[..], 2, 2));
        let number = |at: usize| u32::from_le_bytes(all[at..at + 4].try_into().unwrap()) as usize;
        let list = number(all.len() - 6);
        assert_eq!(&all[list..list + 4], b"PK\x01\x02");
        assert_eq!(list + number(all.len() - 10), all.len() - 22);
        // The first is pressed, and the second is too small for that.
        let (name, pressed) = ("ก.ttf".len(), number(18));
        let data = &all[30 + name..30 + name + pressed];
        assert_eq!(miniz_oxide::inflate::decompress_to_vec(data).unwrap(), [7; 1000]);
        let second = 30 + name + pressed;
        assert_eq!(&all[second..second + 4], b"PK\x03\x04");
        assert_eq!(&all[second + 30..second + 33], b"bxy");
        assert_eq!(&all[list - 2..list], b"xy");
    }
}
