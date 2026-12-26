#!/usr/bin/env python3
"""Compare the subtitles KaniSub draws with Aegisub's own pictures.

    python tools/bench/compare_subtitles.py <private_copy>/aegisub.exe <empty folder>

Aegisub runs on a hidden desktop, opens a script over a grey blank video, goes
to each line and saves a snapshot; KaniSub's example `draw` draws the same
moments. Point it at a private copy of Aegisub's folder: its config.json is
written here, so that it never reads or writes the settings of an installed one.
Requires pywin32, psutil, Pillow and numpy, and
`cargo build --release -p kanisub-media --example draw`.
"""
import json
import os
import pathlib
import subprocess
import sys
import time

import numpy as np
import win32con as wc
from PIL import Image

import hidden
from measure_aegisub import EXT, VK_DOWN, send

ROOT = pathlib.Path(__file__).resolve().parents[2]
WIDTH, HEIGHT = 1280, 720
LONG = "เมื่อวานนี้ฉันเดินไปตลาดกับเพื่อนเพื่อซื้อผลไม้และดอกไม้หลายชนิดก่อนที่ฝนจะตกลงมาอย่างหนักจนถนนทั้งสายกลายเป็นแม่น้ำ"
SPACED = "เมื่อวานนี้ฉันเดินไปตลาด กับเพื่อน เพื่อซื้อผลไม้และดอกไม้ หลายชนิด ก่อนที่ฝนจะตกลงมา อย่างหนัก จนถนนทั้งสาย กลายเป็นแม่น้ำ"
ENGLISH = "Yesterday I walked to the market with a friend to buy fruit and all kinds of flowers before the rain came down and the whole street became a river."
CASES = [
    ("english, short", "Default", "Hello there."),
    ("english, long", "Default", ENGLISH),
    ("english, \\q1", "Default", "{\\q1}" + ENGLISH),
    ("english, \\q2", "Default", "{\\q2}" + ENGLISH),
    ("english, \\q3", "Default", "{\\q3}" + ENGLISH),
    ("thai, short", "Default", "สวัสดีครับ ยินดีที่ได้รู้จัก"),
    ("thai, no spaces", "Default", LONG),
    ("thai, spaces", "Default", SPACED),
    ("thai, spaces, \\q1", "Default", "{\\q1}" + SPACED),
    ("thai, zero width spaces", "Default", "\u200b".join([LONG[:24], LONG[24:49], LONG[49:77], LONG[77:]])),
    ("thai, \\N", "Default", LONG[:49] + "\\N" + LONG[49:]),
    ("thai, tone marks", "Default", "{\\fs90}ปี่ ป้ำ ฟื้น ที่ น้ำ ญี่ปุ่น ฐิ กฎุ ฤๅษี เก๊กฮวย"),
    ("thai, TH font", "Thai", SPACED),
    ("thai, Angsana", "Default", "{\\fnAngsana New\\fs80}" + SPACED),
    ("thai, Cordia bold italic", "Default", "{\\fnCordia New\\fs80\\b1\\i1}" + SPACED),
    ("thai, missing font", "Default", "{\\fnNo Such Font}ภาษาไทยในฟอนต์ที่ไม่มี and English"),
    ("thai in a font without thai", "Default", "{\\fnTimes New Roman}ภาษาไทย with Times"),
    ("mixed with japanese", "Default", "ไทย English 日本語 한국어 العربية"),
    ("half seen", "Default", "{\\an5\\1a&H80&\\3a&H40&\\blur3\\bord6\\shad8}โปร่งแสง See-through"),
    ("placed and turned", "Default", "{\\pos(640,360)\\frz20\\frx30\\fry-25\\fax0.2}หมุนข้อความ Turned"),
    ("clip and colours", "Default", "{\\an8\\1c&H3050F0&\\3c&HF0F0F0&\\clip(300,0,900,60)}ตัดบางส่วน Clipped"),
    ("drawing", "Default", "{\\an7\\pos(200,200)\\p1\\1c&H00FF80&}m 0 0 b 100 -80 300 180 400 0 l 400 200 0 200"),
    ("karaoke, in the middle", "Default", "{\\k30}คา{\\kf50}รา{\\ko40}โอ{\\k100}เกะ"),
    ("moves and fades", "Default", "{\\move(100,100,900,500)\\fad(500,500)\\t(\\fscx200)}เคลื่อนที่"),
    ("a style that is not there", "Nowhere", "สไตล์ที่ไม่มี takes the default"),
    ("opaque box", "Box", "กล่องทึบ\\Nสองบรรทัด"),
]


def script(cases):
    rows = [f"""[Script Info]
ScriptType: v4.00+
WrapStyle: 0
ScaledBorderAndShadow: yes
PlayResX: {WIDTH}
PlayResY: {HEIGHT}
YCbCr Matrix: None

[Aegisub Project Garbage]
Video File: ?dummy:1.000000:200:{WIDTH}:{HEIGHT}:128:128:128:

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Tahoma,48,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,2,2,40,40,30,1
Style: Thai,Leelawadee UI,52,&H0000FFFF,&H000000FF,&H00402000,&H80000000,-1,0,0,0,100,100,0,0,1,3,0,2,40,40,30,222
Style: Box,Leelawadee UI,52,&H00FFFFFF,&H000000FF,&H60402000,&H80000000,0,0,0,0,100,100,0,0,3,6,0,8,40,40,30,222

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text"""]
    clock = lambda s: f"{s // 3600}:{s // 60 % 60:02}:{s % 60:02}"
    for i, (_, style, text) in enumerate(cases):
        # On the picture for three frames; the second is looked at.
        rows.append(f"Dialogue: 0,{clock(i * 4)}.00,{clock(i * 4 + 3)}.00,{style},,0,0,0,,{text}")
    return "\r\n".join(rows) + "\r\n"


def main(exe, out):
    exe, out = pathlib.Path(exe).resolve(), pathlib.Path(out).resolve()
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
    # Commands are reached through the menu, whose own lacks two of these.
    commands = ["video/jump/start", "video/frame/next", "video/frame/save"]
    (exe.parent / "menu.json").write_text(json.dumps({
        "main": [{"submenu": "main/video", "text": "&Video"}],
        "main/video": [{"command": command} for command in commands],
        "grid_context": [], "video_context": [],
    }), encoding="utf-8")
    source = out / "cases.ass"
    source.write_text(script(CASES), encoding="utf-8-sig", newline="")
    hidden.enter()
    app = hidden.App(exe, source)
    try:
        end = time.time() + 20
        while not app.child("wxGLCanvas") and time.time() < end:
            time.sleep(.1)
        app.wait_quiet(10)
        grid = app.grid()
        for i in range(len(CASES)):
            app.command("Video", "Jump Video to Start")
            app.command("Video", "Next Frame")
            app.command("Video", "Save PNG snapshot")
            send(grid, wc.WM_KEYDOWN, VK_DOWN, EXT)
    finally:
        app.close()
    environment = dict(os.environ, KANISUB_LIBASS=str(ROOT / ".tools/libass/bin"))
    draw = ROOT / "target/release/examples/draw.exe"
    print("largest difference, pixels off by more than 2, by more than 16, pixels drawn on")
    worst = 0
    for i, (name, _, _) in enumerate(CASES):
        file = out / f"dummy_001_{i * 4 + 1}.png"
        if not file.exists():
            print("no picture of", name)
            worst = 255
            continue
        theirs = np.asarray(Image.open(file).convert("RGB")).astype(int)
        raw = out / "ours.rgba"
        subprocess.run([draw, source, str(i * 4000 + 1000), str(WIDTH), str(HEIGHT), raw], check=True, env=environment)
        ours = np.fromfile(raw, np.uint8).reshape(HEIGHT, WIDTH, 4)[..., :3]
        Image.fromarray(ours).save(out / f"ours_{i * 4 + 1}.png")
        off = np.abs(theirs - ours.astype(int)).max(axis=2)
        worst = max(worst, off.max())
        drawn = (np.abs(theirs - 128).max(axis=2) > 0).sum()
        print(f"{name:32} {off.max():4} {(off > 2).sum():7} {(off > 16).sum():7} {drawn:7}")
    print("worst", worst)


if __name__ == "__main__":
    main(*sys.argv[1:3])
