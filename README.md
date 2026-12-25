# KaniSub

A subtitle editor for Windows, written in Rust on [Native Shell](https://nsh.dev) (nsh). Early work: scripts open, edit and
save, and lines are timed against the sound of audio and video files; the picture is a test signal until video is in.

## Run

Needs Windows 10 or 11, [rustup](https://rustup.rs) and the Visual Studio C++ build tools with a Windows SDK. The right Rust version
installs itself. From this folder:

```
cargo run --release
```

The first build takes a few minutes. A script and a sound can be given on the command line: `cargo run --release -- subtitles.ass episode.mkv`.

Theme and language are in the View menu.

AAC, Opus, AC-3 and the sound of video files need FFmpeg, which is not in the repository. This puts an LGPL build of it in `.tools`:

```
powershell -ExecutionPolicy Bypass -File tools\ffmpeg\fetch.ps1
```

From the source tree KaniSub finds it when `KANISUB_FFMPEG` names the folder `.tools\ffmpeg\bin`; an installed one looks in `ffmpeg` beside the
program. Without it KaniSub starts and says what is missing when such a file is opened.

## Check

```
powershell -ExecutionPolicy Bypass -File tools\check.ps1
```

Gets FFmpeg if it is not there, then runs formatting, lints, tests, the licence rules (needs `cargo install cargo-deny --locked`) and builds the core and
the sound for the web.

## Measure

`python tools/measure.py --rows 100000 --bench page,type` measures the release build with large scripts; `docs/nsh-findings.md` has the
results and what they mean. With `--audio FILE` it opens a sound too, played nowhere; `KANISUB_AUDIO=nowhere` does the same for any run.

## Layout

| Path | |
|---|---|
| `crates/kanisub-core` | Scripts, editing, undo, search, times, waveform peaks. No interface, no operating system. |
| `crates/kanisub-media` | Sound: decoding with Symphonia and FFmpeg, peaks, spectrum, playing. Video: exact pictures by number or time. No interface. |
| `crates/kanisub-ui` | The interface. `src/platform` holds everything that differs between machines. |
| `crates/kanisub` | The Windows program, on nsh's own Direct2D backend. |
| `crates/kanisub-gpui` | The same interface on nsh's GPUI backend, for comparison. |
| `tools` | Checks and measurements. |
| `docs` | Studies, decisions and plans, in Thai. |

## Licence

Apache-2.0, see [LICENSE](LICENSE). Icons are from [Lucide](https://lucide.dev) (ISC), see `crates/kanisub-ui/assets/icons/LICENSE`.
