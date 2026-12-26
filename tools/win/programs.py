"""How much an AI program is felt while one types and scrolls in the translation view, on a desktop
that is never shown. The program reads all lines in parts and hands in 2,000 proposals at once, again
and again, ten questions a second, more than any AI has.

    python tools/win/programs.py [exe] [--rows 20000] [--repeat 1]
"""
import argparse
import concurrent.futures
import json
import os
import pathlib
import shutil
import statistics
import subprocess
import sys
import threading
import time

sys.path[:0] = [str(pathlib.Path(__file__).parent), str(pathlib.Path(__file__).parents[1])]
import measure
from drive import OUT, ROOT, Hidden, enter


class Client:
    """What an AI program is to KaniSub, without the AI."""

    def __init__(self, exe, data):
        self.program = subprocess.Popen([str(exe), "mcp"], stdin=subprocess.PIPE, stdout=subprocess.PIPE,
                                        env=os.environ | {"KANISUB_DATA": str(data)}, creationflags=subprocess.CREATE_NO_WINDOW)
        self.ask("initialize", protocolVersion="2025-11-25", capabilities={}, clientInfo={"name": "measure", "version": "1"})

    def ask(self, method, **params):
        self.program.stdin.write((json.dumps({"jsonrpc": "2.0", "id": 1, "method": method, "params": params}) + "\n").encode())
        self.program.stdin.flush()
        return json.loads(self.program.stdout.readline())["result"]

    def call(self, tool, **arguments):
        result = self.ask("tools/call", name=tool, arguments=arguments)
        text = result["content"][0]["text"]
        if result["isError"]:
            raise RuntimeError(text)
        return json.loads(text)

    def close(self):
        self.program.kill()
        self.program.wait()


def work(exe, data, is_over, times, only_once):
    client = None
    try:
        client = Client(exe, data)
        while not is_over.is_set():
            try:
                [now] = client.call("get_open_subtitles")["open"]
                if now["lines"] > 2000:  # The file is open by now.
                    script = now["script"]
                    break
            except (RuntimeError, ValueError):
                pass
            time.sleep(.02)
        lines, start = [], 1
        while start and not is_over.is_set():
            began = time.perf_counter()
            part = client.call("read_lines", script=script, which="all", count=200, **{"from": start})
            times["read 200"].append(time.perf_counter() - began)
            start = part["next"]
            lines += part["lines"]
            if len(lines) >= 2000:
                began = time.perf_counter()
                answer = client.call("propose_translations", script=script, translations=[
                    {"line": line["line"], "text": f"คำแปลของบรรทัดที่ {line['number']}"} for line in lines[:2000]])
                times["propose 2,000"].append(time.perf_counter() - began)
                assert answer["kept"] == 2000, answer
                if only_once:
                    return
                lines, start = [], start or 1
            # The bench waits for a moment in which nothing is drawn.
            is_over.wait(.1 if not only_once else 0)
    except (json.JSONDecodeError, OSError, RuntimeError) as error:
        if not is_over.is_set():
            print("the client:", error)
    finally:
        if client:
            client.close()


def run(exe, bench, rows, how, times):
    enter()
    data = OUT / f"data-programs-{how}"
    shutil.rmtree(data, ignore_errors=True)
    data.mkdir(parents=True)
    (data / "storage.json").write_text(json.dumps({"language": "en", "layout": "translation", "ai_programs": str(how != "off").lower()}), "utf-8")
    script = data / "lines.ass"
    shutil.copy(measure.sample(rows), script)
    out = data / "result.json"
    env = os.environ | {"KANISUB_DATA": str(data), "KANISUB_BACKGROUND": "1", "KANISUB_AUDIO": "nowhere", "KANISUB_BENCH": bench,
                        "KANISUB_BENCH_OUT": str(out), "KANISUB_BENCH_TIMES": "150", "KANISUB_LIBASS": str(ROOT / ".tools/libass/bin"), "RUST_LOG": "warn"}
    is_over = threading.Event()
    began = time.time()
    with open(data / "log.txt", "wb") as log:
        program = Hidden([str(exe), str(script)], env, log)
        client = threading.Thread(target=work, args=(exe, data, is_over, times, how == "waiting"))
        if how != "off":
            client.start()
        while program.poll() is None and time.time() < began + 60:
            time.sleep(.05)
        is_over.set()
        program.kill()
        program.wait()
        if how != "off":
            client.join()
    result = json.loads(out.read_text("utf-8"))
    return result["result"], result["ready_at"] - began * 1000


def main():
    ask = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ask.add_argument("exe", nargs="?", type=pathlib.Path, default=ROOT / "target/quick/kanisub.exe")
    ask.add_argument("--bench", default="type,scroll")
    ask.add_argument("--how", default="off,waiting,busy", help="no program; one that proposed and left; one that goes on")
    ask.add_argument("--rows", type=int, default=20000)
    ask.add_argument("--repeat", type=int, default=1)
    args = ask.parse_args()
    found, times = {}, {"read 200": [], "propose 2,000": []}
    with concurrent.futures.ThreadPoolExecutor(1) as pool:
        for _ in range(args.repeat):
            for bench in args.bench.split(","):
                for how in args.how.split(","):
                    result, _ = pool.submit(run, args.exe.resolve(), bench, args.rows, how, times).result()
                    found.setdefault((bench, how), []).append(result)
    for (bench, how), results in found.items():
        of = {name: statistics.median(result[name] for result in results) for name in ("p50", "p95", "max")}
        print(f"{bench:<7} {how:<8} " + "  ".join(f"{name} {value:6.2f}" for name, value in of.items()) + f"  n {sum(r['n'] for r in results)}")
    for what, all in times.items():
        if all:
            print(f"{what}: median {statistics.median(all) * 1000:.0f} ms, most {max(all) * 1000:.0f} ms, n {len(all)}")


if __name__ == "__main__":
    main()
