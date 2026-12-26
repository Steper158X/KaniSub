"""Puts the source of every part under the LGPL that is in the packages into one
archive, for beside the release:

    python tools/lgpl_sources.py [folder for the archive]

KaniSub-<version>-lgpl-sources.tar holds one archive for each part, exactly as at
the commit that was built, what built them (BtbN's scripts and patches, and
tools/ffmpeg, tools/libass and tools/linux from here) and a list. The commits are
those tools/ffmpeg/licences.py names. Git checks what it fetches against them, and
each file in an archive is compared with the commit again. LAME comes from
Subversion, checked file by file against the sums that server has. The same
commits make the same archive, byte for byte. Needs git, Cargo and some 2 GB in
target/lgpl-sources. It publishes nothing.
"""
import concurrent.futures
import hashlib
import io
import json
import lzma
import os
import pathlib
import re
import subprocess
import sys
import tarfile
import tomllib
import urllib.parse
import urllib.request
import xml.etree.ElementTree as xml

ROOT = pathlib.Path(__file__).resolve().parents[1]
sys.path.insert(0, str(ROOT / "tools/ffmpeg"))
import licences  # noqa: E402

GH = "https://github.com/"
WORK = ROOT / "target/lgpl-sources"
TAG = "autobuild-2026-11-30-12-45"
SCRIPTS = "c749f2e6531ef8ff4b83c5babe7af739d5243aa6"  # that tag of BtbN/FFmpeg-Builds
# The tags among the commits, as they stood when this was written.
TAGS = {"0.5": "33934de09af6a6627eb44e310a8079df009abdbb", "R82": "e0fadcc1c8977e99b11ce2e478996a867a939874"}
# Name, source, commit, licence, what for.
MORE = [
    ("gnulib", GH + "coreutils/gnulib", "f9e4c24e9bf3f878a11505a8d06bec965f0fca02", "LGPL-2.1-or-later, and each file as it says", "libiconv is made with it"),
]
# Name, address, SHA-256, licence, what for.
FILES = [
    ("fuse-3.15.0.tar.xz", GH + "libfuse/libfuse/releases/download/fuse-3.15.0/fuse-3.15.0.tar.xz", "70589cfd5e1cff7ccd6ac91c86c01be340b227285c5e200baa284e401eea2ca0",
     "LGPL-2.1", "in the first part of the AppImage"),
    ("appimage-runtime-20251108.tar.gz", GH + "AppImage/type2-runtime/archive/refs/tags/20251108.tar.gz", "4c4f6df4647c9f01f871d7edd3716d8aeeffda9d22ffbebe3fccd95a6ab52c95", "MIT", "builds that part and has the change to libfuse"),
]


def git(*words, at=None, text=True):
    out = subprocess.run(["git", *map(str, words)], cwd=at, check=True, stdout=subprocess.PIPE).stdout
    return out.decode("utf-8", "replace") if text else out


def said(library):
    return re.search(r"\bLGPL", library[3])


def at_commit(name, source, commit):
    """All of the source at that commit, as a tar."""
    folder = WORK / "git" / licences.slug(name)
    commit = TAGS.get(commit, commit)
    if not (folder / ".git").exists():
        folder.mkdir(parents=True)
        git("init", "-q", at=folder)
        git("remote", "add", "origin", source, at=folder)
    if subprocess.run(["git", "cat-file", "-e", f"{commit}^{{tree}}"], cwd=folder, stderr=subprocess.DEVNULL).returncode:
        git("fetch", "-q", "--depth", 1, "origin", commit, at=folder)
    # Each file as it is there: nothing left out, filled in or turned to CRLF.
    (folder / ".git/info").mkdir(exist_ok=True)
    (folder / ".git/info/attributes").write_text("* -export-ignore -export-subst -text -eol -ident -filter -working-tree-encoding\n")
    top = f"{licences.slug(name)}-{commit[:12]}"
    data = git("-c", "core.autocrlf=false", "archive", "--format=tar", f"--prefix={top}/", commit, at=folder, text=False)
    wanted, inside = {}, 0
    for line in git("ls-tree", "-r", "-z", commit, at=folder).split("\0"):
        if line:
            (_, kind, sum_), path = line.split("\t", 1)[0].split(), line.split("\t", 1)[1]
            if kind == "blob":
                wanted[f"{top}/{path}"] = sum_
    with tarfile.open(fileobj=io.BytesIO(data)) as tar:
        for one in tar:
            if one.isdir():
                continue
            body = one.linkname.encode() if one.issym() else tar.extractfile(one).read()
            found = hashlib.sha1(b"blob %d\0" % len(body) + body).hexdigest()
            if wanted.get(one.name) != found:
                sys.exit(f"{name}: {one.name} is not as at {commit}")
            inside += 1
    if inside != len(wanted):
        sys.exit(f"{name}: {len(wanted) - inside} files are missing")
    return f"{top}.tar.xz", data


def of_lame(source, revision):
    """From a Subversion server, read as a web page, with the sums it gives."""
    base = urllib.parse.urlsplit(source)
    place = base.path.replace("/trunk", f"/!svn/bc/{revision[1:]}/trunk") + "/"
    top, dav, files, folders = f"lame-{revision}", "{DAV:}", {}, [place]
    sums = "{http://subversion.tigris.org/xmlns/dav/}sha1-checksum"
    while folders:
        at = folders.pop()
        ask = urllib.request.Request(f"https://{base.netloc}{at}", method="PROPFIND", headers={"Depth": "1"})
        for one in xml.fromstring(urllib.request.urlopen(ask).read()).iter(dav + "response"):
            path = one.findtext(dav + "href")
            if one.find(f".//{dav}collection") is not None:
                if urllib.parse.unquote(path.rstrip("/")) != urllib.parse.unquote(at.rstrip("/")):
                    folders.append(path.rstrip("/") + "/")
            else:
                files[path] = next(one.iter(sums)).text
    kept = WORK / "lame"
    kept.mkdir(parents=True, exist_ok=True)

    def get(item):
        path, sum_ = item
        file = kept / sum_
        if not file.exists():
            body = urllib.request.urlopen(f"https://{base.netloc}{path}").read()
            if hashlib.sha1(body).hexdigest() != sum_:
                sys.exit(f"LAME: {path} is not what the server says it is")
            file.write_bytes(body)
        return urllib.parse.unquote(path[len(place):]), file.read_bytes()
    out = io.BytesIO()
    with concurrent.futures.ThreadPoolExecutor(8) as pool, tarfile.open(fileobj=out, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, body in sorted(pool.map(get, files.items())):
            add(tar, f"{top}/{name}", body, 0)
    return f"{top}.tar.xz", out.getvalue()


def crates(folder):
    """What librsvg is built with, as crates.io has it, against its Cargo.lock."""
    where = WORK / "librsvg"
    if not (where / "Cargo.lock").exists():
        git("worktree", "add", "-f", "--detach", where, TAGS.get(folder[1], folder[1]), at=folder[0])
    lock = {(one["name"], one["version"]): one.get("checksum") for one in tomllib.loads((where / "Cargo.lock").read_text("utf-8"))["package"]}
    used = set()
    for target in ("x86_64-pc-windows-gnu", "x86_64-unknown-linux-gnu"):
        said = subprocess.run(["cargo", "tree", "--locked", "-p", "librsvg-c", "--features", "avif", "-e", "normal,build", "--target", target, "--prefix", "none", "--format", "{p}"],
                              cwd=where, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
        used |= {(line.split()[0], line.split()[1][1:]) for line in said.splitlines() if line}
    out = io.BytesIO()
    kept = WORK / "crates"
    kept.mkdir(exist_ok=True)
    count = 0
    with tarfile.open(fileobj=out, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name, version in sorted(used):
            if not (sum_ := lock[name, version]):
                continue
            body = checked(kept / f"{name}-{version}.crate", f"https://static.crates.io/crates/{name}/{name}-{version}.crate", sum_)
            add(tar, f"librsvg-crates/{name}-{version}.crate", body, 0)
            count += 1
    return "librsvg-crates.tar", out.getvalue(), count


def checked(file, address, sum_):
    if not file.exists():
        file.parent.mkdir(parents=True, exist_ok=True)
        ask = urllib.request.Request(address, headers={"User-Agent": "curl"})
        file.write_bytes(urllib.request.urlopen(ask).read())
    body = file.read_bytes()
    found = hashlib.sha256(body).hexdigest()
    if found != sum_:
        file.unlink()
        sys.exit(f"{address} has the sum {found}, not {sum_}")
    return body


def add(tar, name, body, when):
    one = tarfile.TarInfo(name)
    one.size, one.mtime, one.mode = len(body), when, 0o644
    tar.addfile(one, io.BytesIO(body))


def pack(name, data):
    """Compressed once: it is the slow part."""
    kept = WORK / "packed" / f"{hashlib.sha256(data).hexdigest()}.xz"
    if not kept.exists():
        kept.parent.mkdir(parents=True, exist_ok=True)
        part = kept.with_suffix(f".{os.getpid()}")
        part.write_bytes(lzma.compress(data, preset=6))
        part.replace(kept)
    return kept.read_bytes()


def main():
    version = re.search(r'(?m)^version = "(.+)"', (ROOT / "Cargo.toml").read_text("utf-8"))[1]
    if git("status", "--porcelain", "--", "tools", at=ROOT).strip():
        sys.exit("There are changes in tools that are not committed. Commit them first.")
    top = f"KaniSub-{version}-lgpl-sources"
    parts, rows = {}, []

    def part(library):
        name, source, commit, licence, *rest = library
        file, data = of_lame(source, commit) if commit.startswith("r") else at_commit(name, source, commit)
        return file, pack(file, data), (name, licence, TAGS.get(commit, commit), source, ", ".join(rest[0]) if isinstance(rest[0], tuple) else rest[0])
    jobs = [one for one in licences.LIBRARIES if said(one)] + MORE
    # Few at a time: compressing takes memory and somebody may be working here.
    with concurrent.futures.ThreadPoolExecutor(4) as pool:
        for file, data, row in pool.map(part, jobs):
            parts[f"ffmpeg/{file}"] = data
            rows.append((file, *row))
    rsvg = next(one for one in jobs if one[0] == "librsvg")
    file, data, count = crates((WORK / "git/librsvg", rsvg[2]))
    parts[f"ffmpeg/{file}"] = data
    rows.append((file, f"{count} crates", "each as it says, none under the GPL alone", "the versions of Cargo.lock", "https://crates.io", "librsvg is built with them"))
    file, data = at_commit("BtbN scripts", GH + "BtbN/FFmpeg-Builds", SCRIPTS)
    parts[f"ffmpeg/{file}"] = pack(file, data)
    rows.append((file, "BtbN's scripts and patches", "MIT", f"{SCRIPTS} ({TAG})", GH + "BtbN/FFmpeg-Builds", "built FFmpeg and all of the above"))

    recipe = (ROOT / "tools/libass/fetch.ps1").read_text("utf-8")
    address, sum_ = re.search(r"Url = '(\S+/(?:fribidi)-[\d.]+\.tar\.xz)'\s+Hash = '(\w+)'", recipe).groups()
    file = address.rsplit("/", 1)[1]
    parts[f"libass/{file}"] = checked(WORK / "files" / file, address, sum_)
    rows.append((file, "FriBidi", "LGPL-2.1-or-later", f"SHA-256 {sum_}", address, "fribidi-0, beside libass; not changed"))
    for file, address, sum_, licence, why in FILES:
        parts[f"appimage/{file}"] = checked(WORK / "files" / file, address, sum_)
        rows.append((file, file.split("-")[0], licence, f"SHA-256 {sum_}", address, why))

    commit = git("rev-parse", "HEAD", at=ROOT).strip()
    when = int(git("log", "-1", "--format=%ct", at=ROOT))
    ours = [name for name in git("ls-tree", "-r", "--name-only", commit, "--", "tools/ffmpeg", "tools/libass", "tools/linux", "tools/lgpl_sources.py", at=ROOT).split("\n") if name]
    texts = {name: git("show", f"{commit}:{name}", at=ROOT, text=False) for name in ours}
    words = [f"KaniSub {version}: the source of its parts under the LGPL", "",
             "KaniSub itself is under Apache-2.0. The parts below are libraries it loads while it",
             "runs, from files of their own: you may change them, build them and put yours in their",
             "place. The licence of each is inside its archive; the licences of everything in the",
             "packages are in their folder licences.", "",
             "ffmpeg/    what is under the LGPL inside FFmpeg's libraries (avcodec, avformat,",
             "           avutil, swresample), and how they were built",
             "libass/    FriBidi, a library of its own beside libass",
             "appimage/  what is in the first part of the AppImage",
             "tools/     KaniSub's own scripts that get or build these, from commit",
             f"           {commit}", "",
             "None of these was changed for KaniSub. What BtbN's scripts change is in them, in",
             "scripts.d and patches. The other libraries inside FFmpeg are not under the LGPL;",
             "tools/ffmpeg/licences names each with its licence and the place of its source.", ""]
    for file, name, licence, exact, source, why in rows:
        words += [file, f"    {name}: {licence}", f"    {why}", f"    {source}", f"    {exact}", ""]
    parts["README.txt"] = ("\n".join(words)).encode()
    parts |= {f"tools/{name.removeprefix('tools/')}": body for name, body in texts.items()}
    parts["SHA256SUMS.txt"] = "".join(f"{hashlib.sha256(body).hexdigest()}  {name}\n" for name, body in sorted(parts.items())).encode()

    to = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "dist/release"
    to.mkdir(parents=True, exist_ok=True)
    out = io.BytesIO()
    with tarfile.open(fileobj=out, mode="w", format=tarfile.PAX_FORMAT) as tar:
        for name in sorted(parts, key=lambda name: ("/" in name, name)):
            add(tar, f"{top}/{name}", parts[name], when)
    data = out.getvalue()
    part_ = to / f"{top}.tar.part"
    part_.write_bytes(data)
    part_.replace(to / f"{top}.tar")
    line = f"{hashlib.sha256(data).hexdigest()}  {top}.tar\n"
    (to / f"{top}-SHA256SUMS.txt").write_text(line, "utf-8", newline="\n")
    for name, body in sorted(parts.items(), key=lambda one: -len(one[1]))[:12]:
        print(f"{len(body):>12,}  {name}")
    print(line + f"{len(data):,} bytes in {to}")


if __name__ == "__main__":
    main()
