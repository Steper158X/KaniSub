"""The pictures of tools/win/shots.py on Linux, in target/look/p.

    python3 tools/linux/shots.py [find select shift post ...]
"""
import pathlib
import runpy

import drive  # noqa: F401  The one beside this file, before the other looks for its own.

if __name__ == "__main__":
    runpy.run_path(str(pathlib.Path(__file__).parents[1] / "win" / "shots.py"), run_name="__main__")
