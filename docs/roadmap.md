# What is left to do in KaniSub

Version 0.1.0 can already be used for translating, timing, karaoke and the tools on the picture. The reasons behind each part are in [decisions](decisions). This page only has what is not done yet, and the order can still change. If you want to help with something here, open an issue to talk about it first ([CONTRIBUTING.md](../CONTRIBUTING.md)).

## Every piece of work must pass

1. `tools/check.ps1` or `tools/check.sh`
2. The UI thread does not read files, decode media, or loop over every line for a keystroke
3. New texts are in both Thai and English, and the screen looks right in both the light and the dark theme
4. Work that affects speed comes with measurements as in [performance.md](performance.md)
5. New dependencies meet the rules in [licensing.md](licensing.md), and ported code has all its notices

## Desktop

### T-2 Resampling and matrices

- **Scope**: change the resolution of a whole file, and warn about HDR
- **See in Aegisub**: `src/resolution_resampler.cpp`, `libaegisub/common/ycbcr.cpp`
- **Done when**: the results match Aegisub's on the sample files

### T-5 Lua automation

- **Scope**: compare `mlua` with `omnilua` using real scripts, then make Aegisub's API
- **See in Aegisub**: `src/auto4_lua.cpp`, `src/auto4_lua_assfile.cpp`, `src/auto4_lua_dialog.cpp`, `automation/include/`
- **Done when**: the scripts that come with Aegisub give the same results; a script that hangs can be canceled

### T-6 The other file formats, and filters

- **Scope**: MicroDVD, TTXT, EBU STL, changing the fps
- **See in Aegisub**: `src/subtitle_format_microdvd.cpp`, `src/subtitle_format_ttxt.cpp`, `src/subtitle_format_ebu3264.cpp`, `src/export_framerate.cpp`
- **Done when**: the sample files come back the same after a round trip

### T-7 Changing colors, and a thesaurus

- **Scope**: choosing the color scheme of the spectrum, changing colors one by one, a Thai and English thesaurus
- **See in Aegisub**: `src/preferences.cpp`, `libaegisub/common/thesaurus.cpp`
- **Done when**: changed colors meet the rule for being readable, or there is a warning

### T-8 The other commands

- **Scope**: picking a color and a font for the selected text, saving and copying a picture from the video, saving the audio of a line, saving keyframes and timecodes, the aspect ratio, a styling assistant
- **See in Aegisub**: `src/command/edit.cpp`, `src/command/video.cpp`, `src/command/audio.cpp`, `src/dialog_styling_assistant.cpp`
- **Done when**: every command in [features.md](aegisub/features.md) that is not skipped is there

### macOS

- **Scope**: windows, video, audio and packages
- **Done when**: it does as much as on Windows and Linux

## Web

### W-1 Open the app on the web

- **Scope**: `kanisub-web` with `Files`, `Store` (OPFS), `Jobs`; subtitles can be edited without media
- **See in Aegisub**: nothing
- **Done when**: opening, editing and saving work in Chrome, Firefox and Safari; no extra OS windows; typing ≤ 4 ms

### W-2 Audio on the web

- **Scope**: Symphonia, waveform peaks in a Worker, sound output
- **See in Aegisub**: nothing
- **Done when**: 2 hours of audio do not freeze the page for more than 50 ms

### W-3 Video on the web

- **Scope**: splitting MKV and MP4, WebCodecs, exact frames, saying which codecs cannot be played
- **See in Aegisub**: nothing
- **Done when**: frame numbers match the desktop's in files with constant and with variable frame rates and with B-frames, such as those `tools/bench/compare_video.py` checks

### W-4 Drawing subtitles on the web

- **Scope**: libass as WASM in a separate file, fonts added by the user
- **See in Aegisub**: nothing
- **Done when**: the picture matches the desktop's with the same fonts; the way to build it and the source are there, as the LGPL asks

### W-5 Hotkeys on the web

- **Scope**: a set of keys in place of those the browser keeps for itself
- **See in Aegisub**: nothing
- **Done when**: every command of the first version can be reached without clashing with the browser
