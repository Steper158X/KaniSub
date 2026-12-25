"""Runs a program on a Windows desktop of its own, where nobody sees its
windows and they can take neither the keyboard nor the pointer from anyone."""
import pathlib
import subprocess
import time

import psutil
import win32con
import win32event
import win32gui
import win32process
import win32service

import measure_aegisub

desktop = None


def enter(name="kanisub-check"):
    """Has to come before this thread makes any window."""
    global desktop
    desktop = win32service.CreateDesktop(name, 0, win32con.MAXIMUM_ALLOWED, None)
    desktop.SetThreadDesktop()


class App(measure_aegisub.App):
    """Aegisub there."""

    def __init__(self, exe, *files):
        start = win32process.STARTUPINFO()
        start.lpDesktop = "kanisub-check"
        self.t0 = time.perf_counter()
        line = subprocess.list2cmdline([str(exe), *map(str, files)])
        folder = str(pathlib.Path(exe).parent)
        self.handle, _, pid, _ = win32process.CreateProcess(None, line, None, None, False, 0, None, folder, start)
        self.p, self.ps, self.h = psutil.Process(pid), psutil.Process(pid), None
        while not self.h:
            if time.perf_counter() - self.t0 > 15:
                said = [measure_aegisub.text_of(c) for w in self.windows() for c in [w, *self.child("Static", parent=w)]]
                self.close()
                raise TimeoutError(said)
            self.h = next((w for w in self.windows() if win32gui.GetMenu(w)), None)
            time.sleep(.01)
        measure_aegisub.send(self.h, 0)

    def windows(self):
        out = []

        def look(window, _):
            if win32gui.IsWindowVisible(window) and win32process.GetWindowThreadProcessId(window)[1] == self.p.pid:
                out.append(window)
            return True
        try:
            win32gui.EnumWindows(look, None)  # those of this thread's desktop
        except win32gui.error:
            pass  # there are none yet
        return out

    def close(self):
        self.p.kill()  # only ever the one started here
        win32event.WaitForSingleObject(self.handle, 10_000)
