//! Matroska files without what is attached to them.
//!
//! FFmpeg keeps three copies of every attached file for as long as the file
//! is open, and KaniSub has it open several times: the fonts of a film can
//! take more memory than everything else. It has no option against it, so it
//! gets such a file through here, where they are unused space. KaniSub takes
//! them itself: `kanisub_core::matroska::attachments`.

use std::ffi::{c_int, c_void};
use std::fs::File;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::ptr::{null, null_mut};

use kanisub_core::matroska::{Instead, without_attachments};

use super::Ffmpeg;
use super::abi::{self, field, format, reader, set_field};
use super::input::Ptr;

/// As much as FFmpeg reads of a file at once.
const AT_ONCE: usize = 32 << 10;

struct Parts {
    file: File,
    at: u64,
    len: u64,
    instead: Vec<Instead>,
}

impl Parts {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        let count = self.file.read(into)?;
        for Instead { at, bytes } in &self.instead {
            let (from, to) = (self.at.max(*at), (self.at + count as u64).min(at + bytes.len() as u64));
            if from < to {
                into[(from - self.at) as usize..(to - self.at) as usize]
                    .copy_from_slice(&bytes[(from - at) as usize..(to - at) as usize]);
            }
        }
        self.at += count as u64;
        Ok(count)
    }

    fn seek(&mut self, by: i64, how: c_int) -> io::Result<u64> {
        let to = match how & !abi::SEEK_FORCE {
            abi::SEEK_SIZE => return Ok(self.len),
            0 => SeekFrom::Start(u64::try_from(by).map_err(|_| io::ErrorKind::InvalidInput)?),
            1 => SeekFrom::Current(by),
            2 => SeekFrom::End(by),
            _ => return Err(io::ErrorKind::InvalidInput.into()),
        };
        self.at = self.file.seek(to)?;
        Ok(self.at)
    }
}

/// `EIO`, for what FFmpeg cannot do anything about.
const FAILED: c_int = -5;

unsafe extern "C" fn read(parts: *mut c_void, into: *mut u8, count: c_int) -> c_int {
    // SAFETY: FFmpeg hands back what `Lean::open` gave it, from one thread at
    // a time, with room for this many bytes.
    let (parts, into) =
        unsafe { (&mut *parts.cast::<Parts>(), std::slice::from_raw_parts_mut(into, count.max(0) as usize)) };
    match parts.read(into) {
        Ok(0) => abi::END,
        Ok(count) => count as c_int,
        Err(_) => FAILED,
    }
}

unsafe extern "C" fn seek(parts: *mut c_void, by: i64, how: c_int) -> i64 {
    // SAFETY: as above.
    let parts = unsafe { &mut *parts.cast::<Parts>() };
    parts.seek(by, how).map_or(FAILED.into(), |at| at as i64)
}

/// What FFmpeg reads such a file through.
pub struct Lean {
    ffmpeg: &'static Ffmpeg,
    reader: Ptr,
    parts: *mut Parts,
}

impl Lean {
    /// Nothing for a file with nothing attached, or that cannot be read:
    /// FFmpeg reads those itself, and says what is wrong.
    pub fn open(ffmpeg: &'static Ffmpeg, path: &Path) -> Option<Self> {
        let mut file = File::open(path).ok()?;
        let instead = without_attachments(&file).ok().filter(|instead| !instead.is_empty())?;
        let len = file.seek(SeekFrom::End(0)).ok()?;
        file.seek(SeekFrom::Start(0)).ok()?;
        let parts = Box::into_raw(Box::new(Parts { file, at: 0, len, instead }));
        // SAFETY: FFmpeg's own memory as it wants it, and `parts` lives until
        // this is dropped. Freeing copes with null.
        unsafe {
            let buffer = (ffmpeg.call.av_malloc)(AT_ONCE);
            let reader = if buffer.is_null() {
                null_mut()
            } else {
                (ffmpeg.call.avio_alloc_context)(buffer, AT_ONCE as c_int, 0, parts.cast(), read, null(), seek)
            };
            if reader.is_null() {
                (ffmpeg.call.av_free)(buffer);
                drop(Box::from_raw(parts));
                return None;
            }
            Some(Lean { ffmpeg, reader, parts })
        }
    }

    /// A new file for FFmpeg to open that is read through this; null without
    /// memory. This has to live longer.
    pub fn context(&self) -> Ptr {
        // SAFETY: a field meant to be set before opening.
        unsafe {
            let context = (self.ffmpeg.call.avformat_alloc_context)();
            if !context.is_null() {
                set_field(context, format::READER, self.reader);
            }
            context
        }
    }
}

impl Drop for Lean {
    fn drop(&mut self) {
        // SAFETY: made in `open` and freed only here. The buffer may be
        // another by now.
        unsafe {
            (self.ffmpeg.call.av_free)(field(self.reader, reader::BUFFER));
            (self.ffmpeg.call.avio_context_free)(&mut self.reader);
            drop(Box::from_raw(self.parts));
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::super::input::Input;
    use super::*;

    fn data(name: &str) -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data").join(name)
    }

    #[test]
    fn ffmpeg_sees_nothing_attached() {
        let ffmpeg = crate::ffmpeg::get().unwrap_or_else(|e| panic!("{e}. Run tools/ffmpeg/fetch.ps1 first."));
        for name in ["attached.mkv", "attached-last.mkv"] {
            assert!(Lean::open(ffmpeg, &data(name)).is_some(), "{name}");
            assert_eq!(Input::open(ffmpeg, &data(name)).unwrap().streams().len(), 1, "{name}");
        }
        assert!(Lean::open(ffmpeg, &data("variable.mkv")).is_none());
    }

    #[test]
    fn a_file_it_cannot_open_is_an_error() {
        let ffmpeg = crate::ffmpeg::get().unwrap();
        let whole = std::fs::read(data("attached.mkv")).unwrap();
        // Up to right after the font: nothing to show, but it is attached.
        let end = whole.windows(4).position(|four| four == [0x1F, 0x43, 0xB6, 0x75]).unwrap();
        let path = std::env::temp_dir().join(format!("kanisub-test-lean-{}.mkv", std::process::id()));
        std::fs::write(&path, [&whole[..4], &[0xFF; 60], &whole[64..end]].concat()).unwrap();
        assert!(Input::open(ffmpeg, &path).is_err());
        std::fs::write(&path, &whole[..end]).unwrap();
        let _ = Input::open(ffmpeg, &path);
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn what_is_read_instead_may_lie_across_two_readings() {
        let path = std::env::temp_dir().join(format!("kanisub-test-parts-{}", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let instead = vec![Instead { at: 3, bytes: b"abcd".to_vec() }];
        let mut parts = Parts { file: File::open(&path).unwrap(), at: 0, len: 10, instead };
        for step in 1..=10 {
            assert_eq!(parts.seek(0, abi::SEEK_FORCE).unwrap(), 0);
            let (mut all, mut some) = (Vec::new(), vec![0; step]);
            while let count @ 1.. = parts.read(&mut some).unwrap() {
                all.extend_from_slice(&some[..count]);
            }
            assert_eq!(all, b"012abcd789", "{step}");
        }
        assert_eq!((parts.seek(0, abi::SEEK_SIZE).unwrap(), parts.seek(-5, 2).unwrap()), (10, 5));
        assert!(parts.seek(-1, 0).is_err());
        drop(parts);
        std::fs::remove_file(&path).unwrap();
    }
}
