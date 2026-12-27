"""Makes the folder that puts KaniSub's web page on Cloudflare Workers, with
nothing but files: no script of ours runs there.

    python tools/web_folder.py [--nsh PATH] [--to DIR] [--page DIR]

In dist/KaniSub-web, or where --to says, are then

    page/            what is given to others: the page, its licences, _headers
    wrangler.jsonc   what Cloudflare is told of it
    serve.ps1 and a .cmd that starts it, to try the page on this computer
    a read-me in Thai

--page takes a page that tools/web.py has built already. It publishes nothing.
It stops, and leaves the old folder as it was, when a file is larger than
Cloudflare takes or tells of this computer or its user.
"""

import argparse
import hashlib
import json
import pathlib
import re
import shutil
import subprocess
import sys

import paths
import web

ROOT = web.ROOT
PARTS = ROOT / "tools" / "web"
# The free plan: https://developers.cloudflare.com/workers/platform/limits/#static-assets
# takes files of 25 MiB and 20,000 of them. The page a folder is dragged onto takes less:
# https://developers.cloudflare.com/workers/platform/claim-deployments/#supported-products-and-limits
LARGEST, MOST_FILES, MOST_RULES, LONGEST_LINE = 5 << 20, 1_000, 100, 2_000
# A name nsh or web.py made from what is in the file, or in the folder.
HASHED = re.compile(r"[.-][0-9a-f]{10,}(?=[./]|$)")
KEPT = "Cache-Control: public, max-age=31536000, immutable"
# What the page does, and nothing else. `blob:` and `data:` are pictures that
# nsh makes in memory.
POLICY = "; ".join((
    "default-src 'none'", "script-src 'self' 'wasm-unsafe-eval'", "style-src 'self'", "img-src 'self' blob: data:",
    "font-src 'self'", "connect-src 'self'", "manifest-src 'self'", "base-uri 'none'", "form-action 'none'",
    "frame-ancestors 'none'"))
EVERYWHERE = (
    f"Content-Security-Policy: {POLICY}",
    "Cross-Origin-Opener-Policy: same-origin",
    "Cross-Origin-Resource-Policy: same-origin",
    "Permissions-Policy: camera=(), geolocation=(), microphone=(), payment=(), usb=()",
    "Referrer-Policy: no-referrer",
    "Strict-Transport-Security: max-age=31536000",
    "X-Content-Type-Options: nosniff",
    "X-Frame-Options: DENY",
    # It is there to be tried, not to be found.
    "X-Robots-Tag: noindex",
)


def files_in(folder):
    return sorted(path for path in folder.rglob("*") if path.is_file())


def headers(page):
    """The rules for the page. A file whose name is made from its contents never
    changes, so a browser asks for it once; for all others it asks each time
    whether there is a new one, which is what Cloudflare says by itself."""
    kept = set()
    for path in files_in(page):
        name = path.relative_to(page).as_posix()
        if found := HASHED.search(name):
            # A folder with such a name stands for all that is in it.
            folder = name.find("/", found.end())
            kept.add("/" + (name[:folder] + "/*" if folder >= 0 else name))
    rules = [("/*", EVERYWHERE), *((name, (KEPT,)) for name in sorted(kept))]
    return "".join(f"{name}\n" + "".join(f"  {line}\n" for line in lines) for name, lines in rules)


def cut(page):
    """Cuts the .wasm that is larger than Cloudflare takes; join.js puts it
    together again while it comes."""
    parts = {}
    for path in files_in(page):
        data = path.read_bytes()
        if len(data) <= LARGEST:
            continue
        name, kind = path.name.rsplit(".", 1)
        if path.parent != page or kind != "wasm":
            sys.exit(f"{path.name} is too large for Cloudflare, and nothing here can cut it")
        count = -(-len(data) // LARGEST)
        size = -(-len(data) // count)
        parts[path.name] = [f"{name}.{number}.{kind}" for number in range(count)]
        for number, part in enumerate(parts[path.name]):
            (page / part).write_bytes(data[number * size:(number + 1) * size])
        path.unlink()
    if not parts:
        return
    script = (PARTS / "join.js").read_bytes().replace(b"\r\n", b"\n")
    join = f"join.{hashlib.sha256(script).hexdigest()[:10]}.js"
    (page / join).write_bytes(script)
    whole = (page / "index.html").read_text("utf-8")
    asked = re.search(r'(?s)<script type="application/json" id="nsh-fetch">(.*?)</script>\n<script src="[^"]+"></script>\n', whole)
    if not asked:
        sys.exit("index.html does not ask for its files as this script expects")
    others = [name for name in json.loads(asked[1]) if name not in parts]
    head = asked[0].replace(asked[1], json.dumps(others)) + (
        f'<script type="application/json" id="kanisub-parts">{json.dumps(parts)}</script>\n<script src="{join}"></script>\n')
    (page / "index.html").write_bytes(whole.replace(asked[0], head).encode())


def licences(page, workspace):
    """All that docs/licensing.md wants given on, with a page that leads to it."""
    folder = page / "licences"
    folder.mkdir()
    sysroot = subprocess.run(["rustc", "--print", "sysroot"], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout.strip()
    for name, source in (
            ("KaniSub.txt", ROOT / "LICENSE"),
            ("CC0-1.0.txt", ROOT / "tools/win/licences/CC0-1.0.txt"),
            ("en_US.txt", ROOT / "crates/kanisub-core/data/README_en_US.txt"),
            ("rust-standard-library.html", pathlib.Path(sysroot) / "share/doc/rust/COPYRIGHT-library.html")):
        shutil.copyfile(source, folder / name)
    subprocess.run([sys.executable, str(ROOT / "tools/win/notices.py"), str(folder / "THIRD-PARTY-NOTICES.txt"), "--web", str(workspace)], check=True)
    shutil.copyfile(PARTS / "licences.html", folder / "index.html")
    named = set(re.findall(r'href="([^":]+)"', (folder / "index.html").read_text("utf-8")))
    if missing := {path.name for path in files_in(folder)} - named - {"index.html"}:
        sys.exit(f"tools/web/licences.html does not lead to {', '.join(sorted(missing))}")


def look(folder):
    """What is wrong with the folder: too large for Cloudflare, or it tells of this computer."""
    page, wrong = folder / "page", []
    files = files_in(page)
    wrong += [f"{path.name} has {path.stat().st_size:,} bytes, Cloudflare takes {LARGEST:,}" for path in files if path.stat().st_size > LARGEST]
    if len(files) > MOST_FILES:
        wrong.append(f"{len(files)} files, Cloudflare takes {MOST_FILES}")
    lines = (page / "_headers").read_text("utf-8").splitlines()
    if sum(line.startswith("/") for line in lines) > MOST_RULES or max(map(len, lines)) > LONGEST_LINE:
        wrong.append("_headers has more rules or longer lines than Cloudflare takes")
    wrong += [f"{path.name}: the folder of a user, at byte {at}" for path in files_in(folder) for at in paths.places(path.read_bytes())]
    if subprocess.run([sys.executable, str(ROOT / "tools/win/private.py"), str(folder)]).returncode:
        wrong.append("the files named above tell of this computer or its user")
    return wrong


def git(*words):
    return subprocess.run(["git", *words], cwd=ROOT, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout.strip()


def fill(stage, page, workspace):
    # Cloudflare packs by itself what it sends; the copies nsh packed would only be more files.
    shutil.copytree(page, stage / "page", ignore=shutil.ignore_patterns("*.br", "*.gz"))
    cut(stage / "page")
    licences(stage / "page", workspace)
    (stage / "page" / "_headers").write_bytes(headers(stage / "page").encode())
    shutil.copyfile(PARTS / "wrangler.jsonc", stage / "wrangler.jsonc")
    shutil.copyfile(PARTS / "serve.ps1", stage / "serve.ps1")
    version = re.search(r'(?m)^version = "(.+)"', (ROOT / "Cargo.toml").read_text("utf-8"))[1]
    commit = git("rev-parse", "--short", "HEAD") + ("+" if git("status", "--porcelain") else "")
    sizes = [path.stat().st_size for path in files_in(stage / "page")]
    fields = {"version": version, "commit": commit, "files": f"{len(sizes)}", "size": f"{sum(sizes) / 1e6:.0f}",
              "largest": f"{max(sizes) / 1e6:.1f}"}
    for source in sorted(PARTS.glob("*.th.*")):
        text = source.read_text("utf-8")
        for name, value in fields.items():
            text = text.replace("{" + name + "}", value)
        name = {"start.th.cmd": "ลอง KaniSub บนเครื่องนี้.cmd", "read-me.th.txt": "อ่านก่อน.txt"}[source.name]
        # Notepad knows the encoding by its mark; cmd would take that for a command.
        mark = b"" if source.suffix == ".cmd" else b"\xef\xbb\xbf"
        (stage / name).write_bytes(mark + text.replace("\r\n", "\n").replace("\n", "\r\n").encode())


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("--nsh", default=shutil.which("nsh"), help="the nsh program, 0.11.0")
    parser.add_argument("--to", type=pathlib.Path, default=ROOT / "dist" / "KaniSub-web")
    parser.add_argument("--page", type=pathlib.Path, help="a page tools/web.py has built already")
    args = parser.parse_args()
    to = args.to.resolve()
    # Only a folder this script made, or an empty one, is filled.
    if to.exists() and any(to.iterdir()) and not (to / "page" / "_headers").is_file():
        sys.exit(f"{to} was not made by this script, so it is left alone. Move it away or rename it, and run this again.")
    page = args.page
    if not page:
        page = ROOT / ".nsh" / "page" / "KaniSub"
        if code := web.build(args.nsh, page.parent):
            sys.exit(code)
    stage = ROOT / "target" / "web" / "folder"
    shutil.rmtree(stage, ignore_errors=True)
    stage.mkdir(parents=True)
    fill(stage, page, web.workspace())
    if wrong := look(stage):
        sys.exit("\n".join([*wrong, f"{to} was not changed."]))
    # The page is taken out whole, or files of the old one would be published
    # with the new. What else somebody put into the folder stays.
    shutil.rmtree(to / "page", ignore_errors=True)
    shutil.copytree(stage, to, dirs_exist_ok=True)
    files = files_in(to / "page")
    print(f"{to}\n{len(files)} files, {sum(path.stat().st_size for path in files):,} bytes; the largest is "
          f"{max(files, key=lambda path: path.stat().st_size).name}")


if __name__ == "__main__":
    # The names of its files are Thai.
    sys.stdout.reconfigure(encoding="utf-8")
    main()
