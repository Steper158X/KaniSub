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


def encoded(data):
    """As a script carries a file: three bytes in four characters, 80 in a line."""
    out = []
    for at in range(0, len(data), 3):
        part = data[at:at + 3]
        n = int.from_bytes(part.ljust(3, b"\0"), "big")
        out += [chr((n >> 18 - 6 * k & 63) + 33) for k in range(len(part) + 1)]
    return "\n".join("".join(out[at:at + 80]) for at in range(0, len(out), 80))


def carrying():
    """The sample with files in it."""
    path = OUT / "carrying.ass"
    box = (ROOT / "crates/kanisub-media/tests/data/box.ttf").read_bytes()
    files = f"[Fonts]\nfontname: box_0.ttf\n{encoded(box)}\n\n[Graphics]\nfilename: ป้ายร้าน.png\n{encoded(bytes(48_000))}\n\n[Events]"
    path.write_text(script().read_text("utf-8-sig").replace("[Events]", files), "utf-8-sig")
    return path


def attachments(app, shot):
    menu(app, "file", *["down"] * ATTACHMENTS, wait=.6)
    app.key("end", "shift+up")
    shot("attachments")


WIDE = ["ทุกคนหายไปไหนกันหมดเช้านี้", "ถ้าเธอยังไม่ยอมบอกความจริงกับฉันตอนนี้เราก็คงไม่มีทางช่วยเพื่อนของเธอออกมาจากที่นั่นได้ทันเวลา", "One more, please.",
        "{\\i1}ฉันรู้ว่าเธอไม่อยากฟัง{\\i0}แต่ John Smith บอกว่าเขาจะรอพวกเราอยู่ที่สถานีรถไฟจนกว่าขบวนสุดท้ายจะออกไป", "ไม่มีใครบอกฉันเรื่องน้ำแข็งเลย",
        "ก่อนที่พายุจะพัดเข้ามาถึงหมู่บ้านริมทะเลแห่งนี้ชาวประมงทุกคนต้องนำเรือกลับเข้าฝั่งและช่วยกันขนข้าวของขึ้นไปไว้บนศาลาวัดเพราะไม่มีใครรู้ว่าน้ำจะขึ้นสูงแค่ไหนในคืนนี้"]


@functools.cache
def wide_script():
    path = OUT / "wide.ass"
    head = SCRIPT.replace("640", "1920").replace("360", "1080").replace("Tahoma,28", "Tahoma,72")
    rows = [f"Dialogue: 0,0:{n // 20:02}:{n % 20 * 3:02}.00,0:{n // 20:02}:{n % 20 * 3 + 2:02}.50,Default,,0,0,0,,{WIDE[n % 6]}" for n in range(60)]
    path.write_text(head + "\n".join(rows) + "\n", "utf-8-sig")
    return path


def wide(app, shot):
    """The sign in the grid and at the edit box, in the translation view, and the dialog for the whole script."""
    app.key("f4", wait=.6)
    shot("wide")
    app.key("ctrl+shift+enter", wait=.6)
    shot("wide-broken")
    app.key("ctrl+z", wait=.4)
    menu(app, "subtitle", "down", "down", "enter", "end", wait=.3)
    shot("wide-all", 1)
    app.key("escape", "ctrl+shift+5", wait=.5)
    shot("wide-translation", 1)


def collector(app, shot):
    """The fonts, with some that are not there."""
    menu(app, "file", *["down"] * (ATTACHMENTS + 1), wait=1.5)
    shot("collector")


def replace(app, shot):
    menu(app, "file", *["down"] * (ATTACHMENTS + 1), wait=1.5)
    app.key("enter", wait=1.5)
    shot("replace")


ATTACHMENTS = 9
ATTACHED = ROOT / "crates/kanisub-core/tests/data/attached.mkv"
SHOTS = {"attachments": attachments, "collector": collector, "replace": replace, "styles": styles, "style": style, "find": find, "shift": shift, "select": select, "post": post, "spelling": spelling, "word": word, "wide": wide}


def one(work, language, theme, size=(1600, 900), name="", **settings):
    of = f"{language}-{theme}{name}"
    files = [script(), *([VIDEO] if work in ("style", "wide") and VIDEO.exists() else [])]
    if work == "wide":
        files[0] = wide_script()
    if work in ("collector", "replace"):
        path = OUT / "fonts.ass"
        rows = [("Gone", "A style that is not there"), ("Default", "{\\fnNo Such Font}Lost"), ("Sign", "{\\i1}aslant{\\b0}")]
        path.write_text(carrying().read_text("utf-8-sig") + "".join(f"Dialogue: 0,0:20:00.00,0:20:02.00,{style},,0,0,0,,{text}\n" for style, text in rows), "utf-8-sig")
        files = [path, ATTACHED]
        if work == "replace":
            folder = OUT / "in the way"
            folder.mkdir(exist_ok=True)
            for name in ("georgia.ttf", "tahoma.ttf"):
                (folder / name).write_text("another file")
            settings |= {"collect_action": "folder", "collect_folder": str(folder)}
    if work == "attachments":
        files = [carrying(), ATTACHED]
    with App(f"{work}-{of}", *files, language=language, theme=theme, size=size, **settings) as app:
        SHOTS[work](app, lambda what, wait=.4: app.shot(f"p/{what}-{of}.png", wait))


if __name__ == "__main__":
    script()
    works = sys.argv[1:] or list(SHOTS)
    with concurrent.futures.ThreadPoolExecutor(2) as pool:
        jobs = [pool.submit(one, work, *look) for work in works for look in (("en", "light"), ("th", "dark"), ("en", "dark"), ("th", "light"))]
        jobs += [pool.submit(one, "find", language, "light", (1280, 720), "-1280", find_at_bottom=bottom) for language, bottom in (("th", False), ("en", True)) if "find" in works]
        jobs += [pool.submit(one, "style", language, "dark", (1280, 720), "-1280") for language in ("th", "en") if "style" in works]
        small = [work for work in ("attachments", "collector", "replace", "wide") if work in works]
        jobs += [pool.submit(one, work, language, theme, (1280, 720), "-1280") for work in small for language in ("th", "en") for theme in ("light", "dark")]
        for job in jobs:
            job.result()
