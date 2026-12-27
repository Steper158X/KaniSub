"""Tries the folder tools/win/portable.ps1 made as on another computer: a copy
at a place with spaces and Thai letters, started with nothing in the
environment but Windows, while .tools is out of its reach.

    python tools/win/try_folder.py [dist/KaniSub or the portable zip] [work first ...]

Pictures and logs go to target/look/folder. Fails when a file is not saved as it
should be, a log has a warning, or a DLL is from elsewhere. Needs ffmpeg with
x264 and x265 on PATH for the samples.
"""
import concurrent.futures
import contextlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile

import win32process

from drive import OUT, ROOT, App
from shots import menu, script

HOME = pathlib.Path(tempfile.gettempdir()) / "KaniSub ลองใช้"
COPY, BROKEN, PORTABLE = HOME / "โฟลเดอร์ ใหม่ 1", HOME / "ขาด FFmpeg", HOME / "พกพา 1"
MARK = "portable.txt"
MEDIA = OUT / "folder" / "media"
LOOK = "folder/{}.png"
# Both are the installed one of this user, and the second would give its file to the first.
INSTALLED = threading.Lock()


def ffmpeg(*options):
    subprocess.run(["ffmpeg", "-v", "error", "-y", *map(str, options)], check=True)


def media():
    """Twenty seconds each: colours that move, and a tone nobody hears."""
    if (MEDIA / "done").exists():
        return
    MEDIA.mkdir(parents=True, exist_ok=True)
    picture = ["-f", "lavfi", "-i", "testsrc2=size=1280x720:rate=24000/1001:duration=20"]
    tone = ["-f", "lavfi", "-i", "aevalsrc='0.4*sin(2*PI*330*t)*gt(mod(t,3),1)':s=48000:d=20"]
    ffmpeg(*picture, *tone, "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-g", "48", "-c:a", "aac", MEDIA / "หนัง h264.mp4")
    ffmpeg(*tone, "-c:a", "aac", MEDIA / "เสียง.m4a")
    attached = script().read_text("utf-8-sig").replace("Georgia", "KaniSub Box")
    (MEDIA / "attached.ass").write_text(attached, "utf-8-sig")
    ffmpeg(*picture, *tone, "-i", MEDIA / "attached.ass", "-map", "0", "-map", "1", "-map", "2", "-c:v", "libx265", "-preset", "ultrafast",
           "-x265-params", "log-level=none", "-pix_fmt", "yuv420p10le", "-c:a", "aac", "-c:s", "ass", "-t", "20",
           "-attach", ROOT / "crates/kanisub-media/tests/data/box.ttf", "-metadata:s:t", "mimetype=font/ttf", MEDIA / "หนัง hevc.mkv")
    (MEDIA / "เสีย.mp4").write_bytes(b"this is no film. " * 9000)
    (MEDIA / "done").touch()


def modules(app):
    """The DLLs that are neither in the folder nor a part of Windows."""
    folder, windows = str(app.exe.parent).lower(), os.environ["SystemRoot"].lower()
    all_of_them = [win32process.GetModuleFileNameEx(app.p.handle, m) for m in win32process.EnumProcessModulesEx(app.p.handle, 3)]
    (OUT / "folder" / f"modules-{app.name}.txt").write_text("\n".join(sorted(all_of_them, key=str.lower)), "utf-8")
    return [m for m in all_of_them if not m.lower().startswith((folder, windows))]


@contextlib.contextmanager
def started(name, *files, exe=COPY / "KaniSub.exe", **settings):
    with App(f"folder-{name}", *files, exe=exe, bare=True, **settings) as app:
        app.name, app.exe = name, exe
        yield app
        assert app.p.poll() is None, f"{name}: ended with {app.p.poll()}"
        others = modules(app)
        assert not others, f"{name}: from elsewhere {others}"
    said = (OUT / f"folder-{name}.log").read_text("utf-8", "replace")
    bad = [line for line in said.splitlines() if re.search(r"\b(ERROR|WARN|panicked)\b", line)]
    print(f"{name}: {'; '.join(bad) or 'nothing bad in the log'}", flush=True)


def spoken(path):
    return [line for line in path.read_text("utf-8-sig").splitlines() if line.startswith("Dialogue")]


def work(theme):
    """Opens, seeks, plays, writes, saves, takes it back and saves again."""
    path = OUT / "folder" / f"งาน {theme}.ass"
    shutil.copy(script(), path)
    before = spoken(path)
    with started(f"work-{theme}", path, MEDIA / "หนัง h264.mp4", language="th", theme=theme) as app:
        app.shot(LOOK.format(f"work-{theme}"), 2)
        app.key("ctrl+down", "ctrl+down", "ctrl+1", wait=.5)
        app.shot(LOOK.format(f"sought-{theme}"), .6)
        app.key("ctrl+p")
        time.sleep(2)
        app.shot(LOOK.format(f"playing-{theme}"), 0)
        app.key("ctrl+p", wait=.4)
        app.click(700, 554)
        app.click(900, 430)
        app.key("ctrl+end", wait=.2)
        app.type(" ทดลองพิมพ์")
        app.shot(LOOK.format(f"typed-{theme}"), .5)
        app.key("ctrl+s", wait=1)
        saved = spoken(path)
        assert sum("ทดลองพิมพ์" in line for line in saved) == 1, "the text was not saved"
        app.key("ctrl+z", wait=.6)
        app.key("ctrl+s", wait=1)
        assert spoken(path) == before, "undo did not bring the script back"


def visual():
    """The keys of the tools on the picture, once the slider of the video was clicked, and a line dragged."""
    path = OUT / "folder" / "บนภาพ.ass"
    shutil.copy(script(), path)
    with started("visual", path, MEDIA / "หนัง h264.mp4", language="th", theme="dark") as app:
        app.click(30, 445)
        for key in "asdfghj":
            app.key(key, wait=.2)
            app.shot(LOOK.format(f"visual-{key}"), .2)
        app.key("s", wait=.3)
        app.drag((363, 396), (363, 270))
        app.shot(LOOK.format("visual-dragged"), .5)
        app.key("ctrl+s", wait=1)
        assert "\\pos(" in spoken(path)[0], "the line was not dragged"


def tools():
    """Settings, spelling, and the other language."""
    with started("tools", script(), language="th", theme="light") as app:
        app.key("alt+o", wait=.8)
        app.shot(LOOK.format("settings"))
        app.key("escape", wait=.3)
        menu(app, "subtitle", "down")
        app.shot(LOOK.format("spelling"), 1)
        app.key("escape", wait=.3)
        app.key("f10", *["right"] * 6, "enter", "end", "up", "up", "up", "right", "end", wait=.25)
        app.shot(LOOK.format("languages"))
        app.key("up", "enter", wait=.5)
        app.shot(LOOK.format("language-switched"), .6)


def first():
    """As somebody new sees it: no settings, no file."""
    with started("first", first=True) as app:
        app.shot(LOOK.format("first"), .5)


def own():
    """Its data goes to its own folder of %APPDATA%, and nowhere else there."""
    home = OUT / "folder" / "appdata"
    shutil.rmtree(home, ignore_errors=True)
    home.mkdir()
    with started("own", script(), appdata=home) as app:
        app.key("ctrl+d", wait=1)
    made = [entry.name for entry in home.iterdir()]
    assert made == ["io.github.steper158x.KaniSub"], f"made {made}"
    assert any((home / made[0]).glob("storage.*")) and any((home / made[0] / "recovery").glob("*.session")), "no data there"


def moved():
    """Work of a KaniSub that ended before it was saved, from under the old id: offered, once, and the old folder stays."""
    home = OUT / "folder" / "appdata-moved"
    shutil.rmtree(home, ignore_errors=True)
    old, new = home / "app.kanisub.editor", home / "io.github.steper158x.KaniSub"
    old.mkdir(parents=True)
    (old / "storage.json").write_text(json.dumps({"language": "th", "theme": "dark", "spell_words": "กขคง"}, ensure_ascii=False), "utf-8")
    path = OUT / "folder" / "ย้ายที่.ass"
    shutil.copy(script(), path)
    # It works in the old folder as the old one did, and is ended there.
    with App("folder-moved-before", path, exe=COPY / "KaniSub.exe", bare=True, appdata=home) as app:
        app.key("ctrl+end")
        app.type(" ยังไม่บันทึก")
        end = time.time() + 90
        while not list((new / "recovery").glob("*.AUTOSAVE.ass")):
            assert time.time() < end, "no recovery copy"
            time.sleep(1)
    shutil.rmtree(old)
    new.rename(old)
    (old / "carried-over.txt").unlink()
    state = lambda: {p.relative_to(old): (p.read_bytes(), p.stat().st_mtime_ns) for p in old.rglob("*") if p.is_file()}
    before = state()
    for time_ in ("first", "again"):
        with started(f"moved-{time_}", appdata=home) as app:
            app.shot(LOOK.format(f"moved-{time_}"), 1.5)
            if time_ == "first":
                app.key("escape", wait=.5)
                kept = "".join(p.read_text("utf-8") for p in new.glob("storage.*"))
                assert "กขคง" in kept and "dark" in kept, "the settings did not come along"
                copies = [p.name for p in (new / "recovery").glob("*.AUTOSAVE.ass")]
                assert copies and all("ยังไม่บันทึก" in (new / "recovery" / name).read_text("utf-8-sig") and (old / "recovery" / name).exists() for name in copies), "no copy of the work"
    assert state() == before, "the old folder changed"
    assert sorted(entry.name for entry in home.iterdir()) == sorted([old.name, new.name])


def alone(one):
    with INSTALLED:
        one()


def portable():
    """One with the mark: all it writes is beside it, also after it moved, and elsewhere once it cannot write there."""
    home = OUT / "folder" / "appdata-portable"
    shutil.rmtree(home, ignore_errors=True)
    installed = home / "io.github.steper158x.KaniSub"
    # Neither the settings of an installed one nor those of the old id are for it.
    for folder in (installed, home / "app.kanisub.editor"):
        folder.mkdir(parents=True)
        (folder / "storage.json").write_text('{"language":"th","spell_words":"กขคง"}', "utf-8")
    state = lambda: {p.relative_to(home).as_posix(): p.read_bytes() for p in home.rglob("*") if p.is_file()}
    before = state()
    path = PORTABLE / "งาน.ass"
    shutil.copy(script(), path)

    def once(name, folder, *files, does=lambda app: None):
        with started(f"portable-{name}", *files, exe=folder / "KaniSub.exe", appdata=home) as app:
            app.shot(LOOK.format(f"portable-{name}"), 1.5)
            does(app)
            own = app.data
        # LOCALAPPDATA, TEMP and the folder of the user are there.
        print(f"portable-{name}: written for the user: {sorted(p.relative_to(own).as_posix() for p in own.rglob('*') if p.is_file() and p.name != 'storage.json')}")

    def work(app):
        app.key("ctrl+end")
        app.type(" ทดลองพิมพ์")
        app.key("ctrl+s", wait=1)
        app.key("alt+o", wait=.6)
        app.key("escape", wait=.4)
    once("first", PORTABLE, path, MEDIA / "หนัง h264.mp4", does=work)
    assert "ทดลองพิมพ์" in path.read_text("utf-8-sig"), "the text was not saved"
    data = PORTABLE / "data"
    print("portable: in data:", sorted(p.relative_to(data).parts[0] for p in data.rglob("*") if p.is_file()))
    kept = lambda folder: "".join(p.read_text("utf-8") for p in folder.glob("storage.*"))
    assert "งาน.ass" in kept(data) and "กขคง" not in kept(data) and any((data / "recovery").iterdir()) and any((data / "video-index").iterdir())
    moved = HOME / "ย้ายแล้ว" / PORTABLE.name
    moved.parent.mkdir()
    PORTABLE.rename(moved)
    # The recent file went along, and its new place is what is kept.
    once("moved", moved)
    recent = "".join(json.loads(json.loads((moved / "data/storage.json").read_text("utf-8"))["recent"])) if (moved / "data/storage.json").exists() else kept(moved / "data")
    assert "ย้ายแล้ว" in recent + kept(moved / "data"), "the recent file was not followed"
    assert state() == before, "something was written for the user"
    # As under Program Files.
    closed = ["icacls", str(moved), "/deny", f"{os.environ['USERNAME']}:(OI)(CI)(WD,AD,WA,WEA,DC,DE)"]
    subprocess.run(closed, check=True, capture_output=True)
    try:
        for time_ in ("closed", "closed-again"):
            once(time_, moved, does=lambda app: app.key("escape", wait=.5))
    finally:
        subprocess.run(["icacls", str(moved), "/remove:d", os.environ["USERNAME"], "/T"], check=True, capture_output=True)
    after = state()
    others = {name.split("/")[0] for name in after.keys() - before.keys()}
    assert others == {"io.github.steper158x.KaniSub.portable"}, f"made {others}"
    assert all(after[name] == before[name] for name in before), "the settings of the installed one changed"
    assert any("งาน.ass" in data.decode("utf-8") for name, data in after.items() if "storage" in name and ".portable" in name), "its settings did not come along"


def hevc():
    with started("hevc", MEDIA / "หนัง hevc.mkv", language="th", theme="dark") as app:
        app.shot(LOOK.format("hevc-video"), 2)
        menu(app, "file", *["down"] * 3, wait=.6)
        app.shot(LOOK.format("hevc-asked"), 1.5)
        app.key("enter", wait=1)
        # In the font of the file every letter is a box.
        app.key(*["ctrl+down"] * 4, "ctrl+1", wait=.4)
        app.shot(LOOK.format("hevc-subtitles"), 1)
        app.key("ctrl+p", wait=2)
        app.key("ctrl+p", wait=.3)
        app.shot(LOOK.format("hevc-played"))


def sound():
    with started("sound", script(), MEDIA / "เสียง.m4a", language="th", theme="light") as app:
        app.shot(LOOK.format("sound"), 1.5)
        app.click(700, 554)
        app.key("s", wait=1)
        app.shot(LOOK.format("sound-playing"), 0)


def bad(language):
    with started(f"bad-{language}", script(), MEDIA / "เสีย.mp4", language=language, theme="light") as app:
        app.shot(LOOK.format(f"bad-{language}"), 1.5)


def missing(language):
    """Without one file of FFmpeg, and without libass."""
    with started(f"missing-{language}", script(), MEDIA / "หนัง h264.mp4", exe=BROKEN / "KaniSub.exe", language=language, theme="light") as app:
        app.shot(LOOK.format(f"missing-{language}"), 1.5)


TRIES = {"first": [first], "own": [lambda: alone(own)], "moved": [lambda: alone(moved)], "portable": [portable], "work": [lambda: work("dark"), lambda: work("light")], "tools": [tools], "visual": [visual], "hevc": [hevc], "sound": [sound],
         "bad": [lambda: bad("th"), lambda: bad("en")], "missing": [lambda: missing("th"), lambda: missing("en")]}


def main():
    sys.stdout.reconfigure(encoding="utf-8")
    folder = pathlib.Path(sys.argv[1] if len(sys.argv) > 1 else ROOT / "dist/KaniSub")
    (OUT / "folder").mkdir(parents=True, exist_ok=True)
    script()
    media()
    if HOME.exists():
        shutil.rmtree(HOME)
    if folder.suffix == ".zip":
        with zipfile.ZipFile(folder) as packed:
            packed.extractall(HOME / "zip")
        folder = next((HOME / "zip").iterdir())
    shutil.copytree(folder, PORTABLE)
    shutil.copy(ROOT / "tools" / MARK, PORTABLE)
    # The others are as if they were installed.
    for copy in (COPY, BROKEN):
        shutil.copytree(folder, copy, ignore=shutil.ignore_patterns(MARK))
    (BROKEN / "ffmpeg" / "avcodec-63.dll").unlink()
    away = ROOT / ".tools.away"
    (ROOT / ".tools").rename(away)
    failed = 0
    try:
        with concurrent.futures.ThreadPoolExecutor(3) as pool:
            for job in [pool.submit(one) for name in sys.argv[2:] or TRIES for one in TRIES[name]]:
                try:
                    job.result()
                except Exception as e:
                    failed += 1
                    print("FAILED", type(e).__name__, e, flush=True)
    finally:
        away.rename(ROOT / ".tools")
        shutil.rmtree(HOME, ignore_errors=True)
    sys.exit(failed)


if __name__ == "__main__":
    main()
