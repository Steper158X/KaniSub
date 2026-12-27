#!/usr/bin/env python3
"""Measure the running KaniSub with the samples of tools/bench.

    python tools/measure.py [--exe target/release/kanisub.exe] [--rows 10000,100000]
                            [--bench type,page,...] [--repeat 5]

Prints one line per measurement and keeps everything in target/measure/.
Times are in ms:

  latency  from a change to the frame that shows it: committed, laid out and
           drawn, without the wait for the display, like measure_aegisub.py
  frame    the part of it the window's thread spends, as nsh's own performance
           monitor counts it

The benches named paced_* do one change per refresh and show the gaps between the
frames drawn instead. They need a display that is on.

With --audio, sound_start is from starting the program until the sound shows and until
all of it is read; wave_* and spectrum_* are about the audio display; syllable_drag moves a
border between syllables, syllable_write puts it into the script each time too.

With --video (its sound opens too), video_start is until the first picture shows and
until every frame is known; picture, picture_near and picture_far go to the next frame,
2.4 s on and anywhere; type_away writes in a line that is not on the picture; picture_edit writes in the line on the picture;
visual_drag, visual_turn and visual_clip drag with a tool on the picture: until the subtitle
is drawn, and as "handle" until the handle is; video_play counts
the frames never drawn while it plays (KANISUB_BENCH_SECONDS, 20 unless set) and how far
the picture was behind the sound.

tabs goes from a tab to the next, each with the script. --env KANISUB_BENCH_TABS=10 opens it in ten
tabs for any other bench.

check is from opening the list of what is still wrong until it shows, and as "with_widths" until
the lines wider than the picture are in it too. --env KANISUB_BENCH_LIST=1 has it open in any
other bench.

With --against, another program is measured in turns with the first, so that both have
the same machine. --layout starts it with that layout of the window.

`start` is from starting the program to the first frame that shows the script,
`cold` the same with the program's file put out of Windows' cache first.

On Linux run it as `xvfb-run -a python3 tools/measure.py`: there the memory is the most
that was held of all, shared or not, and `cold` and --repaint are not known.
"""
import argparse
import ctypes
import json
import os
import pathlib
import re
import shutil
import statistics
import subprocess
import sys
import threading
import time

ON_WINDOWS = sys.platform == "win32"
# The measurements to compare with began at 6 to 12 % too.
BUSY = 12
ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "target" / "measure"
sys.path.insert(0, str(ROOT / "tools" / "bench"))
BENCHES = "start,open,page,scroll,type,undo_type,next,select,all,shift,undo_shift,drag,picture,idle"


def sample(rows):
    from gen_samples import make_ass

    path = ROOT / "tools" / "bench" / "samples" / f"lines_{rows}.ass"
    if not path.exists():
        path.parent.mkdir(exist_ok=True)
        make_ass(path, rows)
    return path


def evict(path):
    """Opening a file unbuffered puts its pages out of the cache."""
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateFileW.restype = ctypes.c_void_p
    handle = kernel.CreateFileW(str(path), 0x80000000, 7, None, 3, 0x20000000, None)
    if handle not in (None, ctypes.c_void_p(-1).value):
        kernel.CloseHandle(ctypes.c_void_p(handle))


def load(seconds=0.5):
    """How busy the processor is with everything, in %."""
    def times():
        if not ON_WINDOWS:
            spent = [int(v) for v in pathlib.Path("/proc/stat").read_text().split("\n", 1)[0].split()[1:9]]
            return spent[3] + spent[4], sum(spent)
        idle, kernel, user = (ctypes.c_uint64() for _ in range(3))
        ctypes.windll.kernel32.GetSystemTimes(ctypes.byref(idle), ctypes.byref(kernel), ctypes.byref(user))
        return idle.value, kernel.value + user.value

    idle, both = times()
    time.sleep(seconds)
    idle, both = times()[0] - idle, times()[1] - both
    return 100 * (1 - idle / both)


def quiet():
    """Waits for a moment without much else going on, half a minute at most."""
    for _ in range(60):
        busy = load()
        if busy <= BUSY:
            break
    return busy


def stat(line, name):
    """`name mean/p50/p95/max` in a line of nsh's performance monitor."""
    found = re.search(rf"\b{name} ([\d.]+)/([\d.]+)/([\d.]+)/([\d.]+)", line)
    return [float(v) for v in found.groups()] if found else None


def value(line, name):
    found = re.search(rf"\b{name} ([\d.]+)", line)
    return float(found.group(1)) if found else None


def repaint(pid, done):
    """Asks the windows of `pid` to paint, every 2 ms, until `done`."""
    from ctypes import wintypes

    user = ctypes.windll.user32
    user.InvalidateRect.argtypes = [wintypes.HWND, ctypes.c_void_p, wintypes.BOOL]
    of = wintypes.DWORD()
    each = ctypes.WINFUNCTYPE(ctypes.c_bool, wintypes.HWND, wintypes.LPARAM)

    @each
    def window(handle, _):
        user.GetWindowThreadProcessId(handle, ctypes.byref(of))
        if of.value == pid and user.IsWindowVisible(handle):
            found.append(handle)
        return True

    ctypes.windll.winmm.timeBeginPeriod(1)
    while not done.wait(0.002):
        found = []
        user.EnumWindows(window, 0)
        for handle in found:
            user.InvalidateRect(handle, None, False)


def memory(handle):
    """What the program has taken and what it holds now, in MB: private bytes, which no other program shares."""
    if not ON_WINDOWS:
        import resource

        most = resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss / 1024
        return {"set": most, "private": most}

    class Counters(ctypes.Structure):
        _fields_ = [("cb", ctypes.c_uint32), ("faults", ctypes.c_uint32)] + [
            (n, ctypes.c_size_t) for n in ("peak_set", "set", "a", "b", "c", "d", "pagefile", "peak_pagefile", "private")]

    counters = Counters(cb=ctypes.sizeof(Counters))
    ctypes.windll.psapi.GetProcessMemoryInfo(ctypes.c_void_p(int(handle)), ctypes.byref(counters), counters.cb)
    return {"set": counters.peak_set / 2**20, "private": counters.peak_pagefile / 2**20}


def run(exe, bench, rows, extra, pump=False, media=(), fresh=False, layout=None):
    data = OUT / (f"data-{layout}" if layout else "data")
    data.mkdir(parents=True, exist_ok=True)
    if layout:
        (data / "storage.log").unlink(missing_ok=True)
        (data / "storage.json").write_text(json.dumps({"layout": layout}), "utf-8")
    out = OUT / "result.json"
    out.unlink(missing_ok=True)
    if fresh:
        for kept in ("audio-cache", "video-index"):
            shutil.rmtree(data / kept, ignore_errors=True)
    # The lines are measured with libass while everything else is.
    extra = {"KANISUB_LIBASS": str(ROOT / ".tools/libass/bin")} | extra
    if media:
        extra = {"KANISUB_AUDIO": "nowhere", "KANISUB_FFMPEG": str(ROOT / ".tools/ffmpeg/bin")} | extra
    env = os.environ | extra | {
        "KANISUB_BENCH": bench, "KANISUB_BENCH_OUT": str(out), "KANISUB_DATA": str(data),
        "KANISUB_BACKGROUND": "1", "RUST_LOG": "nsh::fps=info,kanisub_ui=info",
    }
    # The monitor makes every frame a little dearer; starting is timed without.
    if bench != "start":
        env["NSH_FPS"] = "hidden"
    busy = quiet()
    began = time.time()
    ended = threading.Event()
    files = [str(sample(rows)), *map(str, media)]
    with subprocess.Popen([str(exe), *files], env=env, stderr=subprocess.PIPE) as program:
        if pump:
            threading.Thread(target=repaint, args=(program.pid, ended), daemon=True).start()
        try:
            said = program.communicate(timeout=120 + float(extra.get("KANISUB_BENCH_SECONDS", 0)))[1]
            taken = memory(program._handle if ON_WINDOWS else None)
        finally:
            ended.set()
            program.kill()
    if not out.exists():
        sys.exit(f"{bench} gave no result: {program.returncode}\n{said.decode('utf-8', 'replace')[-3000:]}")
    result = json.loads(out.read_text("utf-8"))
    result["load_before"] = round(busy, 1)
    result["memory"] = taken
    if bench in ("sound_start", "video_start"):
        result["result"] = {k: v - began * 1000 for k, v in result["result"].items() if v}
    result["start"] = result["ready_at"] - began * 1000
    log = said.decode("utf-8", "replace")
    during = re.search(r"bench \w+ begins(.*)bench \w+ ends", log, re.S)
    lines = [l for l in (during.group(1) if during else "").splitlines() if "fps " in l]
    # The first second also holds what came before.
    result["fps_lines"] = lines[1:] or lines
    return result


def summarise(bench, runs):
    parts = []
    lines = [l for r in runs for l in r["fps_lines"]]
    shown = [l for l in lines if stat(l, "frame")]
    if shown:
        parts.append(f"frame {statistics.median(stat(l, 'frame')[1] for l in shown):.2f}")
        parts.append(f"cpu {statistics.median(value(l, 'cpu') or 0 for l in shown):.0f}%")
        if any(value(l, "mem") for l in shown):  # nsh does not know it on Linux
            parts.append(f"mem {statistics.median(value(l, 'mem') or 0 for l in shown):.0f} MB")
    result = [r["result"] for r in runs if r["result"]]
    if result and "first" in result[0]:
        for what in ("first", "whole"):
            times = [r[what] for r in result]
            parts.insert(0, f"{what} {statistics.median(times):.0f} ({min(times):.0f}-{max(times):.0f})")
        parts.append(f"memory {max(r['memory']['private'] for r in runs):.0f} MB")
    elif result and "given" in result[0]:
        for which in ("given", "drawn"):
            each = [r[which] for r in result]
            worst = {of: "/".join(str(max(e[of][at] for e in each)) for at in ("p50", "p95", "max")) for of in ("behind", "gaps")}
            parts.append(f"{which}: frames {sum(e['frames'] for e in each)} missing {sum(e['missing'] for e in each)} "
                         f"behind {worst['behind']} ahead {min(e['ahead'] for e in each):.1f} gaps {worst['gaps']}")
        parts.append(f"memory {max(r['memory']['private'] for r in runs):.0f} MB")
    elif result and "drawn" in result[0]:
        parts.insert(0, "gaps {:.2f} slowest1% {:.2f} fps {:.1f} pictures/s {:.1f}".format(
            statistics.median(r["drawn"]["p50"] for r in result),
            statistics.median(r["drawn"]["slowest1%"] for r in result),
            statistics.median(r["fps"] for r in result),
            statistics.median(r["pictures_per_second"] for r in result)))
    elif result:
        mid = [r["p50"] for r in result]
        parts.insert(0, f"latency {statistics.median(mid):.2f} ({min(mid):.2f}-{max(mid):.2f}) "
                        f"p95 {statistics.median(r['p95'] for r in result):.2f} slowest1% "
                        f"{statistics.median(r['slowest1%'] for r in result):.2f} n {sum(r['n'] for r in result)}")
        if "frames" in result[0]:
            first = statistics.median(r["first_frame"]["p50"] for r in result)
            parts.insert(1, f"first {first:.2f} frames {statistics.mean(r['frames'] for r in result):.2f}")
        if "handle" in result[0]:
            parts.insert(1, "handle {:.2f} p95 {:.2f} max {:.2f}".format(
                *(statistics.median(r["handle"][of] for r in result) for of in ("p50", "p95")), max(r["handle"]["max"] for r in result)))
        if lost := sum(r.get("lost", 0) for r in result):
            parts.append(f"LOST {lost}")
    if bench in ("start", "cold"):
        times = [r["start"] for r in runs]
        parts.append(f"{statistics.median(times):.0f} ({min(times):.0f}-{max(times):.0f}) n {len(times)}")
    if (busy := max(r["load_before"] for r in runs)) > BUSY:
        parts.append(f"BUSY MACHINE {busy:.0f}%")
    return "  ".join(parts)


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--exe", type=pathlib.Path, default=ROOT / ("target/release/kanisub.exe" if ON_WINDOWS else "target/release/kanisub"))
    ask.add_argument("--rows", default="10000,100000")
    ask.add_argument("--bench", default=BENCHES)
    ask.add_argument("--repeat", type=int, default=5)
    ask.add_argument("--env", action="append", default=[], help="NAME=VALUE for the program")
    ask.add_argument("--repaint", action="store_true",
                     help="ask for a paint every 2 ms: GPUI draws nothing while the display is off")
    ask.add_argument("--audio", type=pathlib.Path, help="a sound to open too; it is played nowhere")
    ask.add_argument("--video", type=pathlib.Path, help="a video to open too, with its sound")
    ask.add_argument("--fresh", action="store_true", help="read the media anew each time, not from the cache")
    ask.add_argument("--against", type=pathlib.Path, help="another program, measured in turns with the first")
    ask.add_argument("--layout", help="full, translation, ...; only the first program knows it for sure")
    args = ask.parse_args()
    exes = [exe.resolve() for exe in (args.exe, args.against) if exe]
    extra = dict(e.split("=", 1) for e in args.env)
    media = [path.resolve() for path in (args.video, args.audio) if path]
    for exe in exes:
        print(f"{exe} {exe.stat().st_size:,} bytes")
    for rows in map(int, args.rows.split(",")):
        for bench in args.bench.split(","):
            runs = [[] for _ in exes]
            for _ in range(args.repeat):
                for exe, own in zip(exes, runs):
                    if bench == "cold":
                        evict(exe)
                    own.append(run(exe, "start" if bench == "cold" else bench, rows, extra, args.repaint,
                                   media, args.fresh, args.layout))
            for n, (exe, own) in enumerate(zip(exes, runs)):
                (OUT / f"{exe.stem}-{n}-{bench}-{rows}.json").write_text(json.dumps(own, indent=1), "utf-8")
                name = f"{'other ' if n else ''}{bench}"
                print(f"{rows:>6} {name:<14} {summarise(bench, own)}", flush=True)


if __name__ == "__main__":
    main()
