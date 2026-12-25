#!/usr/bin/env python3
"""Whether lines KaniSub broke are inside the picture in Aegisub too.

    python tools/bench/compare_widths.py <private_copy>/aegisub.exe <empty folder>

KaniSub opens a script, breaks every line that is too wide with the keyboard
and saves it. Aegisub, on a hidden desktop, then draws each line of the script
as it was and as it was saved, over a grey blank video. Text that goes on
beyond the picture reaches its first or last column. Point it at a private copy
of Aegisub's folder: its config.json is written here. Needs what
compare_subtitles.py needs, and `cargo build --profile quick -p kanisub`.
"""
import concurrent.futures
import json
import pathlib
import sys
import time

import numpy as np
import win32con as wc
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path += [str(ROOT / "tools/win")]
import hidden  # noqa: E402
from drive import App  # noqa: E402
from measure_aegisub import EXT, VK_DOWN, send  # noqa: E402
from shots import SCRIPT  # noqa: E402

LINES = [
    "ถ้าเธอยังไม่ยอมบอกความจริงกับฉันตอนนี้เราก็คงไม่มีทางช่วยเพื่อนของเธอออกมาจากที่นั่นได้ทันเวลา",
    "ทุกคนหายไปไหนกันหมดเช้านี้",
    "{\\i1}ฉันรู้ว่าเธอไม่อยากฟังแต่{\\i0}จอห์นบอกว่าเขาจะรอพวกเราอยู่ที่สถานีรถไฟจนกว่าขบวนสุดท้ายจะออกไป",
    "ก่อนที่พายุจะพัดเข้ามาถึงหมู่บ้านริมทะเลแห่งนี้ชาวประมงทุกคนต้องนำเรือกลับเข้าฝั่งและช่วยกันขนข้าวของขึ้นไปไว้บนศาลาวัดเพราะไม่มีใครรู้ว่าน้ำจะขึ้นสูงแค่ไหนในคืนนี้",
    "{\\fs100}พวกเขาบอกว่าจะกลับมาพรุ่งนี้แต่ฉันไม่เชื่อเลยสักนิดเดียวเพราะเคยโดนหลอก",
    "{\\q2}Yesterday I walked to the market with a friend to buy fruit and all kinds of flowers before the rain came",
    "{\\an8}เด็กๆวิ่งเล่นอยู่ในสวนหลังบ้านทั้งวันโดยไม่มีใครรู้เลยว่าประตูรั้วถูกเปิดทิ้งไว้ตั้งแต่เมื่อคืน",
    "{\\fnLeelawadee UI\\b1}รถเมล์สายสุดท้ายออกจากท่าไปแล้วเราคงต้องเดินกลับบ้านด้วยกันท่ามกลางสายฝนที่ตกหนักขึ้นเรื่อยๆ",
]


def script():
    head = SCRIPT.replace("640", "1920").replace("360", "1080").replace("Tahoma,28", "Tahoma,72")
    head = head.replace("[V4+", "[Aegisub Project Garbage]\nVideo File: ?dummy:1.000000:200:1920:1080:128:128:128:\n\n[V4+")
    rows = [f"Dialogue: 0,0:00:{n * 3:02}.00,0:00:{n * 3 + 3:02}.00,Default,,0,0,0,,{line}" for n, line in enumerate(LINES)]
    return head + "\n".join(rows) + "\n"


def broken(path):
    """The script as KaniSub saves it with all of its lines selected and broken."""
    with App("compare-widths", path) as app:
        # Away from the question about the video, and from the text to the grid.
        app.key("escape", "escape", "ctrl+a", wait=.4)
        app.key("ctrl+shift+enter", wait=2)
        app.key("ctrl+s", wait=1)


def pictures(exe, source, out):
    """For each line whether Aegisub draws in the first or the last column."""
    out.mkdir(parents=True, exist_ok=True)
    for old in out.glob("dummy_*.png"):
        old.unlink()
    (exe.parent / "config.json").write_text(json.dumps({
        "App": {"Auto": {"Check For Updates": False, "Load Linked Files": 1, "Backup": False, "Save": False},
                "First Start": False, "Language": "en", "Maximized": False},
        "Path": {"Screenshot": str(out)},
        "Subtitle": {"Provider": "libass"},
        "Video": {"Script Resolution Mismatch": 0},
    }), encoding="utf-8")
    commands = ["video/jump/start", "video/frame/next", "video/frame/save"]
    (exe.parent / "menu.json").write_text(json.dumps({
        "main": [{"submenu": "main/video", "text": "&Video"}],
        "main/video": [{"command": command} for command in commands],
        "grid_context": [], "video_context": [],
    }), encoding="utf-8")
    hidden.enter()
    app = hidden.App(exe, source)
    try:
        end = time.time() + 20
        while not app.child("wxGLCanvas") and time.time() < end:
            time.sleep(.1)
        app.wait_quiet(10)
        grid = app.grid()
        for _ in LINES:
            app.command("Video", "Jump Video to Start")
            app.command("Video", "Next Frame")
            app.command("Video", "Save PNG snapshot")
            send(grid, wc.WM_KEYDOWN, VK_DOWN, EXT)
    finally:
        app.close()
    found = []
    for n in range(len(LINES)):
        picture = np.asarray(Image.open(out / f"dummy_001_{n * 3 + 1}.png").convert("RGB")).astype(int)
        drawn = np.abs(picture - 128).max(axis=2) > 16
        assert drawn.any(), f"line {n + 1} is not there"
        columns = np.flatnonzero(drawn.any(axis=0))
        found.append((int(columns[0]), picture.shape[1] - 1 - int(columns[-1])))
    return found


def main(exe, out):
    exe, out = pathlib.Path(exe).resolve(), pathlib.Path(out).resolve()
    out.mkdir(parents=True, exist_ok=True)
    before, after = out / "before.ass", out / "after.ass"
    for path in (before, after):
        path.write_text(script(), "utf-8-sig")
    run = lambda *job: concurrent.futures.ThreadPoolExecutor(1).submit(*job).result()
    run(broken, after)
    then, now = (run(pictures, exe, path, out / path.stem) for path in (before, after))
    texts = [line.split(",", 9)[9] for line in after.read_text("utf-8-sig").splitlines() if line.startswith("Dialogue:")]
    print("free columns at the left and right, before and after, and the rows added")
    for a, b, old, new in zip(then, now, LINES, texts):
        assert new.replace("\\N", "").replace(" ", "") == old.replace(" ", "")
        print(a, b, new.count("\\N"))
    outside = lambda of: sum(min(ends) == 0 for ends in of)
    print(f"out of the picture: {outside(then)} before, {outside(now)} after")
    assert outside(now) == 0


if __name__ == "__main__":
    main(*sys.argv[1:3])
