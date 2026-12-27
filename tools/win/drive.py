"""Starts KaniSub on a desktop of its own that is never shown, and uses it as the
keyboard and the mouse do, for screenshots and checks. It only ever touches the
program it started.

    with App("name", files, language="th", theme="dark") as app:
        app.key("ctrl+h"); app.type("text"); app.shot("find.png")
"""
import contextlib
import ctypes
import json
import msvcrt
import os
import pathlib
import shutil
import subprocess
import threading
import time
from ctypes import wintypes

import win32api
import win32con
import win32event
import win32gui
import win32process
import win32service
import win32ui
from PIL import Image

ROOT = pathlib.Path(__file__).resolve().parents[2]
OUT = ROOT / "target" / "look"
user32 = ctypes.windll.user32
user32.SetProcessDpiAwarenessContext(ctypes.c_void_p(-4))
KEYS = {"enter": 0x0D, "escape": 0x1B, "tab": 0x09, "space": 0x20, "home": 0x24, "end": 0x23, "left": 0x25, "up": 0x26,
        "right": 0x27, "down": 0x28, "pageup": 0x21, "pagedown": 0x22, "delete": 0x2E, "backspace": 0x08, "insert": 0x2D,
        **{f"f{n}": 0x6F + n for n in range(1, 13)}}
DESKTOP = "kanisub-drive"
desktops = threading.local()


def enter():
    """Each thread sees and reaches only the windows of its desktop."""
    if not hasattr(desktops, "own"):
        desktops.own = win32service.CreateDesktop(DESKTOP, 0, win32con.MAXIMUM_ALLOWED, None)
        desktops.own.SetThreadDesktop()


class Hidden:
    """A program there, with what `subprocess.Popen` offers of it. That one knows no desktops."""

    def __init__(self, line, env, log, folder=None):
        start, out = win32process.STARTUPINFO(), msvcrt.get_osfhandle(log.fileno())
        os.set_handle_inheritable(out, True)
        start.lpDesktop, start.dwFlags = DESKTOP, win32con.STARTF_USESTDHANDLES
        start.hStdInput, start.hStdOutput, start.hStdError = 0, out, out
        self.handle, _, self.pid, _ = win32process.CreateProcess(
            None, subprocess.list2cmdline(line), None, None, True, win32con.CREATE_UNICODE_ENVIRONMENT, env, folder, start)

    def poll(self):
        code = win32process.GetExitCodeProcess(self.handle)
        return None if code == win32con.STILL_ACTIVE else code

    def kill(self):
        if self.poll() is None:
            win32process.TerminateProcess(self.handle, 1)

    def wait(self):
        win32event.WaitForSingleObject(self.handle, 10_000)


class App:
    def __init__(self, name, *files, exe=ROOT / "target/quick/kanisub.exe", size=(1600, 900), bare=False, first=False, appdata=None, **settings):
        """`bare` starts it in its own folder with nothing in the environment but Windows, `first` without any settings.
        With `appdata` it chooses its folder by itself, as for a user with that %APPDATA%, and finds what is there."""
        enter()
        data = OUT / f"data-{name}"
        shutil.rmtree(data, ignore_errors=True)
        data.mkdir(parents=True)
        kept = {"language": "en", "theme": "light"} | {k: v if isinstance(v, str) else json.dumps(v) for k, v in settings.items()}
        if not first:
            (data / "storage.json").write_text(json.dumps(kept, ensure_ascii=False), "utf-8")
        env = dict(os.environ) | {"KANISUB_DATA": str(data), "KANISUB_BACKGROUND": "1", "KANISUB_AUDIO": "nowhere", "RUST_LOG": "info",
                            "KANISUB_FFMPEG": str(ROOT / ".tools/ffmpeg/bin"), "KANISUB_LIBASS": str(ROOT / ".tools/libass/bin")}
        if bare:
            windows = os.environ["SystemRoot"]
            env = {"SystemRoot": windows, "windir": windows, "SystemDrive": windows[:2], "PATH": f"{windows}\\system32;{windows}",
                   **{name: str(data) for name in ("APPDATA", "LOCALAPPDATA", "USERPROFILE", "TEMP", "TMP")},
                   **{name: env[name] for name in ("KANISUB_DATA", "KANISUB_BACKGROUND", "KANISUB_AUDIO", "RUST_LOG")}}
        if appdata:
            env["APPDATA"] = str(appdata)
            del env["KANISUB_DATA"]
        self.shares_with = None
        self.data, self.log = data, open(OUT / f"{name}.log", "wb")
        self.p = Hidden([str(exe), *map(str, files)], env, self.log, str(pathlib.Path(exe).parent) if bare else None)
        end = time.time() + 20
        # Windows can lay one of its own for the input language over a program.
        while not (found := [h for h in self.windows() if win32gui.GetWindowText(h).endswith("KaniSub")]):
            if time.time() > end or self.p.poll() is not None:
                self.close()
                raise AssertionError("no window")
            time.sleep(.05)
        self.h = max(found, key=lambda h: self.area(h))
        win32gui.SetWindowPos(self.h, win32con.HWND_BOTTOM, 30, 30, *size, win32con.SWP_NOACTIVATE)
        time.sleep(1.2)

    __enter__ = lambda self: self
    __exit__ = lambda self, *_: self.close()

    def area(self, h):
        l, t, r, b = win32gui.GetWindowRect(h)
        return (r - l) * (b - t)

    def windows(self):
        out = []

        def look(h, _):
            if win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] == self.p.pid and self.area(h) > 1:
                out.append(h)
            return True
        # It is an error to ask a desktop without any window.
        with contextlib.suppress(win32gui.error):
            win32gui.EnumWindows(look, None)
        return out

    def hold(self, mods, down):
        """What the window takes as held from now on: `mods`, or nothing. For its thread only, which shares its state
        with this one. They never part: whoever is let go gets what is held on the real keyboard just then, and Escape
        with somebody's Shift closes nothing."""
        me, its = win32api.GetCurrentThreadId(), win32process.GetWindowThreadProcessId(self.h)[0]
        if self.shares_with != me:
            user32.AttachThreadInput(me, its, True)
            self.shares_with = me
        state = (ctypes.c_ubyte * 256)()
        user32.GetKeyboardState(state)
        for mod, keys in {"shift": (0x10, 0xA0, 0xA1), "ctrl": (0x11, 0xA2, 0xA3), "alt": (0x12, 0xA4, 0xA5)}.items():
            for vk in keys:
                state[vk] = 0x80 if down and mod in mods and vk != keys[2] else 0
        user32.SetKeyboardState(state)

    def key(self, *strokes, wait=.12):
        for stroke in strokes:
            *mods, key = stroke.split("+")
            vk = KEYS.get(key) or ord(key.upper())
            self.hold(mods, True)
            scan = user32.MapVirtualKeyW(vk, 0) << 16 | ((1 << 24) if 0x21 <= vk <= 0x2E else 0)
            down, up = (0x104, 0x105) if "alt" in mods else (0x100, 0x101)
            context = 1 << 29 if "alt" in mods else 0
            # Windows makes a character of a key with Alt, and sounds an alert, aloud, when no program takes it, also
            # for a window never shown. It makes none of a key that says it comes up; a program does not look at that.
            mute = 1 << 31 if "alt" in mods else 0
            win32gui.PostMessage(self.h, down, vk, ctypes.c_long(mute | 1 | scan | context).value)
            win32gui.PostMessage(self.h, up, vk, ctypes.c_long(0xC0000001 | scan | context).value)
            time.sleep(wait)
            self.hold(mods, False)

    def press(self, tabs):
        """The button so many stops on."""
        self.key(*["tab"] * tabs, "space", wait=.06)

    def type(self, text):
        for c in text:
            win32gui.PostMessage(self.h, win32con.WM_CHAR, ord(c), 1)
            time.sleep(.02)
        time.sleep(.1)

    def click(self, x, y, button="left", times=1):
        down, up, held = {"left": (0x201, 0x202, 1), "right": (0x204, 0x205, 2)}[button]
        at = y << 16 | x
        self.hold((), False)
        win32gui.PostMessage(self.h, 0x200, 0, at)
        for _ in range(times):
            win32gui.PostMessage(self.h, down, held, at)
            win32gui.PostMessage(self.h, up, 0, at)
        time.sleep(.25)

    def mouse(self, message, x, y, held=0):
        win32gui.PostMessage(self.h, message, held, (int(y) & 0xFFFF) << 16 | int(x) & 0xFFFF)

    def drag(self, *points, mods=(), steps=8, let_go=True, wait=.016):
        """Holds the left button from the first point over the others, as the hand does."""
        self.hold(mods, True)
        self.mouse(0x200, *points[0])
        self.mouse(0x201, *points[0], 1)
        time.sleep(wait)
        for (x0, y0), (x1, y1) in zip(points, points[1:]):
            for n in range(1, steps + 1):
                self.mouse(0x200, x0 + (x1 - x0) * n / steps, y0 + (y1 - y0) * n / steps, 1)
                time.sleep(wait)
        if let_go:
            self.mouse(0x202, *points[-1])
        time.sleep(.1)
        self.hold(mods, False)

    def picture(self, h):
        l, t, r, b = win32gui.GetWindowRect(h)
        dc = win32gui.GetWindowDC(h)
        source = win32ui.CreateDCFromHandle(dc)
        memory, bitmap = source.CreateCompatibleDC(), win32ui.CreateBitmap()
        bitmap.CreateCompatibleBitmap(source, r - l, b - t)
        memory.SelectObject(bitmap)
        user32.PrintWindow(h, memory.GetSafeHdc(), 2)
        image = Image.frombuffer("RGB", (r - l, b - t), bitmap.GetBitmapBits(True), "raw", "BGRX", 0, 1)
        win32gui.DeleteObject(bitmap.GetHandle())
        memory.DeleteDC(), source.DeleteDC(), win32gui.ReleaseDC(h, dc)
        f = wintypes.RECT()
        ctypes.windll.dwmapi.DwmGetWindowAttribute(wintypes.HWND(h), 9, ctypes.byref(f), 16)
        return image.crop((f.left - l, f.top - t, f.right - l, f.bottom - t)), (f.left, f.top)

    def shot(self, name, wait=.4):
        """The window, and over it the popups of the program."""
        time.sleep(wait)
        whole, at = self.picture(self.h)
        for popup in reversed([h for h in self.windows() if h != self.h]):
            image, place = self.picture(popup)
            mask = image.convert("L").point(lambda v: 255 if v else 0)
            whole.paste(image, (place[0] - at[0], place[1] - at[1]), mask)
        path = OUT / name
        path.parent.mkdir(parents=True, exist_ok=True)
        whole.save(path)
        return path

    def close(self):
        self.p.kill()  # only ever the one started here
        self.p.wait()
        self.log.close()
