#!/usr/bin/env python3
"""Compare the picture of a font attached to an MKV with that of the same font
installed in Windows.

    python tools/bench/compare_fonts.py <empty folder>

Nothing is installed. The font is one that is installed already and whose
licence allows changes (Sarabun, SIL Open Font License): copies of it get a
name that no font has and are attached to a video by FFmpeg. KaniSub's example
`draw` draws the same lines with the installed font and with the attached one.
The pictures have to be the same, byte for byte, and another one than without
the video. Requires fontTools, ffmpeg and
`cargo build --release -p kanisub-media --example draw`.
"""
import os
import pathlib
import subprocess
import sys
import winreg

from fontTools.ttLib import TTFont

ROOT = pathlib.Path(__file__).resolve().parents[2]
DRAW = ROOT / "target/release/examples/draw.exe"
OWN, OTHER = "Sarabun", "KaniSub Copy"
FACES = ["Regular", "Bold", "Italic", "BoldItalic"]
LINES = [
    "ภาษาไทย ปี่ ป้ำ ฟื้น ที่ น้ำ ญี่ปุ่น ฐิ กฎุ and English 0123",
    "{\\b1}ตัวหนา Bold {\\i1}ทั้งหนาและเอียง Bold italic{\\b0} ตัวเอียง Italic",
    "{\\fs90\\blur2\\bord5\\shad6}เงาและขอบ Shadow",
    "{\\an5\\frz20\\fry-25\\fscx130}หมุนข้อความ Turned",
    "{\\an8\\q0}" + "ข้อความยาวที่ต้องตัดบรรทัด with English words between " * 5,
    "{\\k30}คา{\\kf50}รา{\\ko40}โอ{\\k100}เกะ {\\u1}ขีดเส้นใต้{\\u0}{\\s1} ขีดฆ่า",
]
SIZES = [(1280, 720), (1920, 1080), (640, 360)]


def installed():
    folders = [r"C:\Windows\Fonts", os.path.expandvars(r"%LOCALAPPDATA%\Microsoft\Windows\Fonts")]
    found = [pathlib.Path(f) / f"{OWN}-{face}.ttf" for face in FACES for f in folders]
    return [path for path in found if path.exists()]


def fonts_in_windows():
    """Every font Windows knows, to see that it knows no other afterwards."""
    key = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts"
    known = set()
    for root in [winreg.HKEY_LOCAL_MACHINE, winreg.HKEY_CURRENT_USER]:
        with winreg.OpenKey(root, key) as opened:
            known |= {winreg.EnumValue(opened, n)[:2] for n in range(winreg.QueryInfoKey(opened)[1])}
    return known


def renamed(path, out):
    font = TTFont(path)
    for record in font["name"].names:
        text = record.toUnicode()
        if record.nameID in (1, 3, 4, 6, 16):
            new = OTHER.replace(" ", "") if record.nameID == 6 else OTHER
            record.string = text.replace(OWN, new)
    font.save(out)


def script(folder, family):
    style = f"Style: Default,{family},48,&H00FFFFFF,&H0000FFFF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,2,2,20,20,20,1"
    rows = [f"Dialogue: 0,0:00:{n:02}.00,0:00:{n:02}.90,Default,,0,0,0,,{line}" for n, line in enumerate(LINES)]
    text = "\n".join([
        "[Script Info]", "ScriptType: v4.00+", "PlayResX: 1280", "PlayResY: 720", "", "[V4+ Styles]",
        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic,"
        " Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL,"
        " MarginR, MarginV, Encoding", style, "", "[Events]",
        "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text", *rows, ""])
    path = folder / f"{family}.ass"
    path.write_text(text, encoding="utf-8")
    return path


def draw(folder, script, ms, size, *video):
    out = folder / "picture.rgba"
    environment = {**os.environ, "KANISUB_LIBASS": str(ROOT / ".tools/libass/bin")}
    subprocess.run([DRAW, script, str(ms), *map(str, size), out, *video], check=True, env=environment)
    return out.read_bytes()


def main():
    folder = pathlib.Path(sys.argv[1])
    if any(folder.iterdir()):
        sys.exit("the folder is not empty")
    before = fonts_in_windows()
    video = folder / "film.mkv"
    attach = []
    for n, path in enumerate(installed()):
        copy = folder / f"copy-{n}.ttf"
        renamed(path, copy)
        attach += ["-attach", copy, f"-metadata:s:t:{n}", "mimetype=font/ttf"]
    if len(attach) != 4 * len(FACES):
        sys.exit(f"{OWN} is not installed in all of {FACES}")
    subprocess.run(["ffmpeg", "-v", "error", "-f", "lavfi", "-i", "color=gray:s=64x36:d=1", *attach, video], check=True)
    own, other = script(folder, OWN), script(folder, OTHER)
    wrong = 0
    for size in SIZES:
        for n, line in enumerate(LINES):
            for ms in [n * 1000, n * 1000 + 450]:
                there = draw(folder, own, ms, size)
                attached = draw(folder, other, ms, size, video)
                without = draw(folder, other, ms, size)
                apart = sum(a != b for a, b in zip(there, attached)) if there != attached else 0
                if apart or attached == without or len(set(there)) < 3:
                    wrong += 1
                    print(f"{size} {ms} ms: {apart} bytes differ, same as without: {attached == without}: {line[:40]}")
    print(f"{len(SIZES) * len(LINES) * 2} pictures, wrong: {wrong}")
    print("fonts in Windows are as before:", fonts_in_windows() == before)
    sys.exit(wrong > 0)


main()
