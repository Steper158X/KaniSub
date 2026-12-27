"""Refuses files of the repository, those that are no text too, with the folder
of a user in them, such as C:\\Users\\<name> or /home/<name>: programs like FFmpeg
write the path of what they read into what they make.

    python tools/paths.py

Prints the file and where in it, never what was found. Packed data inside a
file, such as the pixels of a picture, is not unpacked.
"""
import pathlib
import re
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[1]
NAME = rb"([^\W_][\w.-]*)"
# With \ or /, also twice as in JSON or code, and as WSL and Git Bash write it.
FOLDER = re.compile(rb"(?i:\b[a-z]:?[\\/]{1,2}users[\\/]{1,2})" + NAME + rb"|/home/" + NAME)
# The user the tests make up, and the folder of all of them on Windows.
NOBODY = {b"person", b"public"}


def places(data):
    """Where they begin, in letters of one byte or of two."""
    for text, wide in ((data, 1), (data[::2], 2), (data[1::2], 2)):
        for found in FOLDER.finditer(text):
            if (found[1] or found[2]).lower() not in NOBODY:
                yield found.start() * wide


def main():
    # Put together here, or this file would not pass.
    for wrong in ("C:?Users?*?a", "d:??users??*", "/mnt/c/Users/*", " /home/*/"):
        wrong = wrong.replace("*", "ann").replace("?", "\\").encode()
        for data in (wrong, wrong.decode().encode("utf-16-le")):
            assert list(places(b"\0" + data)) and list(places(b"\0\0" + data)), data
    listed = subprocess.run(["git", "ls-files", "-z"], cwd=ROOT, check=True, stdout=subprocess.PIPE).stdout.decode()
    files = [name for name in listed.split("\0") if name and (ROOT / name).is_file()]
    bad = [f"{name}: the folder of a user, at byte {at}" for name in files for at in places((ROOT / name).read_bytes())]
    print("\n".join(bad) or f"{len(files)} files")
    sys.exit(bool(bad))


if __name__ == "__main__":
    main()
