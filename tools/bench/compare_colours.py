"""Compares the colours KaniSub shows with those zimg makes of the same video.

    python tools/bench/compare_colours.py <folder>

Makes lossless videos of moving colours in BT.601, BT.709 and BT.2020, limited
and full range, 8 and 10 bits, and of flat patches, where how colour is blended
between pixels does not matter. Needs ffmpeg with x264 and zimg on PATH, and
numpy.
"""

import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy

ROOT = Path(__file__).resolve().parents[2]
MATRICES = {"601": ("smpte170m", "170m"), "709": ("bt709", "709"), "2020": ("bt2020nc", "2020_ncl")}
SIZE = (640, 384)
# Every colour of an even grid, 32 pixels wide each.
PATCHES = ("color=size=640x384:rate=5:duration=1,format=gbrp,geq="
           "r='mod(floor(X/32)*51\\,306)':g='mod(floor(Y/32)*51\\,306)':b='mod(floor(X/192)*85+floor(Y/192)*40\\,256)'")
MOVING = "testsrc2=size=640x384:rate=5:duration=1"


def check(job):
    folder, picture, matrix, full, depth = job
    tag, zimg = MATRICES[matrix]
    size = "x".join(map(str, SIZE))
    video = folder / f"{picture}_{matrix}_{'full' if full else 'limited'}_{depth}.mkv"
    reach = "full" if full else "limited"
    pixels = "yuv420p10le" if depth == 10 else "yuv420p"
    source = PATCHES if picture == "patches" else MOVING
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
         f"{source},format=gbrp,zscale=min=gbr:rin=full:m={zimg}:r={reach}:c=left,format={pixels}",
         "-c:v", "libx264", "-qp", "0", "-colorspace", tag, "-color_range", "pc" if full else "tv",
         "-chroma_sample_location", "left", video], check=True)
    wanted = subprocess.run(
        ["ffmpeg", "-v", "error", "-i", video, "-frames:v", "1", "-vf",
         f"zscale=min={zimg}:rin={reach}:cin=left:m=gbr:r=full:f=bilinear:d=none,format=gbrp,format=rgba",
         "-f", "rawvideo", "-s", size, "-"], check=True, capture_output=True).stdout
    out = video.with_suffix(".rgba")
    program = ROOT / "target" / "release" / "examples" / "look"
    said = subprocess.run([program, "card", video, "0", out], capture_output=True, text=True,
                          env=dict(os.environ, KANISUB_FFMPEG=str(ROOT / ".tools/ffmpeg/bin")))
    try:
        found = numpy.fromfile(out, numpy.uint8).astype(int)
    except OSError:
        return f"{video.stem:26} WRONG: {said.stdout}{said.stderr}", False
    off = abs(found - numpy.frombuffer(wanted, numpy.uint8).astype(int)).reshape(-1, 4)[:, :3]
    good = off.max() <= (1 if picture == "patches" else 2)
    return f"{video.stem:26} at most {off.max()}, {off.mean():.3f} on average, {(off > 1).mean():.3%} by more than 1", good


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "kanisub-media", "--example", "look"], cwd=ROOT, check=True)
    jobs = [(folder, p, m, f, d) for p in ("patches", "moving") for m in MATRICES for f in (False, True) for d in (8, 10)]
    with ThreadPoolExecutor(6) as pool:
        results = list(pool.map(check, jobs))
    print("\n".join(line for line, _ in results))
    sys.exit(not all(good for _, good in results))


main()
