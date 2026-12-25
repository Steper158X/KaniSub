#!/usr/bin/env python3
"""Compare KaniSub's decoding with ffmpeg's, sample by sample.

    python tools/bench/compare_audio.py FILE...

ffmpeg (from PATH) fills gaps and puts the first picture at zero as KaniSub
does. Prints by how many samples the two are apart and the largest difference
that leaves. Needs numpy.
"""
import json
import pathlib
import subprocess
import sys
import tempfile

import numpy as np

ROOT = pathlib.Path(__file__).resolve().parents[2]


def probe(path, *what):
    return json.loads(subprocess.check_output(["ffprobe", "-v", "error", *what, "-of", "json", str(path)]))


def main():
    subprocess.run(["cargo", "build", "-q", "-p", "kanisub-media", "--example", "probe"], cwd=ROOT, check=True)
    failed = False
    for path in map(pathlib.Path, sys.argv[1:]):
        with tempfile.TemporaryDirectory() as folder:
            ours, theirs = pathlib.Path(folder) / "ours", pathlib.Path(folder) / "theirs"
            said = subprocess.check_output(["cargo", "run", "-q", "-p", "kanisub-media", "--example", "probe", "--",
                                            str(path.resolve()), str(ours)], cwd=ROOT, stderr=subprocess.DEVNULL)
            codec, rate, channels, length, claimed = said.decode().split()
            streams = probe(path, "-show_streams")["streams"]
            sounds = [s for s in streams if s["codec_type"] == "audio"]
            index = next((i for i, s in enumerate(sounds) if s["disposition"]["default"]), 0)
            subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(path), "-map", f"0:a:{index}", "-c:a", "pcm_f32le",
                            "-f", "f32le", str(theirs)], check=True)
            a = np.fromfile(ours, "<f4").reshape(-1, int(channels))[:, 0]
            b = np.fromfile(theirs, "<f4").reshape(-1, int(channels))[:, 0]
        # Where the reference starts in the file: its first time stamp.
        pictures = [s for s in streams if s["codec_type"] == "video" and not s["disposition"]["attached_pic"]]
        zero = float(pictures[0].get("start_time", 0)) if pictures else 0.0
        start = float(sounds[index].get("start_time", 0)) - zero
        if not pictures and path.suffix in (".ts", ".mp3", ".ogg", ".aac", ".ac3"):
            start = 0.0
        want = round(start * int(rate))
        a = a[max(want, 0):]
        b = b[max(-want, 0):]
        n = min(len(a), len(b))
        apart = np.abs(a[:n] - b[:n])
        off = int(np.argmax(apart > 0.01)) if (apart > 0.01).any() else None
        ok = off is None and abs(len(a) - len(b)) <= 2
        failed |= not ok
        print(f"{'same' if ok else 'DIFFERENT':9} {path.name:14} {codec:7} starts at {want:6}  "
              f"lengths {len(a)} {len(b)}  largest difference {apart.max():.6f}"
              + (f" first at {off}" if off is not None else "") + f"  claimed {claimed} of {length}")
    sys.exit(failed)


main()
