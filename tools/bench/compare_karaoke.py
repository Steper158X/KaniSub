#!/usr/bin/env python3
"""Compare what KaniSub makes of karaoke with what Aegisub makes of it: syllables
split, joined and timed with the mouse and the keys, and the Kanji Timer.

    python tools/bench/compare_karaoke.py <folder of Aegisub> <work folder> [again] [words of a case...]

The folder is only read: private copies of the program run on a hidden desktop,
with settings of their own beside them and a sound of silence, and nothing is
played. "again" compares with what Aegisub made the last time. Cases whose name
starts with * differ on purpose; docs/decisions/karaoke.md says why.
Requires pywin32 and psutil, and
`cargo build --profile quick -p kanisub-core --example karaoke`.
"""
import concurrent.futures
import json
import pathlib
import shutil
import subprocess
import sys
import threading
import time
import unicodedata

import win32con as wc
import win32gui

import hidden
from compare_tools import line, script
from measure_aegisub import send

ROOT = pathlib.Path(__file__).resolve().parents[2]
COPIES = 8
ZOOM = 6  # 250 %: 8 ms a pixel
MS = 8
COMMANDS = ["audio/karaoke", "audio/commit/stay", "time/length/increase", "time/length/decrease", "time/length/increase/shift", "time/length/decrease/shift",
            "time/start/increase", "time/start/decrease", "time/lead/in", "time/lead/out", "tool/time/kanji", "subtitle/save"]
KEYS = {"R": wc.VK_RIGHT, "L": wc.VK_LEFT, "U": wc.VK_UP, "D": wc.VK_DOWN, "E": wc.VK_RETURN, "B": wc.VK_BACK}


def cells(text):
    """The characters as Aegisub shows them; enough for the texts here."""
    out = []
    for c in text:
        if out and (unicodedata.combining(c) or unicodedata.category(c) in ("Mn", "Me") or c == "ำ"):
            out[-1] += c
        else:
            out.append(c)
    return out


def cases():
    """Aegisub takes the spaces at the end of a line away as it reads a file, so
    none has any."""
    out = []

    def add(name, text, *actions, shown=None, auto=True, start=100, end=400):
        """`shown` are the texts of the syllables at first, for the clicks on them."""
        out.append(dict(name=name, kind="syllables", rows=[line(start, end, text)], actions=[list(a) for a in actions], shown=shown, auto=auto))

    accept = ("accept",)
    texts = {
        "no tag": ("one two three", ["one ", "two ", "three"]), "one word": ("alone", ["alone"]), "spaces at the edges": (" one two", [" ", "one ", "two"]),
        "\\k": ("{\\k50}ka{\\k100}ra{\\k150}oke", ["ka", "ra", "oke"]), "mixed": ("{\\k50}ka{\\kf100}ra{\\ko50}o{\\K100}ke", ["ka", "ra", "o", "ke"]),
        "\\pos and \\t": ("{\\pos(10,20)\\k50}ka{\\t(0,100,\\fscx120)\\k100}ra{\\k150\\i1}oke", ["ka", "ra", "oke"]),
        "a \\t within": ("{\\k50}k{\\t(0,100,\\fscx120)}a{\\i1}{\\k100}ra{note}s{\\k150}oke", ["ka", "ras", "oke"]),
        "empty ones": ("{\\k20}{\\k30}ka{\\k0}{\\k50}{\\k200}ra", ["", "ka", "", "ra"]), "a late start": ("{\\k80}{\\k100}ka{\\k120}ra", ["", "ka", "ra"]),
        "text before it": ("la{\\k80}ka{\\k100}ra", ["la", "ka", "ra"]), "shorter than the line": ("{\\k50}ka{\\k50}ra", ["ka", "ra"]),
        "longer than the line": ("{\\k150}ka{\\k100}ra{\\k100}o{\\k10}ke", ["ka", "ra", "o", "ke"]), "Thai": ("{\\k100}ฉันรัก{\\k200}เธอที่สุด", ["ฉันรัก", "เธอที่สุด"]),
        "Thai without a tag": ("ฉันรัก เธอที่สุด", ["ฉันรัก ", "เธอที่สุด"]), "Japanese": ("{\\k100}君と{\\k200}走った", ["君と", "走った"]),
        "Japanese without a tag": ("君と走った", ["君と走った"]), "\\kt": ("{\\k50}ka{\\kt100}ra{\\k20}o", ["ka", "ra", "o"]), "no time": ("{\\k}ka{\\k-5}ra", ["ka", "ra"]),
        "spaces between": ("{\\k50} ka {\\k100} {\\k150}ra", [" ka ", " ", "ra"]), "a comment before": ("{note\\k50}ka{\\k250}ra", ["ka", "ra"]),
        "one tag, spaces": ("{\\k300}one two three", ["one ", "two ", "three"]), "an empty one, then spaces": ("{\\k0}{\\k300} one two", [" ", "one ", "two"]),
        "one tag late, spaces": ("{\\k100}{\\k200} one two", ["", " one two"]),
    }
    for name, (text, shown) in texts.items():
        last = len(shown) - 1
        add(f"{name}, accepted", text, accept, shown=shown)
        first = next(n for n, s in enumerate(shown) if len(cells(s)) > 1)
        add(f"{name}, split", text, ("split", first, 1), accept, shown=shown)
        if last:
            add(f"{name}, joined", text, ("join", 1), accept, shown=shown)
            add(f"{name}, the last joined", text, ("join", last), accept, shown=shown)
            add(f"{name}, joined and split", text, ("join", 1), ("split", 0, 1), accept, shown=shown)
            for along in (False, True):
                add(f"{name}, longer{' with all' * along}", text, *[("length", 1, along)] * 3)
                add(f"{name}, shorter{' with all' * along}", text, *[("length", -1, along)] * 3)
        add(f"{name}, only a commit", text, ("commit",), auto=False)
        add(f"{name}, lead in and out", text, ("lead", "in"), ("lead", "out"))
    K, shown = texts["\\k"]
    M = "{\\k50}one {\\k50}two {\\k50}three {\\k50}four {\\k100}five"
    five = ["one ", "two ", "three ", "four ", "five"]
    for name, x0, x1, keys in (("on", 187, 219, ""), ("back", 188, 155, ""), ("past the next", 187, 330, ""), ("past the one before", 251, 100, ""), ("all after it", 187, 210, "c"),
                               ("all after it, back", 187, 160, "c"), ("all after it to the end", 187, 450, "c"), ("before the line", 187, 20, ""), ("after the line", 312, 600, ""), ("by a pixel", 187, 188, "")):
        add(f"dragged {name}", M, ("drag", x0, x1, keys))
        add(f"dragged {name}, committed", M, ("drag", x0, x1, keys), ("commit",), auto=False)
    add("dragged and not committed", M, ("drag", 187, 219, ""), auto=False)
    add("two dragged", M, ("drag", 187, 219, ""), ("drag", 312, 290, ""))
    add("dragged, then split", M, ("drag", 187, 211, ""), ("split", 2, 3), accept, shown=five)
    add("split, then dragged", M, ("split", 2, 3), ("drag", 187, 211, ""), shown=five)
    add("split and not accepted", M, ("split", 2, 3), shown=five)
    add("split and canceled", M, ("split", 2, 3), ("cancel",), accept, shown=five)
    add("split at the start", M, ("split", 2, 0), accept, shown=five)
    add("split at the end", M, ("split", 4, 4), accept, shown=five)
    add("split five times", K, ("split", 2, 1), ("split", 3, 1), ("split", 1, 1), ("split", 0, 1), ("join", 3), accept, shown=shown)
    for syllable, x in enumerate((140, 215, 270, 330, 400)):
        for along in (False, True):
            add(f"syllable {syllable} longer{' with all' * along}", M, ("choose", x), *[("length", 1, along)] * 5)
            add(f"syllable {syllable} shorter{' with all' * along}", M, ("choose", x), *[("length", -1, along)] * 60)
        add(f"syllable {syllable} starts later", M, ("choose", x), *[("start", 1)] * 4)
        add(f"syllable {syllable} starts earlier", M, ("choose", x), *[("start", -1)] * 60)
    add("a changed line time, shorter", M, accept, end=250)
    add("a changed line time, longer", M, ("length", 1, False), end=600)
    for tag in range(3):
        add(f"tag {tag}", texts["mixed"][0], ("tag", tag))
        add(f"tag {tag} after a split", M, ("split", 2, 3), ("tag", tag), shown=five)
    add("* split alone, then a commit", M, ("split", 2, 3), ("commit",), auto=False, shown=five)
    add("* two tags at one place, joined", "{\\k100}ka{\\b1}{\\k200}{\\i1}ra", ("join", 1), accept, shown=["ka", "ra"])
    add("no time, one tag, spaces", "{\\k0}{\\k0} one two", accept, end=100)
    add("text after a time", "{\\k100 x}ka{\\k200}ra", accept)

    def kanji(name, source, text, *keys, guess=True, start=100, end=400):
        out.append(dict(name=f"Kanji Timer: {name}", kind="kanji", guess=guess, keys=list(keys),
                        rows=[line(100, 400, s, "Romaji") for s in source] + [line(start, end, t, "Kanji") for t in text]))
    bo, koi = "{\\k30}Bo{\\k30}ku {\\k40}wa {\\k50}ha{\\k50}shi{\\k100}ru", "{\\k50}ko{\\k50}i {\\k50}shi{\\k50}ta {\\k100}yo"
    kanji("links as guessed", [bo], ["僕は走る"], "EEEEEE")
    kanji("without guessing", [bo], ["僕は走る"], "UE", "E", "UE", "E", "E", guess=False)
    kanji("one by one", [bo], ["ぼくははしる"], "EEEEEE", "E", guess=False)
    kanji("two lines", [bo, koi], ["僕は走る", "恋したよ"], "EEEE", "EEEEEE")
    kanji("unlinked and linked again", [bo], ["僕は走る"], "EEBBUDEEEEEE")
    kanji("more and less", [bo], ["僕は走る"], "UURRDDLLEEEEEEE", "E", guess=False)
    kanji("katakana", ["{\\k100}ma{\\k100}ji{\\k100}de"], ["マジで"], "EEEE")
    kanji("same letters", ["{\\k100}you {\\k100}and {\\k100}me"], ["you and me"], "EEEE")
    kanji("Thai", ["{\\k100}rak {\\k200}thoe"], ["รักเธอ"], "RRREEE", guess=False)
    kanji("closed at once", [bo], ["僕は走る"], "E")
    kanji("a style's second line", [koi, bo], ["僕は走る"], ["skip source"], "EEEEEE")
    kanji("a line passed over", [bo], ["x", "僕は走る"], ["skip text"], "EEEEEE")
    kanji("a line gone back to", [bo, koi], ["僕は走る", "恋したよ"], "EEEEE", ["back"], "EEEE", "EEEEEEE")
    kanji("* tags of the line itself", [bo], ["{\\fad(100,0)}僕は{\\i1}走る"], "EEEEEE")
    kanji("* some text left", [bo], ["僕は走る!!!"], "UUUUUE", ["accept"], guess=False)
    kanji("* another length", [bo], ["僕は走る"], "EEEEEE", end=300)
    return out


def settings(case):
    return {"App": {"Auto": {"Check For Updates": False, "Load Linked Files": 1, "Backup": False, "Save": False}, "First Start": False, "Language": "en", "Maximized": True},
            "Audio": {"Auto": {"Commit": case.get("auto", True), "Scroll": False, "Focus": False}, "Zoom": {"Horizontal": ZOOM}, "Snap": {"Enable": False},
                      "Karaoke": {"Font Face": "Verdana", "Font Size": 9}, "Next Line on Commit": False},
            "Tool": {"Kanji Timer": {"Interpolation": case.get("guess", True)}}, "Subtitle": {"Provider": "libass"}, "Video": {"Script Resolution Mismatch": 0}}


def widths(texts):
    """How wide Aegisub makes every character: as the widest of them."""
    import win32ui
    screen = win32gui.GetDC(0)
    dc = win32ui.CreateDCFromHandle(screen)
    font = win32ui.CreateFont({"name": "Verdana", "height": -round(9 * dc.GetDeviceCaps(wc.LOGPIXELSY) / 72), "charset": wc.DEFAULT_CHARSET})
    dc.SelectObject(font)
    widest = max(dc.GetTextExtent(cell)[0] for cell in [" ", *(c for text in texts for c in cells(text))])
    win32gui.ReleaseDC(0, screen)
    return widest


class Aegisub(hidden.App):
    def choose(self, command, post=False):
        # It looks at what can be done only when the menu opens.
        send(self.h, wc.WM_INITMENUPOPUP, self.bar, 0)
        (win32gui.PostMessage if post else send)(self.h, wc.WM_COMMAND, self.ids[COMMANDS.index(command)], 0)

    def wait_still(self):
        """Until it did next to nothing for a third of a second."""
        last, was, end = time.time(), sum(self.ps.cpu_times()[:2]), time.time() + 4
        while time.time() < end and time.time() - last < .35:
            time.sleep(.05)
            now = sum(self.ps.cpu_times()[:2])
            if now - was > .003:
                last, was = time.time(), now

    def rows(self):
        """The buttons and the row of syllables, and the picture of the sound."""
        buttons = [b for b in self.child("Button", win32gui.IsWindowVisible) if win32gui.GetParent(b) != self.h]
        for bar in {win32gui.GetParent(b) for b in buttons}:
            its = sorted((win32gui.GetWindowRect(c)[0], c) for c in self.child("Button", win32gui.IsWindowVisible, parent=bar) if win32gui.GetParent(c) == bar)
            others = [c for c in self.child("wxWindowNR", win32gui.IsWindowVisible, parent=bar) if win32gui.GetParent(c) == bar]
            if len(its) == 2 and len(others) == 1:
                return its[0][1], its[1][1], others[0], bar
        raise KeyError("the row of syllables")

    def sound(self, row):
        """The highest window above the row; the sliders are beside it."""
        left, top, right, _ = win32gui.GetWindowRect(row)
        found = []

        def look(child, _):
            l, t, r, b = win32gui.GetWindowRect(child)
            if win32gui.IsWindowVisible(child) and b <= top + 4 and abs(l - left) < 12 and r - l > (right - left) / 2:
                found.append((-(b - t), child))
            return True
        win32gui.EnumChildWindows(self.h, look, None)
        return min(found)[1]


def syllables(app, case):
    app.choose("audio/karaoke")
    cancel, accept, area, row = app.rows()
    canvas = app.sound(row)
    shown = [cells(s) for s in case["shown"] or [""]]
    wide = widths(case["shown"] or [""])
    for name, *rest in case["actions"]:
        # A space goes before each syllable.
        starts = [sum(1 + len(s) for s in shown[:n]) for n in range(len(shown) + 1)]
        click = lambda x: (send(area, wc.WM_MOUSEMOVE, 0, 12 << 16 | x), send(area, wc.WM_LBUTTONDOWN, 1, 12 << 16 | x), send(area, wc.WM_LBUTTONUP, 0, 12 << 16 | x))
        if name == "split":
            n, at = rest
            click((starts[n] + 1 + at) * wide)
            shown[n:n + 1] = [shown[n][:at], shown[n][at:]]
        elif name == "join":
            click(starts[rest[0]] * wide + wide // 2)
            shown[rest[0] - 1:rest[0] + 1] = [shown[rest[0] - 1] + shown[rest[0]]]
        elif name in ("accept", "cancel"):
            button = accept if name == "accept" else cancel
            if win32gui.IsWindowEnabled(button):
                send(button, wc.BM_CLICK)
            if name == "cancel":
                shown = [cells(s) for s in case["shown"]]
        elif name == "commit":
            app.choose("audio/commit/stay")
        elif name == "length":
            app.choose(f"time/length/{'increase' if rest[0] > 0 else 'decrease'}{'/shift' * rest[1]}")
        elif name == "start":
            app.choose(f"time/start/{'increase' if rest[0] > 0 else 'decrease'}")
        elif name == "lead":
            app.choose(f"time/lead/{rest[0]}")
        elif name == "choose":
            for message, held in ((wc.WM_LBUTTONDOWN, 1), (wc.WM_LBUTTONUP, 0)):
                send(canvas, message, held, 60 << 16 | rest[0])
        elif name == "drag":
            x0, x1, keys = rest
            held = wc.MK_CONTROL if "c" in keys else 0
            for message, more, x in ((wc.WM_MOUSEMOVE, 0, x0), (wc.WM_LBUTTONDOWN, 1, x0), *((wc.WM_MOUSEMOVE, 1, x0 + (x1 - x0) * n // 16) for n in range(1, 17)), (wc.WM_LBUTTONUP, 0, x1)):
                send(canvas, message, held | more, 60 << 16 | x & 0xFFFF)
        elif name == "tag":
            win32gui.PostMessage(area, wc.WM_CONTEXTMENU, area, 0)
            time.sleep(.2)
            for key in [wc.VK_DOWN] * (rest[0] + 2) + [wc.VK_RETURN]:
                win32gui.PostMessage(area, wc.WM_KEYDOWN, key, 1)
                time.sleep(.03)
            send(app.h, 0)
            time.sleep(.1)


def kanji(app, case):
    app.choose("tool/time/kanji", post=True)
    end = time.time() + 8
    # A hint of the main window may be there too.
    is_it = lambda window: any("Start!" in win32gui.GetWindowText(b).replace("&", "") for b in app.child("Button", parent=window))
    while not (dialog := next(filter(is_it, app.dialogs()), None)):
        if time.time() > end:
            raise TimeoutError("no Kanji Timer")
        time.sleep(.02)
    send(dialog, 0)
    lists = sorted(app.child("ComboBox", parent=dialog), key=lambda c: win32gui.GetWindowRect(c)[1])
    for box, style in zip(lists, ("Romaji", "Kanji")):
        at = win32gui.SendMessage(box, wc.CB_FINDSTRINGEXACT, -1, style)
        send(box, wc.CB_SETCURSEL, at)
        send(dialog if win32gui.GetParent(box) == dialog else win32gui.GetParent(box), wc.WM_COMMAND, wc.CBN_SELCHANGE << 16 | win32gui.GetDlgCtrlID(box), box)
    buttons = {win32gui.GetWindowText(b).replace("&", ""): b for b in app.child("Button", parent=dialog)}
    names = {"skip source": "Skip Source Line", "skip text": "Skip Dest Line", "back": "Go Back a Line", "accept": "Accept Line"}
    send(buttons["Start!"], wc.BM_CLICK)
    display = next(c for c in app.child("wxWindowNR", parent=dialog) if win32gui.GetWindowRect(c)[3] - win32gui.GetWindowRect(c)[1] > 20)
    for keys in case["keys"]:
        if isinstance(keys, list):
            send(buttons[names[keys[0]]], wc.BM_CLICK)
        else:
            for key in keys:
                send(display, wc.WM_KEYDOWN, KEYS[key], 1 | (key in "RLUD") << 24)
    send(buttons["Close"], wc.BM_CLICK)
    time.sleep(.1)


def theirs(exe, case):
    exe.with_name("config.json").write_text(json.dumps(settings(case)), "utf-8")
    app = Aegisub(exe, case["theirs"])
    try:
        app.wait_still()
        app.bar = win32gui.GetSubMenu(win32gui.GetMenu(app.h), 0)
        app.ids = [win32gui.GetMenuItemID(app.bar, n) for n in range(win32gui.GetMenuItemCount(app.bar))]
        (syllables if case["kind"] == "syllables" else kanji)(app, case)
        app.choose("subtitle/save")
        time.sleep(.1)
    finally:
        app.close()


def events(path):
    return [row for row in pathlib.Path(path).read_text("utf-8-sig").splitlines() if row.startswith("Dialogue")]


def compare(todo, work):
    (work / "cases.json").write_text(json.dumps(todo, ensure_ascii=False), "utf-8")
    subprocess.run([ROOT / "target/quick/examples/karaoke.exe", work / "cases.json"], check=True)
    bad = same = 0
    for case in todo:
        a, b = events(case["theirs"]), events(case["ours"])
        changed = sum(x != y for x, y in zip(a, case["rows"]))
        is_same = a == b and "trouble" not in case
        same += is_same
        bad += not is_same and "*" not in case["name"]
        if not is_same or not changed:
            print(f"{'same, unchanged' if is_same else 'DIFFERENT':16}{case['name']:48} changed {changed}  {case.get('trouble', '')}")
        for x, y in zip(a, b):
            if x != y:
                print("    Aegisub ", x[12:34], x.split(",", 9)[-1], "\n    KaniSub ", y[12:34], y.split(",", 9)[-1])
    print(f"cases {len(todo)}, the same {same}, different without a reason {bad}")


def main(source, work, *wanted):
    again = "again" in wanted
    wanted = [word for word in wanted if word != "again"]
    source, work = pathlib.Path(source).resolve(), pathlib.Path(work).resolve()
    if ROOT == work or ROOT in work.parents and work.relative_to(ROOT).parts[0] != "target":
        sys.exit("the work folder has to be outside of the repository")
    work.mkdir(parents=True, exist_ok=True)
    todo = [case | {"ms": MS} for case in cases() if all(word in case["name"] for word in wanted)]
    for case in todo:
        folder = work / "".join(c if c.isalnum() else "_" for c in case["name"])
        folder.mkdir(exist_ok=True)
        text = script(case["rows"], "Audio File: dummy-audio:silence?sr=44100&bd=16&ch=1&ln=8820000\nActive Line: 0")
        text = text.replace("Style: Sign,", "Style: Romaji,").replace("Style: ไทย,", "Style: Kanji,")
        if not again:
            (folder / "case.ass").write_text(text, "utf-8-sig", newline="")
        (folder / "in.ass").write_text(text, "utf-8", newline="")
        case |= {"script": str(folder / "in.ass"), "ours": str(folder / "ours.ass"), "theirs": str(folder / "case.ass")}
    if again:
        return compare(todo, work)
    for copy in range(COPIES):
        folder = work / f"copy{copy}"
        if not (folder / "aegisub.exe").exists():
            shutil.copytree(source, folder, dirs_exist_ok=True)
        (folder / "menu.json").write_text(json.dumps({"main": [{"submenu": "main/tools", "text": "&Tools"}], "main/tools": [{"command": c} for c in COMMANDS],
                                                      "grid_context": [], "video_context": []}), "utf-8")
    hidden.enter()
    import win32ui  # noqa: F401  Makes a window, so only now.
    seats, local, lock = list(range(COPIES)), threading.local(), threading.Lock()

    def sit():
        with lock:
            local.exe = work / f"copy{seats.pop()}" / "aegisub.exe"
            hidden.desktop.SetThreadDesktop()

    def run(case):
        before = pathlib.Path(case["theirs"]).read_bytes()
        for _ in range(2):
            try:
                theirs(local.exe, case)
                return case.pop("trouble", None)
            except (TimeoutError, IndexError, KeyError, StopIteration, win32gui.error) as error:
                case["trouble"] = repr(error)
                pathlib.Path(case["theirs"]).write_bytes(before)
    with concurrent.futures.ThreadPoolExecutor(COPIES, initializer=sit) as pool:
        list(pool.map(run, todo))
    compare(todo, work)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(*sys.argv[1:])
