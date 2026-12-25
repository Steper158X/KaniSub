"""The visual tools on the video, used with the mouse as a hand would: pictures of
them in target/look/v, and one use and one undo of each that must leave the file
byte for byte as it was.

    python tools/win/visual.py [shots] [undo]
"""
import concurrent.futures
import ctypes
import functools
import shutil
import subprocess
import sys
import time
from ctypes import wintypes

import win32gui

from drive import OUT, ROOT, App

SCRIPT = """[Script Info]
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 720
WrapStyle: 0
ScaledBorderAndShadow: yes

[Aegisub Project Garbage]
Video File: visual.mkv
Video Position: 0

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Tahoma,52,&H00FFFFFF,&H000000FF,&H00203040,&H80000000,0,0,0,0,100,100,0,0,1,3,1,2,20,20,40,1
Style: Sign,Georgia,64,&H0060C0F0,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,1,3,0,5,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
TEXTS = [("Default", "Where is everyone this morning?"), ("Sign", "{\\pos(640,300)}ร้านกาแฟ"),
         ("Sign", "{\\move(300,200,900,420,500,3500)}Moving sign"),
         ("Sign", "{\\pos(640,360)\\org(500,300)\\frz20}Turned"), ("Sign", "{\\pos(640,360)\\frx30\\fry20}Leaning"),
         ("Sign", "{\\pos(640,360)\\fscx120\\fscy90}Scaled"), ("Sign", "{\\pos(640,360)\\clip(420,280,860,440)}Clipped sign"),
         ("Sign", "{\\pos(640,360)\\clip(m 400 260 l 700 240 b 900 260 920 440 740 460 l 420 450)}Vector clip"),
         ("Default", "Aaaa {\\i1}bbbb{\\i0} \\Nplain")]
VIDEO = OUT / "visual.mkv"


@functools.cache
def files():
    OUT.mkdir(parents=True, exist_ok=True)
    rows = [f"Dialogue: 0,0:00:00.00,0:00:04.00,{style},,0,0,0,,{text}" for style, text in TEXTS]
    paths = [OUT / f"visual-{n}.ass" for n in range(len(rows))]
    for n, path in enumerate(paths):
        # The line that is worked on, and one beside it that is not on the picture.
        path.write_bytes(("\ufeff" + SCRIPT + rows[n] + "\nDialogue: 0,0:00:08.00,0:00:09.00,Default,,0,0,0,,Later\n").replace("\n", "\r\n").encode())
    if not VIDEO.exists():
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i",
                        "gradients=s=1920x1080:d=10:r=24:c0=0x101820:c1=0x406080:c2=0xf4e8d0:n=3:x0=0:y0=0:x1=1920:y1=1080:speed=0.00001",
                        "-c:v", "libx264", "-g", "24", "-pix_fmt", "yuv420p", str(VIDEO)], check=True)
    return paths


# The room for the picture in a picture of the window: right, top and bottom.
ROOM = {(1600, 900): (667, 80, 463), (1280, 720): (533, 80, 364)}


class Hand:
    def __init__(self, app, size, columns=1):
        (right, top, bottom), left = ROOM[size], 1 + 30 * columns
        self.app, self.scale = app, min((right - left) / 1280, (bottom - top) / 720)
        self.left, self.top = (left + right - 1280 * self.scale) / 2, (top + bottom - 720 * self.scale) / 2

    def at(self, x, y):
        """A place of the script, as the messages of the mouse count."""
        left, top = win32gui.ClientToScreen(self.app.h, (0, 0))
        frame = wintypes.RECT()
        ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(self.app.h), 9, ctypes.byref(frame), 16)
        return round(self.left + x * self.scale + frame.left - left), round(self.top + y * self.scale + frame.top - top)

    def click(self, x, y, **how):
        self.app.click(*self.at(x, y), **how)

    def drag(self, *points, **how):
        self.app.drag(*(self.at(*point) for point in points), **how)

    def move(self, x, y):
        self.app.mouse(0x200, *self.at(x, y))


# What is done with each tool: the script, the keys, and the places.
def standard(hand, let_go):
    hand.move(700, 420)
    if let_go:
        return hand.click(700, 420, times=2)
    # The pointer is not really there, and Windows says so at once: with the keys.
    time.sleep(.3)
    hand.app.key("k", "shift+right", "shift+right", "shift+down")


def dragged(*points, **how):
    return lambda hand, let_go: hand.drag(*points, let_go=let_go, **how)


def vector(key, *points):
    def use(hand, let_go):
        if key:
            hand.app.key(key)
        hand.drag(*points, let_go=let_go)
    return use


TOOLS = {
    "standard": (1, "a", standard), "drag": (2, "s", dragged((900, 420), (960, 480))),
    "rotate-z": (3, "d", dragged((700, 400), (760, 300))), "rotate-xy": (4, "f", dragged((700, 400), (720, 412))),
    "scale": (5, "g", dragged((700, 400), (760, 460))), "clip": (6, "h", dragged((860, 440), (940, 500))),
    "vector-clip": (7, "j", dragged((740, 460), (800, 520))),
}


def use(name, size=(1600, 900), let_go=False, look="", **settings):
    n, key, act = TOOLS[name]
    path = OUT / f"visual-{name}{look}.ass"
    shutil.copy(files()[n], path)
    app = App(f"visual-{name}{look}", path, VIDEO, size=size, **settings)
    hand = Hand(app, size, 2 if name in ("drag", "vector-clip") else 1)
    time.sleep(.6)
    hand.click(200, 650)  # gives the keyboard to the video
    app.key(key)
    act(hand, let_go)
    return app, path


def shots(name, size, look, settings):
    app, _ = use(name, size, look=look, **settings)
    with app:
        app.shot(f"v/{name}{look}.png", .5)


def undo(name):
    """Once used, saved, undone and saved again: is it the file of before?"""
    app, path = use(name, let_go=True, look="-undo")
    with app:
        before = path.read_bytes()
        app.key("ctrl+s", wait=.5)
        used = path.read_bytes()
        app.key("ctrl+z", wait=.3)
        app.key("ctrl+s", wait=.5)
        after = path.read_bytes()
    changed = [row for row, old in zip(used.decode("utf-8-sig").splitlines(), before.decode("utf-8-sig").splitlines()) if row != old]
    is_good = before == after and len(changed) == 1
    print("good" if is_good else "BAD ", name, *(row.split(",,")[-1] for row in changed))
    return is_good


def escape():
    """A drag that is given up, and the other buttons, leave the file as it was."""
    app, path = use("drag", look="-escape")
    with app:
        before = path.read_bytes()
        hand = Hand(app, (1600, 900), 2)
        app.key("escape", wait=.3)
        app.mouse(0x202, *hand.at(960, 480))
        hand.click(300, 200, button="right")
        app.shot("v/menu.png", .4)
        app.key("escape", wait=.3)
        app.key("ctrl+s", wait=.5)
        is_good = before == path.read_bytes()
    print("good" if is_good else "BAD ", "a drag that is given up")
    return is_good


def pan():
    """The middle button moves the picture, though it fits, and the handles with
    it; what is dragged then goes where the pointer does."""
    app, path = use("drag", look="-pan", let_go=False)
    with app:
        hand = Hand(app, (1600, 900), 2)
        app.key("escape", wait=.3)
        app.mouse(0x202, *hand.at(960, 480))
        app.shot("v/pan-before.png", .3)
        (x, y), (dx, dy) = hand.at(300, 200), (140, 70)
        app.mouse(0x207, x, y, 16)
        for n in range(11):
            app.mouse(0x200, x + dx * n / 10, y + dy * n / 10, 16)
            time.sleep(.016)
        app.mouse(0x208, x + dx, y + dy)
        hand.left, hand.top = hand.left + dx, hand.top + dy
        app.shot("v/panned.png", .4)
        hand.drag((900, 420), (700, 300))
        app.key("ctrl+s", wait=.5)
        tag = path.read_text("utf-8-sig").splitlines()[-2].split(",,")[-1]
        app.shot("v/pan-dragged.png", .3)
    end = [float(part) for part in tag.split("(")[1].split(",")[2:4]]
    is_good = abs(end[0] - 700) < 2.5 and abs(end[1] - 300) < 2.5
    print("good" if is_good else "BAD ", "a drag after the picture was moved", tag)
    return is_good


def help_page(language, theme):
    with App(f"visual-help-{language}", files()[1], VIDEO, size=(1280, 720), language=language, theme=theme) as app:
        time.sleep(.5)
        app.click(16, 277 - 32)
        app.shot(f"v/help-{language}-{theme}.png", .5)


def hidden(language, theme):
    with App(f"visual-hidden-{language}", files()[1], VIDEO, size=(1280, 720), language=language, theme=theme, visual_bar=False) as app:
        app.shot(f"v/hidden-{language}-{theme}.png", .8)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    wanted = sys.argv[1:] or ["shots", "undo"]
    files()
    # The thread that loads win32ui cannot go to another desktop.
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        jobs = []
        if "undo" in wanted:
            jobs += [pool.submit(undo, name) for name in TOOLS] + [pool.submit(escape), pool.submit(pan)]
        if "shots" in wanted:
            for name in TOOLS:
                jobs += [pool.submit(shots, name, (1600, 900), f"-{language}-{theme}", {"language": language, "theme": theme}) for language, theme in (("en", "light"), ("th", "dark"))]
            jobs += [pool.submit(shots, name, (1280, 720), f"-{language}-{theme}-1280", {"language": language, "theme": theme})
                     for name in ("drag", "vector-clip") for language, theme in (("th", "light"), ("en", "dark"))]
            jobs += [pool.submit(page, *look) for page in (help_page, hidden) for look in (("th", "light"), ("en", "dark"))]
        assert all(job.result() is not False for job in jobs)
