<img src="crates/kanisub-ui/assets/logo/kanisub.svg" width="72" height="72" alt="">

# KaniSub

**English** · [ไทย](README.th.md)

KaniSub is a free subtitle editor: write and translate lines, time them to the sound, style them, and see them on the video as you work. The menus are in English and Thai.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/kanisub-en-dark.webp">
  <img src="docs/images/kanisub-en-light.webp" alt="KaniSub with a video, its spectrum, the edit box and the subtitle grid">
</picture>

Version 0.1.0 is a first test version. Work on a copy of your subtitles, not on the only file you have.

## Get it

Everything is on the [releases page](https://github.com/Steper158X/KaniSub/releases).

| Your computer | File |
|---|---|
| Windows 10 or 11, 64-bit | `KaniSub-0.1.0-windows-x64-setup.exe`, or the `.zip` to use it without installing |
| Ubuntu 24.04, Debian 13 or later | `kanisub_0.1.0_amd64.deb`. [How to install it](docs/linux-install.md) |
| Fedora 40 or later | `kanisub-0.1.0-1.x86_64.rpm`. [How to install it](docs/linux-install.md) |
| Other Linux, 64-bit, with GTK 4.14 or later | `KaniSub-0.1.0-x86_64.AppImage`. [How to open it](docs/linux-install.md) |
| macOS | Coming soon |

KaniSub has no digital signature yet, so Windows warns when you open it for the first time. [What the warning means and what to do](docs/windows-warning.md).

## What it does

- **Subtitles**: opens and saves ASS, SSA, SRT and plain text, and takes subtitles out of MKV files. Files from Aegisub open as they are.
- **Timing**: lines against the waveform or the spectrum, with keyframes, snapping to scenes and a timing post-processor.
- **Video**: plays with the subtitles on the picture, to the exact frame. Tools on the picture move, rotate, scale and clip a line.
- **Translation**: the original stands beside your translation, with a count of what is done and a key to the next line that is not.
- **Thai**: rows break between words, and the spell checker knows Thai and English.
- **Lines wider than the picture**: they are marked, and one key breaks them.
- **Karaoke**: splits syllables, also Thai and kana, and times them on the waveform.
- **Fonts**: uses those attached to a video, and collects the ones a script needs.
- **Recovery**: a copy of unsaved work is written within a minute, and offered after a crash.

The hotkeys start out as Aegisub's. You can change them, or copy your own from Aegisub, in Tools > Preferences.

## What it does not do yet

- Lua scripts, and karaoke templates and effects made with them
- Changing the resolution of a whole script, colour matrices and HDR
- MicroDVD, TTXT and EBU STL files, and changing the frame rate of subtitles
- Picking a colour or a font for part of a line from a dialog. Tags typed by hand work.
- Saving a frame as a picture, the sound of a line, keyframes or timecodes to a file
- A styling assistant and a thesaurus
- Video and sound in a browser. The web version can only be built from the source so far, and edits subtitles alone.

## Beside Aegisub

Both programs were measured on the same computer with the same files. It is one computer, so take this as a hint, not a promise.

| | Aegisub 3.5.1 | KaniSub |
|---|---:|---:|
| Start the program | 856 ms (15 times) | 472 ms (6 times) |
| Open 100,000 lines | 357 ms (5 times) | 77 ms (42 times) |
| Shift the times of 100,000 lines | 42 ms (5 times) | 12 ms (80 times) |
| Two hours of FLAC, until the sound is seen | 4.27 s (once) | 0.41 s (7 times) |
| Jump far in a 1080p video | 166 ms (20 times) | 60 ms (100 times) |

The values are medians; those that say "once" were measured a single time. The computer has a Ryzen 9 5900X, an RTX 3080 Ti and 32 GB of memory, with Windows 11 and other programs running. The video is H.264 with a keyframe every ten seconds. The two times for media count from starting the program or from the command until it is drawn. How all this was measured, and where KaniSub misses its own goals, is in [docs/performance.md](docs/performance.md) (in Thai).

## Build it on Windows

You need [rustup](https://rustup.rs), Python, and Visual Studio's C++ build tools with a Windows SDK and ninja. In PowerShell, from this folder:

```
powershell -ExecutionPolicy Bypass -File tools\ffmpeg\fetch.ps1
powershell -ExecutionPolicy Bypass -File tools\libass\fetch.ps1
cargo run --release
```

The first build takes a few minutes. Linux, the web version, tests and packages are in [docs/building.md](docs/building.md).

## Help with it

Everybody is welcome, in English or Thai. [CONTRIBUTING.md](CONTRIBUTING.md) says how, whether you change the code ([where things are](docs/architecture.md)), translate the interface into your language, or only try KaniSub on your computer and [say how it went](https://github.com/Steper158X/KaniSub/issues/new/choose).

## Read more

- [CHANGELOG.md](CHANGELOG.md): what is new in each version
- [CONTRIBUTING.md](CONTRIBUTING.md): how to report a fault and send a change
- [SECURITY.md](SECURITY.md): how to report a security problem in private
- [docs](docs): studies, measurements and decisions, mostly in Thai

## Licence

KaniSub is under the [Apache License 2.0](LICENSE). FFmpeg and FriBidi, which come with it, are under the LGPL; their exact source is beside each release. Icons are from [Lucide](https://lucide.dev) (ISC).

KaniSub is a project of its own, not made or endorsed by the Aegisub project. Parts of its code are ported from [Aegisub](https://github.com/TypesettingTools/Aegisub) under the ISC and BSD licences; the notices come with the program in `THIRD-PARTY-NOTICES.txt`. We thank the developers of Aegisub for their work.
