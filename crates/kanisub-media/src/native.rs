//! WAV, FLAC and Ogg Vorbis, decoded in Rust by Symphonia. These say exactly
//! where every packet belongs, so any part can be read at once.

use std::fs::File;
use std::io::Read;
use std::path::Path;

use symphonia::core::codecs::audio::{AudioDecoder, AudioDecoderOptions};
use symphonia::core::formats::probe::Hint;
use symphonia::core::formats::{FormatOptions, FormatReader, SeekMode, SeekTo, TrackType};
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::units::Timestamp;

use crate::sound::{Decoder, Error, Track};

pub struct Native {
    format: Box<dyn FormatReader>,
    decoder: Box<dyn AudioDecoder>,
    id: u32,
    /// Time of the first sample; Ogg cut from a stream starts anywhere.
    start: i64,
    /// Samples before the wanted one that a decoder needs to get it right.
    early: i64,
    track: Track,
    length: i64,
}

/// Which of the formats a file is, by its first bytes.
fn named(path: &Path) -> Option<&'static str> {
    let mut head = Vec::new();
    File::open(path).ok()?.take(64).read_to_end(&mut head).ok()?;
    match head.get(..12)? {
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'A', b'V', b'E'] => Some("wav"),
        [b'f', b'L', b'a', b'C', ..] => Some("flac"),
        // The first page of the first stream says which codec it is.
        [b'O', b'g', b'g', b'S', ..] => head.windows(7).any(|w| w == b"\x01vorbis").then_some("ogg"),
        _ => None,
    }
}

/// The track and the length of a file this can read.
pub fn look(path: &Path) -> Option<(Track, i64)> {
    let native = Native::open(path).inspect_err(|e| log::debug!("{}: {e}", path.display())).ok()?;
    (native.length > 0).then_some((native.track, native.length))
}

impl Native {
    pub fn open(path: &Path) -> Result<Self, Error> {
        let unknown = |e: symphonia::core::errors::Error| Error::Unknown(e.to_string());
        let name = named(path).ok_or_else(|| Error::Unknown("another format".into()))?;
        let file = File::open(path).map_err(Error::File)?;
        let mut hint = Hint::new();
        hint.with_extension(name);
        let format = symphonia::default::get_probe()
            .probe(
                &hint,
                MediaSourceStream::new(Box::new(file), Default::default()),
                FormatOptions::default(),
                MetadataOptions::default(),
            )
            .map_err(unknown)?;
        let found = format.default_track(TrackType::Audio).ok_or(Error::Silent)?;
        let params = found.codec_params.as_ref().and_then(|p| p.audio()).ok_or(Error::Silent)?;
        let decoder = symphonia::default::get_codecs()
            .make_audio_decoder(params, &AudioDecoderOptions::default())
            .map_err(unknown)?;
        let codec = decoder.codec_info().short_name.to_string();
        let (rate, channels) = (params.sample_rate.unwrap_or(0), params.channels.as_ref().map_or(0, |c| c.count()));
        if rate == 0 || channels == 0 {
            return Err(Error::Silent);
        }
        let track = Track { codec, channels, rate, ..Track::default() };
        // Before zero is what the encoder added, which `Reader` leaves out.
        let (id, start, length) = (found.id, found.start_ts.get().max(0), found.num_frames.unwrap_or(0) as i64);
        // Vorbis overlaps blocks of up to 8192.
        let early = if name == "ogg" { 16384 } else { 0 };
        Ok(Native { format, decoder, id, start, early, track, length })
    }
}

impl Decoder for Native {
    fn next(&mut self, out: &mut Vec<f32>) -> Option<i64> {
        loop {
            let packet = match self.format.next_packet() {
                Ok(packet) => packet?,
                Err(e) => {
                    log::warn!("the sound stops early: {e}");
                    return None;
                }
            };
            if packet.track_id != self.id {
                continue;
            }
            match self.decoder.decode(&packet) {
                Ok(samples) if samples.frames() > 0 => {
                    samples.copy_to_vec_interleaved(out);
                    let at = packet.pts.get() - self.start;
                    // The last block goes on past the end the file states.
                    out.truncate((self.length - at).max(0) as usize * self.track.channels);
                    return (!out.is_empty()).then_some(at);
                }
                Ok(_) => {}
                // Silence there, and on with the next.
                Err(e) => log::debug!("skipped a packet: {e}"),
            }
        }
    }

    fn seek(&mut self, to: i64) {
        let ts = Timestamp::from((to - self.early).clamp(0, (self.length - 1).max(0)) + self.start);
        if let Err(e) = self.format.seek(SeekMode::Accurate, SeekTo::Timestamp { ts, track_id: self.id }) {
            log::warn!("cannot go to {to}: {e}");
        }
        self.decoder.reset();
    }
}
