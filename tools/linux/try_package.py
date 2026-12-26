"""Tries a package of tools/linux/release.sh on a clean system, as a person would:
installs it, opens a script with a video, edits, saves, closes, removes it, and
looks whether the settings are still there.

    sudo python3 tools/linux/try_package.py PACKAGE ROOT VIDEO

ROOT is a folder with the root file system of that system as it is published
(ubuntu-base or the one of Fedora for WSL). The X server and the keyboard come from outside, so
nothing else is installed in it; what the package draws in stays there. An
AppImage is started before and after GTK is there. Pictures go to target/look.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

import drive

ENVIRONMENT = {"PATH": "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin", "HOME": "/root", "LANG": "C.UTF-8", "DEBIAN_FRONTEND": "noninteractive"}
SCRIPT = """[Script Info]
ScriptType: v4.00+
PlayResX: 1280
PlayResY: 720

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Noto Sans,60,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,1,2,20,20,40,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
Dialogue: 0,0:00:00.00,0:00:02.50,Default,,0,0,0,,ที่นี่ไม่มีใครรู้เรื่องน้ำแข็งเลย
Dialogue: 0,0:00:03.00,0:00:05.50,Default,,0,0,0,,Where is everyone?
"""


class System:
    def __init__(self, root):
        self.root, self.mounts = pathlib.Path(root).resolve(), []
        assert (self.root / "etc/os-release").exists(), "no system there"
        self.name = dict(line.split("=", 1) for line in (self.root / "etc/os-release").read_text().splitlines() if "=" in line)["PRETTY_NAME"].strip('"')
        self.apt = (self.root / "usr/bin/apt-get").exists()

    def __enter__(self):
        for place in ("proc", "dev", "tmp/.X11-unix"):
            (self.root / place).mkdir(parents=True, exist_ok=True)
            subprocess.run(["mount", "--rbind", f"/{place}", self.root / place], check=True)
            subprocess.run(["mount", "--make-rslave", self.root / place], check=True)
            self.mounts.append(self.root / place)
        resolv = self.root / "etc/resolv.conf"
        resolv.unlink(missing_ok=True)
        shutil.copy("/etc/resolv.conf", resolv)
        if self.run("id", "person", check=False).returncode:
            self.run("useradd", "-m", "-u", "1000", "person")
        return self

    def __exit__(self, *_):
        for place in reversed(self.mounts):
            subprocess.run(["umount", "-R", "-l", place], check=True)

    def run(self, *words, check=True):
        said = subprocess.run(["chroot", self.root, *words], env=ENVIRONMENT, capture_output=True, text=True)
        if check and said.returncode:
            sys.exit(f"{' '.join(words)}\n{said.stdout[-3000:]}{said.stderr[-3000:]}")
        return said

    def install(self, *what):
        if self.apt:
            self.run("apt-get", "update", "-q")
            self.run("apt-get", "install", "-qy", *what)
        else:
            self.run("dnf", "install", "-qy", *what)

    def remove(self, what):
        self.run(*(["apt-get", "remove", "-qy"] if self.apt else ["dnf", "remove", "-qy"]), what)

    def files(self):
        """What there is of KaniSub outside the home folder."""
        return [str(p.relative_to(self.root)) for top in ("usr", "etc", "opt", "var/lib/dpkg/info") for p in (self.root / top).rglob("*kanisub*")]


def use(system, name, program, video):
    """Opens, edits and saves; gives back what is in the file then."""
    home = system.root / "home/person"
    for file, data in (("ทดลอง.ass", SCRIPT.encode()), ("video.mkv", pathlib.Path(video).read_bytes())):
        (home / file).write_bytes(data)
        os.chown(home / file, 1000, 1000)
    exe = ["chroot", "--userspec=1000:1000", str(system.root), *program]
    env = ENVIRONMENT | {"HOME": "/home/person", "USER": "person", "XDG_RUNTIME_DIR": "/tmp", "LANG": "C.UTF-8", "KANISUB_FFMPEG": "", "KANISUB_LIBASS": ""}
    before = time.time()
    with drive.App(name, "/home/person/ทดลอง.ass", "/home/person/video.mkv", exe=exe, home="/home/person", env=env, bus=False) as app:
        print(f"  the window was there after {time.time() - before - 1.5:.1f} s")
        time.sleep(3)
        app.shot(f"{name}-open.png")
        # The keyboard is in the text of the first line.
        app.key("ctrl+end")
        app.type(" edited")
        app.key("ctrl+s", wait=1)
        app.shot(f"{name}-saved.png")
        app.key("ctrl+q")
        for _ in range(50):
            if app.p.poll() is not None:
                break
            time.sleep(.1)
        print("  closed by Ctrl+Q:", app.p.poll() == 0)
        for line in app.text().splitlines():
            if "WARN" in line or "ERROR" in line or "CRITICAL" in line or "panicked" in line:
                print("  said:", line[:300])
    text = (home / "ทดลอง.ass").read_text("utf-8-sig")
    print("  the edit is in the file:", "เลย edited" in text)
    print("  settings:", sorted(p.name for p in (home / ".local/share/io.github.steper158x.KaniSub").iterdir()), "caches:",
          sorted(p.name for p in (home / ".cache/io.github.steper158x.KaniSub").iterdir()) if (home / ".cache/io.github.steper158x.KaniSub").exists() else None)


def main(package, root, video):
    package = pathlib.Path(package).resolve()
    with System(root) as system:
        print(f"{package.name} on {system.name}")
        name = f"try-{package.suffix[1:].lower()}-{'ubuntu' if system.apt else 'fedora'}"
        shutil.copy(package, system.root / "tmp" / package.name)
        inside = f"/tmp/{package.name}"
        if package.suffix == ".AppImage":
            program = [inside, "--appimage-extract-and-run"]
            needs = ["libgtk-4-1", "libasound2t64"] if system.apt else ["gtk4", "alsa-lib"]
            has = system.run("ldconfig", "-p").stdout.count("libgtk-4.so.1")
            if not has:
                said = system.run("chroot", "--userspec=1000:1000", "/", *program, check=False)
                print("  without GTK it ends with", said.returncode, "and says:", said.stderr.strip().splitlines()[:1])
            system.install(*needs, "fuse3")
            use(system, name, program, video)
            if pathlib.Path("/dev/fuse").exists():
                use(system, name + "-fuse", [inside], video)
        else:
            system.install(inside)
            # The desktop file, icons and kinds of files, as the system sees them.
            print("  installed:", len(system.files()), "places; starts as", system.run("sh", "-c", "command -v kanisub").stdout.strip())
            use(system, name, ["kanisub"], video)
            system.remove("kanisub")
            print("  left after removing it:", system.files())
        kept = system.root / "home/person/.local/share/io.github.steper158x.KaniSub/storage.json"
        print("  settings remain:", kept.exists() and bool(json.loads(kept.read_text("utf-8"))))
        (system.root / "tmp" / package.name).unlink()


if __name__ == "__main__":
    main(*sys.argv[1:])
