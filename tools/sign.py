"""Signs the files of a release, the last step before they are given out: no byte
of them may change after it.

    python tools/sign.py --home FOLDER [dist/release]

FOLDER is the GnuPG home with the private key, or KANISUB_SIGNING_HOME names it.
It is only read by gpg, which is on the path or comes with Git for Windows.
What release.ps1, release.sh and lgpl_sources.py put there has to be there, whole,
and nothing else. Their three lists of sums (.sha256) become
KaniSub-<version>-SHA256SUMS.txt, and beside every file comes a FILE.sig, a
detached OpenPGP signature. Then every signature is verified in a new home that
has only the public key, docs/kanisub-release-key.asc. A signature that is there
already is verified and stays; one of other contents stops this. It publishes
nothing. To try it, --public names the public part of another key.
"""
import argparse
import hashlib
import os
import pathlib
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
PUBLIC = ROOT / "docs/kanisub-release-key.asc"
FINGERPRINT = "06D3CD1FD8099A063F607F9501ED079BFE28641A"


def names(version):
    """What is given out, by who makes it."""
    return {
        f"KaniSub-{version}-windows-x64.sha256": [f"KaniSub-{version}-windows-x64-portable.zip", f"KaniSub-{version}-windows-x64-setup.exe"],
        f"KaniSub-{version}-linux-x64.sha256": [f"KaniSub-{version}-linux-x64-portable.tar.gz", f"KaniSub-{version}-x86_64.AppImage", f"KaniSub-{version}-x86_64.flatpak",
                                              f"kanisub-{version}-1.x86_64.rpm", f"kanisub_{version}_amd64.deb"],
        f"KaniSub-{version}-lgpl-sources.sha256": [f"KaniSub-{version}-lgpl-sources.tar"],
    }


def gpg_program():
    if found := shutil.which("gpg"):
        return found
    if git := shutil.which("git"):
        inside = subprocess.run([git, "--exec-path"], check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout.strip()
        for above in pathlib.Path(inside).parents:
            if (above / "usr/bin/gpg.exe").is_file():
                return str(above / "usr/bin/gpg.exe")
    sys.exit("There is no gpg. Git for Windows brings one.")


GPG = gpg_program()
# The one of Git for Windows knows no drives.
IS_MSYS = os.name == "nt" and pathlib.Path(GPG).parent.as_posix().lower().endswith("/usr/bin")


def told(path):
    path = pathlib.Path(path).resolve()
    return f"/{path.drive[0].lower()}{path.as_posix()[2:]}" if IS_MSYS else str(path)


def gpg(home, *words, may_fail=False):
    """What gpg reports for programs, a line each."""
    said = subprocess.run([GPG, "--homedir", told(home), "--batch", "--no-tty", "--status-fd", "1", *words], capture_output=True, encoding="utf-8", errors="replace")
    if said.returncode and not may_fail:
        sys.exit(f"gpg failed:\n{said.stderr.strip()}")
    return said.returncode, [line.removeprefix("[GNUPG:] ").split() for line in said.stdout.splitlines() if line.startswith("[GNUPG:] ")]


def rest(home):
    """Ends the agent gpg started there, which would keep the folder in use."""
    tool = pathlib.Path(GPG).with_name("gpgconf" + pathlib.Path(GPG).suffix)
    subprocess.run([str(tool), "--homedir", told(home), "--kill", "all"], capture_output=True)


def is_signed(home, file, key):
    """Whether the signature beside `file` is of this key and of these contents."""
    code, said = gpg(home, "--verify", told(f"{file}.sig"), told(file), may_fail=True)
    good = [words for words in said if words and words[0] == "VALIDSIG"]
    # The key itself is the last word, also where a part of it signed.
    return code == 0 and len(good) == 1 and good[0][-1] == key and not any(words[0] in ("BADSIG", "ERRSIG", "EXPKEYSIG", "REVKEYSIG") for words in said if words)


def sum_of(file):
    with open(file, "rb") as data:
        return hashlib.file_digest(data, "sha256").hexdigest()


def read_sums(file, wanted):
    listed = dict(reversed(re.split(r" [ *]", line, maxsplit=1)) for line in file.read_text("utf-8").splitlines())
    if sorted(listed) != sorted(wanted):
        sys.exit(f"{file.name} is not of these files: {', '.join(wanted)}")
    return listed


def join_sums(folder, version):
    """The one list of the sums, after every file was compared with its own."""
    parts = names(version)
    files = sorted(name for some in parts.values() for name in some)
    whole = folder / f"KaniSub-{version}-SHA256SUMS.txt"
    allowed = {*files, *parts, whole.name, *(f"{name}.sig" for name in (*files, whole.name))}
    there = {path.name for path in folder.iterdir()}
    if missing := sorted({*files} - there):
        sys.exit(f"Missing: {', '.join(missing)}")
    if others := sorted(there - allowed):
        sys.exit(f"No part of the release: {', '.join(others)}")
    is_new = not whole.exists()
    if not is_new and there & {*parts}:
        sys.exit(f"{whole.name} is there, and lists of newer files too. Delete it and all .sig files, and sign again.")
    if is_new:
        if lost := sorted({*parts} - there):
            sys.exit(f"Missing: {', '.join(lost)}")
        listed = {}
        for part, wanted in parts.items():
            listed |= read_sums(folder / part, wanted)
    else:
        listed = read_sums(whole, files)
    if wrong := [name for name in files if sum_of(folder / name) != listed[name]]:
        sys.exit(f"Not as when they were made, by their sums: {', '.join(wrong)}")
    if is_new:
        whole.write_text("".join(f"{listed[name]}  {name}\n" for name in files), "utf-8", newline="\n")
        for part in parts:
            (folder / part).unlink()
    return [folder / name for name in (*files, whole.name)]


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("--home", default=os.environ.get("KANISUB_SIGNING_HOME"))
    ask.add_argument("--public", type=pathlib.Path, default=PUBLIC)
    ask.add_argument("folder", nargs="?", type=pathlib.Path, default=ROOT / "dist/release")
    told_ = ask.parse_args()
    if not told_.home or not pathlib.Path(told_.home).is_dir():
        sys.exit("Name the GnuPG home of the key with --home or KANISUB_SIGNING_HOME.")
    version = re.search(r'(?m)^version = "(.+)"', (ROOT / "Cargo.toml").read_text("utf-8"))[1]
    with tempfile.TemporaryDirectory(prefix="kanisub-sign-", ignore_cleanup_errors=True) as fresh:
        try:
            _, said = gpg(fresh, "--import", told(told_.public))
            keys = {words[2] for words in said if words[0] == "IMPORT_OK"}
            key = keys.pop() if len(keys) == 1 else sys.exit(f"{told_.public.name} is not one key.")
            if told_.public.resolve() == PUBLIC.resolve() and key != FINGERPRINT:
                sys.exit(f"{PUBLIC.name} is another key: {key}")
            files = join_sums(told_.folder, version)
            before = [file for file in files if pathlib.Path(f"{file}.sig").exists()]
            if wrong := [file.name for file in before if not is_signed(fresh, file, key)]:
                sys.exit(f"The signature is of other contents or of another key: {', '.join(wrong)}")
            for file in files:
                if file not in before:
                    gpg(told_.home, "--pinentry-mode", "error", "--local-user", key, "--output", told(f"{file}.sig"), "--detach-sign", told(file))
            if wrong := [file.name for file in files if not is_signed(fresh, file, key)]:
                sys.exit(f"Signed, but the signature does not verify: {', '.join(wrong)}")
        finally:
            rest(fresh)
            rest(told_.home)
    print(f"{len(files)} files are signed by {key}, and every signature verifies.")


if __name__ == "__main__":
    main()
