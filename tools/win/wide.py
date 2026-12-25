"""Breaks lines that are too wide with the keyboard alone, in the real window:
finds one, breaks it, saves, undoes and saves again. The file has to be the
same to the byte then.

    python tools/win/wide.py [folder for the broken file]
"""
import concurrent.futures
import pathlib
import shutil
import sys
import time

from drive import OUT, App
from shots import wide_script


def written(path, before):
    """What the file holds once it was saved again."""
    end = time.time() + 5
    while path.stat().st_mtime_ns == before:
        assert time.time() < end, "it was not saved"
        time.sleep(.05)
    time.sleep(.3)
    return path.read_bytes()


def save(app, path):
    before = path.stat().st_mtime_ns
    app.key("ctrl+s")
    return written(path, before)


def main(folder):
    for ending in ("\r\n", "\n"):
        path = OUT / "wide-keys.ass"
        path.write_bytes(wide_script().read_text("utf-8-sig").replace("\n", ending).encode("utf-8-sig"))
        first = path.read_bytes()
        with App("wide-keys", path) as app:
            app.key("f4", wait=.6)
            app.key("ctrl+shift+enter", wait=.8)
            one = save(app, path)
            assert one.count(rb"\N") == 1, one.count(rb"\N")
            app.key("ctrl+z", wait=.4)
            assert save(app, path) == first, "one undo did not give the file back"
            # Every line, with the menu and the dialog.
            app.key("f10", "right", "right", "enter", "down", "down", "enter", "end", "enter", wait=.3)
            time.sleep(1)
            app.key("enter", wait=.8)
            most = save(app, path)
            assert most.count(rb"\N") == 10, most.count(rb"\N")
            assert most.replace(rb"\N", b"") == first
            app.key("ctrl+z", wait=.4)
            assert save(app, path) == first, "one undo did not give the file back"
            app.key("ctrl+y", wait=.4)
            assert save(app, path) == most
        shutil.copy(path, folder / "wide-broken.ass")
    print("The same bytes after each undo, with both kinds of line ends.")


if __name__ == "__main__":
    # A thread of its own: the first one may have windows already.
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        pool.submit(main, pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else OUT).result()
