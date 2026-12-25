"""Pictures of the tools in both languages and both themes, in target/look/p.

    python tools/win/shots.py [find select shift post ...]
"""
import concurrent.futures
import functools
import sys

from drive import OUT, ROOT, App

SCRIPT = """[Script Info]
ScriptType: v4.00+
PlayResX: 640
PlayResY: 360
[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Tahoma,28,&H00FFFFFF,&H000000FF,&H00203040,&H80000000,0,0,0,0,100,100,0,0,1,2,1,2,10,10,14,1
Style: Sign,Georgia,24,&H0060C0F0,&H000000FF,&H00000000,&H80000000,-1,0,0,0,100,100,0,0,1,2,0,8,10,10,14,1
Style: Song ไทย,Leelawadee UI,26,&H00FFD0A0,&H000000FF,&H00402010,&H80000000,0,-1,0,0,100,100,0,0,1,2,0,2,10,10,14,1
[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
# Made by tools/measure.py; without it the picture is empty.
VIDEO = ROOT / "target/measure/media/part.mkv"
TEXTS = ["Where is everyone this morning?", "ทุกคนหายไปไหนกันหมดเช้านี้", "I will see you tomrrow, {\\i1}maybe{\\i0}.", "น้ำใจของเพื่อนไม่เคยหมดไป",
         "No one told me about the ice.", "ไม่มีใครบอกฉันเรื่องน้ำแข็งเลย", "She ordered กาแฟเย็น for evryone.", "One more, please."]


@functools.cache
def script():
    path = OUT / "sample.ass"
    path.parent.mkdir(parents=True, exist_ok=True)
    rows = [f"Dialogue: 0,0:{n // 20:02}:{n % 20 * 3:02}.00,0:{n // 20:02}:{n % 20 * 3 + 2:02}.50,{['Default', 'Default', 'Sign', 'Song ไทย'][n // 2 % 4]},"
            f"{['Mali', 'Nok', ''][n % 3]},0,0,0,,{TEXTS[n % 8]}" for n in range(200)]
    path.write_text(SCRIPT + "\n".join(rows) + "\n", "utf-8-sig")
    return path


def find(app, shot):
    app.key("ctrl+h")
    app.type("one")
    app.key("enter")
    shot("find")


def shift(app, shot):
    app.key("ctrl+i")
    app.type("0000150")
    app.key("enter", "ctrl+i")
    shot("shift")


def menu(app, name, *keys, wait=.2):
    """An entry of a menu, with the keyboard."""
    app.key("f10", *["right"] * ["file", "edit", "subtitle", "timing", "video", "audio", "view", "tools", "help"].index(name), "enter", *keys, "enter", wait=wait)


def select(app, shot):
    menu(app, "edit", "end")
    app.type("one")
    shot("select")


def post(app, shot):
    menu(app, "timing", "down")
    shot("post")


def spelling(app, shot):
    app.key("ctrl+a", "ctrl+home", wait=.6)
    menu(app, "subtitle", "down")
    shot("spelling")


def word(app, shot):
    """The menu over a misspelled word."""
    app.click(700, 554)
    app.click(785, 326, "right")
    shot("word")


def styles(app, shot):
    menu(app, "subtitle", wait=.5)
    shot("styles")


def style(app, shot):
    """The editor of a style, with another size that is not in the script yet, and the picker of a colour."""
    menu(app, "subtitle")
    app.key("enter", wait=.8)
    app.key("tab", "tab", "tab", "ctrl+a")
    app.type("60")
    shot("style", 1)
    app.key(*["tab"] * 5, "space", wait=.2)
    shot("colour", .6)


SHOTS = {"styles": styles, "style": style, "find": find, "shift": shift, "select": select, "post": post, "spelling": spelling, "word": word}


def one(work, language, theme, size=(1600, 900), name="", **settings):
    of = f"{language}-{theme}{name}"
    files = [script(), *([VIDEO] if work == "style" and VIDEO.exists() else [])]
    with App(f"{work}-{of}", *files, language=language, theme=theme, size=size, **settings) as app:
        SHOTS[work](app, lambda what, wait=.4: app.shot(f"p/{what}-{of}.png", wait))


if __name__ == "__main__":
    script()
    works = sys.argv[1:] or list(SHOTS)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        jobs = [pool.submit(one, work, *look) for work in works for look in (("en", "light"), ("th", "dark"), ("en", "dark"), ("th", "light"))]
        jobs += [pool.submit(one, "find", language, "light", (1280, 720), "-1280", find_at_bottom=bottom) for language, bottom in (("th", False), ("en", True)) if "find" in works]
        jobs += [pool.submit(one, "style", language, "dark", (1280, 720), "-1280") for language in ("th", "en") if "style" in works]
        for job in jobs:
            job.result()
