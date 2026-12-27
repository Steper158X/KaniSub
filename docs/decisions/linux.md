# KaniSub on Linux

- **The window**: uses `nsh-platform-linux`, which draws with GTK 4, and not GPUI, for the same reasons as [nsh on Windows](stay-on-nsh.md). `crates/kanisub` has one program, and what differs is in `src/windows` and `src/linux`.
- **The video picture**: a widget of our own (`src/linux/screen.rs`) gives the pixels to GTK as a texture without copying. The picture and the subtitles are separate layers, as on Windows. The layer of the subtitles lies between pixels, and there GTK 4.14 (Ubuntu 24.04) draws a scaled texture about 1 % too wide, soft, and with its end cut off. So it is a plain texture, and in a picture below half its size it is moved to whole pixels.
- **Video is decoded by the CPU**: on Windows the graphics card is used through Direct3D. VAAPI on Linux is not done yet, because there is no computer to try it on. "Video Details" says what is decoding.
- **Audio**: `cpal` talks to PulseAudio, which PipeWire answers too, and to ALSA if there is none. The queue is set to 50 ms, because the usual value of the sound server is 2 seconds, and the sound would go on after pressing stop.
- **Fonts**: asks Fontconfig, as libass does. The way a face is chosen is ported from libass, so a font the program says is there is the one that is really drawn.
- **New scripts**: use Tahoma if it is there, and otherwise the font that computer uses for Thai. Without this, every new script would begin with a warning that a font is missing.
- **Keys**: the numeric keypad and `Ctrl+Q` are read from the window before nsh, as on Windows (`src/linux/keys.rs`).
- **Folders**: the settings and the recovery files are in `$XDG_DATA_HOME/io.github.steper158x.KaniSub` (usually `~/.local/share`), and what can be made again in `$XDG_CACHE_HOME/io.github.steper158x.KaniSub` (usually `~/.cache`). If `KANISUB_DATA` is set, or it is [portable](portable-data.md), everything is in one folder.
- **Open and save**: uses the desktop's dialogs through GTK, which asks the portal if there is one.

## Tried, and how to check it again

- `tools/check.sh` does what `tools/check.ps1` does.
- `tools/linux/shots.py` takes pictures of all the dialogs in an invisible X server.
- Audio was measured with PipeWire 1.0.5 and an output that is not a sound card: the first sample is sent 8.7 ms after play, it is heard after 39 ms, and after ten seconds the clock is off by 0.6 ms (`examples/silent.rs`).
- **Open and save**: tried with GTK's own dialogs and through the portal, with Thai file names and with spaces.
- **Recovery**: the program was killed with `kill -9` after a copy had been written. The next start offers to restore it.
- **No sound device**: after pressing play, the status bar says why it cannot play.

## Speed

`xvfb-run -a python3 tools/measure.py --rows 100000 --bench start,open,type,page` on 2026-12-26 in WSL 2 on a Ryzen 9 5900X, in ms. In brackets is the range of the medians of five runs.

| Work with 100,000 lines | Linux | Windows |
|---|---:|---:|
| Start the program with the file | 395 (372–546) | 350 |
| Open the file | 73 (66–79) | 88 |
| Type | 13.2 (13.0–13.4) | 3.8 |
| Scroll one page | 15.6 (15.5–16.7) | 4.9 |

**These numbers are from a virtual machine without a real screen or a graphics card.** GTK therefore paints every pixel of the 1920×1080 window with the CPU, and another program was running on the same computer. Typing and paging are slower than a real computer should be, but nobody has measured that yet. The Windows column is from the [first round](../nsh-findings.md). A later round of measuring gave 4.1–4.9 ms for typing ([performance.md](../performance.md#typing-with-media-open-the-cause-and-the-result-of-the-fix)).

## Not tried yet

A real screen, a real graphics card, a real sound device, Wayland on GNOME or KDE, screens scaled by a fraction, and typing Thai through IBus or Fcitx.
