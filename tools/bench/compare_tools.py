#!/usr/bin/env python3
"""Compare what KaniSub's tools make of a script with what Aegisub makes of it:
replacing, choosing lines, shifting times and the timing post-processor.

    python tools/bench/compare_tools.py <folder of Aegisub> <work folder> [words of a case...]

The folder is only read: private copies of the program run on a hidden desktop,
with settings of their own beside them, so that those of an installed one are never touched.
Lines that were chosen are deleted, to see which they were. Cases whose name
starts with * differ on purpose; docs/decisions says why.
Requires pywin32 and psutil, and
`cargo build --release -p kanisub-core --example tools`.
"""
import concurrent.futures
import json
import pathlib
import random
import shutil
import subprocess
import sys
import threading
import time
import unicodedata

import win32con as wc
import win32gui
import win32service

import hidden
from measure_aegisub import send, text_of

ROOT = pathlib.Path(__file__).resolve().parents[2]
COPIES = 6
STYLES = ["Default", "Sign", "ไทย"]
TEXTS = [
    "Where is everyone this morning?", "every{\\i1}one{\\i0} is here, one by one", "One, ONE and one", "{one}one{\\b1}",
    "ไม่มีใครบอกฉันเรื่องน้ำแข็ง", "น้ำ{\\b1}ใจ{\\b0}ของเขา น้ำใจงาม", "ที่นี่มีน้ำ\\Nที่นั่นก็มี", "ปี่ชวาดังที่สุดในโลก",
    "Straße and STRASSE", "Café and Cafe\u0301", "ΣΊΣΥΦΟΣ σίσυφος", "a  b   c", "", "x", "{\\pos(1,2)}one", "aaa", "one{\\one}two",
    "ทั้งone และ one ทั้งหมด", "price is $1 (one)", "un{\\k10}{\\k20}even {\\fnOne Font}text", "เก๊กฮวย กฎุมพี ฤๅษี", "one\\None\\None",
]


def line(start, end, text, style="Default", actor="", effect="", comment=False):
    clock = lambda cs: f"{cs // 360000}:{cs // 6000 % 60:02}:{cs // 100 % 60:02}.{cs % 100:02}"
    return f"{'Comment' if comment else 'Dialogue'}: 0,{clock(start)},{clock(end)},{style},{actor},0,0,0,{effect},{text}"


def words():
    rows, chance = [], random.Random(1)
    for n in range(3 * len(TEXTS)):
        rows.append(line(n * 300, n * 300 + 250, TEXTS[n % len(TEXTS)], STYLES[n // 5 % 3], ["", "One", "นที", "one two"][n % 4],
                         ["", "sel", "one"][chance.randrange(3)], n % 7 == 3))
    return rows


def times(seed, count=120, spread=260):
    """Lines whose starts all differ: Aegisub does not say which of two equal ones comes first."""
    chance, rows, at = random.Random(seed), [], 0
    for n in range(count):
        at += chance.choice([1, 3, 20, spread, spread * 2]) if n else 0
        long = chance.choice([0, 4, 90, 150, 300, 700])
        rows.append(line(at, at + long, f"line {n}", STYLES[n % 3], "", chance.choice(["", "sel"]), chance.random() < .1))
    chance.shuffle(rows)
    return rows


def script(rows, garbage):
    styles = "\n".join(f"Style: {name},Tahoma,48,&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,2,2,10,10,10,1"
                       for name in STYLES)
    return "\r\n".join(f"""[Script Info]
ScriptType: v4.00+
PlayResX: 640
PlayResY: 480

[Aegisub Project Garbage]
{garbage}

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
{styles}

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
""".splitlines() + rows) + "\r\n"


SELECT = dict(text="", field=0, mode=1, case=False, dialogue=True, comment=False, action=0, **{"not": False})
MARKED = SELECT | dict(text="sel", field=3, mode=0, comment=True)
REPLACE = dict(find="one", field=0, case=False, regex=False, skip_comments=False, skip_tags=False, limit=0, **{"with": "1"})
SHIFT = dict(affect=0, by_time=True, backward=True, frames=0, time=0, type=0)
POST = dict(lead_in=100, lead_out=350, gap=300, overlap=50, bias=.9, start_before=200, start_after=150, end_before=200, end_after=250,
            adjacent=True, keys=True, only_selected=False, out=True, **{"in": True})


def cases():
    out = []

    def add(name, tool, base, select=None, rows=None, video=None, **options):
        out.append(dict(name=name, tool=tool, options=base | options, select=select, rows=rows or words(), video=video))

    for name, options in {
        "": {}, "case": dict(find="One", case=True), "skip tags": dict(find="everyone", skip_tags=True),
        "skip comments": dict(skip_comments=True), "skip both": dict(skip_comments=True, skip_tags=True),
        "selected": dict(limit=1), "style": dict(find="sig", field=1), "actor": dict(field=2), "effect": dict(field=3, **{"with": "uno"}),
        "thai": dict(find="น้ำ", **{"with": "ชา"}), "thai vowel": dict(find="ำ", **{"with": "ำๆ"}), "thai consonant": dict(find="น", **{"with": "_"}),
        "thai mark": dict(find="้", **{"with": ""}), "thai skip tags": dict(find="น้ำใจ", skip_tags=True, **{"with": "ใจ"}),
        "sharp s": dict(find="STRASSE"), "sharp s back": dict(find="straße"), "accent": dict(find="café"), "*accent apart": dict(find="Cafe\u0301"),
        "sigma": dict(find="Σίσυφος"), "new row": dict(find="\\N", **{"with": " "}), "deletes": dict(find=" ", **{"with": ""}),
        "within itself": dict(find="aa", **{"with": "a"}), "tag": dict(find="{\\", **{"with": "{\\\\"}),
        "regex": dict(find="([a-z]+) ([a-z]+)", regex=True, **{"with": "$2 $1"}), "regex case": dict(find="[a-z]+", case=True, regex=True, **{"with": "<$&>"}),
        "regex start": dict(find="^", regex=True, **{"with": "- "}), "regex end": dict(find="$", regex=True, **{"with": "!"}),
        "regex empty": dict(find="x*", regex=True, **{"with": "-"}), "regex or": dict(find="one|two", regex=True, **{"with": "[$0]"}),
        "regex case of letters": dict(find="(o)(ne)", regex=True, **{"with": "\\u$1\\U$2\\E$2"}), "regex named": dict(find="(?<a>o)n", regex=True, **{"with": "${1}x"}),
        "regex look": dict(find="(?<=one )[a-z]", regex=True, **{"with": "_"}), "regex back": dict(find="(.)\\1", regex=True, **{"with": "$1"}),
        "regex new row": dict(find="\\\\N", regex=True, **{"with": " / "}), "regex new rows": dict(find="\\s", regex=True, **{"with": "\\\\N"}),
        "regex thai": dict(find="[ก-ฮ]น้ำ|น้ำ.", regex=True, **{"with": "[$&]"}), "regex skip tags": dict(find="every.*here", regex=True, skip_tags=True),
        "regex words of thai": dict(find="\\w+", regex=True, **{"with": "<$&>"}), "*regex skip tags all": dict(find=".", regex=True, skip_tags=True, **{"with": "."}),
    }.items():
        add(f"replace {name}", "replace", REPLACE, select=MARKED if name == "selected" else None, **options)
    for name, options in {
        "contains": dict(text="one"), "case": dict(text="One", case=True), "exact": dict(text="X", mode=0), "exact style": dict(text="sign", mode=0, field=1),
        "regex": dict(text="^.{3}$", mode=2), "regex thai": dict(text="น้ำ.*ี", mode=2), "comments": dict(text="one", comment=True, dialogue=False), "both": dict(text="one", comment=True),
        "not": dict(text="one", **{"not": True}), "not exact": dict(text="x", mode=0, comment=True, **{"not": True}), "actor": dict(text="one", field=2),
        "effect": dict(text="sel", field=3), "add": dict(text="aaa", action=1), "thai": dict(text="ที่"), "empty exact": dict(text="", mode=0),
    }.items():
        add(f"select {name}", "select", {}, select=SELECT | options)
    cfr, vfr = ("cfr", None), ("vfr", None)
    for name, options, video in [
        ("back", dict(time=1230), None), ("on", dict(time=54321, backward=False), None), ("selected", dict(time=500, affect=1), None),
        ("onward", dict(time=500, affect=2), None), ("starts", dict(time=700, type=1), None), ("ends", dict(time=70, type=2, backward=False), None),
        ("frames", dict(by_time=False, frames=7), cfr), ("frames on", dict(by_time=False, frames=13, backward=False), cfr), ("no frames", dict(by_time=False), cfr),
        ("frames that vary", dict(by_time=False, frames=5), vfr), ("frames that vary on", dict(by_time=False, frames=31, backward=False), vfr),
        ("ends by frames that vary", dict(by_time=False, frames=3, type=2, affect=2), vfr),
    ]:
        add(f"shift {name}", "shift", SHIFT, select=MARKED if "affect" in options else None, rows=times(len(name)), video=video, **options)
    keyed, keyed_vfr = ("cfr", 7), ("vfr", 8)
    off = dict(out=False, adjacent=False, keys=False, **{"in": False})
    for name, options, video in [
        ("first settings", {}, keyed), ("first settings, frames that vary", {}, keyed_vfr), ("no video", {}, None), ("lead in", off | {"in": True, "lead_in": 900}, None),
        ("lead out", off | dict(out=True, lead_out=1500), None), ("adjacent", off | dict(adjacent=True, gap=2700, overlap=900, bias=.35), None),
        ("adjacent, at the end", off | dict(adjacent=True, gap=2700, overlap=2000, bias=1.0), None),
        ("scenes", off | dict(keys=True), keyed), ("scenes far", off | dict(keys=True, start_before=900, start_after=700, end_before=800, end_after=1000), keyed_vfr),
        ("selected", dict(only_selected=True), keyed), ("all far", dict(lead_in=700, lead_out=900, gap=1000, overlap=400, bias=.5), keyed_vfr),
    ]:
        add(f"post {name}", "post", POST, select=MARKED if "only_selected" in options else None, rows=times(100 + len(name)), video=video, **options)
    return out


def files(case, folder, again):
    """The script of a case and what belongs to it."""
    garbage = "Audio URI: \r\nScroll Position: 0"
    if case["video"]:
        kind, keys = case["video"]
        count = 9000
        garbage += f"\r\nVideo File: ?dummy:23.976:{count}:320:180:0:0:0:"
        chance = random.Random(5)
        if kind == "vfr":
            at, stamps = 0.0, []
            for n in range(count):
                stamps.append(at)
                at += [1001 / 24, 1001 / 30, 1001 / 60, 200][(n // 50) % 4]
            (folder / "times.txt").write_text("# timecode format v2\n" + "\n".join(f"{t:.6f}" for t in stamps) + "\n")
            garbage += "\r\nTimecodes File: times.txt"
            case["timecodes"] = str(folder / "times.txt")
        if keys:
            frames = sorted({0, *(chance.randrange(count) for _ in range(count // 60))})
            (folder / "keys.txt").write_text("# keyframe format v1\nfps 0\n" + "\n".join(map(str, frames)) + "\n")
            garbage += "\r\nKeyframes File: keys.txt"
            case["keyframes"], case["last"] = str(folder / "keys.txt"), count - 1
    if not again:
        (folder / "case.ass").write_text(script(case["rows"], garbage), "utf-8-sig", newline="")
    (folder / "ours_in.ass").write_text(script(case["rows"], ""), "utf-8", newline="")
    case["script"], case["ours"] = str(folder / "ours_in.ass"), str(folder / "ours.ass")
    case["theirs"] = str(folder / "case.ass")


def settings(case):
    select = SELECT | (case["select"] or {})
    r, s, p = (base | (case["options"] if case["tool"] == tool else {}) for tool, base in (("replace", REPLACE), ("shift", SHIFT), ("post", POST)))
    return {
        "App": {"Auto": {"Check For Updates": False, "Load Linked Files": 1, "Backup": False, "Save": False}, "First Start": False, "Language": "en", "Maximized": False},
        "Subtitle": {"Provider": "libass"}, "Video": {"Script Resolution Mismatch": 0},
        "Tool": {
            "Select Lines": {"Action": select["action"], "Condition": int(select["not"]), "Field": select["field"], "Mode": select["mode"], "Text": select["text"],
                             "Match": {"Case": select["case"], "Comment": select["comment"], "Dialogue": select["dialogue"]}},
            "Search Replace": {"Affect": r["limit"], "Field": r["field"], "Match Case": r["case"], "RegExp": r["regex"], "Skip Comments": r["skip_comments"], "Skip Tags": r["skip_tags"]},
            "Shift Times": {"Affect": s["affect"], "ByTime": s["by_time"], "Direction": s["backward"], "Frames": s["frames"], "Time": s["time"], "Type": s["type"]},
            "Timing Post Processor": {
                "Adjacent Bias": p["bias"], "Enable": {"Adjacent": p["adjacent"], "Keyframe": p["keys"], "Lead": {"IN": p["in"], "OUT": p["out"]}},
                "Only Selection": p["only_selected"], "Lead": {"IN": p["lead_in"], "OUT": p["lead_out"]},
                "Threshold": {"Adjacent Gap": p["gap"], "Adjacent Overlap": p["overlap"], "Key End After": p["end_after"], "Key End Before": p["end_before"],
                              "Key Start After": p["start_after"], "Key Start Before": p["start_before"]}}},
    }


class Aegisub(hidden.App):
    def dialog(self, limit=5, but=None):
        """The dialog that opens next, once it answers."""
        end = time.time() + limit
        while time.time() < end:
            for window in self.windows():
                if window not in (self.h, but) and win32gui.IsWindowEnabled(window) and self.child("Button", parent=window):
                    send(window, 0)
                    return window
            time.sleep(.02)
        raise TimeoutError("no dialog")

    def press(self, dialog, label):
        # Posted: what opens next would keep the message from returning.
        found = [b for b in self.child("Button", parent=dialog) if text_of(b).replace("&", "").lower() == label.lower()]
        win32gui.PostMessage(found[0], wc.BM_CLICK, 0, 0)

    def gone(self, dialog, limit=10):
        end = time.time() + limit
        while win32gui.IsWindow(dialog) and win32gui.IsWindowVisible(dialog):
            if time.time() > end:
                raise TimeoutError("the dialog stays")
            time.sleep(.02)
        send(self.h, 0)

    def open(self, *path):
        win32gui.PostMessage(self.h, wc.WM_COMMAND, self.menu_id(*path), 0)
        return self.dialog()


def theirs(exe, case):
    folder = exe.parent
    (folder / "config.json").write_text(json.dumps(settings(case), ensure_ascii=False), "utf-8")
    names = {"Find": [case["options"].get("find", "")], "Replace": [case["options"].get("with", "")]}
    (folder / "mru.json").write_text(json.dumps(names, ensure_ascii=False), "utf-8")
    app = Aegisub(exe, case["theirs"])
    try:
        if case["video"]:
            app.wait_quiet(5)
        if case["select"]:
            dialog = app.open("tools", "Select Lines")
            app.press(dialog, "OK")
            app.gone(dialog)
        if case["tool"] == "select":
            app.command("tools", "Delete Lines")
        elif case["tool"] == "replace":
            dialog = app.open("tools", "Find and Replace")
            app.press(dialog, "Replace all")
            # It says how many there were in a box of its own.
            box = app.dialog(but=dialog)
            app.press(box, "OK")
            app.gone(box)
        else:
            dialog = app.open("tools", "Shift Times" if case["tool"] == "shift" else "Timing Post-Processor")
            app.press(dialog, "OK")
            app.gone(dialog)
        time.sleep(.1)
        app.command("tools", "Save Subtitles")
        time.sleep(.1)
    finally:
        app.close()


def events(path):
    # Aegisub also composes letters and marks in lines it only looked at.
    return [unicodedata.normalize("NFC", row) for row in pathlib.Path(path).read_text("utf-8-sig").splitlines() if row.startswith(("Dialogue:", "Comment:"))]


def compare(todo, work):
    (work / "cases.json").write_text(json.dumps([{k: v for k, v in case.items() if k != "rows"} for case in todo], ensure_ascii=False), "utf-8")
    subprocess.run([ROOT / "target/release/examples/tools.exe", work / "cases.json"], check=True)
    bad = 0
    for case in todo:
        a, b = events(case["theirs"]), events(case["ours"])
        changed = sum(x != y for x, y in zip(a, case["rows"])) + abs(len(a) - len(case["rows"]))
        off = [(x, y) for x, y in zip(a, b) if x != y]
        is_same = not off and len(a) == len(b)
        bad += not is_same and not case["name"].startswith("*") and "*" not in case["name"]
        print(f"{'same' if is_same else 'DIFFERENT':10}{case['name']:48} lines {len(a):4} changed {changed:4}  {case.get('trouble', '')}")
        shown = {tuple(row.split(",", 9)[-1] for row in pair) for pair in off} if case["tool"] == "replace" else off
        for x, y in list(shown)[:12]:
            print("    Aegisub ", x, "\n    KaniSub ", y)
        if len(a) != len(b):
            print("    lines", len(a), len(b))
    print("different without a reason:", bad)



def main(source, work, *wanted):
    again = "again" in wanted  # with what Aegisub made the last time
    wanted = [word for word in wanted if word != "again"]
    source, work = pathlib.Path(source).resolve(), pathlib.Path(work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    todo = [case for case in cases() if all(word in case["name"] for word in wanted)]
    menu = ["tool/line/select", "edit/find_replace", "time/shift", "tool/time/postprocess", "edit/line/delete", "subtitle/save"]
    for copy in range(COPIES):
        folder = work / f"copy{copy}"
        if not (folder / "aegisub.exe").exists():
            shutil.copytree(source, folder, dirs_exist_ok=True)
        (folder / "menu.json").write_text(json.dumps({"main": [{"submenu": "main/tools", "text": "&Tools"}], "main/tools": [{"command": c} for c in menu],
                                                      "grid_context": [], "video_context": []}), "utf-8")
    for n, case in enumerate(todo):
        folder = work / f"case{n}"
        folder.mkdir(exist_ok=True)
        files(case, folder, again)
    if again:
        return compare(todo, work)
    hidden.enter()
    seats, local, lock = list(range(COPIES)), threading.local(), threading.Lock()

    def sit():
        with lock:
            local.exe = work / f"copy{seats.pop()}" / "aegisub.exe"
            hidden.desktop.SetThreadDesktop()

    def run(case):
        for again in range(2):
            try:
                return theirs(local.exe, case)
            except (TimeoutError, IndexError, KeyError) as error:
                case["trouble"] = repr(error)
                (pathlib.Path(case["theirs"])).write_text(script(case["rows"], ""), "utf-8-sig", newline="")
    with concurrent.futures.ThreadPoolExecutor(COPIES, initializer=sit) as pool:
        list(pool.map(run, todo))
    compare(todo, work)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(*sys.argv[1:])
