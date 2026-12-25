#!/usr/bin/env python3
"""Files attached by KaniSub taken out by Aegisub, and the other way round.

    python tools/bench/compare_attachments.py <source of Aegisub> <work folder> [folder of Aegisub]

Builds Aegisub's own src/ass_attachment.cpp and uuencode.cpp, with stand-ins for
what they include, and lets each side write scripts that the other reads. With
a program folder, a private copy of it on a hidden desktop also opens a script
of KaniSub's and saves it. Its dialog to attach needs a file dialog of Windows,
which programs like rustyfiles replace.
Needs MSVC, pywin32, psutil and
`cargo build --release -p kanisub-core --example attachments`.
"""
import json
import pathlib
import random
import re
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
VSWHERE = r"C:\Program Files (x86)\Microsoft Visual Studio\Installer\vswhere.exe"
STANDINS = {
    "ass_attachment.h": """#pragma once
#include <cstdint>
#include <filesystem>
#include <fstream>
#include <iterator>
#include <sstream>
#include <string>
namespace agi {
namespace fs { using path = std::filesystem::path; }
template<class... T> std::string Str(T const&... parts) { std::ostringstream out; (out << ... << parts); return out.str(); }
struct read_file_mapping {
	std::string all;
	read_file_mapping(fs::path const& name) { std::ifstream in(name, std::ios::binary); all.assign(std::istreambuf_iterator<char>(in), {}); }
	std::string const& read() { return all; }
};
namespace io { struct Save { std::ofstream out; Save(fs::path const& name, bool) : out(name, std::ios::binary) {} std::ofstream& Get() { return out; } }; }
}
struct Held { std::string text; Held(std::string const& text = {}) : text(text) {} std::string const& get() const { return text; } operator std::string const&() const { return text; } };
enum class AssEntryGroup { FONT, GRAPHIC };
class AssAttachment {
	Held entry_data, filename;
	AssEntryGroup group;
public:
	AssEntryGroup Group() const;
	AssAttachment(std::string const& data, AssEntryGroup group);
	AssAttachment(agi::fs::path const& name, AssEntryGroup group);
	size_t GetSize() const;
	void Extract(agi::fs::path const& filename) const;
	std::string GetFileName(bool raw = false) const;
	std::string const& GetEntryData() const { return entry_data.get(); }
};
""",
    "libaegisub/file_mapping.h": "", "libaegisub/io.h": "", "libaegisub/string.h": "",
    "boost/algorithm/string/predicate.hpp": """#pragma once
#include <algorithm>
#include <cctype>
namespace boost { inline bool iends_with(std::string const& text, std::string const& end) {
	return text.size() >= end.size() && std::equal(end.rbegin(), end.rend(), text.rbegin(), [](char a, char b) { return tolower((unsigned char)a) == tolower((unsigned char)b); }); } }
""",
    "main.cpp": """#include "ass_attachment.h"
#include <iostream>
#include <vector>
// attach <out> <file>...; extract <folder> <in>. An entry ends with an empty line.
int wmain(int count, wchar_t** given) {
	std::ios::sync_with_stdio(false);
	if (std::wstring(given[1]) == L"attach") {
		std::ofstream out(given[2], std::ios::binary);
		for (int n = 3; n < count; ++n) out << AssAttachment(agi::fs::path(given[n]), AssEntryGroup::FONT).GetEntryData() << "\\n\\n";
		return 0;
	}
	std::ifstream in(given[3], std::ios::binary);
	std::string line, entry;
	for (int number = 0; std::getline(in, line);) {
		if (!line.empty()) { entry += line + "\\n"; continue; }
		AssAttachment(entry, AssEntryGroup::FONT).Extract(agi::fs::path(given[2]) / std::to_string(number++));
		entry.clear();
	}
}
""",
}


def build(source, work):
    folder = work / "build"
    for name, text in STANDINS.items():
        (folder / name).parent.mkdir(parents=True, exist_ok=True)
        (folder / name).write_text(text)
    # Its own folder first would find the real header beside it.
    shutil.copy(source / "src/ass_attachment.cpp", folder)
    shutil.copy(source / "libaegisub/ass/uuencode.cpp", folder)
    (folder / "libaegisub/ass").mkdir(parents=True, exist_ok=True)
    shutil.copy(source / "libaegisub/include/libaegisub/ass/uuencode.h", folder / "libaegisub/ass")
    studio = subprocess.check_output([VSWHERE, "-latest", "-products", "*", "-property", "installationPath"], text=True).strip()
    (folder / "build.cmd").write_text(f'@call "{studio}\\VC\\Auxiliary\\Build\\vcvars64.bat" >nul\n@cl /nologo /std:c++20 /EHsc /O2 /utf-8 /I. main.cpp ass_attachment.cpp uuencode.cpp /Fe:theirs.exe\n')
    subprocess.run(["cmd", "/c", folder / "build.cmd"], cwd=folder, check=True, stdout=subprocess.DEVNULL)
    return folder / "theirs.exe"


def entries(script):
    """The files of a script as they stand in it."""
    out, section = [], ""
    for row in script.read_text("utf-8-sig").splitlines():
        if re.fullmatch(r"\[[A-Za-z0-9 +]+\]", row) and row[1:-1].lower() in ("fonts", "graphics", "events", "script info", "v4+ styles", "aegisub project garbage", "aegisub extradata"):
            section = row
        elif section in ("[Fonts]", "[Graphics]") and row:
            if row.startswith(("fontname: ", "filename: ")):
                out.append([])
            out[-1].append(row)
    return ["\n".join(entry) for entry in out]


def in_the_program(program, work, script):
    import time

    import hidden
    from compare_tools import Aegisub
    folder = work / "copy"
    if not (folder / "aegisub.exe").exists():
        shutil.copytree(program, folder, dirs_exist_ok=True)
    (folder / "menu.json").write_text(json.dumps({"main": [{"submenu": "main/tools", "text": "&Tools"}], "main/tools": [{"command": "subtitle/save"}, {"command": "edit/line/duplicate"}],
                                                  "grid_context": [], "video_context": []}), "utf-8")
    (folder / "config.json").write_text(json.dumps({"App": {"Auto": {"Check For Updates": False, "Backup": False, "Save": False}, "First Start": False, "Language": "en"}}), "utf-8")
    saved = work / "saved.ass"
    shutil.copy(script, saved)
    hidden.enter()
    app = Aegisub(folder / "aegisub.exe", saved)
    try:
        app.command("tools", "Duplicate")
        app.command("tools", "Save Subtitles")
        time.sleep(.5)
    finally:
        app.close()
    assert saved.read_bytes() != script.read_bytes(), "it was not saved"
    print("program", "same" if entries(saved) == entries(script) else "DIFFERENT")


def main(source, work, program=None):
    source, work = pathlib.Path(source).resolve(), pathlib.Path(work).resolve()
    files, chance = [], random.Random(1)
    (work / "files").mkdir(parents=True, exist_ok=True)
    sizes = [*range(1, 200), 239, 240, 241, 4095, 4096, 1_000_003, 5_000_000]
    for size in sizes:
        file = work / "files" / f"f{size}{['.ttf', '.TTF', '.otf', '_a.ttf'][size % 4]}"
        file.write_bytes(chance.choice([chance.randbytes(size), b"\0" * size, b"\xff" * size]))
        files.append(file)
    theirs, ours = build(source, work), ROOT / "target/release/examples/attachments.exe"
    # What each writes, and what the other makes of it.
    subprocess.run([ours, "pack", work / "ours.ass", *files], check=True)
    subprocess.run([theirs, "attach", work / "theirs.txt", *files], check=True)
    written = (work / "theirs.txt").read_text("ascii").rstrip("\n").split("\n\n")
    print("written", len(files), "different", sum(a != b for a, b in zip(entries(work / "ours.ass"), written, strict=True)))
    (work / "ours.txt").write_text("".join(entry + "\n\n" for entry in entries(work / "ours.ass")), "ascii", newline="\n")
    head = (work / "ours.ass").read_text("utf-8-sig").split("[Fonts]")[0].split("[Events]")[0]
    (work / "theirs.ass").write_text(head + "[Fonts]\n" + "\n".join(written) + "\n\n[Events]\n", "utf-8-sig")
    for name, line in {"theirs of ours": [theirs, "extract", work / "a", work / "ours.txt"], "ours of theirs": [ours, "unpack", work / "theirs.ass", work / "b"]}.items():
        folder = work / ("a" if line[0] == theirs else "b")
        shutil.rmtree(folder, ignore_errors=True)
        folder.mkdir()
        subprocess.run(line, check=True, stdout=subprocess.DEVNULL)
        bad = [file.name for n, file in enumerate(files) if (folder / str(n)).read_bytes() != file.read_bytes()]
        print(name, len(files), "different", len(bad), bad[:5])
    if program:
        in_the_program(pathlib.Path(program), work, work / "ours.ass")


if __name__ == "__main__":
    main(*sys.argv[1:])
