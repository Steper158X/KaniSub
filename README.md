<img src="crates/kanisub-ui/assets/logo/kanisub.svg" width="96" height="96" alt="">

# KaniSub

A subtitle editor for Windows and Linux, written in Rust on [Native Shell](https://nsh.dev) (nsh). Early work: scripts open, edit and
save, lines are timed against the sound of audio and video files, videos play with the subtitles on the picture,
a translation is written beside its original, and subtitles are taken out of MKV files.

## Run

Needs Windows 10 or 11, [rustup](https://rustup.rs) and the Visual Studio C++ build tools with a Windows SDK. The right Rust version
installs itself. What Linux needs is [below](#linux). From this folder:

```
cargo run --release
```

The first build takes a few minutes. A script and a video or a sound can be given on the command line: `cargo run --release -- subtitles.ass episode.mkv`.

Theme and language are in the View menu.

Videos, their sound, AAC, Opus and AC-3 need FFmpeg, which is not in the repository. This puts an LGPL build of it in `.tools`:

```
powershell -ExecutionPolicy Bypass -File tools\ffmpeg\fetch.ps1
```

Subtitles are drawn by libass. This builds it there from its source, which needs Visual Studio's C++ tools, ninja and Python and takes a few
minutes:

```
powershell -ExecutionPolicy Bypass -File tools\libass\fetch.ps1
```

`cargo run` finds both. A program started otherwise finds them when `KANISUB_FFMPEG` and `KANISUB_LIBASS` name the folders `.tools\ffmpeg\bin` and
`.tools\libass\bin`; an installed one looks in `ffmpeg` and `libass` beside itself. Without them KaniSub starts and says what is missing.

## A folder to open with a double click

```
powershell -ExecutionPolicy Bypass -File tools\win\portable.ps1
```

Builds what is checked out and fills `dist\KaniSub` with the program, FFmpeg, libass and the licences. The folder works anywhere, on a Windows without
Rust or the Visual C++ runtime. Run it again after changes, with KaniSub closed.

## The packages

```
powershell -ExecutionPolicy Bypass -File tools\win\release.ps1
```

Makes the zip and the installer of what is committed, with their SHA-256 sums, in `dist\release`. Needs [Inno Setup 6](https://jrsoftware.org/isdl.php).
It publishes nothing. `docs/download-page.md` has what to tell people about the warning of Windows.

## Linux

Needs GTK 4.14 or later, as Ubuntu 24.04 and Fedora 40 have it, [rustup](https://rustup.rs) and, on Ubuntu:

```
sudo apt install build-essential pkg-config libgtk-4-dev libasound2-dev meson ninja-build nasm
tools/ffmpeg/fetch.sh
tools/libass/fetch.sh
cargo run --release
```

`tools/check.sh` is the check there. Its tests want the Noto, DejaVu and Liberation fonts, and an X server, which can be an invisible one:
`xvfb-run -a tools/check.sh`. `python3 tools/linux/shots.py` takes the pictures of the dialogs in one of its own.

`tools/linux/release.sh` makes the deb, the rpm and the AppImage of what is committed, with their SHA-256 sums, in `dist/release`. Run it on Ubuntu 24.04,
the oldest system they are for, with `sudo apt install dpkg-dev rpm squashfs-tools appstream desktop-file-utils`. It publishes nothing.
`tools/linux/try_package.py` installs one on a clean system, uses it and removes it.

## Check

```
powershell -ExecutionPolicy Bypass -File tools\check.ps1
```

Gets FFmpeg and libass if they are not there, then runs formatting, lints, tests, the licence rules (needs `cargo install cargo-deny --locked`) and builds the core and
the sound for the web.

## Measure

`python tools/measure.py --rows 100000 --bench page,type` measures the release build with large scripts; `docs/nsh-findings.md` has the
results and what they mean. With `--audio FILE` or `--video FILE` it opens that too, its sound played nowhere; `KANISUB_AUDIO=nowhere` does the same for any run.

## Icon

`crates/kanisub-ui/assets/logo/kanisub.svg` is the drawing, and `kanisub-small.svg` beside it the one up to 24 pixels. After a change to either,
`cargo run -p kanisub-ui --example icons` makes all sizes again.

## Layout

| Path | |
|---|---|
| `crates/kanisub-core` | Scripts, editing, undo, search, times, waveform peaks. No interface, no operating system. |
| `crates/kanisub-media` | Sound: decoding with Symphonia and FFmpeg, peaks, spectrum, playing. Video: exact pictures by number or time, with the subtitles libass draws. No interface. |
| `crates/kanisub-ui` | The interface. `src/platform` holds everything that differs between machines. |
| `crates/kanisub` | The program, on nsh's own backends: Direct2D in `src/windows`, GTK 4 in `src/linux`. |
| `crates/kanisub-gpui` | The same interface on nsh's GPUI backend, for comparison. |
| `tools` | Checks and measurements. |
| `docs` | Studies, decisions and plans, in Thai. |

## Licence

Apache-2.0, see [LICENSE](LICENSE). Icons are from [Lucide](https://lucide.dev) (ISC), see `crates/kanisub-ui/assets/icons/LICENSE`.
