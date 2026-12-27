# Building KaniSub

How to build, check, measure and pack it. Only what is needed to try it is in the [README](../README.md#build-it-on-windows).

## Run

Needs Windows 10 or 11, [rustup](https://rustup.rs) and the Visual Studio C++ build tools with a Windows SDK. The right Rust version
installs itself. What Linux needs is [below](#linux). From the folder of the repository:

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

Builds what is checked out and fills `dist\KaniSub` with the program, FFmpeg, libass and the licenses. The folder works anywhere, on a Windows without
Rust or the Visual C++ runtime. Run it again after changes, with KaniSub closed.

## The packages

All steps of a release are in [releasing.md](releasing.md).

```
powershell -ExecutionPolicy Bypass -File tools\win\release.ps1
```

Makes the portable zip and the installer of what is committed, with their SHA-256 sums, in `dist\release`. The zip differs from the folder above only by `portable.txt`, which makes it keep its data beside itself. Needs [Inno Setup 6](https://jrsoftware.org/isdl.php).
It publishes nothing. [windows-warning.md](windows-warning.md) is what people are told about the warning of Windows.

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

`tools/linux/release.sh` makes the deb, the rpm, the AppImage, the portable `tar.gz` and the Flatpak of what is committed, with their SHA-256 sums, in `dist/release`.
Run it on Ubuntu 24.04, the oldest system they are for. It publishes nothing. It needs

```
sudo apt install dpkg-dev rpm squashfs-tools appstream desktop-file-utils librsvg2-common flatpak flatpak-builder
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user flathub org.gnome.Platform//51 org.gnome.Sdk//51
```

`tools/linux/try_package.py` installs one on a clean system, uses it and removes it. [linux-install.md](linux-install.md) is what people are told about installing them.

## The sources of the LGPL parts

```
python tools/lgpl_sources.py
```

Puts the exact source of every part of the packages that is under the LGPL, with the scripts that built it, into
`KaniSub-<version>-lgpl-sources.tar` in `dist/release`, checked against the commits and sums it was built from. It goes beside the packages of
each release ([why](licensing.md#lgpl-conditions)). It publishes nothing.

## The signatures

`python tools/sign.py --home <the folder of the key>` signs all that is in `dist/release` and checks it again. Only whoever has the key can do it: [releasing.md](releasing.md#7-sign).

## The web page

```
python tools/web.py
```

Builds it in `.nsh/page/KaniSub`, with nsh 0.11.0 on the path or given with `--nsh`. It needs clang: LLVM in its usual folder is found.
It edits subtitles; video and sound do not open there yet.

```
python tools/web_folder.py
```

Builds it and makes `dist/KaniSub-web`, a folder to put on [Cloudflare Workers](https://developers.cloudflare.com/workers/static-assets/) as files
alone. `page` in it has the page with its licenses and `_headers`, beside it are `wrangler.jsonc`, a read-me in Thai and a file to double-click
that shows the page on this computer. What of it is written by hand is in `tools/web`. The `.wasm`
is cut into parts of less than 5 MiB, which is all that dragging a folder to Cloudflare takes, and `join.js` puts them together while they come.
It publishes nothing, and stops when something is larger than Cloudflare takes or tells of the computer it was built on.

## Check

```
powershell -ExecutionPolicy Bypass -File tools\check.ps1
```

Gets FFmpeg and libass if they are not there, then runs formatting, lints, tests, the license rules (needs `cargo install cargo-deny --locked`), the notices of others, that no file holds the path of a user's folder, and builds the core and
the sound for the web. GitHub runs the same for every pull request ([check.yml](../.github/workflows/check.yml)).

## Measure

`python tools/measure.py --rows 100000 --bench page,type` measures the release build with large scripts; [nsh-findings.md](nsh-findings.md) has the
results and what they mean. With `--audio FILE` or `--video FILE` it opens that too, its sound played nowhere; `KANISUB_AUDIO=nowhere` does the same for any run.

## Icon

`crates/kanisub-ui/assets/logo/kanisub.svg` is the drawing, and `kanisub-small.svg` beside it the one up to 24 pixels. After a change to either,
`cargo run -p kanisub-ui --example icons` makes all sizes again.

## Layout

What is in the crates and where to change what: [architecture.md](architecture.md). Beside them, `tools` has checks, measurements and what makes the packages, and `docs` has studies,
decisions and plans.
