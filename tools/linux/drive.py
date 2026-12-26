"""tools/win/drive.py for Linux: starts KaniSub on an X server of its own that
nobody sees, without the sound and the bus of the desktop, and uses it as the
keyboard and the mouse do. Needs Xvfb, xdotool, ImageMagick and dbus.

    with App("name", files, language="th", theme="dark") as app:
        app.key("ctrl+h"); app.type("text"); app.shot("find.png")
"""
import itertools
import json
import os
import pathlib
import shutil
import signal
import subprocess
import threading
import time

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "look"
KEYS = {"enter": "Return", "escape": "Escape", "tab": "Tab", "space": "space", "home": "Home", "end": "End", "left": "Left",
        "up": "Up", "right": "Right", "down": "Down", "pageup": "Prior", "pagedown": "Next", "delete": "Delete",
        "backspace": "BackSpace", "insert": "Insert", ",": "comma", ".": "period", "/": "slash", "-": "minus", "=": "equal",
        **{f"f{n}": f"F{n}" for n in range(1, 13)}}
BUTTONS = {"left": "1", "middle": "2", "right": "3", "up": "4", "down": "5"}
displays, taking = itertools.count(90 + os.getpid() % 400), threading.Lock()


class App:
    def __init__(self, name, *files, exe=ROOT / "target/quick/kanisub", size=(1600, 900), first=False, home=None, env=None, bus=True, **settings):
        """`first` starts it without any settings. With `home` it chooses its folders by itself, as for a user with that home.
        `exe` may be a list, of a program that starts it."""
        self.name, self.x, self.p = name, None, None
        data = OUT / f"data-{name}"
        shutil.rmtree(data, ignore_errors=True)
        (data / "run").mkdir(parents=True, mode=0o700)
        kept = {"language": "en", "theme": "light"} | {k: v if isinstance(v, str) else json.dumps(v) for k, v in settings.items()}
        if not first:
            (data / "storage.json").write_text(json.dumps(kept, ensure_ascii=False), "utf-8")
        # Nothing that leads to the desktop of whoever runs this.
        away = ("DISPLAY", "WAYLAND_DISPLAY", "PULSE_SERVER", "DBUS_SESSION_BUS_ADDRESS")
        self.env = {k: v for k, v in os.environ.items() if k not in away} | {
            "KANISUB_DATA": str(data), "KANISUB_AUDIO": "nowhere", "RUST_LOG": "info", "XDG_RUNTIME_DIR": str(data / "run"),
            "KANISUB_FFMPEG": str(ROOT / ".tools/ffmpeg/bin"), "KANISUB_LIBASS": str(ROOT / ".tools/libass/bin"), "GDK_BACKEND": "x11"}
        if home:
            self.env["HOME"] = str(home)
            del self.env["KANISUB_DATA"]
        self.env |= env or {}
        self.data, self.log = data, open(OUT / f"{name}.log", "wb")
        with taking:
            self.start_x(size)
        self.p = subprocess.Popen([*(["dbus-run-session", "--"] if bus else []), *(exe if isinstance(exe, list) else [str(exe)]), *map(str, files)], env=self.env, stdout=self.log,
                                  stderr=subprocess.STDOUT, stdin=subprocess.DEVNULL, start_new_session=True)
        end = time.time() + 30
        while not (found := self.windows("KaniSub$")):
            if time.time() > end or self.p.poll() is not None:
                self.close()
                raise AssertionError("no window: " + str(OUT / f"{name}.log"))
            time.sleep(.05)
        self.h = found[-1]
        self.do("windowmove", self.h, 0, 0, "windowsize", self.h, *size, "windowfocus", self.h)
        time.sleep(1.5)

    def start_x(self, size):
        while True:
            number = next(displays)
            if pathlib.Path(f"/tmp/.X{number}-lock").exists():
                continue
            self.env["DISPLAY"] = f":{number}"
            self.x = subprocess.Popen(["Xvfb", f":{number}", "-screen", "0", "{}x{}x24".format(*size), "-nolisten", "tcp"],
                                      stdout=self.log, stderr=self.log, start_new_session=True)
            for _ in range(100):
                if pathlib.Path(f"/tmp/.X11-unix/X{number}").exists():
                    return
                time.sleep(.05)
            self.x.kill()

    __enter__ = lambda self: self
    __exit__ = lambda self, *_: self.close()

    def do(self, *words, check=True):
        return subprocess.run(["xdotool", *map(str, words)], env=self.env, check=check, capture_output=True, text=True).stdout

    def windows(self, title):
        return self.do("search", "--onlyvisible", "--name", title, check=False).split()

    def key(self, *strokes, wait=.12):
        for stroke in strokes:
            *mods, key = stroke.split("+")
            self.do("key", "+".join([*mods, KEYS.get(key, key)]))
            time.sleep(wait)

    def press(self, tabs):
        """The button so many stops on."""
        self.key(*["tab"] * tabs, "space", wait=.06)

    def type(self, text):
        self.do("type", "--delay", "20", text)
        time.sleep(.1)

    def click(self, x, y, button="left", times=1):
        self.do("mousemove", int(x), int(y), "click", "--repeat", times, "--delay", 60, BUTTONS[button])
        time.sleep(.25)

    def drag(self, *points, mods=(), steps=8, let_go=True, wait=.016):
        """Holds the left button from the first point over the others, as the hand does."""
        for mod in mods:
            self.do("keydown", mod)
        self.do("mousemove", *map(int, points[0]), "mousedown", 1)
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            for n in range(1, steps + 1):
                self.do("mousemove", int(x0 + (x1 - x0) * n / steps), int(y0 + (y1 - y0) * n / steps))
                time.sleep(wait)
        if let_go:
            self.do("mouseup", 1)
        time.sleep(.1)
        for mod in mods:
            self.do("keyup", mod)

    def shot(self, name, wait=.4):
        """Everything on the screen: the window and the popups of the program."""
        time.sleep(wait)
        path = OUT / name
        path.parent.mkdir(parents=True, exist_ok=True)
        subprocess.run(["import", "-window", "root", str(path)], env=self.env, check=True)
        return path

    def text(self):
        return (OUT / f"{self.name}.log").read_text("utf-8", "replace")

    def close(self):
        """Only ever what was started here."""
        for one in (self.p, self.x):
            if one:
                try:
                    os.killpg(one.pid, signal.SIGTERM)
                    one.wait(5)
                except ProcessLookupError:
                    pass
                except subprocess.TimeoutExpired:
                    os.killpg(one.pid, signal.SIGKILL)
                    one.wait()
        self.log.close()
