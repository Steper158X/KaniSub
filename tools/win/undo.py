"""Uses each tool once in the real window with the keyboard alone, saves, undoes it
once, saves again: the file has to be the same byte for byte as before.

    python tools/win/undo.py [find shift ...]
"""
import concurrent.futures
import shutil
import sys

from drive import OUT, App
from shots import menu, script


def find(app):
    app.key("ctrl+h")
    app.type("one")
    app.key("tab", "tab")
    app.type("eins")
    # Find next, Replace next, Replace all come after the ticks and choices.
    app.key("enter", wait=.5)
    app.press(12)


def shift(app):
    app.key("ctrl+i")
    app.type("0000150")
    app.key("enter", wait=.5)


def select(app):
    menu(app, "edit", "end")
    app.type("one")
    app.key("enter", wait=.5)
    app.key("ctrl+delete", wait=.5)


def post(app):
    menu(app, "timing", "down")
    app.key("enter", wait=.8)


def spelling(app):
    menu(app, "subtitle", "down")
    # The first suggestion, everywhere.
    app.key("tab", wait=1)
    app.press(4)


def word(app):
    """The first suggestion of the menu over a word."""
    app.click(700, 554)
    app.click(785, 326, "right")
    app.key("down", wait=.15)
    app.key("enter", wait=.4)


def style(app):
    """Another name for a style, in its lines too, and a larger size."""
    menu(app, "subtitle")
    app.key("enter", wait=.8)
    app.key("ctrl+a")
    app.type("Talk")
    app.key("tab", "tab", "tab", "tab", "ctrl+a")
    app.type("60")
    app.key("enter", wait=.8)


def styles(app):
    """All the styles deleted at once."""
    menu(app, "subtitle")
    app.key("ctrl+a", wait=.4)
    app.key("delete", wait=.5)


TOOLS = {"style": style, "styles": styles, "find": find, "shift": shift, "select": select, "post": post, "spelling": spelling, "word": word}


def one(name):
    path = OUT / f"undo-{name}.ass"
    shutil.copy(script(), path)

    def saved(app):
        app.key("ctrl+s", wait=.8)
        return path.read_bytes()
    with App(f"undo-{name}", path) as app:
        app.key("ctrl+a", "home")
        before = saved(app)
        TOOLS[name](app)
        after = saved(app)
        app.shot(f"undo/{name}.png")
        app.key("ctrl+z", wait=.4)
        back = saved(app)
    was, now = before.decode("utf-8-sig").splitlines(), after.decode("utf-8-sig").splitlines()
    changed = sum(a != b for a, b in zip(was, now)) + abs(len(was) - len(now))
    print(f"{name:8} lines changed {changed:4}  one undo gives the same file: {back == before}")
    return changed > 0 and back == before


if __name__ == "__main__":
    script()
    with concurrent.futures.ThreadPoolExecutor(3) as pool:
        sys.exit(not all(pool.map(one, sys.argv[1:] or TOOLS)))
