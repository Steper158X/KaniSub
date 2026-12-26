"""Writes what the authors of the parts of KaniSub want said with it: its crates,
nsh, code ported from Aegisub, icons, dictionaries and the DLLs. For the program
of Windows, or on Linux for the one of Linux.

    python tools/win/notices.py THIRD-PARTY-NOTICES.txt

Stops when a crate has neither a licence file nor a licence known here, or when
something of the notices of Aegisub is not there.
"""
import json
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
ON_LINUX = sys.platform == "linux"
TARGET = "x86_64-unknown-linux-gnu" if ON_LINUX else "x86_64-pc-windows-msvc"
FILES = re.compile(r"(licen[sc]e|copying|notice|copyright|unlicense)", re.I)
MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy of this software and associated documentation files (the
"Software"), to deal in the Software without restriction, including without limitation the rights to use, copy, modify, merge, publish,
distribute, sublicense, and/or sell copies of the Software, and to permit persons to whom the Software is furnished to do so, subject to the
following conditions:

The above copyright notice and this permission notice shall be included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY
CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE
SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE."""
AEGISUB = ROOT / "tools/win/licences/Aegisub.txt"
# How the texts of the licences of ported files begin and end.
WORDS = {"ISC": ("Permission to use, copy, modify", "OR PERFORMANCE OF THIS SOFTWARE."),
         "BSD-3-Clause": ("Redistribution and use in source and binary forms", "ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.")}
DLLS = """FFmpeg 9.1 (folder "ffmpeg"), LGPL version 3 or later
  Not changed. licences/ffmpeg/source.txt says where its source is and how it was built, licences/ffmpeg/LIST.txt which libraries are inside it.
  Each of those has a file there with its licence, its copyright lines and the place of its source. You may replace these DLLs with your own
  build of the same major versions.
  This software is based in part on the work of the Independent JPEG Group.
FriBidi 1.0.17 (libass/fribidi-0.dll), LGPL version 2.1 or later
  Not changed. Source: https://github.com/fribidi/fribidi/releases/download/v1.0.17/fribidi-1.0.17.tar.xz
  It is also in the archive of sources that licences/ffmpeg/source.txt names.
  Licence: licences/libass/fribidi.txt. You may replace this DLL with your own build.
libass 0.17.5 (libass/ass-9.dll), ISC: licences/libass/libass.txt
HarfBuzz 14.5.1, in ass-9.dll, Old MIT: licences/libass/harfbuzz.txt
FreeType 2.14.3, in ass-9.dll, FreeType Project License: licences/libass/freetype.txt
  Portions of this software are copyright (C) 2026 The FreeType Project (https://freetype.org). All rights reserved.
American English dictionary (SCOWL, from LibreOffice), like BSD: licences/en_US.txt
Thai words (words_th.txt and tnc_freq.txt of PyThaiNLP 5.4.1, https://github.com/PyThaiNLP/pythainlp), CC0-1.0: licences/CC0-1.0.txt
The runtime library of Microsoft Visual C++ is in KaniSub.exe and in the two DLLs of libass, as Microsoft's licence of Visual Studio allows.
The installer, and the uninstaller it puts beside the program, are made with Inno Setup: licences/Inno-Setup.txt
KaniSub brings no font."""
LIBRARIES = """FFmpeg 9.1 (folder "ffmpeg"), LGPL version 3 or later
  Not changed. licences/ffmpeg/source.txt says where its source is and how it was built, licences/ffmpeg/LIST.txt and
  licences/ffmpeg/linux/LIST.txt which libraries are inside it. Each of those has a file there with its licence, its copyright lines and the
  place of its source. You may replace these files with your own build of the same major versions.
  This software is based in part on the work of the Independent JPEG Group.
libass 0.17.5 (libass/libass.so.9), ISC: licences/libass/libass.txt
American English dictionary (SCOWL, from LibreOffice), like BSD: licences/en_US.txt
Thai words (words_th.txt and tnc_freq.txt of PyThaiNLP 5.4.1, https://github.com/PyThaiNLP/pythainlp), CC0-1.0: licences/CC0-1.0.txt
The AppImage begins with the AppImage runtime, MIT, with libfuse in it, LGPL version 2.1: licences/appimage-runtime.txt
GTK, Fontconfig, FreeType, FriBidi, HarfBuzz and all other libraries are the system's. KaniSub brings no font."""

def cargo(*words):
    return subprocess.run(["cargo", *words], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout


def read(path):
    return path.read_text("utf-8", "replace").replace("\r\n", "\n").strip()


def crates():
    """Those that are in the program, with their licence files."""
    tree = cargo("tree", "--locked", "-p", "kanisub", "-e", "normal", "--target", TARGET, "--prefix", "none", "--format", "{p}")
    inside = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    known = json.loads(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", TARGET))["packages"]
    for one in sorted(known, key=lambda one: (one["name"], one["version"])):
        if (one["name"], "v" + one["version"]) not in inside or one["name"].startswith("kanisub"):
            continue
        folder = pathlib.Path(one["manifest_path"]).parent
        places = [folder, *(p for p in folder.iterdir() if p.is_dir() and FILES.match(p.name))]
        files = [f for place in places for f in sorted(place.iterdir()) if f.is_file() and (FILES.search(f.name) and f.suffix != ".rs" or place != folder)]
        texts = [read(f) for f in files]
        if not texts:
            whose = ", ".join(a.split(" <")[0] for a in one["authors"]) or f"the authors of {one['name']}"
            licence = one["license"] or ""
            if "MIT" in licence:
                texts = [f"MIT License\n\nCopyright (c) {whose}\n\n{MIT}"]
            elif "Apache-2.0" in licence:
                texts = [read(ROOT / "LICENSE")]
            else:
                sys.exit(f"{one['name']} {one['version']} ({licence or 'no licence'}) has no licence file")
        yield one, texts


def ported():
    """The heads of files that came from other projects."""
    heads = {}
    for path in sorted((ROOT / "crates").glob("*/src/**/*.rs")):
        head = re.match(r"(?://.*\n)+", read(path) + "\n")
        words = re.sub(r"(?m)^// ?", "", head[0]).strip() if head else ""
        if "Ported from" in words:
            heads.setdefault(words, []).append(path.relative_to(ROOT).as_posix())
    return heads


def main(out):
    by_text, table = {}, []
    for one, texts in crates():
        name = f"{one['name']} {one['version']}"
        table.append(f"{name}  {one['license']}  {one['repository'] or 'https://crates.io/crates/' + one['name']}")
        for text in texts:
            # The same words, however they are broken into lines.
            by_text.setdefault(" ".join(text.split()), (text, []))[1].append(name)
    parts = [("KaniSub is under the Apache License 2.0, see KaniSub.txt. It has these parts of others in it.", ""),
             ("Files beside the program, and data in it", LIBRARIES if ON_LINUX else DLLS),
             ("Icons: Lucide, https://lucide.dev", read(ROOT / "crates/kanisub-ui/assets/icons/LICENSE")),
             ("The standard library of Rust, https://github.com/rust-lang/rust, MIT or Apache-2.0", "What it says of itself and of its parts: licences/rust-standard-library.html"),
             ("nsh-base was changed for KaniSub: vendor/nsh-base.patch in its source says how", ""),
             ("Crates", "The source of each is at https://crates.io/crates/<name>/<version>. Those under the MPL-2.0 are not changed.\n\n" + "\n".join(table))]
    parts += [("Aegisub, https://github.com/TypesettingTools/Aegisub: its LICENCE file. Parts of KaniSub are ported from it, none from the folders and\n"
               "files with other licences that are named at its end. The notices of the ported files themselves follow.", read(AEGISUB))]
    parts += [("Ported from another project, in " + ", ".join(files), words) for words, files in ported().items()]
    parts += [("Licence of " + ", ".join(sorted(set(names))), text) for text, names in by_text.values()]
    rule = "=" * 80
    whole = "\n\n".join(f"{rule}\n{head}\n{rule}\n\n{text}".strip() for head, text in parts) + "\n"
    # What Aegisub asks for: its copyright line, and the whole text of the licence of each file ported.
    if "Copyright (c) 2004-2012, Aegisub Project\nAll rights reserved." not in whole:
        sys.exit("the copyright line of Aegisub is not in the notices")
    for words, files in ported().items():
        for licence, (first, last) in WORDS.items():
            if licence in words.split("\n")[1] and not (first in words and last in " ".join(words.split())):
                sys.exit(f"{files[0]}: the text of its {licence} licence is not whole")
    pathlib.Path(out).write_text(whole, "utf-8", newline="\r\n")
    print(f"{len(table)} crates, {len(by_text)} texts of licences")


if __name__ == "__main__":
    main(sys.argv[1])
