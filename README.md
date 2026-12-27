<img src="crates/kanisub-ui/assets/logo/kanisub.svg" width="72" height="72" alt="">

# KaniSub

**English** · [ไทย](README.th.md)

KaniSub is a free subtitle editor: write and translate lines, time them to the sound, style them, and see them on the video as you work. The menus are in English and Thai.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/kanisub-en-dark.webp">
  <img src="docs/images/kanisub-en-light.webp" alt="KaniSub with a video, its spectrum, the edit box and the subtitle grid">
</picture>

Version 0.2.0 is still a test version. Work on a copy of your subtitles, not on the only file you have.

## Get it

Everything is on the [releases page](https://github.com/Steper158X/KaniSub/releases).

| Your computer | File |
|---|---|
| Windows 10 or 11, 64-bit | `KaniSub-0.2.0-windows-x64-setup.exe` |
| Windows, without installing | `KaniSub-0.2.0-windows-x64-portable.zip`, which keeps its settings in its own folder |
| Ubuntu 24.04, Debian 13 or later | `kanisub_0.2.0_amd64.deb`. [How to install it](docs/linux-install.md) |
| Fedora 40 or later | `kanisub-0.2.0-1.x86_64.rpm`. [How to install it](docs/linux-install.md) |
| Other Linux, 64-bit, with GTK 4.14 or later | `KaniSub-0.2.0-x86_64.AppImage`. [How to open it](docs/linux-install.md) |
| Any Linux with Flatpak, 64-bit | `KaniSub-0.2.0-x86_64.flatpak`. [How to install it](docs/linux-install.md#flatpak) |
| Linux, without installing | `KaniSub-0.2.0-linux-x64-portable.tar.gz`, which keeps its settings in its own folder |
| macOS | Coming soon |

Windows does not know KaniSub yet and warns when you open it for the first time. [What the warning means and what to do](docs/windows-warning.md). If you want to be sure that a file comes from here, [check it](docs/verify-downloads.md).

## What it does

- **Subtitles**: opens and saves ASS, SSA, SRT and plain text, and takes subtitles out of MKV files. Files from Aegisub open as they are.
- **Timing**: lines against the waveform or the spectrum, with keyframes, snapping to scenes and a timing post-processor.
- **Video**: plays with the subtitles on the picture, to the exact frame. Tools on the picture move, rotate, scale and clip a line.
- **Translation**: the original stands beside your translation, with a count of what is done and a key to the next line that is not.
- **A glossary for each series**: names, places and terms with their translation, and how each character speaks. It is shown at the line you translate, and marks lines that do not follow it.
- **Proposals from an AI app** such as Claude, Codex or Gemini CLI, through MCP, if you turn it on. Each waits beside its line until you take it, change it or throw it away.
- **Check before handing over**: one list of everything still wrong, from times that overlap to lines not translated.
- **Several files**: each opens in a tab of the same window.
- **Thai**: rows break between words, and the spell checker knows Thai and English.
- **Lines wider than the picture**: they are marked, and one key breaks them.
- **Karaoke**: splits syllables, also Thai and kana, and times them on the waveform.
- **Fonts**: uses those attached to a video, and collects the ones a script needs.
- **Recovery**: a copy of unsaved work is written within a minute, and offered after a crash.

The layout and the hotkeys are familiar if you have made subtitles before. You can change the hotkeys, or copy your own from Aegisub, in Tools > Preferences.

## What leaves your computer

Nothing, until you turn on one of these two. Both are off to begin with.

- **MCP** (Preferences > MCP): the AI app you connect reads the subtitles you have open and the glossary entries they need, and sends the text to its AI service, unless its AI runs on your computer. KaniSub itself talks only to that app on your computer. What the service does with the text is up to its own terms, so leave this off for work you may not pass on.
- **Check for new versions** (Preferences > General): KaniSub asks GitHub once a day for the list of its versions. It sends nothing about you or your files; as with every connection, GitHub sees your IP address. Help > Check for Updates… asks once, right then. Nothing is downloaded or installed by itself.

## What it does not do yet

- Lua scripts, and karaoke templates and effects made with them
- Changing the resolution of a whole script, color matrices and HDR
- MicroDVD, TTXT and EBU STL files, and changing the frame rate of subtitles
- Picking a color or a font for part of a line from a dialog. Tags typed by hand work.
- Saving a frame as a picture, the sound of a line, keyframes or timecodes to a file
- A styling assistant and a thesaurus
- Video and sound in a browser. The web version can only be built from the source so far, and edits subtitles alone.

## How fast it is

KaniSub starts in 0.47 seconds, opens a file of 100,000 lines in 77 ms, shows the waveform of a two-hour FLAC 0.41 seconds after the start, and jumps far in a 1080p video in 60 ms. These are medians from one computer (Ryzen 9 5900X, RTX 3080 Ti, 32 GB of memory, Windows 11, other programs running), so take them as a hint, not a promise. [docs/performance.md](docs/performance.md) says how they were measured, and where KaniSub misses its own goals.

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
- [docs](docs): measurements, decisions, and how the code is laid out

## License

KaniSub is under the [Apache License 2.0](LICENSE). FFmpeg and FriBidi, which come with it, are under the LGPL; their exact source is beside each release. Icons are from [Lucide](https://lucide.dev) (ISC).

KaniSub is a project of its own, not made or endorsed by the Aegisub project. Parts of its code are ported from [Aegisub](https://github.com/TypesettingTools/Aegisub) under the ISC and BSD licenses; the notices come with the program in `THIRD-PARTY-NOTICES.txt`. We thank the developers of Aegisub for their work.
