"""Packs a folder of tools/win/portable.ps1 into a zip, and nothing that script
did not put there: python tools/win/zip.py FOLDER ZIP SECONDS

Everything is in one folder of the same name. The seconds since 1970 date all
files, so that the same files make the same zip. Names that are not ASCII are
marked as UTF-8, which Explorer has read since Windows 8.
"""
import hashlib
import pathlib
import sys
import time
import zipfile

LIST = "licences/files.txt"


def main(folder, out, seconds):
    folder = pathlib.Path(folder)
    listed = dict(reversed(line.split("  ", 1)) for line in (folder / LIST).read_text("utf-8-sig").splitlines() if line)
    listed = {name.replace("\\", "/"): value for name, value in listed.items()}
    there = {path.relative_to(folder).as_posix() for path in folder.rglob("*") if path.is_file()}
    if there != {*listed, LIST}:
        sys.exit(f"not as it was made: {sorted(there ^ {*listed, LIST})}")
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as packed:
        for name in sorted(there):
            data = (folder / name).read_bytes()
            if name != LIST and hashlib.sha256(data).hexdigest().upper() != listed[name]:
                sys.exit(f"changed since it was made: {name}")
            entry = zipfile.ZipInfo(f"{folder.name}/{name}", time.gmtime(int(seconds))[:6])
            entry.compress_type = zipfile.ZIP_DEFLATED
            packed.writestr(entry, data)
    print(f"{len(there)} files")


if __name__ == "__main__":
    main(*sys.argv[1:])
