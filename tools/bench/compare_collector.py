#!/usr/bin/env python3
"""The fonts that KaniSub's collector finds beside those of Aegisub's.

    python tools/bench/compare_collector.py <folder of Aegisub> <work folder>

Both programs run on a hidden desktop, Aegisub as a private copy with settings
of its own, and copy the fonts of the same scripts into folders: one script
with every font of this computer in four faces, and one with all that tags do.
Compared are the files they copied, the fonts they did not find and the
characters they miss. Fonts in Windows are only read.
Requires pywin32, psutil, Pillow and `cargo build --profile quick -p kanisub`.
"""
import collections
import concurrent.futures
import ctypes
import hashlib
import json
import pathlib
import re
import shutil
import sys
import time
import winreg

ROOT = pathlib.Path(__file__).resolve().parents[2]
sys.path[:0] = [str(ROOT / "tools/win")]
HEAD = """[Script Info]
ScriptType: v4.00+
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
"""
EVENTS = "[Events]\nFormat: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text\n"
TAGS = [
    ("Default", "plain"), ("Default", "ก ข น้ำใจ"), ("Default", "{\\b1}bold{\\i1}both{\\b0}aslant{\\r}plain"),
    ("Default", "{\\b500}medium{\\b900}black{\\b}own"), ("Sign", "{\\fn0}zero{\\fn}nothing{\\fntahoma}lower"), ("Sign", "{\\rSong}song{\\r}sign"),
    ("Song", "{\\fnNo Such Font}lost{\\fnArial}found"), ("Song", "a\\hb\\Nc\\nd\\x"), ("Default", "{\\p1}m 0 0 l 9 9{\\p0}"),
    ("Default", "{\\fnWingdings\\p1}m 0 0 l 9 9{\\p0}"), ("Default", "{only a comment}x"), ("Default", "日本語{\\fnMS Gothic}日本語"),
    ("Default", "{\\t(0,500,\\fs40)}grows"), ("Default", "{\\b1}"), ("Upright", "{\\i0}y{\\i}z"), ("Default", "{\\fnCourier New\\fnConsolas}last"),
]
# On purpose, see docs/decisions/font-collector.md.
DIFFERENT = {"@": [("Up", "vertical")], "\\t": [("Default", "{\\t(0,500,\\i1)}turns")], "style": [("Gone", "no style")], "\\r": [("Default", "{\\rNobody}x")],
             "case": [("Default", "{\\fnARIAL}a{\\fnarial}ก")]}


def family_names():
    """What a script would call the fonts here."""
    names = set()
    with winreg.OpenKey(winreg.HKEY_LOCAL_MACHINE, r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\Fonts") as key:
        for n in range(winreg.QueryInfoKey(key)[1]):
            for name in winreg.EnumValue(key, n)[0].split(" (")[0].split(" & "):
                names.add(re.sub(r"( (Bold|Italic|Oblique|Regular))+$", "", name.strip()))
    return sorted(name for name in names if len(name) < 32 and "," not in name and not re.search(r"\d+,\d+|\d{2}$", name))


def script(styles, lines):
    row = "Style: {},{},40,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,{},{},0,0,100,100,0,0,1,2,2,2,10,10,10,1\n"
    out = HEAD + "".join(row.format(*style) for style in styles) + "\n" + EVENTS
    return out + "".join(f"Dialogue: 0,0:00:{n % 60:02}.00,0:00:{n % 60:02}.50,{style},,0,0,0,,{text}\n" for n, (style, text) in enumerate(lines))


def cases():
    styles = [("Default", "Arial", 0, 0), ("Sign", "Georgia", -1, 0), ("Song", "Leelawadee UI", 0, -1), ("Upright", "Times New Roman", 0, -1), ("Up", "@MS Gothic", 0, 0)]
    out = {"tags": (styles, TAGS)} | {f"* {name}": (styles, lines) for name, lines in DIFFERENT.items()}
    faces = [f"{{\\fn{name}\\b{bold}\\i{italic}}}Ab1 กน้ำ ß Ж" for name in family_names() for bold in (0, 1) for italic in (0, 1)]
    out["all fonts"] = (styles, [("Default", text) for text in faces])
    return out




def text_of_editor(window, pid):
    """The text of a Scintilla control in another program, which only answers into its own memory."""
    from measure_aegisub import send
    kernel = ctypes.WinDLL("kernel32")
    kernel.VirtualAllocEx.restype = kernel.OpenProcess.restype = ctypes.c_void_p
    process = ctypes.c_void_p(kernel.OpenProcess(0x38, False, pid))
    length = ctypes.windll.user32.SendMessageW(window, 2006, 0, 0)
    place = ctypes.c_void_p(kernel.VirtualAllocEx(process, None, ctypes.c_size_t(length + 1), 0x3000, 4))
    send(window, 2182, length + 1, place.value)
    out = ctypes.create_string_buffer(length + 1)
    kernel.ReadProcessMemory(process, place, out, ctypes.c_size_t(length + 1), None)
    kernel.VirtualFreeEx(process, place, ctypes.c_size_t(0), 0x8000)
    kernel.CloseHandle(process)
    return out.value.decode("utf-8")


def theirs(exe, file, folder):
    import win32gui

    from compare_tools import Aegisub
    from measure_aegisub import text_of
    home = exe.parent
    (home / "menu.json").write_text(json.dumps({"main": [{"submenu": "main/tools", "text": "&Tools"}], "main/tools": [{"command": "tool/font_collector"}],
                                                "grid_context": [], "video_context": []}), "utf-8")
    (home / "config.json").write_text(json.dumps({
        "App": {"Auto": {"Check For Updates": False, "Backup": False, "Save": False, "Load Linked Files": 0}, "First Start": False, "Language": "en"},
        "Tool": {"Fonts Collector": {"Action": 1}}, "Path": {"Fonts Collector Destination": str(folder)}}), "utf-8")
    app = Aegisub(exe, file)
    try:
        dialog = app.open("tools", "Fonts Collector")
        start = next(b for b in app.child("Button", parent=dialog) if "Start" in text_of(b))
        app.press(dialog, "Start!")
        time.sleep(.3)
        end = time.time() + 120
        while not win32gui.IsWindowEnabled(start):
            assert time.time() < end, "it does not end"
            time.sleep(.1)
        editor = []
        win32gui.EnumChildWindows(dialog, lambda c, _: editor.append(c) or True, None)
        editor = [c for c in editor if ctypes.windll.user32.SendMessageW(c, 2006, 0, 0) > 0 and "Scintilla" in win32gui.GetClassName(c) or win32gui.GetWindowRect(c)[3] - win32gui.GetWindowRect(c)[1] > 250 and win32gui.GetClassName(c) not in ("Button", "Static")]
        log = max((text_of_editor(c, app.p.pid) for c in editor), key=len)
    finally:
        app.close()
    (folder.parent / f"{folder.name}.txt").write_text(log, "utf-8")
    lost = {name.lower().lstrip("@") for name in re.findall(r"Could not find font '(.*)'", log)}
    lacks = collections.Counter()
    for name, count in re.findall(r"'(.*)' is missing (\d+) glyphs used", log):
        lacks[name.lower(), int(count)] += 1
    for name, characters in re.findall(r"'(.*)' is missing the following glyphs used: ((?:.|\n - U\+)*)", log):
        shown, *blank = characters.split("\n - U+")
        lacks[name.lower(), len(shown.strip()) + len(blank)] += 1
    return lost, lacks


def ours(file, folder, name):
    from drive import App

    from shots import ATTACHMENTS, menu
    with App(f"collector-{name}", file, size=(1280, 720), collect_action="folder", collect_folder=str(folder)) as app:
        log = lambda: (ROOT / f"target/look/collector-{name}.log").read_text("utf-8", "replace")

        def wait(times):
            end = time.time() + 120
            while log().count("collected fonts:") < times:
                assert time.time() < end, "it does not end"
                time.sleep(.1)
        menu(app, "file", *["down"] * (ATTACHMENTS + 1))
        wait(1)
        time.sleep(.3)
        app.key("enter")
        wait(2)
        said = log().split("collected fonts:")[1]
    lost, lacks = set(), collections.Counter()
    for family, origin, missing in re.findall(r'font Face \{ family: "(.*?)", .*?\} from (.*?) in \d+ lines lacks "(.*)"', said):
        if origin == "Missing":
            lost.add(family.lower())
        missing = re.sub(r"\\u\{[0-9a-f]+\}", "?", missing)
        if missing:
            lacks[family.lower(), len(missing)] += 1
    return lost, lacks


def main(program, work):
    import drive  # makes windows in the thread that imports it, which then cannot change desktop
    from compare_tools import hidden
    work = pathlib.Path(work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    exe = work / "copy/aegisub.exe"
    if not exe.exists():
        shutil.copytree(program, exe.parent, dirs_exist_ok=True)
    todo = []
    for n, (name, (styles, lines)) in enumerate(cases().items()):
        folder = work / str(n)
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
        (folder / "a.ass").write_text(script(styles, lines), "utf-8-sig")
        todo.append((n, name, folder, len(lines)))
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        our = {n: pool.submit(ours, folder / "a.ass", folder / "ours", str(n)).result() for n, _, folder, _ in todo}
    with concurrent.futures.ThreadPoolExecutor(1, initializer=hidden.enter) as pool:
        their = {n: pool.submit(theirs, exe, folder / "a.ass", folder / "theirs").result() for n, _, folder, _ in todo}
    bad = 0
    for n, name, folder, lines in todo:
        files = [{f.name.lower(): hashlib.sha256(f.read_bytes()).hexdigest() for f in (folder / side).glob("*")} for side in ("theirs", "ours")]
        parts = {"files": files, "not found": (their[n][0], our[n][0]), "lacking": (their[n][1], our[n][1])}
        same = all(a == b for a, b in parts.values())
        bad += not same and not name.startswith("*")
        print(f"{'same' if same else 'DIFFERENT':10}{name:12} lines {lines:4} files {len(files[0]):4} {len(files[1]):4}  not found {len(their[n][0])} {len(our[n][0])}  lacking {sum(their[n][1].values())} {sum(our[n][1].values())}")
        for what, (a, b) in parts.items():
            for side, one, other in (("only Aegisub", a, b), ("only KaniSub", b, a)):
                more = sorted(str(key) for key in one if key not in other or (isinstance(one, dict) and one[key] != other[key]))
                if more:
                    print(f"    {what}, {side}: {', '.join(more[:12])}{' …' if len(more) > 12 else ''}")
    print("different without a reason:", bad)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(*sys.argv[1:])
