"""Looks for what belongs to this computer and its user in the files of a folder:
python tools/win/private.py FOLDER

The names of the user and the computer, their folders, the folder of the sources
and the name and address git writes into commits. A word is looked for as text
of one and of two bytes a letter. Prints where, never what was found.
The ids of the program and its developer, and the address of its sources are public, with the name
of the account in them.
"""
import getpass
import os
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parents[2]
PUBLIC = ("io.github.steper158x", "github.com/steper158x/kanisub", "/repos/steper158x/kanisub/releases")


def is_in(data, word):
    """A short one inside another word is another word."""
    at = data.find(word)
    while at >= 0:
        if not data[max(at - 1, 0):at].isalnum() and not data[at + len(word):at + len(word) + 1].isalnum():
            return True
        at = data.find(word, at + 1)
    return False


def main(folder):
    def git(what):
        """All it knows, from the settings of the repository and of the user."""
        said = subprocess.run(["git", "config", "--get-all", what], cwd=ROOT, stdout=subprocess.PIPE, encoding="utf-8").stdout
        return dict.fromkeys(said.split("\n")[:-1])

    words = {"the user": getpass.getuser(), "the computer": os.environ.get("COMPUTERNAME", ""), "the folder of the user": str(pathlib.Path.home()),
             "the sources": str(ROOT)}
    words = [*words.items(), *(("the name in git", name) for name in git("user.name")), *(("the address in git", mail) for mail in git("user.email"))]
    found = 0
    for path in sorted(pathlib.Path(folder).rglob("*")):
        if "nvidia corporation" in path.as_posix().lower():
            print(f"{path.name}: a folder of the NVIDIA driver")
            found += 1
        if not path.is_file():
            continue
        data = path.read_bytes().lower()
        for text in PUBLIC:
            for code in ("utf-8", "utf-16-le"):
                data = data.replace(text.encode(code), b"\0")
        for what, word in words:
            for form in {word, word.replace("\\", "/")}:
                if len(form) > 3 and any(is_in(data, form.lower().encode(code)) for code in ("utf-8", "utf-16-le")):
                    print(f"{path.name}: {what}")
                    found += 1
                    break
    sys.exit(bool(found))


if __name__ == "__main__":
    main(sys.argv[1])
