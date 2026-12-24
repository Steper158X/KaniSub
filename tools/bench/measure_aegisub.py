#!/usr/bin/env python3
"""Measure an Aegisub build on Windows without touching the user's own setup.

    python tools/bench/measure_aegisub.py <private_copy>/aegisub.exe <start|cold|subs N|audio|video> [repeats]

Point it at a private copy of the install folder that contains a config.json:
Aegisub then runs in portable mode and never reads or writes %APPDATA%.
Requires pywin32, psutil and Pillow (video only), plus the files from gen_samples.py.

Method: each action is delivered with SendMessage, which returns only when
Aegisub's UI thread has finished handling it, followed by a forced synchronous
repaint of the whole window. A figure is therefore handler time plus redraw. It
leaves out keyboard hardware, compositor and monitor latency.
"""
import ctypes as C
import ctypes.wintypes as W
import json
import pathlib
import shutil
import statistics as st
import subprocess
import sys
import time

import psutil
import win32con as wc
import win32gui
import win32gui_struct
import win32process

C.windll.shcore.SetProcessDpiAwareness(2)
u = C.windll.user32
u.SendMessageTimeoutW.argtypes = [W.HWND, W.UINT, C.c_size_t, C.c_ssize_t, W.UINT, W.UINT, C.c_void_p]
HERE = pathlib.Path(__file__).parent
SAMPLES, WORK = HERE / "samples", HERE / "results" / "work"
VK_NEXT, VK_HOME, VK_DOWN = 0x22, 0x24, 0x28
EXT = 1 | 1 << 24  # repeat count 1 + extended key; without it wx sees numpad keys


def send(h, msg, wp=0, lp=0, timeout=90_000):
    t = time.perf_counter()
    if not u.SendMessageTimeoutW(h, msg, wp, lp, 0, timeout, None):
        raise TimeoutError(f"message {msg:#x} not handled")
    return (time.perf_counter() - t) * 1000


def redraw(h):
    t = time.perf_counter()
    u.RedrawWindow(W.HWND(h), None, None, 0x0100 | 0x0080)  # UPDATENOW | ALLCHILDREN: only what the app invalidated
    send(h, 0)
    return (time.perf_counter() - t) * 1000


def summary(xs):
    xs = sorted(xs)
    return dict(n=len(xs), median=round(st.median(xs), 2), min=round(xs[0], 2), max=round(xs[-1], 2),
                p95=round(xs[min(len(xs) - 1, int(len(xs) * .95))], 2), sd=round(st.pstdev(xs), 2))


class App:
    def __init__(self, exe, *files):
        self.t0 = time.perf_counter()
        self.p = subprocess.Popen([exe, *map(str, files)])
        self.ps, self.h = psutil.Process(self.p.pid), None
        while not self.h:
            if time.perf_counter() - self.t0 > 60:
                raise TimeoutError("no main window")
            self.h = next((w for w in self.windows() if win32gui.GetMenu(w)), None)
            time.sleep(.001)
        self.visible_ms = (time.perf_counter() - self.t0) * 1000
        send(self.h, 0)
        self.usable_ms = (time.perf_counter() - self.t0) * 1000

    def windows(self):
        out = []

        def cb(h, _):
            if win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] == self.p.pid:
                out.append(h)
            return True
        win32gui.EnumWindows(cb, None)
        return out

    def dialogs(self):
        return [w for w in self.windows() if w != self.h]

    def child(self, cls, pick=lambda c: True, parent=None):
        out = []
        win32gui.EnumChildWindows(parent or self.h, lambda c, _: out.append(c) or True, None)
        return [c for c in out if win32gui.GetClassName(c) == cls and pick(c)]

    def menu_id(self, *path):
        hm, wid = win32gui.GetMenu(self.h), None
        for i, want in enumerate(path):
            for n in range(win32gui.GetMenuItemCount(hm)):
                buf, _keep = win32gui_struct.EmptyMENUITEMINFO()
                win32gui.GetMenuItemInfo(hm, n, True, buf)
                x = win32gui_struct.UnpackMENUITEMINFO(buf)
                if want.lower() in (x.text or "").replace("&", "").lower():
                    if i == len(path) - 1:
                        return x.wID
                    hm = x.hSubMenu
                    send(self.h, wc.WM_INITMENUPOPUP, hm, n)  # rebuild the dynamic items
                    break
            else:
                raise KeyError(path)

    def command(self, *path):
        wid = self.menu_id(*path)
        return send(self.h, wc.WM_COMMAND, wid)

    def grid(self):
        return win32gui.GetParent(self.child("ScrollBar", win32gui.IsWindowVisible)[0])

    def mem(self):
        m = self.ps.memory_info()
        return dict(working_set_mb=round(m.rss / 2**20, 1), private_mb=round(m.private / 2**20, 1))

    def wait_quiet(self, limit=80):
        """Seconds until the process used under 3 % of a core for 1 s."""
        t0 = last = time.perf_counter()
        cpu = sum(self.ps.cpu_times()[:2])
        while time.perf_counter() - t0 < limit:
            time.sleep(.1)
            now = sum(self.ps.cpu_times()[:2])
            if now - cpu > .003:
                cpu, last = now, time.perf_counter()
            elif time.perf_counter() - last > 1:
                return last - t0
        return None

    def close(self):
        self.p.kill()  # only ever the instance started here; nothing is left to save
        self.p.wait()


def evict(folder):
    """Drop cached pages of every app file (opening unbuffered purges them)."""
    k = C.windll.kernel32
    k.CreateFileW.restype = W.HANDLE
    for f in pathlib.Path(folder).rglob("*"):
        if f.is_file():
            h = k.CreateFileW(str(f), 0x80000000, 3, None, 3, 0x20000000, None)
            if h not in (None, W.HANDLE(-1).value):
                k.CloseHandle(W.HANDLE(h))


def bench_start(exe, reps, cold=False):
    vis, use, mem = [], [], None
    for i in range(reps + (0 if cold else 1)):
        if cold:
            evict(pathlib.Path(exe).parent)
            time.sleep(.5)
        a = App(exe)
        if cold or i:  # the first warm run only fills the cache
            vis.append(a.visible_ms)
            use.append(a.usable_ms)
        a.wait_quiet(5)
        mem = a.mem()
        a.close()
        time.sleep(.3)
    return dict(window_visible_ms=summary(vis), usable_ms=summary(use), memory=mem)


def bench_subs(exe, n, reps):
    WORK.mkdir(parents=True, exist_ok=True)
    work = WORK / f"work_{n}.ass"
    shutil.copy(SAMPLES / f"lines_{n}.ass", work)
    a = App(exe, work)
    r = {"file_bytes": work.stat().st_size}
    try:
        win32gui.SetWindowPos(a.h, 0, 40, 20, 1600, 1000, wc.SWP_NOZORDER | wc.SWP_NOACTIVATE)
        a.wait_quiet(20)
        opens = []
        for _ in range(reps):
            a.command("File", "New Subtitles")
            redraw(a.h)
            t = a.command("File", "Recent", work.name)
            opens.append(t + redraw(a.h))
        assert work.name in win32gui.GetWindowText(a.h)
        r["open_ms"] = summary(opens)
        a.wait_quiet(10)
        r["memory_after_open"] = a.mem()

        grid, bar = a.grid(), a.child("ScrollBar", win32gui.IsWindowVisible)[0]
        r["scroll_page_ms"] = summary([send(grid, wc.WM_VSCROLL, wc.SB_PAGEDOWN, bar) + redraw(a.h) for _ in range(150)])
        send(grid, wc.WM_KEYDOWN, VK_HOME, EXT)
        redraw(a.h)
        first = text_of(edits_of(a)[0])
        r["next_line_ms"] = summary([send(grid, wc.WM_KEYDOWN, VK_DOWN, EXT) + redraw(a.h) for _ in range(60)])
        assert text_of(edits_of(a)[0]) != first, "the active line did not move"

        edit = a.child("Scintilla")[0]
        keys = [send(edit, wc.WM_CHAR, ord("abcde "[i % 6]), 1) + redraw(a.h) for i in range(61)]
        r["type_first_key_ms"] = round(keys[0], 2)
        r["type_next_keys_ms"] = summary(keys[1:])
        assert win32gui.GetWindowText(a.h).startswith("*"), "typing did not reach the document"

        r["undo_ms"] = summary(_undo_redo(a, reps))

        shifts, saves = [], []
        for _ in range(reps):
            shifts.append(_shift(a) + redraw(a.h))
            saves.append(a.command("File", "Save Subtitles"))
            r["first_event_after_shift"] = _first_start(work)
            assert not win32gui.GetWindowText(a.h).startswith("*"), "save did not finish"
        r["shift_all_ms"], r["save_ms"] = summary(shifts), summary(saves)
        r["undo_shift_ms"] = summary(_undo_redo(a, reps))
        a.wait_quiet(10)
        r["memory_after_edits"] = a.mem()
    finally:
        a.close()
    return r


def text_of(h):
    buf = C.create_unicode_buffer(256)  # GetWindowText cannot read another process's edit controls
    u.SendMessageW(W.HWND(h), wc.WM_GETTEXT, 256, buf)
    return buf.value


def edits_of(a):
    """The start-time field first: it changes with the active line."""
    times = [c for c in a.child("Edit", win32gui.IsWindowVisible) if text_of(c).count(":") == 2]
    return sorted(times, key=lambda c: win32gui.GetWindowRect(c)[0])


def _undo_redo(a, reps):
    out = []
    for _ in range(reps):
        out.append(a.command("Edit", "Undo") + redraw(a.h))
        a.command("Edit", "Redo")
    return out


def _first_start(path):
    with open(path, encoding="utf-8-sig") as f:
        return next(line for line in f if line.startswith(("Dialogue:", "Comment:"))).split(",")[1]


def _shift(a):
    u.PostMessageW(W.HWND(a.h), wc.WM_COMMAND, a.menu_id("Timing", "Shift Times"), 0)
    t = time.perf_counter()
    while not a.dialogs():
        if time.perf_counter() - t > 10:
            raise TimeoutError("no shift dialog")
        time.sleep(.01)
    d = a.dialogs()[0]
    time.sleep(.2)
    label = lambda want: (lambda c: win32gui.GetWindowText(c).replace("&", "") == want)
    for want in ("Time: ", "Forward", "All rows"):
        send(a.child("Button", label(want), d)[0], wc.BM_CLICK)
    edit = sorted(a.child("Edit", parent=d), key=lambda c: win32gui.GetWindowRect(c)[1])[0]
    send(edit, wc.WM_KEYDOWN, VK_HOME, EXT)
    for ch in "00001":  # 0:00:01.00
        send(edit, wc.WM_CHAR, ord(ch), 1)
    ok = a.child("Button", label("OK"), d)[0]
    return send(d, wc.WM_COMMAND, win32gui.GetDlgCtrlID(ok), ok)


def _open_recent(a, menu, name):
    """Open a recent file; a progress dialog may pump messages meanwhile."""
    return a.command(menu, "Recent", name)


def bench_audio(exe, reps):
    name, r = "audio_2h_48k_stereo.flac", {}
    r["file_bytes"] = (SAMPLES / name).stat().st_size
    ui, done = [], []
    for i in range(reps + 1):
        if i == 0:
            shutil.rmtree(pathlib.Path(exe).parent / "ffms2cache", ignore_errors=True)
        a = App(exe)
        try:
            win32gui.SetWindowPos(a.h, 0, 40, 20, 1600, 1000, wc.SWP_NOZORDER | wc.SWP_NOACTIVATE)
            a.close()
            t = time.perf_counter()
            a = App(exe, SAMPLES / name)
            while not a.child("msctls_trackbar32", win32gui.IsWindowVisible):
                if time.perf_counter() - t > 90:
                    raise TimeoutError("audio never shown")
                time.sleep(.02)
            shown = time.perf_counter() - t
            quiet = a.wait_quiet(60)
            total = None if quiet is None else shown + quiet
            if i == 0:
                r["first_open_no_index"] = dict(display_shown_s=round(shown, 2), fully_decoded_s=total and round(total, 2))
            else:
                ui.append(shown)
                done.append(total or float("nan"))
            if i == reps:
                r["memory"] = a.mem()
                win32gui.SetWindowPos(a.h, 0, 40, 20, 1600, 1000, wc.SWP_NOZORDER | wc.SWP_NOACTIVATE)
                a.wait_quiet(5)
                wave, spec = [], []
                for _ in range(10):
                    wave.append(a.command("Audio", "Waveform Display") + redraw(a.h))
                    spec.append(a.command("Audio", "Spectrum Display") + redraw(a.h))
                r["switch_to_waveform_ms"], r["switch_to_spectrum_ms"] = summary(wave), summary(spec)
        finally:
            a.close()
    r["reopen_display_shown_s"], r["reopen_fully_decoded_s"] = summary(ui), summary(done)
    return r


def bench_video(exe, reps):
    name, r = "video_20min_1080p.mkv", {}
    r["file_bytes"] = (SAMPLES / name).stat().st_size
    subs = SAMPLES / "lines_1000.ass"
    canvas_of = lambda a: a.child("wxGLCanvas", win32gui.IsWindowVisible)
    opens = []
    for i in range(3):
        if i == 0:
            shutil.rmtree(pathlib.Path(exe).parent / "ffms2cache", ignore_errors=True)
        t = time.perf_counter()
        a = App(exe, subs, SAMPLES / name)
        while not canvas_of(a):
            if time.perf_counter() - t > 60:
                raise TimeoutError([win32gui.GetWindowText(w) for w in a.windows()])
            time.sleep(.02)
        opens.append(round(time.perf_counter() - t, 2))
        if i < 2:
            a.wait_quiet(20)
            a.close()
    try:
        r["open_no_index_s"], r["open_indexed_s"] = opens[0], opens[1:]
        a.wait_quiet(30)
        r["memory"] = a.mem()
        canvas, grid = canvas_of(a)[0], a.grid()
        far, near = [], []
        for i in range(reps):
            before = grab(canvas)
            t = time.perf_counter()
            send(grid, wc.WM_KEYDOWN, VK_NEXT if i % 2 == 0 else VK_DOWN, EXT)
            while grab(canvas) == before:
                if time.perf_counter() - t > 5:
                    break
            (far if i % 2 == 0 else near).append((time.perf_counter() - t) * 1000)
        r["seek_far_ms"], r["seek_2_4s_ms"] = summary(far), summary(near)
        t = time.perf_counter()
        for _ in range(20):
            grab(canvas)
        r["capture_poll_ms"] = round((time.perf_counter() - t) * 50, 2)
    finally:
        a.close()
    return r


def grab(h, w=200, hh=120):
    """Pixels of the middle of a window, rendered by the window itself."""
    g = C.windll.gdi32
    l, t, r, b = win32gui.GetClientRect(h)
    dc = win32gui.GetDC(0)
    mdc = g.CreateCompatibleDC(dc)
    bm = g.CreateCompatibleBitmap(dc, r, b)
    old = g.SelectObject(mdc, bm)
    u.PrintWindow(W.HWND(h), mdc, 3)  # PW_CLIENTONLY | PW_RENDERFULLCONTENT
    g.SelectObject(mdc, old)

    class BMI(C.Structure):
        _fields_ = [("s", W.DWORD), ("w", W.LONG), ("h", W.LONG), ("p", W.WORD), ("bits", W.WORD), ("rest", W.DWORD * 6)]
    bmi = BMI(40, r, -b, 1, 32)
    buf = C.create_string_buffer(r * b * 4)
    g.GetDIBits(mdc, bm, 0, b, buf, C.byref(bmi), 0)
    g.DeleteObject(bm)
    g.DeleteDC(mdc)
    win32gui.ReleaseDC(0, dc)
    # Skip the bottom quarter, where the subtitles change before the picture does.
    return buf.raw[: r * (b // 2) * 4]


def main():
    exe, what = sys.argv[1], sys.argv[2]
    if not (pathlib.Path(exe).parent / "config.json").exists():
        sys.exit("refusing to run: no config.json next to the exe, so this is not a private portable copy")
    waited = time.perf_counter()
    while (load := psutil.cpu_percent(2)) > 12 and time.perf_counter() - waited < 40:
        pass
    psutil.cpu_percent()
    if what in ("start", "cold"):
        r = bench_start(exe, int(sys.argv[3]) if len(sys.argv) > 3 else 10, what == "cold")
    elif what == "subs":
        r = bench_subs(exe, int(sys.argv[3]), int(sys.argv[4]) if len(sys.argv) > 4 else 5)
        what += sys.argv[3]
    else:
        r = {"audio": bench_audio, "video": bench_video}[what](exe, int(sys.argv[3]) if len(sys.argv) > 3 else 3)
    r["cpu_load_percent"] = dict(before=load, during_including_aegisub=psutil.cpu_percent())
    out = HERE / "results" / f"aegisub_{what}.json"
    out.parent.mkdir(exist_ok=True)
    out.write_text(json.dumps(r, indent=1))
    print(json.dumps(r, indent=1))


if __name__ == "__main__":
    main()
