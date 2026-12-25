"""Compares every picture KaniSub decodes with ffprobe and ffmpeg.

    python tools/bench/compare_video.py <folder>

Makes small videos in the folder, outside the repository: H.264, HEVC, AV1 and
VP9, 8 and 10 bits, in MKV and MP4, with a constant and a variable rate, with
B-frames, open groups, and cut in the middle of an open group. Then it checks
numbers, times, keys and pixels of all of them, from front to back, backwards
and anywhere, with the graphics card and without. Needs ffmpeg and ffprobe with
x264, x265, SVT-AV1 and libvpx on PATH; KaniSub uses neither.
"""

import os
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
SOURCE = "testsrc2=size=320x192:rate=24000/1001:duration=5,noise=alls=12:allf=t"
VARIABLE = "settb=1/24000,setpts='N*1001+mod(N*7\\,5)*144+floor(N/40)*7201'"
CODECS = {
    "h264": ["-c:v", "libx264", "-preset", "fast", "-g", "40"],
    "hevc": ["-c:v", "libx265", "-preset", "fast", "-g", "40"],
    "av1": ["-c:v", "libsvtav1", "-preset", "9", "-g", "40"],
    "vp9": ["-c:v", "libvpx-vp9", "-cpu-used", "5", "-deadline", "realtime", "-g", "40", "-b:v", "400k",
            "-auto-alt-ref", "1", "-lag-in-frames", "16"],
}
# What B-frames and open groups are called; AV1 and VP9 have hidden pictures.
KINDS = {
    "h264": {"plain": ["-bf", "0"], "b": ["-bf", "3", "-x264-params", "b-pyramid=normal"],
             "open": ["-bf", "3", "-x264-params", "open-gop=1"]},
    "hevc": {"plain": ["-x265-params", "bframes=0:log-level=none"],
             "b": ["-x265-params", "bframes=4:open-gop=0:log-level=none"],
             "open": ["-x265-params", "bframes=4:open-gop=1:log-level=none"]},
    "av1": {"plain": ["-svtav1-params", "pred-struct=1"], "open": ["-svtav1-params", "enable-overlays=1"]},
    "vp9": {"plain": []},
}


def run(*command, **how):
    return subprocess.run([str(c) for c in command], capture_output=True, text=True, **how)


def make(job):
    file, codec, options, depth, variable = job
    if file.exists():
        return
    chain = SOURCE + ("," + VARIABLE if variable else "")
    pixels = "yuv420p10le" if depth == 10 else "yuv420p"
    # Several of these run at once.
    result = run("ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", chain, "-pix_fmt", pixels, *CODECS[codec],
                 *options, "-threads", "2", "-fps_mode", "passthrough", "-enc_time_base", "1:24000", file)
    if result.returncode or not file.exists():
        sys.exit(f"{file.name}: {result.stderr}")


def cut(job):
    source, file = job
    if not file.exists():
        run("ffmpeg", "-v", "error", "-y", "-ss", "2.2", "-i", source, "-c", "copy", file, check=True)


def reference(file):
    out = file.with_suffix(file.suffix + ".txt")
    if out.exists():
        return
    probe = run("ffprobe", "-v", "error", "-select_streams", "v:0", "-show_entries", "frame=pts,key_frame",
                "-of", "csv=p=0", file).stdout.split()
    sums = run("ffmpeg", "-v", "error", "-noautorotate", "-i", file, "-map", "0:v:0", "-fps_mode", "passthrough",
               "-f", "framecrc", "-").stdout.splitlines()
    sums = [line.split(",")[5].strip() for line in sums if line and line[0] != "#"]
    if len(probe) != len(sums):
        sys.exit(f"{file.name}: ffprobe has {len(probe)} pictures and ffmpeg {len(sums)}")
    lines = []
    for frame, total in zip(probe, sums):
        key, pts = frame.strip(",").split(",")[:2]
        lines.append(f"{pts} {key} {total}\n")
    out.write_text("".join(lines))


def main():
    folder = Path(sys.argv[1])
    folder.mkdir(parents=True, exist_ok=True)
    jobs, cuts = [], []
    for codec, kinds in KINDS.items():
        for kind, options in kinds.items():
            for depth in (8, 10):
                for container in ("mkv", "mp4"):
                    for variable in (False, True):
                        rate = "vfr" if variable else "cfr"
                        file = folder / f"{codec}_{depth}_{kind}_{rate}.{container}"
                        jobs.append((file, codec, options, depth, variable))
                        if kind == "open" and not variable:
                            cuts.append((file, folder / f"{codec}_{depth}_cut.{container}"))
    with ThreadPoolExecutor(max(2, (os.cpu_count() or 4) // 3)) as pool:
        list(pool.map(make, jobs))
        list(pool.map(cut, cuts))
        files = [job[0] for job in jobs] + [job[1] for job in cuts]
        list(pool.map(reference, files))
    built = subprocess.run(["cargo", "build", "-q", "--release", "-p", "kanisub-media", "--example", "frames"], cwd=ROOT)
    if built.returncode:
        sys.exit("the example does not build")
    program = ROOT / "target" / "release" / "examples" / "frames"
    surroundings = dict(os.environ, KANISUB_FFMPEG=str(ROOT / ".tools" / "ffmpeg" / "bin"))

    def check(job):
        file, how = job
        try:
            result = run(program, how, file, str(file) + ".txt", env=surroundings, timeout=120)
        except subprocess.TimeoutExpired:
            return file.name, how, "WRONG: takes too long"
        return file.name, how, (result.stdout.strip() or "WRONG: " + result.stderr.strip()[-300:])

    everything = [(file, how) for file in files for how in ("card", "processor")]
    with ThreadPoolExecutor(6) as pool:
        results = list(pool.map(check, everything))
    wrong = [r for r in results if not r[2].startswith("ok")]
    for name, how, said in wrong:
        print(f"{name:28} {how:9} {said}")
    by_card = sum(said.startswith("ok card") for _, _, said in results)
    pictures = sum(int(said.split()[-1]) for _, _, said in results if said.startswith("ok"))
    print(f"{len(results) - len(wrong)} of {len(results)} right, {by_card} by the graphics card, {pictures} pictures")
    sys.exit(bool(wrong))


main()
