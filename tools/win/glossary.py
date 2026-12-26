"""How much a glossary is felt while one types and scrolls in the translation view, and when a file
opens, on a desktop that is never shown. All lines are translated and have one or two words of the
glossary in their original; every fifth line lacks one of them in the translation.

    python tools/win/glossary.py [exe] [--against other.exe] [--rows 20000] [--entries 2000] [--repeat 3]
"""
import argparse
import concurrent.futures
import json
import os
import pathlib
import random
import shutil
import statistics
import sys
import time

sys.path[:0] = [str(pathlib.Path(__file__).parent), str(pathlib.Path(__file__).parents[1])]
from drive import OUT, ROOT, Hidden, enter

HEAD = """[Script Info]
ScriptType: v4.00+
PlayResX: 1920
PlayResY: 1080

[V4+ Styles]
Format: Name, Fontname, Fontsize
Style: Default,Tahoma,60

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""
SAID = ["We have to reach {} before dawn.", "Who told you about {} and {}?", "{\\i1}{}{\\i0} is not what it was.", "I saw {} with {} yesterday."]
THAI = ["เราต้องไปถึง{}ก่อนรุ่งสาง", "ใครบอกคุณเรื่อง{}กับ{}", "{\\i1}{}{\\i0} ไม่เหมือนเดิมแล้ว", "เมื่อวานฉันเห็น{}อยู่กับ{}"]


def names(count):
    chance = random.Random(5)
    parts = ["ka", "lor", "en", "mi", "dra", "vel", "tho", "ran", "sei", "bur", "os", "ith"]
    sounds = ["กา", "ลอร์", "เอน", "มี", "ดรา", "เวล", "โธ", "รัน", "เซย์", "เบอร์", "ออส", "อิธ"]
    found = {}
    while len(found) < count:
        at = [chance.randrange(len(parts)) for _ in range(chance.choice((2, 3, 3, 4)))]
        found["".join(parts[n] for n in at).capitalize()] = "".join(sounds[n] for n in at)
    return list(found.items())


def put(text, words):
    for word in words:
        text = text.replace("{}", word, 1)
    return text


def series(folder, rows, entries):
    """A script, its original, and a glossary, as KaniSub keeps them."""
    folder.mkdir(parents=True, exist_ok=True)
    all_names, chance = names(entries), random.Random(9)
    clock = lambda ms: f"{ms // 3600000}:{ms // 60000 % 60:02}:{ms // 1000 % 60:02}.{ms // 10 % 100:02}"
    done, original, links = [], [], []
    for row in range(rows):
        kind = row % len(SAID)
        two = [chance.choice(all_names) for _ in range(2)]
        thai = [two[0][1], "มัน" if row % 5 == 0 else two[1][1]] if row % 10 else ["ที่นั่น", "มัน"]
        start, end = row * 1500, row * 1500 + 1400
        begin = f"Dialogue: 0,{clock(start)},{clock(end)},Default,{all_names[row % 12][0]},0,0,0,,"
        original.append(begin + put(SAID[kind], [name for name, _ in two]))
        done.append(begin + put(THAI[kind], thai))
        links.append(f"Line: {start},{end},00000000,0,{row}")
    (folder / "Lines - 01.ass").write_text(HEAD + "\n".join(done) + "\n", "utf-8")
    (folder / "Lines - 01.ass.kanisub").write_text(
        HEAD + "\n".join(original) + f"\n\n[KaniSub Translation]\nVersion: 1\nName: x\nOriginals: {rows}\nLines: {rows}\n" + "\n".join(links) + "\n", "utf-8")
    glossary = {"kanisub_glossary": 1, "words": [{"word": word, "translation": thai, "kind": "name"} for word, thai in all_names[12:]],
                "characters": [{"names": word, "translation": thai, "self": "ฉัน", "others": "คุณ"} for word, thai in all_names[:12]]}
    return json.dumps(glossary, ensure_ascii=False)


def run(exe, bench, how, glossary, folder):
    enter()
    data = OUT / "data-glossary"
    shutil.rmtree(data, ignore_errors=True)
    data.mkdir(parents=True)
    (data / "storage.json").write_text(json.dumps({"language": "en", "layout": "translation"}), "utf-8")
    file, out = folder / "Lines.glossary.kanisub", data / "result.json"
    file.unlink(missing_ok=True)
    if how == "glossary":
        file.write_text(glossary, "utf-8")
    env = os.environ | {"KANISUB_DATA": str(data), "KANISUB_BACKGROUND": "1", "KANISUB_AUDIO": "nowhere", "KANISUB_BENCH": bench,
                        "KANISUB_BENCH_OUT": str(out), "KANISUB_BENCH_TIMES": "150", "KANISUB_LIBASS": str(ROOT / ".tools/libass/bin"), "RUST_LOG": "warn"}
    began = time.time()
    with open(data / "log.txt", "wb") as log:
        program = Hidden([str(exe), str(folder / "Lines - 01.ass")], env, log)
        while program.poll() is None and time.time() < began + 60:
            time.sleep(.02)
        program.kill()
        program.wait()
    result = json.loads(out.read_text("utf-8"))
    return result["result"] | {"ready": result["ready_at"] - began * 1000}


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("exe", nargs="?", type=pathlib.Path, default=ROOT / "target/quick/kanisub.exe")
    ask.add_argument("--against", type=pathlib.Path)
    ask.add_argument("--bench", default="type,scroll")
    ask.add_argument("--rows", type=int, default=20000)
    ask.add_argument("--entries", type=int, default=2000)
    ask.add_argument("--repeat", type=int, default=3)
    args = ask.parse_args()
    folder = OUT / "series"
    glossary = series(folder, args.rows, args.entries)
    ways = [("before", args.against, "none")] if args.against else []
    ways += [("none", args.exe, "none"), ("glossary", args.exe, "glossary")]
    found = {}
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        for _ in range(args.repeat):
            for bench in args.bench.split(","):
                for name, exe, how in ways:
                    result = pool.submit(run, exe.resolve(), bench, how, glossary, folder).result()
                    found.setdefault((bench, name), []).append(result)
    for (bench, name), results in found.items():
        of = {part: [result[part] for result in results] for part in ("p50", "p95", "max", "ready")}
        print(f"{bench:<7} {name:<9}" + "  ".join(f"{part} {statistics.median(all):6.2f} ({min(all):.2f}–{max(all):.2f})" for part, all in of.items()))


if __name__ == "__main__":
    main()
