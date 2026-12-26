"""Karaoke mode and the Kanji Timer in the real window: pictures of them in
target/look/k, and one use and one undo of each tool that must leave the file byte
for byte as it was.

    python tools/win/karaoke.py [shots] [undo]
"""
import concurrent.futures
import ctypes
import functools
import math
import struct
import subprocess
import sys
import time
import wave
from ctypes import wintypes

import win32gui

from drive import OUT, App
from shots import SCRIPT, menu
from visual import VIDEO, files as with_video

SONG = [("Default", 1, 5, "{\\k60}ko{\\k40}no {\\k80}yo{\\k50}ru {\\kf90}ni {\\k80}saku"),
        ("Song ไทย", 1, 5, "この夜に咲く"),
        ("Default", 6, 10, "คืนนี้ฉันยังคิดถึงเธอเหมือนเดิม"),
        ("Default", 11, 15, "{\\k100\\pos(320,300)}One {\\k100\\t(\\fscx120)}more {\\ko120}song {\\k80}now")]


@functools.cache
def song():
    """A script to sing, and a video whose sound has a beat for each half second."""
    OUT.mkdir(parents=True, exist_ok=True)
    rows = [f"Dialogue: 0,0:00:{start:02}.00,0:00:{end:02}.00,{style},,0,0,0,,{text}" for style, start, end, text in SONG]
    script, sound = OUT / "song.ass", OUT / "song.wav"
    script.write_bytes(("\ufeff" + SCRIPT + "\n".join(rows) + "\n").replace("\n", "\r\n").encode())
    with wave.open(str(sound), "wb") as out:
        out.setparams((1, 2, 16000, 0, "NONE", None))
        tones = (math.sin(n * (.12 + .03 * (n // 8000 % 5))) * math.exp(-(n % 8000) / 2500) for n in range(16000 * 20))
        out.writeframes(b"".join(struct.pack("<h", int(22000 * tone)) for tone in tones))
    with_video()
    video = OUT / "song.mkv"
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-stream_loop", "1", "-i", str(VIDEO), "-i", str(sound), "-map", "0:v", "-map", "1:a",
                    "-c:v", "copy", "-c:a", "flac", str(video)], check=True)
    return script, video


# Of a picture of the window: where the button of the mode is, for both widths of the window. It is higher once the row shows.
MODE, BUTTONS, UNDER = {1600: 1168, 1280: 1032}, 270, 242
# With the row, in the wide window: its middle, its buttons, and the border and the middle of the first syllables over the sound.
ROW, CANCEL, ACCEPT, TAG, BY_LANGUAGE, WAVE = 269, 686, 711, 1535, 1571, 160


def on(app, x, y):
    """A place in a picture of the window, as the messages of the mouse count."""
    left, top = win32gui.ClientToScreen(app.h, (0, 0))
    frame = wintypes.RECT()
    ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(app.h), 9, ctypes.byref(frame), 16)
    return int(x + frame.left - left), int(y + frame.top - top)


def click(app, x, y):
    app.click(*on(app, x, y))


def look(language, theme, size):
    script, video = song()
    name = f"{language}-{theme}{'-1280' if size[0] == 1280 else ''}"
    with App(f"kara-{name}", script, video, language=language, theme=theme, size=size, audio_zoom=12) as app:
        time.sleep(1.5)
        app.shot(f"k/off-{name}.png")
        click(app, MODE[size[0]], BUTTONS)
        app.key("ctrl+1", wait=.4)
        app.shot(f"k/mode-{name}.png", 1)
        if size[0] == 1600:
            click(app, 300, 586)
            click(app, BY_LANGUAGE, ROW)
            app.mouse(0x200, *on(app, 800, ROW))
            app.shot(f"k/thai-{name}.png", .8)
            click(app, TAG, ROW)
            app.shot(f"k/tags-{name}.png", .5)


def open_timer(app):
    """The dialog with the first line of a style and that of another, with the keyboard."""
    menu(app, "timing", "down", "down", wait=.3)
    time.sleep(.5)
    # Past the lines and the tick. Default is the first style, that of the kanji the third.
    app.key("tab", "tab", "space", "home", "enter", "tab", "space", "end", "enter", wait=.25)


def timer(language, theme, size):
    script, _ = song()
    name = f"{language}-{theme}{'-1280' if size[0] == 1280 else ''}"
    with App(f"kanji-{name}", script, language=language, theme=theme, size=size) as app:
        open_timer(app)
        app.shot(f"k/kanji-open-{name}.png")
        app.key("tab", "space", wait=.3)
        app.key("enter", wait=.3)
        app.shot(f"k/kanji-{name}.png")
        app.key("escape", wait=.4)
        menu(app, "help", "down", wait=.3)
        app.shot(f"k/help-{name}.png", .6)


def drag(app):
    app.drag(on(app, 833, WAVE), on(app, 873, WAVE), steps=12)
    app.key("g")


def drag_all(app):
    app.drag(on(app, 833, WAVE), on(app, 853, WAVE), mods=("ctrl",), steps=12)
    # Not with G: the window can still take Ctrl for held.
    click(app, ACCEPT, ROW)


def split(app):
    click(app, 750, ROW)
    click(app, ACCEPT, ROW)


def join(app):
    click(app, 771, ROW)
    click(app, ACCEPT, ROW)


def tag(app):
    click(app, TAG, ROW)
    app.key("down", "down", "enter", wait=.2)


def language(app):
    click(app, 300, 586)
    click(app, BY_LANGUAGE, ROW)
    click(app, ACCEPT, ROW)


def keys(app):
    """With the keyboard alone, once the sound has it."""
    click(app, 760, WAVE)
    app.key("k", "right", "enter", "escape", "g", wait=.2)


def kanji(app):
    """All of one line, with the keyboard alone, and Escape writes it."""
    open_timer(app)
    app.key("tab", "space", *["enter"] * 6, "escape", wait=.3)


def cancel(app):
    """Nothing is left of it, so there is nothing to undo either."""
    drag_only = on(app, 833, WAVE), on(app, 873, WAVE)
    app.drag(*drag_only, steps=12)
    click(app, 750, ROW)
    click(app, CANCEL, ROW)
    app.key("g")


def escape(app):
    app.drag(on(app, 833, WAVE), on(app, 873, WAVE), steps=12, let_go=False)
    app.key("escape")
    app.mouse(0x202, *on(app, 873, WAVE))
    app.key("g")


TOOLS = {"drag": drag, "drag_all": drag_all, "split": split, "join": join, "tag": tag, "language": language, "keys": keys, "kanji": kanji}
NOTHING = {"cancel": cancel, "escape": escape}


def use(name):
    script, video = song()
    path = OUT / f"kara-{name}.ass"
    path.write_bytes(script.read_bytes())

    def saved(app):
        app.key("ctrl+s", wait=.8)
        return path.read_bytes()
    with App(f"kara-{name}", path, video, audio_zoom=12, video_scroll=False) as app:
        # The script knows its media once they are open.
        while b"Video Position" not in saved(app):
            time.sleep(.2)
        time.sleep(.5)
        click(app, MODE[1600], BUTTONS)
        before = saved(app)
        (TOOLS | NOTHING)[name](app)
        after = saved(app)
        app.shot(f"k/undo-{name}.png")
        if name in TOOLS:
            app.key("ctrl+z", wait=.4)
        back = saved(app)
    was, now = before.decode("utf-8-sig").splitlines(), after.decode("utf-8-sig").splitlines()
    changed = [line.split(",", 9)[-1] for old, line in zip(was, now) if old != line]
    print(f"{name:9} {'one undo gives' if name in TOOLS else 'the file is'} the same file: {back == before}  {' | '.join(changed)}", flush=True)
    return back == before and bool(changed) == (name in TOOLS)


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    song()
    wanted = sys.argv[1:] or ["shots", "undo"]
    looks = [(language, theme, size) for size in ((1600, 900), (1280, 720)) for language, theme in (("en", "light"), ("th", "dark"), ("en", "dark"), ("th", "light"))]
    names = [name for name in TOOLS | NOTHING if "undo" in wanted or name in wanted]
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for job in [pool.submit(which, *one) for one in looks for which in (look, timer) if "shots" in wanted or which.__name__ in wanted]:
            job.result()
        sys.exit(not all(list(pool.map(use, names))))
