"""No source may have a word that makes the web page ask for what is not there.

`nsh package` guesses from the words in an app's Rust sources, comments too,
which parts of nsh-base it needs. The copy in vendor/nsh-base lacks those that
KaniSub does not use (vendor/README.md), and with such a word the page does not
build: "file not found for module `term`". Building it takes minutes; this
takes a moment and says which word it is.

The rules are those of `code_name_features` in nsh-cli 0.11.0,
src/rust_app/features.rs. Look at them again with another version of nsh.

    python tools/web_words.py [FOLDER]
"""

import pathlib
import re
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
# In this order: a word is taken for the first that is in it.
PARTS = [("richeditor", "rich_editor"), ("textview", None), ("markdown", None), ("math", None), ("editor", None),
         ("diffview", None), ("shader", None), ("gpuview", None), ("screentransition", None), ("screeneffect", None),
         ("emojipicker", "emoji_picker"), ("plot", "plot"), ("chart", "plot"), ("terminal", "term")]


def asks_for(word):
    """The module of nsh-base that nsh takes `word` for a sign of, if it is not there."""
    word = word.replace("_", "").lower()
    return next((module for part, module in PARTS if part in word), None)


def main():
    folder = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "crates"
    base = ROOT / "vendor/nsh-base/src"
    is_there = lambda module: (base / module).exists() or (base / f"{module}.rs").exists()
    missing = {module for _, module in PARTS if module and not is_there(module)}
    found = 0
    for path in sorted(folder.rglob("*.rs")):
        # nsh passes over these too.
        if any(part == "target" or part.startswith(".") for part in path.relative_to(folder).parts[:-1]):
            continue
        for number, line in enumerate(path.read_text("utf-8").splitlines(), 1):
            for word in re.findall(r"[A-Za-z0-9_]+", line):
                if (module := asks_for(word)) in missing and module:
                    print(f"{path}:{number}: “{word}” makes nsh ask for `{module}`, "
                          "which vendor/nsh-base lacks: use another word")
                    found += 1
    return 1 if found else 0


if __name__ == "__main__":
    sys.stdout.reconfigure(encoding="utf-8")
    sys.exit(main())
