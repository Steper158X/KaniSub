#!/usr/bin/env python3
"""Compare the tags KaniSub's visual tools write with those of the real Aegisub,
for the same presses and drags at the same pixels of the video.

    python tools/bench/compare_visual.py <folder of Aegisub> <work folder> [words of a case...]

The folder is only read: private copies of the program run on a hidden desktop
with settings of their own beside them, and the video is Aegisub's own dummy.
A case whose name starts with * differs on purpose; docs/decisions says why.
Requires pywin32 and psutil, and
`cargo build --profile quick -p kanisub-core --example visual`.
"""
import concurrent.futures
import ctypes
import json
import pathlib
import shutil
import subprocess
import sys
import threading
import time

import win32api
import win32con as wc
import win32gui
import win32process

import hidden
from compare_tools import ROOT, events, line
from measure_aegisub import send

COPIES = 8
SIZE = (640, 360)
FRAME = 48
STYLE = "Style: {},Tahoma,{},&H00FFFFFF,&H000000FF,&H00000000,&H80000000,0,0,0,0,{},{},0,{},1,2,2,{},{},{},{},1"
STYLES = [STYLE.format("Default", 40, 100, 100, 0, 2, 10, 10, 10), STYLE.format("Odd", 40, 80, 125.5, 12.5, 5, 30, 70, 25)]
STYLES += [STYLE.format(f"A{n}", 40, 100, 100, 0, n, 30, 75, 25) for n in range(1, 10)]
TOOLS = ["cross", "drag", "rotate/z", "rotate/xy", "scale", "clip", "vector_clip"]
MODES = ["drag", "line", "bicubic", "convert", "insert", "remove", "freehand", "freehand_smooth"]
COMMANDS = [f"video/tool/{tool}" for tool in TOOLS] + [f"video/tool/vclip/{mode}" for mode in MODES] + ["subtitle/select/all", "subtitle/save"]


def script(case, garbage=""):
    return "\r\n".join(["[Script Info]", "ScriptType: v4.00+", f"PlayResX: {case['res'][0]}", f"PlayResY: {case['res'][1]}", "", "[Aegisub Project Garbage]",
                        *garbage.splitlines(), "", "[V4+ Styles]",
                        "Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding",
                        *STYLES, "", "[Events]", "Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text", *case["rows"]]) + "\r\n"


def cases():
    out = []

    def add(name, tool, texts, *actions, res=(1280, 720), all=False, active=0, style="Default", keys=""):
        """`actions` are in the pixels of the script; tuples with a word and a place, or only a word."""
        texts = [texts] if isinstance(texts, str) else texts
        # From 1.00 to 5.00, and each later one a little later.
        rows = [text if text.startswith(("Dialogue", "Comment")) else line(100 + 13 * n, 500 + 13 * n, text, style) for n, text in enumerate(texts)]
        panel = lambda x, y: (round(x * SIZE[0] / res[0]), round(y * SIZE[1] / res[1]))
        done = [list(a) if a[0] == "pan" else [a[0], *panel(a[1], a[2]), *(a[3:] or [keys])] if len(a) > 1 else [a[0]] for a in actions]
        out.append(dict(name=f"{tool}: {name}", tool=tool, rows=rows, actions=done, res=res, all=all, active=active, frame=FRAME))

    def drag(x0, y0, x1, y1, keys=""):
        half = ((x0 + x1) / 2 + 6, (y0 + y1) / 2 - 10)
        return ("press", x0, y0, keys), ("move", *half, keys), ("move", x1, y1, keys), ("release", x1, y1, keys)

    def home(n, w=1280, h=720, l=30, r=75, v=25):
        return (l, (w + l - r) // 2, w - r)[(n - 1) % 3], (h - v, h // 2, v)[(n - 1) // 3]

    for n in range(1, 10):
        x, y = home(n)
        add(f"alignment {n} of the style", "drag", "Text", *drag(x, y, x + (90 if n % 3 != 0 else -90), y + (-70 if n < 7 else 70)), style=f"A{n}")
        add(f"alignment {n} of \\an", "drag", f"{{\\an{n}}}Text", *drag(x, y, 500, 300), style="A2")
    add("the old \\a6", "drag", "{\\a6}Text", *drag((1280 + 30 - 75) // 2, 25, 500, 300), style="A2")
    add("margins of the line", "drag", "Dialogue: 0,0:00:01.00,0:00:05.00,A1,,111,0,99,,Text", *drag(111, 621, 300, 300))
    P = {"pos": "{\\pos(640,360)}Text", "half": "{\\pos(640.25,360.755)}Text", "middle": "Some {\\i1\\pos(640,360)\\b1}text{\\i0} here", "late": "Some {\\i1}text {\\pos(640,360)}here",
         "twice": "{\\pos(640,360)}Some {\\pos(10,20)}text", "t": "{\\t(0,500,\\frz30\\fscx150)\\pos(640,360)}Text", "note": "{a note}Te{\\pos(640,360)}xt", "other tag first": "{\\i1}Text",
         "capital and spaces": "{\\pos( 640 , 360 )}Text", "drawing": "{\\pos(640,360)\\p1}m 0 0 l 100 0 100 100{\\p0}"}
    for name, text in P.items():
        at = (640, 360) if "\\pos" in text else (640, 710)
        add(f"\\pos {name}", "drag", text, *drag(*at, 733, 301))
        add(f"\\pos {name}, double click", "drag", text, ("press", 433, 201), ("release", 433, 201), ("again", 433, 201), ("release", 433, 201))
        add(f"\\pos {name}, double click", "cross", text, ("press", 433, 201), ("release", 433, 201), ("again", 433, 201), ("release", 433, 201))
    for by in ((3, 90), (95, 7), (60, 44)):
        add(f"along an axis {by}", "drag", P["pos"], *drag(640, 360, 640 + by[0], 360 + by[1], "s"))
    M = "{\\move(200,200,900,500)}Text"
    T = "{\\fad(100,100)\\move(200,200,900,500,250,3000)\\b1}Text"
    for name, text in (("", M), (" with times", T)):
        add(f"\\move{name}, its start", "drag", text, *drag(200, 200, 260, 330))
        add(f"\\move{name}, its end", "drag", text, *drag(900, 500, 860, 330))
        add(f"* \\move{name}, both", "drag", text, ("press", 200, 200), ("release", 200, 200), *drag(900, 500, 860, 330, "c"))
        add(f"\\move{name}, double click", "drag", text, ("press", 433, 401), ("release", 433, 401), ("again", 433, 401), ("release", 433, 401))
        add(f"\\move{name}, double click", "cross", text, ("press", 433, 401), ("release", 433, 401), ("again", 433, 401), ("release", 433, 401))
        add(f"\\move{name} to \\pos", "drag", text, ("toggle",))
    add("* \\pos to \\move", "drag", P["pos"], ("toggle",))
    O = "{\\pos(640,360)\\org(300,200)}Text"
    add("\\org", "drag", O, *drag(300, 200, 420, 260))
    add("\\pos beside \\org", "drag", O, *drag(640, 360, 700, 300))
    add("\\org, double click", "drag", O, ("press", 433, 401), ("release", 433, 401), ("again", 433, 401), ("release", 433, 401))
    several = ["{\\pos(300,300)}One", "{\\pos(640,300)}Two", "{\\pos(900,300)\\org(700,500)}Three", "{\\move(300,500,400,600)}Four"]
    add("two lines with Ctrl", "drag", several, ("press", 300, 300), ("release", 300, 300), *drag(640, 300, 700, 260, "c"))
    add("all the lines", "drag", several, *drag(640, 300, 700, 260), all=True)
    add("all the lines, double click", "drag", several, ("press", 433, 201, "a"), ("release", 433, 201, "a"), ("again", 433, 201, "a"), ("release", 433, 201, "a"), all=True)
    add("the line of a handle becomes the active one", "drag", several, *drag(900, 300, 950, 260))
    add("snapped to another line", "drag", several, *drag(300, 300, 637, 303))
    add("three lines after another", "drag", several, *drag(300, 300, 350, 260), *drag(640, 300, 700, 260), *drag(400, 600, 420, 500))
    add("one after another", "drag", P["pos"], *drag(640, 360, 700, 300), *drag(700, 300, 300, 200))

    R = {"no tag": "{\\pos(640,360)}Text", "\\frz20": "{\\pos(640,360)\\frz20}Text", "\\fr20": "{\\pos(640,360)\\fr20}Text", "\\frz in \\t": "{\\pos(640,360)\\frz10\\t(\\b1)}Text",
         "\\org": "{\\pos(640,360)\\org(500,300)\\frz-33.333}Text", "\\frx and \\fry": "{\\pos(640,360)\\frx30\\fry-20\\frz5}Text", "in the middle": "{\\pos(640,360)}Some {\\frz15}text", "no position": "Text",
         "\\fax": "{\\pos(640,360)\\fax0.3\\fscx150}Text"}
    for tool in ("rotate/z", "rotate/xy", "scale"):
        for name, text in R.items():
            add(name, tool, text, *drag(760, 380, 820, 250))
        for keys in ("s", "c", "sc"):
            add(f"with {keys}", tool, R["\\frz20"], *drag(760, 380, 853, 247, keys))
        add("a style of its own", tool, "{\\pos(640,360)}Text", *drag(760, 380, 820, 250), style="Odd")
        add("back over the start", tool, R["\\frx and \\fry"], *drag(900, 380, 300, 390))
        add("several lines", tool, several, *drag(760, 480, 820, 350, "a"), all=True)
        add("twice", tool, R["no tag"], *drag(760, 380, 820, 250), *drag(700, 500, 650, 420))
        add("only a press", tool, R["\\frz20"], ("press", 760, 380), ("release", 760, 380))
    for tool in ("rotate/z", "rotate/xy"):
        add("the origin", tool, R["no tag"], *drag(640, 360, 500, 300))
        add("the origin that is there", tool, R["\\org"], *drag(500, 300, 640, 360))
    add("in \\t too", "scale", "{\\fscx50\\fscy60\\t(0,1000,\\fscx100)}Text", *drag(760, 380, 820, 250))
    add("to nothing", "scale", R["no tag"], *drag(760, 300, 100, 700))

    C = {"none": "{\\pos(640,360)}Text", "a rectangle": "{\\clip(300,200,900,500)}Text", "\\iclip": "{\\iclip(300,200,900,500)}Text", "a shape": "{\\clip(m 300 200 l 900 200 900 500 300 500)}Text",
         "an \\iclip shape": "{\\iclip(m 300 200 l 900 200 900 500 300 500)}Text", "no tags": "Text", "in the middle": "Some {\\clip(300,200,900,500)}text"}
    for name, text in C.items():
        add(f"{name}, a new one", "clip", text, *drag(100, 100, 233, 377))
    for name in ("a rectangle", "\\iclip", "in the middle"):
        add(f"{name}, a corner", "clip", C[name], *drag(900, 500, 1000, 420))
        add(f"{name}, another corner", "clip", C[name], *drag(300, 500, 350, 640))
    add("a corner past the other", "clip", C["a rectangle"], *drag(900, 500, 200, 100))
    add("backwards", "clip", C["none"], *drag(700, 500, 200, 100))
    add("beyond the picture", "clip", C["none"], *drag(700, 500, 1278, 718))
    add("several lines", "clip", several, *drag(400, 100, 533, 200, "a"), all=True)

    V = "{\\pos(640,360)\\clip(m 300 200 l 900 200 900 500 300 500)}Text"
    B = "{\\clip(m 300 200 b 500 100 700 100 900 200 l 900 500)}Text"
    S = "{\\clip(2,m 600 400 l 1800 400 1800 1000)}Text"
    clicks = lambda *places: [a for x, y in places for a in (("press", x, y), ("release", x, y))]
    for name, text in {"none": "Text", "a rectangle": C["a rectangle"], "\\iclip": C["\\iclip"], "a shape": V}.items():
        add(f"{name}, lines", "vector_clip", text, ("line",), *clicks((400, 300), (600, 310), (620, 450)))
        add(f"{name}, a curve", "vector_clip", text, ("bicubic",), *clicks((400, 300), (600, 310), (620, 450)))
        add(f"{name}, freehand", "vector_clip", text, ("freehand",), ("press", 400, 300), *[("move", 400 + 20 * n, 300 + (n * 37) % 90) for n in range(1, 12)], ("release", 640, 340))
        add(f"{name}, smooth", "vector_clip", text, ("freehand_smooth",), ("press", 400, 300), *[("move", 400 + 20 * n, 300 + (n * 37) % 90) for n in range(1, 12)], ("release", 640, 340))
    for name, text, corner in (("lines", V, (900, 200)), ("a curve", B, (900, 200)), ("a scaled one", S, (900, 200))):
        add(f"{name}, a point", "vector_clip", text, ("drag",), *drag(*corner, 960, 270))
        add(f"{name}, two points", "vector_clip", text, ("drag",), ("press", *corner), ("release", *corner), *drag(900, 500, 960, 570, "c"))
        add(f"{name}, insert", "vector_clip", text, ("insert",), *clicks((900, 340)))
        add(f"{name}, convert", "vector_clip", text, ("convert",), *clicks((900, 340)))
        add(f"{name}, convert the first", "vector_clip", text, ("convert",), *clicks((600, 150)))
        add(f"{name}, remove", "vector_clip", text, ("remove",), *clicks(corner))
        add(f"{name}, remove the first", "vector_clip", text, ("remove",), *clicks((300, 200)))
        add(f"{name}, a line dragged", "vector_clip", text, ("line",), *drag(500, 600, 560, 620))
    add("a handle of a curve", "vector_clip", B, ("drag",), *drag(500, 100, 520, 160))
    add("* two shapes, remove", "vector_clip", "{\\clip(m 300 200 l 900 200 900 500 m 200 100 l 260 100 260 160)}Text", ("remove",), *clicks((900, 500)))
    add("two shapes, a point", "vector_clip", "{\\clip(m 300 200 l 900 200 900 500 m 200 100 l 260 100 260 160)}Text", ("drag",), *drag(260, 160, 280, 240))
    add("several lines", "vector_clip", [V, "{\\pos(3,4)}Two"], ("drag",), ("press", 900, 200, "a"), ("move", 950, 250, "a"), ("release", 950, 250, "a"), all=True)

    # The middle button moves the picture, though all of it shows, by so many
    # pixels, as far as it goes: 576 and 324 from the middle.
    for by, (x, y) in {(60, 30): (633, 241), (-200, 0): (733, 301), (5000, 5000): (60, 30), (-5000, -5000): (1220, 690), (5000, -40): (60, 200)}.items():
        x, y = x + 2 * max(-576, min(576, by[0])), y + 2 * max(-324, min(324, by[1]))
        add(f"moved by {by}", "clip", C["none"], ("pan", *by), *drag(x, y, x + 24, y + 20))
    add("moved, then dragged", "drag", P["pos"], ("pan", 60, 30), *drag(760, 420, 853, 361))

    # The same with scripts that are not as large as the video, or not as wide.
    for res in ((640, 480), (384, 288), (1920, 1080), (640, 360)):
        x = lambda v: v * res[0] / 1280
        y = lambda v: v * res[1] / 720
        of = f"at {res[0]}x{res[1]}, "
        text = f"{{\\pos({res[0] // 2},{res[1] // 2})}}Text"
        add(of + "drag", "drag", text, *drag(x(640), y(360), x(733), y(301)), res=res)
        add(of + "no tag", "drag", "Text", *drag(*home(3, *res), x(733), y(301)), res=res, style="A3")
        add(of + "double click", "cross", text, ("press", x(433), y(201)), ("release", x(433), y(201)), ("again", x(433), y(201)), ("release", x(433), y(201)), res=res)
        for tool in ("rotate/z", "rotate/xy", "scale", "clip"):
            add(of + "drag", tool, text, *drag(x(760), y(380), x(820), y(250)), res=res)
        for mode in ("line", "bicubic", "freehand_smooth"):
            add(of + mode, "vector_clip", text, (mode,), *drag(x(400), y(300), x(500), y(420)), res=res)
    return out


def settings():
    return {"App": {"Auto": {"Check For Updates": False, "Load Linked Files": 1, "Backup": False, "Save": False}, "First Start": False, "Language": "en", "Maximized": False},
            "Subtitle": {"Provider": "libass"}, "Video": {"Script Resolution Mismatch": 0, "Subtitle Sync": False}}


class Aegisub(hidden.App):
    def canvas(self):
        found = []

        def look(child, _):
            left, top, right, bottom = win32gui.GetWindowRect(child)
            if (right - left, bottom - top) == SIZE and win32gui.IsWindowVisible(child):
                found.append(child)
            return True
        win32gui.EnumChildWindows(self.h, look, None)
        return found[-1] if found else None

    def alt(self, down):
        me, its = win32api.GetCurrentThreadId(), win32process.GetWindowThreadProcessId(self.h)[0]
        # The state is shared only while they are attached.
        if down:
            ctypes.windll.user32.AttachThreadInput(me, its, True)
        state = (ctypes.c_ubyte * 256)()
        ctypes.windll.user32.GetKeyboardState(state)
        state[wc.VK_MENU] = 0x80 if down else 0
        ctypes.windll.user32.SetKeyboardState(state)
        if not down:
            ctypes.windll.user32.AttachThreadInput(me, its, False)

    def choose(self, command):
        # It looks at what can be done only when the menu opens.
        send(self.h, wc.WM_INITMENUPOPUP, self.bar, 0)
        send(self.h, wc.WM_COMMAND, self.ids[COMMANDS.index(command)])


def theirs(exe, case):
    app = Aegisub(exe, case["theirs"])
    try:
        end = time.time() + 10
        while not (canvas := app.canvas()):
            if time.time() > end:
                raise TimeoutError("no video")
            time.sleep(.05)
        app.wait_quiet(3)
        app.bar = win32gui.GetSubMenu(win32gui.GetMenu(app.h), 0)
        app.ids = [win32gui.GetMenuItemID(app.bar, n) for n in range(win32gui.GetMenuItemCount(app.bar))]
        if case["all"]:
            app.choose("subtitle/select/all")
        app.choose(f"video/tool/{case['tool']}")
        canvas = app.canvas() or canvas
        for name, *rest in case["actions"]:
            if name in MODES:
                app.choose(f"video/tool/vclip/{name}")
            elif name == "toggle":
                app.toggle()
            elif name == "pan":
                # The pointer is not really there, and Windows says that it left after each move,
                # which loses the way of the next. In one burst they come before that.
                moves = [(wc.WM_MOUSEMOVE, 0, 0, 0), (wc.WM_MBUTTONDOWN, wc.MK_MBUTTON, 0, 0), (wc.WM_MOUSEMOVE, wc.MK_MBUTTON, *rest), (wc.WM_MBUTTONUP, 0, *rest)]
                for message, held, x, y in moves:
                    ctypes.windll.user32.SendNotifyMessageW(canvas, message, held, ctypes.c_int32((180 + y & 0xFFFF) << 16 | 320 + x & 0xFFFF).value)
                send(canvas, 0)
            else:
                x, y, keys = rest
                held = (wc.MK_SHIFT if "s" in keys else 0) | (wc.MK_CONTROL if "c" in keys else 0)
                at = y << 16 | x
                if "a" in keys:
                    app.alt(True)
                if name == "press":
                    send(canvas, wc.WM_MOUSEMOVE, held, at)
                message = {"press": wc.WM_LBUTTONDOWN, "again": wc.WM_LBUTTONDBLCLK, "move": wc.WM_MOUSEMOVE, "release": wc.WM_LBUTTONUP}[name]
                send(canvas, message, held | (0 if name == "release" else wc.MK_LBUTTON), at)
                if "a" in keys:
                    app.alt(False)
        time.sleep(.05)
        app.choose("subtitle/save")
        time.sleep(.1)
    finally:
        app.close()


def toggle(app):
    """The button beside the tools of Aegisub, which no command has."""
    bars = sorted((win32gui.GetWindowRect(b) for b in app.child("ToolbarWindow32", win32gui.IsWindowVisible)), key=lambda r: r[:2])
    # Of those that stand upright, the lower one of the left.
    standing = [r for r in bars if r[3] - r[1] > r[2] - r[0]]
    left, top, right, _ = standing[-1]
    bar = next(b for b in app.child("ToolbarWindow32", win32gui.IsWindowVisible) if win32gui.GetWindowRect(b)[:2] == (left, top))
    at = 18 << 16 | (right - left) // 2
    for message, held in ((wc.WM_MOUSEMOVE, 0), (wc.WM_LBUTTONDOWN, 1), (wc.WM_LBUTTONUP, 0)):
        send(bar, message, held, at)


Aegisub.toggle = toggle


def compare(todo, work):
    (work / "cases.json").write_text(json.dumps([{k: v for k, v in case.items() if k != "rows"} for case in todo], ensure_ascii=False), "utf-8")
    subprocess.run([ROOT / "target/quick/examples/visual.exe", work / "cases.json"], check=True)
    bad = same = 0
    for case in todo:
        a, b = events(case["theirs"]), events(case["ours"])
        changed = sum(x != y for x, y in zip(a, case["rows"]))
        off = [(x, y) for x, y in zip(a, b) if x != y]
        is_same = not off and len(a) == len(b) and "trouble" not in case
        same += is_same
        bad += not is_same and "*" not in case["name"]
        if not is_same or not changed:
            print(f"{'same, unchanged' if is_same else 'DIFFERENT':16}{case['name']:48} changed {changed}  {case.get('trouble', '')}")
        for x, y in off:
            print("    Aegisub ", x.split(",", 9)[-1], "\n    KaniSub ", y.split(",", 9)[-1])
    print(f"cases {len(todo)}, the same {same}, different without a reason {bad}")


def main(source, work, *wanted):
    again = "again" in wanted  # with what Aegisub made the last time
    wanted = [word for word in wanted if word != "again"]
    source, work = pathlib.Path(source).resolve(), pathlib.Path(work).resolve()
    work.mkdir(parents=True, exist_ok=True)
    todo = [case for case in cases() if all(word in case["name"] for word in wanted)]
    for n, case in enumerate(todo):
        folder = work / f"case{n}"
        folder.mkdir(exist_ok=True)
        garbage = f"Video File: ?dummy:23.976:9000:{SIZE[0]}:{SIZE[1]}:0:0:0:\nVideo Zoom Percent: 1.000000\nActive Line: {case['active']}\nVideo Position: {FRAME}"
        if not again:
            (folder / "case.ass").write_text(script(case, garbage), "utf-8-sig", newline="")
        (folder / "ours_in.ass").write_text(script(case), "utf-8", newline="")
        case |= {"script": str(folder / "ours_in.ass"), "ours": str(folder / "ours.ass"), "theirs": str(folder / "case.ass"), "shown": SIZE}
    if again:
        return compare(todo, work)
    for copy in range(COPIES):
        folder = work / f"copy{copy}"
        if not (folder / "aegisub.exe").exists():
            shutil.copytree(source, folder, dirs_exist_ok=True)
        (folder / "config.json").write_text(json.dumps(settings()), "utf-8")
        (folder / "menu.json").write_text(json.dumps({"main": [{"submenu": "main/tools", "text": "&Tools"}], "main/tools": [{"command": c} for c in COMMANDS],
                                                      "grid_context": [], "video_context": []}), "utf-8")
    hidden.enter()
    seats, local, lock = list(range(COPIES)), threading.local(), threading.Lock()

    def sit():
        with lock:
            local.exe = work / f"copy{seats.pop()}" / "aegisub.exe"
            hidden.desktop.SetThreadDesktop()

    def run(case):
        before = pathlib.Path(case["theirs"]).read_bytes()
        for _ in range(2):
            try:
                case.pop("trouble", None)
                return theirs(local.exe, case)
            except (TimeoutError, IndexError, KeyError, win32gui.error) as error:
                case["trouble"] = repr(error)
                pathlib.Path(case["theirs"]).write_bytes(before)
    with concurrent.futures.ThreadPoolExecutor(COPIES, initializer=sit) as pool:
        list(pool.map(run, todo))
    compare(todo, work)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    main(*sys.argv[1:])
