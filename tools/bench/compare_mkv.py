"""Holds the subtitles KaniSub takes out of MKV files against FFmpeg's.

    python tools/bench/compare_mkv.py [--big DIR]

Makes its files itself with FFmpeg, in target/mkv. --big also makes one of
several gigabytes in DIR, for speed and memory, and deletes it when done.
"""

import argparse
import ctypes
import os
import pathlib
import random
import re
import subprocess
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "mkv"
TOOL = ROOT / "target" / "release" / "examples" / "mkv.exe"
FF = ["ffmpeg", "-v", "error", "-y"]
HEAD = """[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Tahoma,60,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,2,1,2,10,10,10,1
Style: ป้าย,Tahoma,40,&H0000FFFF,&H000000FF,&H00000000,&H00000000,-1,0,0,0,100,100,0,0,1,2,1,8,10,10,10,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""


def stamp(at, comma):
    ms = at if comma else at // 10
    whole, part = divmod(ms, 1000 if comma else 100)
    hms = f"{whole // 3600:0{2 if comma else 1}}:{whole // 60 % 60:02}:{whole % 60:02}"
    return f"{hms},{part:03}" if comma else f"{hms}.{part:02}"


def scripts(length):
    """An ASS and an SRT with everything that makes a difference on the way."""
    pick = random.Random(4)
    texts = ["Hello, world, again", r"{\i1}เอียง{\i0} แล้วตรง", r"{\pos(10,20)\c&H00FF00&}สองแถว\Nแถวล่าง", "ไม่มีอะไร",
             r"{\k20}คา{\k30}รา", " space before", "a {comment} inside", ""]
    rows, cues, at = [], [], 0
    for n in range(length // 2500):
        at = n * 2500 + pick.randrange(0, 200) * 10
        end = at + pick.randrange(30, 400) * 10
        style = pick.choice(["Default", "ป้าย"])
        rows.append((at, f"Dialogue: {n % 3},{stamp(at, False)},{stamp(end, False)},{style},{pick.choice(['', 'นก'])},0,{n % 5},0,,{texts[n % len(texts)]}"))
        text = ["Plain", "<i>เอียง</i>\nแถวสอง", "<b>หนา</b>", '<font color="#00ff00">เขียว</font>'][n % 4]
        cues.append(f"{n + 1}\n{stamp(at + 3, True)} --> {stamp(end + 7, True)}\n{text}\n\n")
    # The order of a script is not that of its times.
    pick.shuffle(rows)
    return HEAD + "\n".join(row for _, row in rows) + "\n", "".join(cues)


def lines(path):
    text = path.read_text("utf-8-sig")
    if path.suffix != ".srt":
        return [re.sub(r"^(Dialogue: )Marked=", r"\1", row) for row in text.splitlines() if row.startswith("Dialogue:")]
    return [cue.strip() for cue in re.split(r"\n\n(?=\d+\n)", text.replace("\r", "")) if cue.strip()]


def run(args):
    """Runs a program; how long it took and the most memory it held, in MB."""
    began = time.perf_counter()
    with subprocess.Popen(args, stdout=subprocess.PIPE, text=True) as program:
        said = program.communicate()[0]
        counters = (ctypes.c_size_t * 10)()
        ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(program._handle)), counters, ctypes.sizeof(counters))
        if program.returncode:
            raise SystemExit(f"{args} failed: {said}")
    return time.perf_counter() - began, counters[1] / 2**20, said


def compare(film):
    listed = [row.split("\t") for row in run([str(TOOL), str(film)])[2].splitlines()]
    for at, (number, kind, codec, language, name) in enumerate(listed):
        if kind == "None":
            continue
        extension = {"Some(Ass)": "ass", "Some(Ssa)": "ssa", "Some(Srt)": "srt"}[kind]
        ours, theirs = OUT / f"ours.{extension}", OUT / f"theirs.{extension}"
        took, memory, said = run([str(TOOL), str(film), number, str(ours)])
        ff_took, ff_memory, _ = run([*FF, "-i", str(film), "-map", f"0:s:{at}", "-c", "copy", str(theirs)])
        a, b = lines(ours), lines(theirs)
        if extension == "srt":
            # KaniSub reads the tags and writes them its own way.
            assert len(a) == len(b)
            plain = lambda cue: re.sub(r"<[^>]*>|\{[^}]*\}", "", cue)
            a, b = [plain(c) for c in a], [plain(c) for c in b]
        differ = [(x, y) for x, y in zip(a, b) if x != y]
        print(f"{film.name} track {number} {codec} {language} {name!r}: {len(a)} lines, "
              f"{'the same as' if a == b else 'NOT AS'} FFmpeg's {len(b)}; "
              f"{took:.2f} s, {memory:.0f} MB (FFmpeg {ff_took:.2f} s, {ff_memory:.0f} MB)")
        for x, y in differ[:3]:
            print("   ours  ", x, "\n   theirs", y)


def make(film, length, video):
    ass, srt = scripts(length)
    (OUT / "a.ass").write_text(ass, "utf-8", newline="\r\n")
    (OUT / "b.srt").write_text(srt, "utf-8", newline="\r\n")
    subprocess.run([*FF, *video, "-i", str(OUT / "a.ass"), "-i", str(OUT / "b.srt"), "-i", str(OUT / "a.ass"),
                    "-map", "0", "-map", "1", "-map", "2", "-map", "3", "-c:v", "copy", "-c:a", "copy",
                    "-c:s:0", "copy", "-c:s:1", "copy", "-c:s:2", "copy",
                    "-metadata:s:s:0", "language=tha", "-metadata:s:s:0", "title=ไทยเต็ม",
                    "-metadata:s:s:1", "language=eng", "-metadata:s:s:2", "language=jpn",
                    "-t", str(length / 1000), str(film)], check=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--big", type=pathlib.Path)
    big = parser.parse_args().big
    subprocess.run(["cargo", "build", "-q", "--release", "-p", "kanisub-core", "--example", "mkv"], cwd=ROOT, check=True)
    OUT.mkdir(parents=True, exist_ok=True)
    source = OUT / "source.mkv"
    subprocess.run([*FF, "-f", "lavfi", "-i", "testsrc2=s=640x360:r=24:d=120", "-f", "lavfi", "-i", "sine=d=120",
                    "-c:v", "mpeg4", "-c:a", "aac", str(source)], check=True)
    make(OUT / "small.mkv", 120_000, ["-i", str(source)])
    compare(OUT / "small.mkv")
    # As a recording that did not know its length: clusters without sizes.
    subprocess.run([*FF, "-i", str(OUT / "small.mkv"), "-map", "0", "-c", "copy", "-f", "matroska", "-live", "1",
                    str(OUT / "live.mkv")], check=True)
    compare(OUT / "live.mkv")
    if big:
        big.mkdir(parents=True, exist_ok=True)
        film = big / "kanisub-big.mkv"
        try:
            # Noise that nothing can pack, over and over.
            noise = OUT / "noise.mkv"
            subprocess.run([*FF, "-f", "lavfi", "-i", "nullsrc=s=640x360:r=24:d=10,geq=random(1)*255:128:128",
                            "-f", "lavfi", "-i", "sine=d=10", "-c:v", "mpeg4", "-q:v", "12", "-c:a", "aac", str(noise)], check=True)
            seconds = round(min(7200, 10 * 6 * 2**30 / noise.stat().st_size))
            make(film, seconds * 1000, ["-stream_loop", "-1", "-i", str(noise)])
            print(f"{film.name}: {film.stat().st_size / 2**30:.2f} GB")
            compare(film)
            # The interface while it is read, and stopping halfway.
            subprocess.run(["cargo", "test", "-q", "--release", "-p", "kanisub-ui", "--test", "tracks", "large", "--",
                            "--ignored", "--nocapture"], cwd=ROOT, check=True, env=os.environ | {"KANISUB_BIG_MKV": str(film)})
        finally:
            film.unlink(missing_ok=True)


main()
