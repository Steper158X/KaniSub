"""Builds KaniSub's web page with the changed nsh-base (vendor/README.md).

    python tools/web.py [--nsh PATH] [--out DIR]

`nsh package` refuses an app that patches one of nsh's crates, so it is given
a copy of the sources that does not, in .nsh/web, and Cargo takes the patch
from a configuration file beside that copy.

The icons are put in here too: nsh would scale one picture to all sizes, and
knows neither an SVG for the tab nor a maskable one.
"""

import argparse
import gzip
import hashlib
import json
import os
import pathlib
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
LOGO = ROOT / "crates/kanisub-ui/assets/logo"
COPY = ROOT / ".nsh" / "web"
PATCH = '[patch.crates-io]\nnsh-base = { path = "vendor/nsh-base" }\n'
# nsh-base 0.11.0 as published: what Cargo.lock says without the patch.
PUBLISHED = """name = "nsh-base"
version = "0.11.0"
source = "registry+https://github.com/rust-lang/crates.io-index"
checksum = "18e38a6f4836e9b9fce877570f4fa155694b3a4881c60e9cf5f4fc4ca929cde3"
"""
PATCHED = 'name = "nsh-base"\nversion = "0.11.0"\n'


def without(text, old, new, name):
    if text.count(old) != 1:
        sys.exit(f"{name} does not hold what this script expects: {old!r}")
    return text.replace(old, new)


def sources():
    """The files of the workspace: tracked or new, not ignored."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "--cached", "--others", "--exclude-standard",
         "Cargo.toml", "Cargo.lock", "rust-toolchain.toml", "crates", "vendor"],
        cwd=ROOT, check=True, capture_output=True).stdout
    names = {name for name in listed.decode().split("\0") if name}
    return {name: ROOT / name for name in names if (ROOT / name).is_file()}


def write(path, data):
    """Leaves a file alone that is the same, so Cargo builds only what changed."""
    if path.is_file() and path.read_bytes() == data:
        return
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)


def copy():
    files = {name: path.read_bytes() for name, path in sources().items()}
    text = lambda name: files[name].decode().replace("\r\n", "\n")
    files["Cargo.toml"] = without(text("Cargo.toml"), PATCH, "", "Cargo.toml").encode()
    files["Cargo.lock"] = without(text("Cargo.lock"), PATCHED, PUBLISHED, "Cargo.lock").encode()
    files[".cargo/config.toml"] = PATCH.encode()
    for name, data in files.items():
        write(COPY / name, data)
    # What was deleted here goes there too; nsh's own .nsh folders stay.
    for top in ("crates", "vendor"):
        for folder, folders, names in os.walk(COPY / top):
            folders[:] = [f for f in folders if f not in (".nsh", "target")]
            for name in names:
                path = pathlib.Path(folder, name)
                if path.relative_to(COPY).as_posix() not in files:
                    path.unlink()


def again(path, text):
    """Writes a file of the page anew, and the packed copies a server may send instead of it."""
    path.write_bytes(text.encode())
    # Python has no Brotli; a server without that copy sends the other.
    path.with_name(path.name + ".br").unlink(missing_ok=True)
    packed = path.with_name(path.name + ".gz")
    if packed.exists():
        packed.write_bytes(gzip.compress(text.encode(), mtime=0))


def icons(page):
    """All by relative paths: the page may be in any folder of a site."""
    (page / "icons").mkdir()

    def add(name):
        data = (LOGO / name).read_bytes()
        stem, kind = name.rsplit(".", 1)
        # As nsh names its files, so a changed one is never taken from a cache.
        to = f"icons/{stem}.{hashlib.sha256(data).hexdigest()[:10]}.{kind}"
        (page / to).write_bytes(data)
        return to

    html, manifest = page / "index.html", page / "manifest.webmanifest"
    before = '<link rel="manifest" '
    # A tab draws the SVG at 16 pixels: the plain K, as in the .ico.
    links = (f'<link rel="icon" type="image/png" sizes="32x32" href="{add("32.png")}">\n'
             f'<link rel="icon" type="image/svg+xml" sizes="any" href="{add("kanisub-small.svg")}">\n')
    again(html, without(html.read_text("utf-8"), before, links + before, html.name))
    whole = json.loads(manifest.read_text("utf-8"))
    whole["icons"] = [{"src": add(name), "sizes": size, "type": "image/png", "purpose": purpose} for name, size, purpose in (
        ("192.png", "192x192", "any"), ("512.png", "512x512", "any"), ("maskable-512.png", "512x512", "maskable"))]
    again(manifest, json.dumps(whole, indent=2, ensure_ascii=False))


def surroundings():
    """What the build is given: no path of this computer goes into the page, and
    clang is found where Windows has it but does not say so."""
    env = dict(os.environ)
    crates = env.get("CARGO_HOME") or pathlib.Path.home() / ".cargo"
    flags = [f"--remap-path-prefix={crates}=cargo", f"--remap-path-prefix={COPY}=KaniSub"]
    given = env.get("CARGO_ENCODED_RUSTFLAGS")
    env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(([given] if given else []) + flags)
    llvm = pathlib.Path(env.get("ProgramFiles", "")) / "LLVM" / "bin"
    for name, program in (("CC", "clang"), ("AR", "llvm-ar")):
        name += "_wasm32_unknown_unknown"
        found = shutil.which(program) or shutil.which(program, path=str(llvm))
        if name not in env and found:
            env[name] = found
    return env


def workspace():
    """Where nsh has Cargo build the page."""
    locks = sorted((COPY / "crates" / "kanisub-ui" / ".nsh").glob("*/Cargo.lock"), key=lambda lock: lock.stat().st_mtime)
    if not locks:
        sys.exit("the page was never built here")
    return locks[-1].parent


def build(nsh, out):
    """Puts the page into `out`/KaniSub. Gives what nsh ended with."""
    if not nsh:
        sys.exit("nsh is not on the path: give it with --nsh")
    copy()
    command = [str(pathlib.Path(nsh).resolve()), "package", "--target", "web",
               "--out", str(out.resolve())]
    app = COPY / "crates" / "kanisub-ui"
    code = subprocess.run(command, cwd=app, env=surroundings()).returncode
    if code:
        return code
    locks = list((app / ".nsh").glob("*/Cargo.lock"))
    for lock in locks:
        entry = re.search(r'name = "nsh-base"\nversion = "[^"]+"\n(source)?', lock.read_text())
        if entry and entry[1]:
            sys.exit(f"{lock} took nsh-base from crates.io, without KaniSub's changes")
    icons(out / "KaniSub")
    return 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--nsh", default=shutil.which("nsh"), help="the nsh program, 0.11.0")
    parser.add_argument("--out", type=pathlib.Path, default=ROOT / ".nsh" / "page")
    args = parser.parse_args()
    return build(args.nsh, args.out)


if __name__ == "__main__":
    sys.exit(main())
