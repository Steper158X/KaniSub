"""Tries a package of tools/linux/release.sh on a clean system, as a person would:
installs it, opens a script with a video, edits, saves, closes, removes it, and
looks whether the settings are still there.

    sudo python3 tools/linux/try_package.py PACKAGE ROOT VIDEO

ROOT is a folder with the root file system of that system as it is published
(ubuntu-base or the one of Fedora for WSL). The X server and the keyboard come from outside, so
nothing else is installed in it; what the package draws in stays there. An
AppImage is started before and after GTK is there. A portable one is used, moved,
and started where it cannot write. A Flatpak brings its runtime from Flathub. All
are started a second time with the script alone, which names its video. Pictures
go to target/look.
"""
import json
import os
import pathlib
import shutil
import subprocess
import sys
import time

import drive

ID = "io.github.steper158x.KaniSub"
DATA = f".local/share/{ID}"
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
        self.root = pathlib.Path(root).resolve()
        assert (self.root / "etc/os-release").exists(), "no system there"
        self.name = dict(line.split("=", 1) for line in (self.root / "etc/os-release").read_text().splitlines() if "=" in line)["PRETTY_NAME"].strip('"')
        self.apt = (self.root / "usr/bin/apt-get").exists()

    def __enter__(self):
        # Its files are the root of a mount namespace, held by a process that sleeps:
        # in a chroot, Flatpak could not make the sandbox of a program.
        places = ("proc", "sys", "dev", "tmp/.X11-unix")
        for place in (*places, ".outside"):
            (self.root / place).mkdir(parents=True, exist_ok=True)
        enter = "".join(f"mount --rbind /{place} {place}; " for place in places)
        self.holder = subprocess.Popen(["unshare", "--mount", "--propagation", "slave", "sh", "-ec",
                                        f'mount --bind "$1" "$1"; cd "$1"; {enter}pivot_root . .outside; cd /; umount -l /.outside; echo there; exec sleep infinity', "sh", self.root], stdout=subprocess.PIPE)
        assert self.holder.stdout.readline() == b"there\n", "its files cannot be used as a system"
        self.enter = ["nsenter", f"--mount=/proc/{self.holder.pid}/ns/mnt", "--"]
        resolv = self.root / "etc/resolv.conf"
        resolv.unlink(missing_ok=True)
        shutil.copy("/etc/resolv.conf", resolv)
        if self.run("id", "person", check=False).returncode:
            self.run("useradd", "-m", "-u", "1000", "person")
        return self

    def __exit__(self, *_):
        # What is mounted goes with it.
        self.holder.kill()
        self.holder.wait()

    def run(self, *words, check=True):
        said = subprocess.run([*self.enter, *words], env=ENVIRONMENT, capture_output=True, text=True)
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


def written(system):
    """Every file in the home folder that was not put there for the trial, by its folder."""
    home = system.root / "home/person"
    files = [path.relative_to(home) for path in home.rglob("*") if path.is_file() or path.is_symlink()]
    # A Flatpak has a home of its own three folders down.
    return sorted({"/".join(path.parts[:6 if path.parts[1] == "app" else 4 if path.parts[0] == ".local" else 3]) for path in files if path.parts[0].startswith(".") and len(path.parts) > 1})


def start(system, name, program, *files):
    env = ENVIRONMENT | {"HOME": "/home/person", "USER": "person", "XDG_RUNTIME_DIR": "/tmp/run-person", "LANG": "C.UTF-8", "KANISUB_FFMPEG": "", "KANISUB_LIBASS": ""}
    exe = [*system.enter, "chroot", "--userspec=1000:1000", "/", *program]
    return drive.App(name, *files, exe=exe, home="/home/person", env=env, bus=False)


def end(app):
    app.key("ctrl+q")
    for _ in range(80):
        if app.p.poll() is not None:
            break
        time.sleep(.1)
    print("  closed by Ctrl+Q:", app.p.poll() == 0)
    for line in app.text().splitlines():
        if "WARN" in line or "ERROR" in line or "CRITICAL" in line or "panicked" in line:
            print("  said:", line[:300])


def use(system, name, program, video, data=DATA):
    """Opens, edits and saves, and looks what is in the file then and in the folder of the `data`. Then starts it again."""
    home = system.root / "home/person"
    for file, contents in (("ทดลอง.ass", SCRIPT.encode()), ("video.mkv", pathlib.Path(video).read_bytes())):
        (home / file).write_bytes(contents)
        os.chown(home / file, 1000, 1000)
    before = time.time()
    with start(system, name, program, "/home/person/ทดลอง.ass", "/home/person/video.mkv") as app:
        print(f"  the window was there after {time.time() - before - 1.5:.1f} s")
        time.sleep(3)
        app.shot(f"{name}-open.png")
        # The keyboard is in the text of the first line.
        app.key("ctrl+end")
        app.type(" edited")
        app.key("ctrl+s", wait=1)
        # On a busy disk that takes a while, and until then closing asks about it.
        for _ in range(200):
            if " edited" in (home / "ทดลอง.ass").read_text("utf-8-sig"):
                break
            time.sleep(.1)
        time.sleep(.5)
        app.shot(f"{name}-saved.png")
        end(app)
    text = (home / "ทดลอง.ass").read_text("utf-8-sig")
    print("  the edit is in the file:", "เลย edited" in text)
    print("  data:", sorted(p.name for p in (home / data).iterdir()))
    again(system, name, program, data)
    print("  written in the home folder:", written(system))


def again(system, name, program, data):
    """The script names its video, and the recent files are those of before: `ทดลอง.ass` is only put there when it is opened."""
    with start(system, f"{name}-again", program) as app:
        app.shot(f"{name}-again.png", 1)
        end(app)
    kept = json.loads((system.root / "home/person" / data / "storage.json").read_text("utf-8"))
    print("  the next start finds the settings:", "ทดลอง.ass" in kept.get("recent", ""))
    with start(system, f"{name}-linked", program, "/home/person/ทดลอง.ass") as app:
        time.sleep(1)
        app.shot(f"{name}-asked.png")
        app.key("enter")
        time.sleep(3)
        app.shot(f"{name}-linked.png")
        end(app)


def try_portable(system, name, package, video):
    """Used, taken to another folder, and to one that only root may write to."""
    home = system.root / "home/person"
    system.install(*(["libgtk-4-1", "libasound2t64"] if system.apt else ["gtk4", "alsa-lib"]))
    system.run("mkdir", "-p", "/home/person/พกพา 1", "/home/person/ที่อื่น")
    system.run("tar", "xzf", package, "-C", "/home/person/พกพา 1")
    system.run("chown", "-R", "1000:1000", "/home/person")
    top = next((home / "พกพา 1").iterdir()).name
    use(system, name, [f"/home/person/พกพา 1/{top}/KaniSub.sh"], video, f"พกพา 1/{top}/data")
    (home / "พกพา 1" / top).rename(home / "ที่อื่น" / top)
    print("  moved to another folder")
    again(system, f"{name}-moved", [f"/home/person/ที่อื่น/{top}/KaniSub.sh"], f"ที่อื่น/{top}/data")
    print("  where it cannot write")
    system.run("chown", "-R", "root:root", f"/home/person/ที่อื่น/{top}")
    for time_ in ("told", "not-again"):
        with start(system, f"{name}-{time_}", [f"/home/person/ที่อื่น/{top}/KaniSub.sh"]) as app:
            app.shot(f"{name}-{time_}.png", 1)
            app.key("escape")
            end(app)
    places = list((home / f"{DATA}.portable").iterdir())
    kept = json.loads((places[0] / "storage.json").read_text("utf-8"))
    print("  one other place, with the settings from beside the program:", len(places) == 1 and "ทดลอง.ass" in kept.get("recent", ""))
    print("  written in the home folder:", written(system))


def try_flatpak(system, name, package, video):
    system.install("flatpak", *(["dbus"] if system.apt else ["dbus-daemon"]))
    system.run("sh", "-c", "mkdir -p /run/dbus; rm -f /run/dbus/pid; dbus-daemon --system --fork")
    system.run("flatpak", "install", "--system", "-y", "--noninteractive", package)
    print("  installed:", system.run("flatpak", "list", "--columns=ref").stdout.split())
    print("  may reach:", " ".join(system.run("flatpak", "info", "--show-permissions", ID).stdout.split()))
    inside = ["dbus-run-session", "--", "flatpak", "run"]
    keys = system.root / "home/person/.config/aegisub"
    keys.mkdir(parents=True)
    (keys / "hotkey.json").write_text("{}")
    system.run("chown", "-R", "1000:1000", "/home/person")
    use(system, name, [*inside, ID], video, f".var/app/{ID}/data/{ID}")
    look = "cat ~/.config/aegisub/hotkey.json; touch /media/x 2>&1 | head -1; fc-match -f '%{file}\n' 'sans:lang=th'; fc-list | grep -c /run/host/; grep -c : /proc/net/dev"
    said = system.run("chroot", "--userspec=1000:1000", "/", "env", "HOME=/home/person", "XDG_RUNTIME_DIR=/tmp/run-person", *inside, "--command=sh", ID, "-c", look, check=False)
    print("  inside: the hotkeys of Aegisub, /media, the font for Thai, fonts of the system, networks (1 is the computer itself):", said.stdout.split("\n"))
    system.run("flatpak", "uninstall", "--system", "-y", "--noninteractive", ID)
    print("  left after removing it:", system.run("flatpak", "list", "--app").stdout.split())
    system.run("sh", "-c", "kill $(cat /run/dbus/pid)")


def main(package, root, video):
    package = pathlib.Path(package).resolve()
    with System(root) as system:
        print(f"{package.name} on {system.name}")
        kind = "portable" if package.name.endswith(".tar.gz") else package.suffix[1:].lower()
        name = f"try-{kind}-{'ubuntu' if system.apt else 'fedora'}"
        shutil.copy(package, system.root / "tmp" / package.name)
        inside = f"/tmp/{package.name}"
        system.run("install", "-d", "-m700", "-o1000", "-g1000", "/tmp/run-person")
        data = DATA
        if kind == "portable":
            return try_portable(system, name, inside, video)
        if kind == "flatpak":
            try_flatpak(system, name, inside, video)
            data = f".var/app/{ID}/data/{ID}"
        elif kind == "appimage":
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
        kept = system.root / "home/person" / data / "storage.json"
        print("  settings remain:", kept.exists() and bool(json.loads(kept.read_text("utf-8"))))
        (system.root / "tmp" / package.name).unlink()


if __name__ == "__main__":
    main(*sys.argv[1:])
