// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0

//! The text subtitles and the attached files in a Matroska file (RFC 9559, inside EBML, RFC 8794).
//! Only the headers of what is not asked for are read, and the rest is
//! stepped over, so the size of a video costs no memory.

use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};

use crate::{
    ass::{self, Loaded},
    document::{Document, Line, Span},
    format::Format,
    srt,
};

/// The elements this knows, by their numbers.
mod id {
    pub const EBML: u32 = 0x1A45_DFA3;
    pub const SEGMENT: u32 = 0x1853_8067;
    pub const INFO: u32 = 0x1549_A966;
    pub const SCALE: u32 = 0x2A_D7B1;
    pub const TRACKS: u32 = 0x1654_AE6B;
    pub const TRACK: u32 = 0xAE;
    pub const NUMBER: u32 = 0xD7;
    pub const KIND: u32 = 0x83;
    pub const IS_DEFAULT: u32 = 0x88;
    pub const IS_FORCED: u32 = 0x55AA;
    pub const DEFAULT_DURATION: u32 = 0x23_E383;
    pub const NAME: u32 = 0x536E;
    pub const LANGUAGE: u32 = 0x22_B59C;
    pub const LANGUAGE_BCP47: u32 = 0x22_B59D;
    pub const CODEC: u32 = 0x86;
    pub const PRIVATE: u32 = 0x63A2;
    pub const ENCODINGS: u32 = 0x6D80;
    pub const ENCODING: u32 = 0x6240;
    pub const ENCODING_ORDER: u32 = 0x5031;
    pub const ENCODING_SCOPE: u32 = 0x5032;
    pub const ENCODING_KIND: u32 = 0x5033;
    pub const COMPRESSION: u32 = 0x5034;
    pub const ALGORITHM: u32 = 0x4254;
    pub const SETTINGS: u32 = 0x4255;
    pub const CLUSTER: u32 = 0x1F43_B675;
    pub const TIME: u32 = 0xE7;
    pub const SIMPLE_BLOCK: u32 = 0xA3;
    pub const GROUP: u32 = 0xA0;
    pub const BLOCK: u32 = 0xA1;
    pub const DURATION: u32 = 0x9B;
    pub const SEEK_HEAD: u32 = 0x114D_9B74;
    pub const SEEK: u32 = 0x4DBB;
    pub const SEEK_ID: u32 = 0x53AB;
    pub const SEEK_POSITION: u32 = 0x53AC;
    pub const ATTACHMENTS: u32 = 0x1941_A469;
    pub const ATTACHED_FILE: u32 = 0x61A7;
    pub const FILE_NAME: u32 = 0x466E;
    pub const FILE_KIND: u32 = 0x4660;
    pub const FILE_DATA: u32 = 0x465C;
    /// Space that is not used.
    pub const VOID: u8 = 0xEC;
}

/// No track description and no subtitle is as large as this; a number that
/// says so is damage.
const LARGEST: u64 = 64 << 20;

/// Read at once. What comes between subtitles is mostly longer.
const AT_ONCE: usize = 16 << 10;

#[derive(Debug)]
pub enum Error {
    /// It is no Matroska file.
    Other,
    /// The way this track is packed is not known.
    Packed,
    Stopped,
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(error: io::Error) -> Self {
        Error::Io(error)
    }
}

/// How a track's frames are packed.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Packing {
    Zlib,
    /// The bytes all frames start with, left out.
    Head(Vec<u8>),
    Unknown,
}

/// A track of subtitles.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Track {
    pub number: u64,
    /// `None` for pictures of subtitles and other kinds KaniSub cannot edit.
    pub format: Option<Format>,
    /// Matroska's name of the kind, like `S_HDMV/PGS`.
    pub codec: String,
    /// Like `eng` or `pt-BR`; `und` when the file does not know.
    pub language: String,
    pub name: String,
    pub is_default: bool,
    pub is_forced: bool,
    private: Vec<u8>,
    /// In the order to undo them, and whether each is about the frames and
    /// about the private data.
    packing: Vec<(Packing, u64)>,
    duration: Option<u64>,
}

/// What came out of a track.
pub struct Taken {
    pub loaded: Loaded,
    /// The file ends or breaks before its end; what came before is there.
    pub is_cut: bool,
}

/// A frame of a track: when it shows, in nanoseconds, and its bytes.
struct Frame {
    start: i64,
    length: Option<u64>,
    data: Vec<u8>,
}

struct Element {
    id: u32,
    /// `None` when the file does not say, as in a live recording.
    size: Option<u64>,
}

/// A place in a file, moving forward.
struct Walk<R> {
    from: BufReader<R>,
    at: u64,
    len: u64,
}

fn broken() -> io::Error {
    io::ErrorKind::InvalidData.into()
}

impl<R: Read + Seek> Walk<R> {
    fn new(mut from: R) -> io::Result<Self> {
        let len = from.seek(SeekFrom::End(0))?;
        from.seek(SeekFrom::Start(0))?;
        Ok(Walk { from: BufReader::with_capacity(AT_ONCE, from), at: 0, len })
    }

    fn is_at_end(&mut self) -> io::Result<bool> {
        Ok(self.from.fill_buf()?.is_empty())
    }

    fn byte(&mut self) -> io::Result<u8> {
        let mut byte = [0];
        self.from.read_exact(&mut byte)?;
        self.at += 1;
        Ok(byte[0])
    }

    /// A number whose first byte says how long it is, with that mark or
    /// without. `None` when all its bits are set.
    fn number(&mut self, longest: u32, is_marked: bool) -> io::Result<Option<u64>> {
        let first = self.byte()?;
        let more = first.leading_zeros();
        if more >= longest {
            return Err(broken());
        }
        let mut value = u64::from(if is_marked { first } else { first & (0x7f >> more) });
        for _ in 0..more {
            value = value << 8 | u64::from(self.byte()?);
        }
        Ok((is_marked || value != (1 << (7 * (more + 1))) - 1).then_some(value))
    }

    fn element(&mut self) -> io::Result<Element> {
        let id = self.number(4, true)?.ok_or_else(broken)?;
        Ok(Element { id: u32::try_from(id).map_err(|_| broken())?, size: self.number(8, false)? })
    }

    fn skip(&mut self, by: u64) -> io::Result<()> {
        // Seeking goes past the end without a word.
        if by > self.len.saturating_sub(self.at) {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.from.seek_relative(i64::try_from(by).map_err(|_| broken())?)?;
        self.at += by;
        Ok(())
    }

    /// Goes to a place anywhere in the file.
    fn go(&mut self, to: u64) -> io::Result<()> {
        if to > self.len {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        self.from.seek(SeekFrom::Start(to))?;
        self.at = to;
        Ok(())
    }

    /// The next element, which has to end by `end`.
    fn element_until(&mut self, end: u64) -> io::Result<(u32, u64)> {
        let element = self.element()?;
        let size = element.size.filter(|size| self.at.checked_add(*size).is_some_and(|stop| stop <= end));
        Ok((element.id, size.ok_or_else(broken)?))
    }

    fn bytes(&mut self, count: u64) -> io::Result<Vec<u8>> {
        if count > LARGEST.min(self.len.saturating_sub(self.at)) {
            return Err(broken());
        }
        let mut bytes = vec![0; usize::try_from(count).map_err(|_| broken())?];
        self.from.read_exact(&mut bytes)?;
        self.at += count;
        Ok(bytes)
    }
}

/// The elements in `data`, up to the first that is broken.
fn elements(mut data: &[u8]) -> impl Iterator<Item = (u32, &[u8])> {
    std::iter::from_fn(move || {
        let mut walk =
            Walk { from: BufReader::with_capacity(16, io::Cursor::new(data)), at: 0, len: data.len() as u64 };
        let element = walk.element().ok()?;
        let rest = &data[usize::try_from(walk.at).ok()?..];
        let size = element.size.map_or(Some(rest.len()), |size| usize::try_from(size).ok())?;
        let inside = rest.get(..size)?;
        data = &rest[size..];
        Some((element.id, inside))
    })
}

fn unsigned(data: &[u8]) -> u64 {
    data.iter().take(8).fold(0, |value, byte| value << 8 | u64::from(*byte))
}

fn string(data: &[u8]) -> String {
    let end = data.iter().position(|byte| *byte == 0).unwrap_or(data.len());
    String::from_utf8_lossy(&data[..end]).trim().to_owned()
}

/// Which of the tracks' data an encoding is about.
const FRAMES: u64 = 1;
const PRIVATE: u64 = 2;

fn packing(data: &[u8]) -> Vec<(Packing, u64)> {
    let mut all: Vec<(u64, Packing, u64)> = elements(data)
        .filter(|(id, _)| *id == id::ENCODING)
        .map(|(_, data)| {
            let (mut order, mut scope, mut is_encrypted, mut algorithm, mut settings) =
                (0, FRAMES, false, 0, Vec::new());
            for (id, data) in elements(data) {
                match id {
                    id::ENCODING_ORDER => order = unsigned(data),
                    id::ENCODING_SCOPE => scope = unsigned(data),
                    id::ENCODING_KIND => is_encrypted = unsigned(data) != 0,
                    id::COMPRESSION => {
                        for (id, data) in elements(data) {
                            match id {
                                id::ALGORITHM => algorithm = unsigned(data),
                                id::SETTINGS => settings = data.to_vec(),
                                _ => {}
                            }
                        }
                    }
                    _ => {}
                }
            }
            let packing = match algorithm {
                _ if is_encrypted => Packing::Unknown,
                0 => Packing::Zlib,
                3 => Packing::Head(settings),
                _ => Packing::Unknown,
            };
            (order, packing, scope)
        })
        .collect();
    // The last one done is the first to undo.
    all.sort_by_key(|(order, ..)| std::cmp::Reverse(*order));
    all.into_iter().map(|(_, packing, scope)| (packing, scope)).collect()
}

/// `None` for what is no track of subtitles.
fn track(data: &[u8]) -> Option<Track> {
    let mut kind = 0;
    let mut bcp47 = String::new();
    let mut track = Track {
        number: 0,
        format: None,
        codec: String::new(),
        // What a file means that does not say.
        language: "eng".to_owned(),
        name: String::new(),
        is_default: true,
        is_forced: false,
        private: Vec::new(),
        packing: Vec::new(),
        duration: None,
    };
    for (id, data) in elements(data) {
        match id {
            id::NUMBER => track.number = unsigned(data),
            id::KIND => kind = unsigned(data),
            id::IS_DEFAULT => track.is_default = unsigned(data) != 0,
            id::IS_FORCED => track.is_forced = unsigned(data) != 0,
            id::DEFAULT_DURATION => track.duration = Some(unsigned(data)),
            id::NAME => track.name = string(data),
            id::LANGUAGE => track.language = string(data),
            id::LANGUAGE_BCP47 => bcp47 = string(data),
            id::CODEC => track.codec = string(data),
            id::PRIVATE => track.private = data.to_vec(),
            id::ENCODINGS => track.packing = packing(data),
            _ => {}
        }
    }
    if !bcp47.is_empty() {
        track.language = bcp47;
    }
    track.format = match track.codec.as_str() {
        "S_TEXT/ASS" | "S_ASS" => Some(Format::Ass),
        "S_TEXT/SSA" | "S_SSA" => Some(Format::Ssa),
        "S_TEXT/UTF8" | "S_TEXT/ASCII" => Some(Format::Srt),
        _ => None,
    };
    (kind == 17).then_some(track)
}

/// The tracks of subtitles in a file, in its order. They stand before the
/// pictures in nearly every file.
pub fn tracks(file: impl Read + Seek) -> Result<Vec<Track>, Error> {
    let mut walk = Walk::new(file)?;
    let first = walk.element().map_err(|_| Error::Other)?;
    if first.id != id::EBML {
        return Err(Error::Other);
    }
    walk.skip(first.size.ok_or(Error::Other)?).map_err(|_| Error::Other)?;
    while !walk.is_at_end()? {
        let element = walk.element()?;
        match (element.id, element.size) {
            (id::TRACKS, Some(size)) => {
                let data = walk.bytes(size)?;
                return Ok(elements(&data).filter(|(id, _)| *id == id::TRACK).filter_map(|(_, d)| track(d)).collect());
            }
            (id::SEGMENT, _) | (id::CLUSTER, None) => {}
            (_, Some(size)) => walk.skip(size)?,
            (_, None) => return Err(broken().into()),
        }
    }
    Ok(Vec::new())
}

/// The frame in a block when it is of `track`. Its time is still from the
/// start of the cluster.
fn frame(walk: &mut Walk<impl Read + Seek>, size: u64, track: u64) -> Result<Option<(i16, Vec<u8>)>, Error> {
    let start = walk.at;
    let number = walk.number(8, false)?;
    let left = size.checked_sub(walk.at - start).ok_or_else(broken)?;
    if number != Some(track) {
        walk.skip(left)?;
        return Ok(None);
    }
    let mut data = walk.bytes(left)?;
    if data.len() < 3 {
        return Err(broken().into());
    }
    let time = i16::from_be_bytes([data[0], data[1]]);
    // Several frames in one block have no times of their own, which no
    // subtitle can do without.
    if data[2] & 0b110 != 0 {
        return Err(Error::Packed);
    }
    data.drain(..3);
    Ok(Some((time, data)))
}

/// The frames of a track, and whether the file breaks off before its end.
/// `go_on` hears how much is done, from 0 to 1, and says whether to go on.
fn frames(
    file: impl Read + Seek,
    track: &Track,
    go_on: &mut dyn FnMut(f64) -> bool,
) -> Result<(Vec<Frame>, bool), Error> {
    let mut walk = Walk::new(file)?;
    let mut frames = Vec::new();
    let (mut scale, mut cluster) = (1_000_000_i64, 0_i64);
    let mut at_cluster = |walk: &mut Walk<_>, frames: &mut Vec<Frame>, count: &mut u32| -> Result<bool, Error> {
        // Asked often enough to stop at once.
        *count = count.wrapping_add(1);
        #[allow(clippy::cast_precision_loss, reason = "a share needs no more")]
        if (*count).is_multiple_of(256) && !go_on(walk.at as f64 / walk.len.max(1) as f64) {
            return Err(Error::Stopped);
        }
        if walk.is_at_end()? {
            return Ok(false);
        }
        let element = walk.element()?;
        let time = |relative: i16| cluster.saturating_add(i64::from(relative)).saturating_mul(scale);
        match (element.id, element.size) {
            (id::SEGMENT | id::CLUSTER, _) => {}
            (id::INFO, Some(size)) => {
                let data = walk.bytes(size)?;
                let found = elements(&data).find(|(id, _)| *id == id::SCALE).map(|(_, data)| unsigned(data));
                scale = found.and_then(|scale| i64::try_from(scale).ok()).unwrap_or(1_000_000);
            }
            (id::TIME, Some(size @ 0..=8)) => cluster = i64::try_from(unsigned(&walk.bytes(size)?)).unwrap_or(0),
            (id::SIMPLE_BLOCK, Some(size)) => {
                if let Some((relative, data)) = frame(walk, size, track.number)? {
                    frames.push(Frame { start: time(relative), length: track.duration, data });
                }
            }
            (id::GROUP, Some(size)) => {
                let end = walk.at + size;
                let (mut block, mut length) = (None, None);
                while walk.at < end {
                    let element = walk.element()?;
                    let size = element.size.ok_or_else(broken)?;
                    match element.id {
                        id::BLOCK => {
                            block = frame(walk, size, track.number)?;
                            if block.is_none() {
                                walk.skip(end.checked_sub(walk.at).ok_or_else(broken)?)?;
                            }
                        }
                        id::DURATION if size <= 8 => length = Some(unsigned(&walk.bytes(size)?)),
                        _ => walk.skip(size)?,
                    }
                }
                if let Some((relative, data)) = block {
                    let length = length.map(|length| length.saturating_mul(scale.unsigned_abs()));
                    frames.push(Frame { start: time(relative), length: length.or(track.duration), data });
                }
            }
            (_, Some(size)) => walk.skip(size)?,
            (_, None) => return Err(broken().into()),
        }
        Ok(true)
    };
    let mut count = 0;
    loop {
        match at_cluster(&mut walk, &mut frames, &mut count) {
            Ok(true) => {}
            Ok(false) => return Ok((frames, false)),
            Err(Error::Io(error)) if is_damage(&error) => return Ok((frames, true)),
            Err(error) => return Err(error),
        }
    }
}

impl Track {
    fn unpacked(&self, mut data: Vec<u8>, of: u64) -> Result<Vec<u8>, Error> {
        for (packing, scope) in &self.packing {
            if scope & of == 0 {
                continue;
            }
            data = match packing {
                Packing::Zlib => miniz_oxide::inflate::decompress_to_vec_zlib_with_limit(&data, LARGEST as usize)
                    .map_err(|_| Error::Packed)?,
                Packing::Head(head) => [head.as_slice(), &data].concat(),
                Packing::Unknown => return Err(Error::Packed),
            };
        }
        Ok(data)
    }

    /// Takes the subtitles out of the file the track is in.
    pub fn take(&self, file: impl Read + Seek, mut go_on: impl FnMut(f64) -> bool) -> Result<Taken, Error> {
        let format = self.format.ok_or(Error::Packed)?;
        let private = self.unpacked(self.private.clone(), PRIVATE)?;
        let (frames, is_cut) = frames(file, self, &mut go_on)?;
        let mut cues = Vec::with_capacity(frames.len());
        for (at, frame) in frames.iter().enumerate() {
            let text = self.unpacked(frame.data.clone(), FRAMES)?;
            let text = String::from_utf8_lossy(&text).trim_end_matches('\0').to_owned();
            // One that does not say how long it shows, shows until the next.
            let end = match frame.length.and_then(|length| i64::try_from(length).ok()) {
                Some(length) => frame.start.saturating_add(length),
                None => frames[at + 1..]
                    .iter()
                    .map(|next| next.start)
                    .find(|next| *next > frame.start)
                    .unwrap_or(frame.start.saturating_add(UNTIL)),
            };
            cues.push((Span { start: ms(frame.start), end: ms(end) }, text));
        }
        let loaded = if format == Format::Srt { of_srt(cues) } else { of_script(&private, cues) };
        Ok(Taken { loaded, is_cut })
    }
}

/// How long a last line shows that does not say.
const UNTIL: i64 = 5_000_000_000;

fn ms(nanoseconds: i64) -> i32 {
    i32::try_from((nanoseconds + 500_000).div_euclid(1_000_000)).unwrap_or(i32::MAX).max(0)
}

fn of_srt(cues: Vec<(Span, String)>) -> Loaded {
    let mut document = ass::template();
    document.insert(0, cues.into_iter().map(|(span, text)| (span, srt::line(&text))));
    Loaded { document, warnings: Vec::new() }
}

/// A frame has the fields of a line without its times, after its place in the
/// script it was made of.
fn of_script(private: &[u8], cues: Vec<(Span, String)>) -> Loaded {
    let head = String::from_utf8_lossy(private);
    let mut loaded = ass::read(head.trim_end_matches('\0'))
        .unwrap_or_else(|_| Loaded { document: ass::template(), warnings: Vec::new() });
    let mut lines: Vec<(Option<i64>, (Span, Line))> = cues
        .into_iter()
        .filter_map(|(span, text)| {
            let (order, rest) = text.split_once(',')?;
            let (layer, rest) = rest.split_once(',')?;
            // A line has one row.
            let rest = rest.trim_end_matches(['\r', '\n']).replace("\r\n", "\\N").replace(['\r', '\n'], "\\N");
            let row = format!("Dialogue: {layer},0:00:00.00,0:00:00.00,{rest}");
            let (_, line) = ass::lines_from_text(&row).pop()?;
            Some((order.trim().parse().ok(), (span, line)))
        })
        .collect();
    // Files put together after one another count again from the start; there
    // the order of the file is the better one.
    let mut orders: Vec<_> = lines.iter().map(|(order, _)| *order).collect();
    orders.sort_unstable();
    if orders.first().is_some_and(Option::is_some) && orders.windows(2).all(|pair| pair[0] != pair[1]) {
        lines.sort_by_key(|(order, _)| *order);
    }
    let document: &mut Document = &mut loaded.document;
    document.insert(document.len(), lines.into_iter().map(|(_, line)| line));
    loaded
}

/// A file attached to a Matroska file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Attachment {
    /// As the file says it. It comes from a stranger: see
    /// [`crate::attachment::safe_name`].
    pub name: String,
    /// The kind it says it is, like `font/ttf`.
    pub kind: String,
    pub size: u64,
    /// Where its bytes are.
    at: u64,
}

/// What is attached to a file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Attached {
    pub files: Vec<Attachment>,
    /// The file breaks off or is damaged, or has more than anyone attaches:
    /// there may be others.
    pub is_cut: bool,
}

/// Nobody attaches more files. One that says so is there to take memory.
const MOST_FILES: usize = 4096;
/// The same for a name, in bytes, and for a table of contents.
const LONGEST_NAME: u64 = 4096;
const LARGEST_CONTENTS: u64 = 1 << 20;

/// The files attached to a file. The table of contents tells where they are;
/// only where there is none, or it is wrong, is the whole file gone through.
/// None of them is read.
pub fn attachments(file: impl Read + Seek, mut go_on: impl FnMut() -> bool) -> Result<Attached, Error> {
    let mut walk = Walk::new(file)?;
    let (mut search, until_pictures) = Search::quick(&mut walk, &mut go_on)?;
    if let Some(pictures) = until_pictures
        && (search.is_wrong || !search.has_contents)
        && search.found.files.is_empty()
    {
        walk.go(pictures)?;
        search.walk(&mut walk, false, &mut go_on)?;
    }
    Ok(search.found)
}

/// Bytes to read in a file instead of those that are there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Instead {
    pub at: u64,
    pub bytes: Vec<u8>,
}

/// What makes the attached files of a file unused space, and moves nothing
/// else: for a reader that would take all of them into memory. Only those
/// before the pictures or in the table of contents, for no reader looks
/// further.
pub fn without_attachments(file: impl Read + Seek) -> Result<Vec<Instead>, Error> {
    let (search, _) = Search::quick(&mut Walk::new(file)?, &mut || true)?;
    Ok(search.sections.into_iter().map(|(at, inside, size)| unused(at, inside - at, size)).collect())
}

/// The start of unused space as long as an element of this `size` after a
/// `head` of at least five bytes.
fn unused(at: u64, head: u64, size: u64) -> Instead {
    let digits = (head - 1).min(8);
    let size = size + head - 1 - digits;
    let mut bytes = vec![id::VOID];
    bytes.extend_from_slice(&(size | 1 << (7 * digits)).to_be_bytes()[8 - digits as usize..]);
    Instead { at, bytes }
}

impl Search {
    /// Looks before the pictures and where the table of contents says. Where
    /// the pictures start, if there are any.
    fn quick(walk: &mut Walk<impl Read + Seek>, go_on: &mut dyn FnMut() -> bool) -> Result<(Self, Option<u64>), Error> {
        let first = walk.element().map_err(|_| Error::Other)?;
        if first.id != id::EBML {
            return Err(Error::Other);
        }
        walk.skip(first.size.ok_or(Error::Other)?).map_err(|_| Error::Other)?;
        let mut search = Search::default();
        let until_pictures = search.walk(walk, true, go_on)?;
        let mut at = 0;
        while let Some(&place) = search.places.get(at) {
            at += 1;
            if search.visited.contains(&place) {
                continue;
            }
            match walk.go(place).and_then(|()| Ok((place, walk.element()?))) {
                Ok((_, Element { id: id::ATTACHMENTS | id::SEEK_HEAD, size: Some(_) })) => {
                    walk.go(place)?;
                    search.one(walk)?;
                }
                _ => search.is_wrong = true,
            }
        }
        Ok((search, until_pictures))
    }
}

/// A search for attachments.
#[derive(Default)]
struct Search {
    found: Attached,
    /// Where each section of them starts, where its inside does, and the size
    /// of that.
    sections: Vec<(u64, u64, u64)>,
    /// Where the inside of the segment starts, which places are counted from.
    base: u64,
    /// Where the table of contents says there is more, and where this was.
    places: Vec<u64>,
    visited: Vec<u64>,
    has_contents: bool,
    is_wrong: bool,
}

impl Search {
    /// Goes on from here to the end, or to the first pictures, whose place is
    /// returned.
    fn walk(
        &mut self,
        walk: &mut Walk<impl Read + Seek>,
        to_pictures: bool,
        go_on: &mut dyn FnMut() -> bool,
    ) -> Result<Option<u64>, Error> {
        loop {
            if !go_on() {
                return Err(Error::Stopped);
            }
            if walk.is_at_end()? {
                return Ok(None);
            }
            let start = walk.at;
            match self.one(walk) {
                Ok(id::CLUSTER) if to_pictures => return Ok(Some(start)),
                Ok(_) => {}
                Err(error) if is_damage(&error) => {
                    self.found.is_cut = true;
                    return Ok(None);
                }
                Err(error) => return Err(error.into()),
            }
        }
    }

    /// Reads or steps over the element that starts here, and says which it
    /// was.
    fn one(&mut self, walk: &mut Walk<impl Read + Seek>) -> io::Result<u32> {
        let start = walk.at;
        let element = walk.element()?;
        match (element.id, element.size) {
            (id::SEGMENT, _) => self.base = walk.at,
            (id::CLUSTER, None) => {}
            (id::SEEK_HEAD, Some(size @ 0..=LARGEST_CONTENTS)) => {
                self.visited.push(start);
                let data = walk.bytes(size)?;
                self.contents(&data);
            }
            (id::ATTACHMENTS, Some(size)) => {
                self.visited.push(start);
                let end = walk.at.checked_add(size).ok_or_else(broken)?;
                if end <= walk.len {
                    self.sections.push((start, walk.at, size));
                }
                self.files(walk, end)?;
            }
            (_, Some(size)) => walk.skip(size)?,
            (_, None) => return Err(broken()),
        }
        Ok(element.id)
    }

    fn contents(&mut self, data: &[u8]) {
        for (_, seek) in elements(data).filter(|(id, _)| *id == id::SEEK) {
            self.has_contents = true;
            let part = |wanted| elements(seek).find(|(id, _)| *id == wanted).map(|(_, data)| unsigned(data));
            let (Some(what), Some(position)) = (part(id::SEEK_ID), part(id::SEEK_POSITION)) else { continue };
            if [id::ATTACHMENTS, id::SEEK_HEAD].map(u64::from).contains(&what) && self.places.len() < 64 {
                self.places.push(self.base.saturating_add(position));
            }
        }
    }

    /// The attached files up to `end`.
    fn files(&mut self, walk: &mut Walk<impl Read + Seek>, end: u64) -> io::Result<()> {
        while walk.at < end {
            let (id, size) = walk.element_until(end)?;
            if id != id::ATTACHED_FILE {
                walk.skip(size)?;
                continue;
            }
            if self.found.files.len() == MOST_FILES {
                self.found.is_cut = true;
                return walk.skip(end - walk.at);
            }
            let end = walk.at + size;
            let (mut name, mut kind, mut data) = (String::new(), String::new(), None);
            while walk.at < end {
                let (id, size) = walk.element_until(end)?;
                match id {
                    id::FILE_NAME if size <= LONGEST_NAME => name = string(&walk.bytes(size)?),
                    id::FILE_KIND if size <= LONGEST_NAME => kind = string(&walk.bytes(size)?),
                    id::FILE_DATA => {
                        data = Some((walk.at, size));
                        walk.skip(size)?;
                    }
                    _ => walk.skip(size)?,
                }
            }
            if let Some((at, size)) = data {
                self.found.files.push(Attachment { name, kind, size, at });
            }
        }
        Ok(())
    }
}

/// A download that stopped, or damage: what came before it is good.
fn is_damage(error: &io::Error) -> bool {
    matches!(error.kind(), io::ErrorKind::UnexpectedEof | io::ErrorKind::InvalidData)
}

impl Attachment {
    /// Whether it says it is a font.
    pub fn is_font(&self) -> bool {
        const KINDS: [&str; 8] = [
            "application/x-truetype-font",
            "application/x-truetype-collection",
            "application/x-font-ttf",
            "application/x-font-otf",
            "application/x-font",
            "application/vnd.ms-opentype",
            "application/font-sfnt",
            "application/font",
        ];
        let kind = self.kind.to_ascii_lowercase();
        kind.starts_with("font/") || KINDS.contains(&kind.as_str()) || crate::attachment::has_name_of_font(&self.name)
    }

    /// Its bytes one after another, from the file it was found in.
    pub fn open<R: Read + Seek>(&self, mut file: R) -> io::Result<io::Take<R>> {
        file.seek(SeekFrom::Start(self.at))?;
        Ok(file.take(self.size))
    }

    /// All of them.
    pub fn read(&self, file: impl Read + Seek) -> io::Result<Vec<u8>> {
        // Memory is taken as the bytes come, not as the file says.
        let mut bytes = Vec::new();
        self.open(file)?.read_to_end(&mut bytes)?;
        if bytes.len() as u64 == self.size { Ok(bytes) } else { Err(io::ErrorKind::UnexpectedEof.into()) }
    }
}

#[cfg(test)]
mod tests {
    use std::io::Cursor;

    use super::*;

    fn element(id: u32, inside: &[u8]) -> Vec<u8> {
        let number = id.to_be_bytes();
        let mut out = number[number.iter().position(|b| *b != 0).unwrap()..].to_vec();
        out.extend(((inside.len() as u64) | 1 << 56).to_be_bytes());
        out.extend(inside);
        out
    }

    fn all(parts: &[Vec<u8>]) -> Vec<u8> {
        parts.concat()
    }

    fn track_of(number: u8, codec: &str, more: &[Vec<u8>]) -> Vec<u8> {
        let known = [element(id::NUMBER, &[number]), element(id::KIND, &[17]), element(id::CODEC, codec.as_bytes())];
        element(id::TRACK, &[all(&known), all(more)].concat())
    }

    fn block(track: u8, time: i16, length: Option<u8>, data: &[u8]) -> Vec<u8> {
        let mut inside = vec![0x80 | track];
        inside.extend(time.to_be_bytes());
        inside.push(0);
        inside.extend(data);
        match length {
            Some(length) => element(id::GROUP, &all(&[element(id::BLOCK, &inside), element(id::DURATION, &[length])])),
            None => element(id::SIMPLE_BLOCK, &inside),
        }
    }

    fn file(tracks: &[Vec<u8>], clusters: &[(u8, Vec<Vec<u8>>)]) -> Vec<u8> {
        let mut inside = element(id::INFO, &element(id::SCALE, &1_000_000_u32.to_be_bytes()));
        inside.extend(element(id::TRACKS, &all(tracks)));
        for (time, blocks) in clusters {
            inside.extend(element(id::CLUSTER, &all(&[element(id::TIME, &[*time]), all(blocks)])));
        }
        all(&[element(id::EBML, &element(0x4282, b"matroska")), element(id::SEGMENT, &inside)])
    }

    fn texts(file: &[u8], at: usize) -> Vec<(i32, i32, String)> {
        let track = &tracks(Cursor::new(file)).unwrap()[at];
        let taken = track.take(Cursor::new(file), |_| true).unwrap();
        taken.loaded.document.iter().map(|(span, line)| (span.start, span.end, line.text.to_string())).collect()
    }

    #[test]
    fn tracks_say_what_they_are() {
        let file = file(
            &[
                track_of(1, "S_TEXT/ASS", &[element(id::NAME, "ไทย".as_bytes()), element(id::LANGUAGE, b"tha\0")]),
                track_of(2, "S_TEXT/UTF8", &[element(id::IS_DEFAULT, &[0]), element(id::LANGUAGE_BCP47, b"pt-BR")]),
                track_of(3, "S_HDMV/PGS", &[element(id::IS_FORCED, &[1])]),
                element(id::TRACK, &all(&[element(id::NUMBER, &[4]), element(id::KIND, &[1])])),
            ],
            &[],
        );
        let tracks = tracks(Cursor::new(&file)).unwrap();
        let said: Vec<_> = tracks
            .iter()
            .map(|t| (t.format, t.language.as_str(), t.name.as_str(), t.is_default, t.is_forced))
            .collect();
        assert_eq!(
            said,
            [
                (Some(Format::Ass), "tha", "ไทย", true, false),
                (Some(Format::Srt), "pt-BR", "", false, false),
                (None, "eng", "", true, true),
            ]
        );
    }

    #[test]
    fn lines_stand_in_the_order_of_their_script() {
        let head = b"[Script Info]\r\nTitle: a\r\n\r\n[V4+ Styles]\r\n\r\n[Events]\r\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n";
        let file = file(
            &[track_of(1, "S_TEXT/ASS", &[element(id::PRIVATE, head)]), track_of(2, "V", &[])],
            &[
                (
                    10,
                    vec![
                        block(2, 0, None, &[0; 40_000]),
                        block(1, 5, Some(20), b"1,3,Default,A,1,2,3,,{\\i1}second, with comma"),
                    ],
                ),
                (90, vec![block(1, -10, Some(20), b"0,0,Default,,0,0,0,,first")]),
            ],
        );
        assert_eq!(texts(&file, 0), [(80, 100, "first".into()), (15, 35, "{\\i1}second, with comma".into())]);
        let track = &tracks(Cursor::new(&file)).unwrap()[0];
        let document = track.take(Cursor::new(&file), |_| true).unwrap().loaded.document;
        let line = document.line(1).unwrap();
        assert_eq!((line.layer, &*line.actor, line.margins), (3, "A", [1, 2, 3]));
        let written = ass::write(&document);
        assert!(written.trim_start_matches('\u{feff}').starts_with("[Script Info]\r\nTitle: a\r\n"), "{written}");
    }

    #[test]
    fn ssa_stays_ssa() {
        let head = b"[Script Info]\r\nScriptType: v4.00\r\n\r\n[V4 Styles]\r\nFormat: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, TertiaryColour, BackColour, Bold, Italic, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, AlphaLevel, Encoding\r\nStyle: Sign,Arial,20,65535,0,0,0,0,0,1,2,1,2,10,10,10,0,0\r\n\r\n[Events]\r\nFormat: Marked, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\r\n\0";
        let file = file(
            &[track_of(1, "S_TEXT/SSA", &[element(id::PRIVATE, head)])],
            &[(7, vec![block(1, 0, Some(20), b"0,Marked=0,Sign,B,0,0,0,,one")])],
        );
        assert_eq!(texts(&file, 0), [(7, 27, "one".into())]);
        let track = &tracks(Cursor::new(&file)).unwrap()[0];
        let written = Format::Ssa.write(&track.take(Cursor::new(&file), |_| true).unwrap().loaded.document);
        assert!(written.contains("Style: Sign,Arial,20,65535"), "{written}");
        assert!(written.contains("Dialogue: Marked=0,0:00:00.01,0:00:00.03,Sign,B,"), "{written}");
    }

    #[test]
    fn scripts_put_after_one_another_keep_the_order_of_the_file() {
        let of = |time, order: &str| block(1, time, Some(5), format!("{order},0,Default,,0,0,0,,{time}").as_bytes());
        let file =
            file(&[track_of(1, "S_TEXT/ASS", &[])], &[(0, vec![of(1, "0"), of(2, "1"), of(3, "0"), of(4, "1")])]);
        assert_eq!(texts(&file, 0).iter().map(|line| line.0).collect::<Vec<_>>(), [1, 2, 3, 4]);
    }

    #[test]
    fn srt_with_tags_and_without_a_length() {
        let file = file(
            &[track_of(1, "S_TEXT/UTF8", &[])],
            &[(0, vec![block(1, 5, None, "<i>หนึ่ง</i>\r\nสอง".as_bytes()), block(1, 50, None, b"3")])],
        );
        assert_eq!(texts(&file, 0), [(5, 50, "{\\i1}หนึ่ง{\\i}\\Nสอง".into()), (50, 5050, "3".into())]);
    }

    #[test]
    fn packed_frames() {
        let zlib = miniz_oxide::deflate::compress_to_vec_zlib(b"packed", 6);
        let encodings = |parts: &[Vec<u8>]| {
            vec![element(id::ENCODINGS, &element(id::ENCODING, &element(id::COMPRESSION, &all(parts))))]
        };
        let head = encodings(&[element(id::ALGORITHM, &[3]), element(id::SETTINGS, b"he")]);
        let file = file(
            &[
                track_of(1, "S_TEXT/UTF8", &encodings(&[])),
                track_of(2, "S_TEXT/UTF8", &head),
                track_of(3, "S_TEXT/UTF8", &encodings(&[element(id::ALGORITHM, &[1])])),
            ],
            &[(0, vec![block(1, 1, Some(1), &zlib), block(2, 1, Some(1), b"llo"), block(3, 1, Some(1), b"?")])],
        );
        assert_eq!((&*texts(&file, 0)[0].2, &*texts(&file, 1)[0].2), ("packed", "hello"));
        let track = &tracks(Cursor::new(&file)).unwrap()[2];
        assert!(matches!(track.take(Cursor::new(&file), |_| true), Err(Error::Packed)));
    }

    /// Whatever is cut or changed, the lines before it come out and nothing
    /// panics.
    #[test]
    fn damage() {
        let of = |time| block(1, time, Some(5), b"text");
        let whole = file(&[track_of(1, "S_TEXT/UTF8", &[])], &[(0, vec![of(1), of(2)]), (9, vec![of(3)])]);
        let track = &tracks(Cursor::new(&whole)).unwrap()[0];
        let mut most = 0;
        for end in 0..whole.len() {
            if let Ok(taken) = track.take(Cursor::new(&whole[..end]), |_| true) {
                assert!(taken.loaded.document.len() >= most);
                most = taken.loaded.document.len();
            }
            let _ = tracks(Cursor::new(&whole[..end]));
        }
        assert_eq!(most, 2);
        for at in 0..whole.len() {
            for value in [0, 0x7f, 0xff] {
                let mut bytes = whole.clone();
                bytes[at] = value;
                let _ = tracks(Cursor::new(&bytes));
                let _ = track.take(Cursor::new(&bytes), |_| true);
            }
        }
        assert!(matches!(tracks(Cursor::new(b"RIFF....AVI ")), Err(Error::Other)));
    }

    #[test]
    fn it_can_be_stopped() {
        let blocks = (0..1000).map(|time| block(1, time, Some(5), b"text")).collect();
        let file = file(&[track_of(1, "S_TEXT/UTF8", &[])], &[(0, blocks)]);
        let track = &tracks(Cursor::new(&file)).unwrap()[0];
        let mut last = 0.0;
        let stopped = track.take(Cursor::new(&file), |done| {
            assert!(done > last && done <= 1.0);
            last = done;
            done < 0.5
        });
        assert!(matches!(stopped, Err(Error::Stopped)));
    }

    fn attached(name: &str, kind: &str, data: &[u8]) -> Vec<u8> {
        element(
            id::ATTACHED_FILE,
            &all(&[
                element(id::FILE_NAME, name.as_bytes()),
                element(id::FILE_KIND, kind.as_bytes()),
                element(id::FILE_DATA, data),
            ]),
        )
    }

    fn contents(what: u32, position: u64) -> Vec<u8> {
        let seek =
            all(&[element(id::SEEK_ID, &what.to_be_bytes()), element(id::SEEK_POSITION, &position.to_be_bytes())]);
        element(id::SEEK_HEAD, &element(id::SEEK, &seek))
    }

    /// The parts of a segment, in one file.
    fn segment(parts: &[Vec<u8>]) -> Vec<u8> {
        all(&[element(id::EBML, &element(0x4282, b"matroska")), element(id::SEGMENT, &all(parts))])
    }

    fn names(file: &[u8]) -> Vec<String> {
        let found = attachments(Cursor::new(file), || true).unwrap();
        found.files.into_iter().map(|file| file.name).collect()
    }

    fn cluster(blocks: u8) -> Vec<u8> {
        element(id::CLUSTER, &all(&(0..blocks).map(|_| block(1, 0, None, &[7; 100])).collect::<Vec<_>>()))
    }

    #[test]
    fn attached_files_wherever_they_are() {
        let fonts = || {
            element(id::ATTACHMENTS, &all(&[attached("a.ttf", "font/ttf", b"one"), attached("b.txt", "text/x", b"")]))
        };
        let (head, clusters) = (contents(id::ATTACHMENTS, 0).len(), cluster(9));
        let before = segment(&[fonts(), clusters.clone()]);
        let after = segment(&[contents(id::ATTACHMENTS, (head + clusters.len()) as u64), clusters.clone(), fonts()]);
        let unsaid = segment(&[clusters.clone(), fonts()]);
        let wrong = segment(&[contents(id::ATTACHMENTS, 3), clusters.clone(), fonts()]);
        // One table of contents leads to the next.
        let far = (2 * head + clusters.len()) as u64;
        let chained = segment(&[
            contents(id::SEEK_HEAD, (head + clusters.len()) as u64),
            clusters.clone(),
            contents(id::ATTACHMENTS, far),
            fonts(),
        ]);
        for file in [before, after, unsaid, wrong, chained] {
            let found = attachments(Cursor::new(&file), || true).unwrap();
            assert!(!found.is_cut);
            let said: Vec<_> = found.files.iter().map(|f| (f.name.as_str(), f.size, f.is_font())).collect();
            assert_eq!(said, [("a.ttf", 3, true), ("b.txt", 0, false)]);
            assert_eq!(found.files[0].read(Cursor::new(&file)).unwrap(), b"one");
        }
        assert!(names(&segment(&[contents(id::TRACKS, 0), clusters])).is_empty());
    }

    #[test]
    fn attached_files_as_unused_space() {
        let fonts = element(id::ATTACHMENTS, &attached("a.ttf", "font/ttf", &[5; 300]));
        let (head, clusters) = (contents(id::ATTACHMENTS, 0).len(), cluster(9));
        let before = segment(&[fonts.clone(), clusters.clone()]);
        let after = segment(&[contents(id::ATTACHMENTS, (head + clusters.len()) as u64), clusters.clone(), fonts]);
        for file in [before, after] {
            let instead = without_attachments(Cursor::new(&file)).unwrap();
            let [Instead { at, bytes }] = &instead[..] else { panic!("{instead:?}") };
            let mut changed = file.clone();
            changed[*at as usize..][..bytes.len()].copy_from_slice(bytes);
            // The same elements, with the space in place of the files.
            let parts = |file: &[u8]| {
                let mut walk = Walk::new(Cursor::new(file.to_vec())).unwrap();
                let mut parts = Vec::new();
                while !walk.is_at_end().unwrap() {
                    let start = walk.at;
                    let Element { id, size } = walk.element().unwrap();
                    if id != id::SEGMENT {
                        walk.skip(size.unwrap()).unwrap();
                    }
                    parts.push((start, if id == id::ATTACHMENTS { id::VOID.into() } else { id }));
                }
                parts
            };
            assert_eq!(parts(&changed), parts(&file));
            assert!(names(&changed).is_empty());
        }
        assert!(without_attachments(Cursor::new(segment(&[clusters]))).unwrap().is_empty());
        // However long the head is that they have.
        for digits in 1..=8_u32 {
            let size = 100_u64;
            let Instead { bytes, .. } = unused(0, 4 + u64::from(digits), size);
            let mut whole = bytes;
            whole.resize((4 + u64::from(digits) + size) as usize, 0);
            let all = whole.len() as u64;
            let mut walk = Walk::new(Cursor::new(whole)).unwrap();
            let Element { id, size } = walk.element().unwrap();
            assert_eq!((id, walk.at + size.unwrap()), (id::VOID.into(), all));
        }
    }

    #[test]
    fn contents_that_lead_in_a_circle() {
        let head = contents(id::SEEK_HEAD, 0);
        let more = contents(id::SEEK_HEAD, 0).len() as u64;
        assert!(names(&segment(&[contents(id::SEEK_HEAD, more), head, cluster(1)])).is_empty());
        assert!(names(&segment(&[contents(id::ATTACHMENTS, u64::MAX), cluster(1)])).is_empty());
    }

    #[test]
    fn attached_files_that_are_cut_or_lie() {
        let whole = segment(&[
            element(id::ATTACHMENTS, &all(&[attached("a", "", b"one"), attached("b", "", b"two")])),
            cluster(1),
        ]);
        for end in 0..whole.len() {
            if let Ok(found) = attachments(Cursor::new(&whole[..end]), || true) {
                for file in &found.files {
                    assert_eq!(file.read(Cursor::new(&whole[..end])).unwrap().len(), 3);
                }
            }
        }
        for at in 0..whole.len() {
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut bytes = whole.clone();
                bytes[at] = value;
                if let Ok(found) = attachments(Cursor::new(&bytes), || true) {
                    for file in &found.files {
                        assert!(file.size <= bytes.len() as u64);
                        let _ = file.read(Cursor::new(&bytes));
                    }
                }
            }
        }
        // A size far beyond the file.
        let mut inside = vec![0x46, 0x5C, 0x01];
        inside.extend([0xff, 0xff, 0xff, 0xff, 0xff, 0xfe, 0xff]);
        let lie = segment(&[element(id::ATTACHMENTS, &element(id::ATTACHED_FILE, &inside))]);
        assert_eq!(attachments(Cursor::new(&lie), || true).unwrap(), Attached { files: Vec::new(), is_cut: true });
        // So many that the list alone would fill the memory.
        let many = segment(&[element(id::ATTACHMENTS, &attached("", "", b"").repeat(MOST_FILES + 5))]);
        let found = attachments(Cursor::new(&many), || true).unwrap();
        assert!(found.is_cut && found.files.len() == MOST_FILES);
    }

    #[test]
    fn a_search_for_attached_files_stops() {
        let file = segment(&vec![cluster(1); 50]);
        let mut left = 10;
        let stopped = attachments(Cursor::new(&file), || {
            left -= 1;
            left > 0
        });
        assert!(matches!(stopped, Err(Error::Stopped)));
        assert!(matches!(attachments(Cursor::new(b"RIFF....AVI "), || true), Err(Error::Other)));
    }
}
