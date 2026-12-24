// Copyright 2026 KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub libaegisub/common/vfr.cpp and keyframe.cpp (commit b8896988).
// Copyright (c) 2010-2011, Thomas Goyne <plorkyeran@aegisub.org>
//
// Permission to use, copy, modify, and distribute this software for any
// purpose with or without fee is hereby granted, provided that the above
// copyright notice and this permission notice appear in all copies.
//
// THE SOFTWARE IS PROVIDED "AS IS" AND THE AUTHOR DISCLAIMS ALL WARRANTIES
// WITH REGARD TO THIS SOFTWARE INCLUDING ALL IMPLIED WARRANTIES OF
// MERCHANTABILITY AND FITNESS. IN NO EVENT SHALL THE AUTHOR BE LIABLE FOR
// ANY SPECIAL, DIRECT, INDIRECT, OR CONSEQUENTIAL DAMAGES OR ANY DAMAGES
// WHATSOEVER RESULTING FROM LOSS OF USE, DATA OR PROFITS, WHETHER IN AN
// ACTION OF CONTRACT, NEGLIGENCE OR OTHER TORTIOUS ACTION, ARISING OUT OF
// OR IN CONNECTION WITH THE USE OR PERFORMANCE OF THIS SOFTWARE.

//! Frames and times: constant and variable frame rates, timecode files
//! (v1 and v2), SMPTE times and keyframe files.

use std::fmt;

const DENOMINATOR: i64 = 1_000_000_000;
/// What a timecode file may describe, so that a broken one cannot fill the
/// memory.
const MAX_FRAMES: usize = 10_000_000;

/// Which frame a time belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rounding {
    /// The frame on screen at that time. At 1 fps frame 0 is `0..=999` ms.
    Exact,
    /// The first frame that shows a line starting then: `-999..=0` ms.
    Start,
    /// The last frame that shows a line ending then: `1..=1000` ms.
    End,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TimecodeError {
    /// Neither a v1 nor a v2 timecode file.
    UnknownFormat,
    /// This line of the file (from 1) cannot be read.
    BadLine(usize),
    /// A frame rate that is not above 0 and at most 1000.
    BadRate,
    /// Override ranges that overlap, run backwards or start before frame 0.
    BadRange,
    /// Fewer than two times, times out of order, or all of them the same.
    BadTimes,
    /// More frames than [`Framerate`] holds, or times beyond 24 days.
    TooLong,
}

impl fmt::Display for TimecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimecodeError::UnknownFormat => f.write_str("not a v1 or v2 timecode file"),
            TimecodeError::BadLine(line) => write!(f, "line {line} of the timecode file cannot be read"),
            TimecodeError::BadRate => f.write_str("the frame rate must be above 0 and at most 1000"),
            TimecodeError::BadRange => f.write_str("frame ranges overlap or run backwards"),
            TimecodeError::BadTimes => f.write_str("frame times are missing or out of order"),
            TimecodeError::TooLong => f.write_str("the timecode file is too long"),
        }
    }
}

impl std::error::Error for TimecodeError {}

/// An hour, minute, second and frame, as broadcast equipment counts them.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Smpte {
    pub hours: i32,
    pub minutes: i32,
    pub seconds: i32,
    pub frames: i32,
}

/// Turns frames into times and back.
#[derive(Debug, Clone, PartialEq)]
pub struct Framerate {
    /// The rate: the assumed one of a v1 file, the average of a v2 file.
    numerator: i64,
    denominator: i64,
    /// The end of the last known frame before rounding, in milliseconds times
    /// `numerator`. mkvmerge counts on from here past the last override.
    last: i128,
    /// When each known frame starts. One entry for a constant rate.
    times: Vec<i32>,
    drop: bool,
}

fn checked_rate(fps: f64) -> Result<i64, TimecodeError> {
    let scaled = fps * DENOMINATOR as f64;
    if fps.is_finite() && fps <= 1000.0 && scaled >= 1.0 { Ok(scaled as i64) } else { Err(TimecodeError::BadRate) }
}

fn clamp(value: i128) -> i32 {
    value.clamp(i128::from(i32::MIN), i128::from(i32::MAX)) as i32
}

/// An "start,end,fps" row of a v1 file.
struct Override {
    start: usize,
    end: usize,
    fps: f64,
}

impl Override {
    fn parse(row: &str, line: usize) -> Result<Self, TimecodeError> {
        let bad = TimecodeError::BadLine(line);
        let mut parts = row.split(',').map(str::trim);
        let (Some(start), Some(end), Some(fps), None) = (parts.next(), parts.next(), parts.next(), parts.next()) else {
            return Err(bad);
        };
        let (Ok(start), Ok(end), Ok(fps)) = (start.parse::<i64>(), end.parse::<i64>(), fps.parse::<f64>()) else {
            return Err(bad);
        };
        if start < 0 || end < start {
            return Err(TimecodeError::BadRange);
        }
        if end > MAX_FRAMES as i64 - 2 {
            return Err(TimecodeError::TooLong);
        }
        if !(fps > 0.0 && fps <= 1000.0) {
            return Err(TimecodeError::BadRate);
        }
        Ok(Override { start: start as usize, end: end as usize, fps })
    }
}

/// The whole number a row starts with. mkvextract writes fractions of a
/// millisecond, and Aegisub drops them.
fn leading_number(row: &str) -> Option<i32> {
    let row = row.trim_start();
    let digits = row.strip_prefix(['-', '+']).unwrap_or(row);
    let count = digits.bytes().take_while(u8::is_ascii_digit).count();
    row[..row.len() - digits.len() + count].parse().ok()
}

/// The rows of a text file with their numbers, without a byte order mark.
fn rows(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    text.lines().enumerate().map(|(at, row)| (at + 1, row.trim_end()))
}

impl Framerate {
    /// A constant rate.
    pub fn constant(fps: f64) -> Result<Self, TimecodeError> {
        let numerator = checked_rate(fps)?;
        Ok(Framerate { numerator, denominator: DENOMINATOR, last: 0, times: vec![0], drop: false })
    }

    /// A constant rate as a fraction, such as 24000/1001. `drop` allows
    /// SMPTE times to skip frame numbers when the rate is not whole.
    pub fn rational(numerator: i64, denominator: i64, drop: bool) -> Result<Self, TimecodeError> {
        if numerator <= 0 || denominator <= 0 || numerator / denominator > 1000 {
            return Err(TimecodeError::BadRate);
        }
        Ok(Framerate { numerator, denominator, last: 0, times: vec![0], drop: drop && numerator % denominator != 0 })
    }

    /// A variable rate from the time of every frame. Times are moved so that
    /// the first frame is at 0.
    pub fn from_times(mut times: Vec<i32>) -> Result<Self, TimecodeError> {
        let (Some(&first), Some(&last)) = (times.first(), times.last()) else {
            return Err(TimecodeError::BadTimes);
        };
        if !times.is_sorted() || first == last {
            return Err(TimecodeError::BadTimes);
        }
        let length = last.checked_sub(first).ok_or(TimecodeError::TooLong)?;
        if times.len() > MAX_FRAMES {
            return Err(TimecodeError::TooLong);
        }
        for time in &mut times {
            *time -= first;
        }
        let frames = i128::from(times.len() as i64 - 1) * i128::from(DENOMINATOR) * 1000;
        let numerator = (frames / i128::from(length)) as i64;
        Ok(Framerate { numerator, denominator: DENOMINATOR, last: frames, times, drop: false })
    }

    /// Reads a timecode file, v1 or v2.
    pub fn parse(text: &str) -> Result<Self, TimecodeError> {
        let mut rows = rows(text);
        let (_, header) = rows.next().ok_or(TimecodeError::UnknownFormat)?;
        let content = |row: &str| !row.trim_start().is_empty() && !row.starts_with('#');
        if header == "# timecode format v2" {
            let mut times = Vec::new();
            for (line, row) in rows.filter(|(_, row)| content(row)) {
                times.push(leading_number(row).ok_or(TimecodeError::BadLine(line))?);
                if times.len() > MAX_FRAMES {
                    return Err(TimecodeError::TooLong);
                }
            }
            return Self::from_times(times);
        }
        let mut rows = rows.filter(|(_, row)| content(row));
        let assume = match header {
            "# timecode format v1" => rows.next().map_or("", |(_, row)| row),
            _ if header.starts_with("Assume ") => header,
            _ => return Err(TimecodeError::UnknownFormat),
        };
        let fps = assume.strip_prefix("Assume").and_then(|fps| fps.trim().parse::<f64>().ok());
        let fps = fps.ok_or(TimecodeError::BadRate)?;
        let numerator = checked_rate(fps)?;
        let mut overrides = rows.map(|(line, row)| Override::parse(row, line)).collect::<Result<Vec<_>, _>>()?;
        overrides.sort_by_key(|o| o.start);
        Self::from_overrides(fps, numerator, &overrides)
    }

    fn from_overrides(fps: f64, numerator: i64, overrides: &[Override]) -> Result<Self, TimecodeError> {
        fn push(times: &mut Vec<i32>, time: f64) -> Result<(), TimecodeError> {
            if time > f64::from(i32::MAX) - 0.5 {
                return Err(TimecodeError::TooLong);
            }
            times.push((time + 0.5) as i32);
            Ok(())
        }
        let mut times = Vec::new();
        let mut time = 0.0;
        for part in overrides {
            // mkvmerge accepts overlapping ranges and makes a mess of them.
            if times.len() > part.start {
                return Err(TimecodeError::BadRange);
            }
            while times.len() < part.start {
                push(&mut times, time)?;
                time += 1000.0 / fps;
            }
            while times.len() <= part.end {
                push(&mut times, time)?;
                time += 1000.0 / part.fps;
            }
        }
        push(&mut times, time)?;
        let last = (time * fps * DENOMINATOR as f64) as i128;
        Ok(Framerate { numerator, denominator: DENOMINATOR, last, times, drop: false })
    }

    /// A v2 timecode file with every known frame, and at least `frames`.
    pub fn to_v2(&self, frames: usize) -> String {
        use fmt::Write as _;
        let mut out = String::from("# timecode format v2\n");
        for time in &self.times {
            let _ = writeln!(out, "{time}");
        }
        for frame in self.times.len()..frames.min(MAX_FRAMES) {
            let _ = writeln!(out, "{}", self.time_at(frame as i32, Rounding::Exact));
        }
        out
    }

    pub fn is_variable(&self) -> bool {
        self.times.len() > 1
    }

    /// Frames a second; the average when it varies.
    pub fn fps(&self) -> f64 {
        self.numerator as f64 / self.denominator as f64
    }

    /// Whether SMPTE times skip frame numbers.
    pub fn drops_frames(&self) -> bool {
        self.drop
    }

    /// The frame that `ms` belongs to.
    pub fn frame_at(&self, ms: i32, rounding: Rounding) -> i32 {
        // End is Exact a millisecond earlier, and Start is the frame after End.
        let ms = i64::from(ms);
        clamp(match rounding {
            Rounding::Exact => self.exact_frame(ms),
            Rounding::Start => self.exact_frame(ms - 1) + 1,
            Rounding::End => self.exact_frame(ms - 1),
        })
    }

    fn exact_frame(&self, ms: i64) -> i128 {
        let (numerator, denominator) = (i128::from(self.numerator), i128::from(self.denominator));
        if ms < 0 {
            return (i128::from(ms) * numerator / denominator - 999) / 1000;
        }
        let known = self.times.len() as i128;
        if ms > i64::from(self.times[self.times.len() - 1]) {
            let second = 1000 * denominator;
            return (i128::from(ms + 1) * numerator - self.last - numerator / 2 + (second - 1)) / second + known - 2;
        }
        self.times.partition_point(|&time| i64::from(time) <= ms) as i128 - 1
    }

    /// When `frame` starts, or for `Start` and `End` a time between frames
    /// that a line can start or end at to begin or finish on that frame.
    pub fn time_at(&self, frame: i32, rounding: Rounding) -> i32 {
        let frame = i64::from(frame);
        // Rounded up for two frames a millisecond apart.
        let between = |a: i128, b: i128| a + (b - a + 1) / 2;
        clamp(match rounding {
            Rounding::Exact => self.exact_time(frame),
            Rounding::Start => between(self.exact_time(frame - 1), self.exact_time(frame)),
            Rounding::End => between(self.exact_time(frame), self.exact_time(frame + 1)),
        })
    }

    fn exact_time(&self, frame: i64) -> i128 {
        let (numerator, denominator) = (i128::from(self.numerator), i128::from(self.denominator));
        if frame < 0 {
            return i128::from(frame) * denominator * 1000 / numerator;
        }
        if let Some(&time) = self.times.get(frame as usize) {
            return i128::from(time);
        }
        let past = i128::from(frame) - self.times.len() as i128 + 1;
        (past * 1000 * denominator + self.last + numerator / 2) / numerator
    }

    /// How many times the 30 fps drop pattern fits in this rate, for NTSC
    /// rates that skip frame numbers.
    fn ntsc(&self) -> Option<i64> {
        (self.drop && self.denominator == 1001 && self.numerator % 30_000 == 0).then_some(self.numerator / 30_000)
    }

    /// The SMPTE time of a frame. NTSC skips two frame numbers a minute but
    /// not every tenth; other broken rates stay within half a second.
    pub fn smpte_at_frame(&self, frame: i32) -> Smpte {
        let mut frame = i64::from(frame.max(0));
        let rate = self.fps().ceil() as i64;
        if let Some(factor) = self.ntsc() {
            let minute = 60 * 30 * factor - factor * 2;
            let ten_minutes = 600 * 30 * factor - factor * 18;
            let (tens, rest) = (frame / ten_minutes, frame % ten_minutes);
            frame += tens * 18 * factor + (rest - 2 * factor) / minute * 2 * factor;
        } else if self.drop {
            frame = (frame as f64 / self.fps() * rate as f64 + 0.5) as i64;
        }
        Smpte {
            hours: (frame / (rate * 3600)) as i32,
            minutes: (frame / (rate * 60) % 60) as i32,
            seconds: (frame / rate % 60) as i32,
            frames: (frame % rate) as i32,
        }
    }

    pub fn smpte_at(&self, ms: i32) -> Smpte {
        self.smpte_at_frame(self.frame_at(ms, Rounding::Exact))
    }

    /// The frame an SMPTE time names. A skipped number leads to the next
    /// frame there is.
    pub fn frame_at_smpte(&self, time: Smpte) -> i32 {
        let Smpte { hours, minutes, seconds, frames } = time;
        let (hours, minutes, seconds) = (i64::from(hours), i64::from(minutes), i64::from(seconds));
        let mut frames = i64::from(frames);
        let rate = self.fps().ceil() as i64;
        let frame = if let Some(factor) = self.ntsc() {
            let minute = 60 * 30 * factor - factor * 2;
            let ten_minutes = 600 * 30 * factor - factor * 18;
            let (tens, minutes) = (minutes / 10, minutes % 10);
            if minutes != 0 && seconds == 0 && frames < 2 * factor {
                frames = 2 * factor;
            }
            hours * ten_minutes * 6 + tens * ten_minutes + minutes * minute + seconds * rate + frames
        } else {
            let frame = (hours * 3600 + minutes * 60 + seconds) * rate + frames;
            if self.drop { (frame as f64 / rate as f64 * self.fps() + 0.5) as i64 } else { frame }
        };
        clamp(i128::from(frame))
    }

    pub fn time_at_smpte(&self, time: Smpte) -> i32 {
        self.time_at(self.frame_at_smpte(time), Rounding::Exact)
    }
}

impl fmt::Display for Smpte {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}:{:02}:{:02}:{:02}", self.hours, self.minutes, self.seconds, self.frames)
    }
}

impl std::str::FromStr for Smpte {
    type Err = TimecodeError;

    /// Reads `HH:MM:SS:FF`.
    fn from_str(text: &str) -> Result<Self, TimecodeError> {
        let mut parts = text.trim().split(':').map(|part| part.parse::<u16>().ok().map(i32::from));
        let mut next = || parts.next().flatten().ok_or(TimecodeError::BadLine(1));
        let time = Smpte { hours: next()?, minutes: next()?, seconds: next()?, frames: next()? };
        if parts.next().is_some() { Err(TimecodeError::BadLine(1)) } else { Ok(time) }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum KeyframeError {
    /// The first line is not that of a known kind of file.
    UnknownFormat,
    /// This line of the file (from 1) cannot be read.
    BadLine(usize),
}

impl fmt::Display for KeyframeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KeyframeError::UnknownFormat => f.write_str("not a known keyframe file"),
            KeyframeError::BadLine(line) => write!(f, "line {line} of the keyframe file cannot be read"),
        }
    }
}

impl std::error::Error for KeyframeError {}

/// Reads the keyframes of a file by Aegisub, XviD (also through ffmpeg,
/// avconv and SCXvid), DivX, x264 or WWXD.
pub fn parse_keyframes(text: &str) -> Result<Vec<i32>, KeyframeError> {
    const XVID: [&str; 3] = [
        "# XviD 2pass stat file",
        "# ffmpeg 2-pass log file, using xvid codec",
        "# avconv 2-pass log file, using xvid codec",
    ];
    let mut rows = rows(text);
    let (_, header) = rows.next().ok_or(KeyframeError::UnknownFormat)?;
    let rows = rows.filter(|(_, row)| !row.is_empty());
    if header == "# keyframe format v1" {
        // The "fps" row is not a number, so it falls out by itself.
        return Ok(rows.filter_map(|(_, row)| leading_number(row)).filter(|&frame| frame >= 0).collect());
    }
    if XVID.iter().any(|known| header.starts_with(known)) {
        return Ok(counted(rows.map(|(_, row)| row.bytes().next())));
    }
    if header.starts_with("##map version") {
        let kind = |row: &str| b"IPB".iter().copied().find(|&kind| row.as_bytes().contains(&kind));
        return Ok(counted(rows.map(|(_, row)| kind(row))));
    }
    if header.starts_with("#options:") {
        // Rows stand in the order of coding. The frame each is for is its "in".
        let kind = |row: &str| row.split_once("type:").and_then(|(_, kind)| kind.bytes().next());
        let shown = |row: &str| row.strip_prefix("in:").and_then(leading_number).filter(|&frame| frame >= 0);
        let rows: Vec<&str> = rows.map(|(_, row)| row).collect();
        if rows.iter().all(|row| kind(row).is_none() || shown(row).is_some()) {
            let key = |row: &&str| matches!(kind(row), Some(b'I' | b'i'));
            let mut found: Vec<i32> = rows.into_iter().filter(key).filter_map(shown).collect();
            found.sort_unstable();
            found.dedup();
            return Ok(found);
        }
        return Ok(counted(rows.into_iter().map(kind)));
    }
    if header.starts_with("# WWXD log file, using qpfile format") {
        let mut found = Vec::new();
        for (line, row) in rows.filter(|(_, row)| !row.starts_with('#')) {
            let frame = leading_number(row).ok_or(KeyframeError::BadLine(line))?;
            let rest = row.trim_start().trim_start_matches(|c: char| c.is_ascii_digit() || matches!(c, '-' | '+'));
            match rest.trim_start().bytes().next() {
                Some(b'I') if frame >= 0 => found.push(frame),
                Some(_) => {}
                None => return Err(KeyframeError::BadLine(line)),
            }
        }
        return Ok(found);
    }
    Err(KeyframeError::UnknownFormat)
}

/// Which of the frames are keyframes, given each row's kind of frame.
fn counted(kinds: impl Iterator<Item = Option<u8>>) -> Vec<i32> {
    kinds
        .filter_map(|kind| Some(kind?.to_ascii_lowercase()).filter(|kind| b"ipb".contains(kind)))
        .zip(0..)
        .filter_map(|(kind, frame)| (kind == b'i').then_some(frame))
        .collect()
}

/// A keyframe file as Aegisub writes it.
pub fn write_keyframes(keyframes: &[i32]) -> String {
    let rows: String = keyframes.iter().map(|frame| format!("{frame}\n")).collect();
    format!("# keyframe format v1\nfps 0\n{rows}")
}
