#!/usr/bin/env python3
"""Make the small sound files of the tests, with ffmpeg from PATH.

    python crates/kanisub-media/tests/data/make.py

`signal` is written again in tests/common/mod.rs, which looks for it at the
right place in every file. All of it is made up here; nothing is recorded.
AAC is made without the noise that decoders fill in at random.
"""
import array
import math
import pathlib
import subprocess
import wave

HERE = pathlib.Path(__file__).parent
SECONDS = 4


def signal(t):
    """Left and right at a time: chords that never repeat, now and then soft."""
    loud = 0.07 if int(t * 5) % 2 == 0 else 0.03
    left = sum(math.sin(2 * math.pi * (150 + 237.77 * k + 3.1 * k * k) * t) for k in range(12))
    right = sum(math.sin(2 * math.pi * (190 + 251.3 * k + 2.3 * k * k) * t) for k in range(12))
    return loud * left, loud * right


def make(rate):
    path = HERE / f"source-{rate}.wav"
    samples = array.array("h")
    for i in range(rate * SECONDS):
        samples.extend(int(s * 32767) for s in signal(i / rate))
    with wave.open(str(path), "wb") as f:
        f.setnchannels(2)
        f.setsampwidth(2)
        f.setframerate(rate)
        f.writeframes(samples.tobytes())
    return path


def ffmpeg(*args):
    exact = ["-fflags", "+bitexact", "-flags:v", "+bitexact", "-flags:a", "+bitexact", "-map_metadata", "-1"]
    subprocess.run(["ffmpeg", "-y", "-loglevel", "error", *args[:-1], *exact, str(HERE / args[-1])], check=True)


a, b = make(44100), make(48000)
sound = ["-i", a]
other = ["-i", b]
picture = ["-f", "lavfi", "-i", f"color=black:s=64x36:r=25:d={SECONDS}"]
video = ["-c:v", "mpeg4", "-b:v", "8k"]

ffmpeg("-t", "0.5", *sound, "-c", "copy", "pcm.wav")
ffmpeg(*sound, "-ac", "1", "-ar", "22050", "-c:a", "flac", "mono.flac")
ffmpeg(*sound, "-c:a", "libmp3lame", "-b:a", "64k", "cbr.mp3")
ffmpeg(*sound, "-c:a", "libmp3lame", "-q:a", "7", "-write_id3v2", "1", "vbr.mp3")
ffmpeg(*sound, "-c:a", "libvorbis", "-q:a", "0", "vorbis.ogg")
ffmpeg(*other, "-c:a", "libopus", "-b:a", "48k", "opus.opus")
ffmpeg(*sound, "-c:a", "aac", "-aac_pns", "0", "-b:a", "64k", "aac.m4a")
ffmpeg(*sound, "-c:a", "aac", "-aac_pns", "0", "-b:a", "64k", "aac.aac")
ffmpeg(*other, "-c:a", "ac3", "-b:a", "96k", "ac3.ac3")
# Picture and sound from zero, two tracks, the second preferred.
ffmpeg(*picture, *sound, *other, "-map", "0:v", "-map", "1:a", "-map", "2:a", *video, "-c:a:0", "aac", "-aac_pns:a:0", "0", "-b:a:0", "64k",
       "-c:a:1", "libopus", "-b:a:1", "32k", "-ac:a:1", "1", "-metadata:s:a:0", "language=jpn",
       "-metadata:s:a:1", "language=tha", "-metadata:s:a:1", "title=พากย์ไทย", "-disposition:a:0", "0",
       "-disposition:a:1", "default", "two.mkv")
ffmpeg(*picture, *sound, *video, "-c:a", "aac", "-aac_pns", "0", "-b:a", "64k", "aac.mp4")
# The sound starts 700 ms after the picture; the picture not at zero either.
ffmpeg(*picture, "-itsoffset", "0.7", *sound, *video, "-c:a", "libmp3lame", "-b:a", "64k", "late.mkv")
ffmpeg(*picture, "-itsoffset", "0.7", *other, *video, "-c:a", "ac3", "-b:a", "96k", "-output_ts_offset", "5", "late.ts")
# A second of sound is missing from the middle.
ffmpeg(*sound, "-c:a", "libvorbis", "-q:a", "0", "whole.mka")
ffmpeg("-i", HERE / "whole.mka", "-c", "copy", "-bsf:a", "noise=drop=between(pts\\,1500\\,2500)", "gap.mka")
for path in (a, b, HERE / "whole.mka"):
    path.unlink()
