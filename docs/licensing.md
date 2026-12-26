# Licenses

KaniSub is published under Apache-2.0. This document says how much of Aegisub's code may be used, and which libraries are allowed.

The author read the licenses in the files of the packages themselves, but is not a lawyer. An expert should look at the sections on the LGPL and on codec patents before the first version is published.

## Summary

- **Aegisub's main code may be ported.** Most of it is ISC and BSD-3-Clause, but the copyright notices must be kept.
- **Not allowed**: `src/avisynth.h`, FFTW, the binaries of FFMS2, and FFmpeg built with `--enable-gpl`, because they are GPL.
- **FFmpeg and FriBidi are LGPL.** They may be used when they are separate DLLs that the user can replace.
- **Aegisub's name, logo and icons must not be used.**
- The Thai dictionary of LibreOffice is LGPL. We recommend the CC0 word list of PyThaiNLP instead.

## Aegisub's code

Counted from the file headers in the source at commit `b8896988`:

| License | Files | With Apache-2.0 |
|---|---:|---|
| ISC | 326 | Yes, the notice must be kept |
| BSD-3-Clause | 182 | Yes, the notice must be kept, and the name must not be used for advertising |
| No header | 71 | Yes, the `LICENCE` file puts them under BSD-3-Clause |
| cajun "License: BSD" | 5 | Yes, the notice must be kept |
| MIT | 3 | Yes, the notice must be kept |
| BSD-2-Clause | 2 | Yes, the notice must be kept (`src/MatroskaParser.c` and `.h`) |
| GPL | 2 | **No** |

The two GPL files are `src/avisynth.h` and `tools/osx-dmg.sh`. Do not copy or port them.

Code that comes with the source but is not Aegisub's: LPeg (MIT style), luabins (MIT), CSRI (BSD-3 style)

`LICENCE` also names universalchardet under MPL 1.1, but the present source uses an outside uchardet instead. The text of the installer in some languages says the binaries are under GPLv2, so no **binary** from Aegisub's installer should be used.

### Notices to include with ported code

By the kind of source file:

1. **ISC files**: copy the copyright lines and the ISC text from the header of that file into the ported Rust file
2. **BSD-3 files, or files without a header**: copy the text of `LICENCE`, and the copyright lines in the header if there are any

The header of a ported file:

```rust
// Copyright <year> KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/<file>.cpp (commit b8896988).
// Copyright (c) <year and name as in the original header>
// <full ISC text from the original header>
```

Gather all notices in the `THIRD-PARTY-NOTICES` that comes with the program, and show them on the About page. For BSD-3 there must be this text, with the full conditions and disclaimer from `LICENCE`:

> Copyright (c) 2004-2012, Aegisub Project. All rights reserved.

Reading the source to understand what it does and then writing your own does not count as porting. Translating the code piece by piece does, and needs the notice.

### What must not be used

- The name Aegisub in the name of the program or in its short description. Elsewhere it may be used to state facts, such as "opens files from Aegisub" or measurements with how they were made, as long as it is said that KaniSub is not connected with that project.
- Logos, icons and pictures in `src/bitmaps/`

### Translations

`po/th.po` may be used: its header puts it under the license of Aegisub, which is BSD-3-Clause. Whoever takes texts from it has to

- keep the copyright line, and name the translators as the header does (`Language-Team: Jibrill`)
- include the text of BSD-3-Clause in `THIRD-PARTY-NOTICES`
- leave out the texts of the installer, because some say that the program is under GPLv2

Many files of other languages have no license line, and the headers of `el` and `ru` still say `PACKAGE`. Ask the project before using those. It is better to take a translation as a source of terms and to write the texts anew, because the interface and the sentences differ.

## Aegisub's dependencies, and what KaniSub uses instead

Versions are from `subprojects/*.wrap` and `meson.build`. Licenses were read in the license files of the original projects, except in rows marked †, whose license files have not been opened and read yet.

| Dependency | Version | License | KaniSub uses | License of that | Allowed |
|---|---|---|---|---|---|
| wxWidgets | 3.2 | wxWindows Licence † | `nsh` 0.11.0 | Apache-2.0 | Yes |
| FFMS2 | git HEAD | source MIT, **binary GPL** | Our own index on FFmpeg | - | Yes |
| FFmpeg | meson-8.1 | LGPL-2.1+; GPL with `--enable-gpl` | An LGPL shared build of FFmpeg, opened through `libloading` 0.9.1 | LGPL-3.0+ (see below) / ISC | Yes, with conditions |
| dav1d | 1.5.5 | BSD-2-Clause | Through FFmpeg | BSD-2-Clause | Yes |
| libass | 0.17.5 | ISC | The same | ISC | Yes |
| FriBidi | 1.0.17 | **LGPL-2.1** | The same (libass requires it) | LGPL-2.1 | Yes, with conditions |
| HarfBuzz | 14.5.1 | Old MIT | The same, inside libass | Old MIT | Yes |
| FreeType | 2.14.3 | FTL or GPLv2 | The same, inside libass, choosing FTL | FTL | Yes, credit must be given |
| FFTW | optional | **GPL-2.0+** | `realfft` 3.5.1 | MIT | Yes; **FFTW is not allowed** |
| Hunspell | 1.7.2 | MPL 1.1 / GPL 2 / LGPL 2.1 | `spellbook` 0.4.2 | MPL-2.0 | Yes |
| uchardet | 0.0.8 | MPL 1.1 | `chardetng` 1.0.0 and `encoding_rs` 0.8.44 | Apache-2.0/MIT; `encoding_rs` has BSD-3 too | Yes |
| iconv | comes with the source | LGPL † | `encoding_rs` | As in the row above | Yes |
| ICU | 67.1 | ICU † | `icu_segmenter` 2.4.0 | Unicode-3.0 | Yes |
| LuaJIT | 2.1 | MIT | `mlua` 0.12.3 with LuaJIT (later) | MIT | Yes |
| Boost | 1.83.0 | BSL-1.0 † | The standard library, and `fancy-regex` 0.22.0 | MIT | Yes |
| zlib, libpng | 1.3.1, 1.6.55 | zlib, libpng † | Not used directly | - | - |
| expat, fontconfig | 2.7.4, optional | MIT † | DirectWrite through `windows` 0.101.0; on Linux the system's fontconfig | MIT/Apache-2.0; MIT | Yes |
| curl | 8.12.1 | curl † | WinHTTP on Windows; on Linux `ureq` 3.5.2 with `rustls` and `ring`, for [new versions](decisions/updates.md) | MIT/Apache-2.0; `ring` has ISC too | Yes |
| AviSynth | optional | **GPL-2.0+** | Left out | - | **No** |
| CSRI / VSFilter | comes with the installer | VSFilter is GPL † | Left out | - | **No** |
| DirectSound, ALSA, PulseAudio, OpenAL, PortAudio | - | depends on which | `cpal` 0.18.2; on Linux `pulseaudio` 0.3.2 through it | Apache-2.0; MIT | Yes |
| GoogleTest | 1.17.0 | BSD-3 † | `cargo test` | - | Yes |

## Recommended libraries, and their use on the web

"Builds" means that they were built for `wasm32-unknown-unknown` on this computer for this study. They have not been tried running in a browser yet.

| Work | Library | License (from the package) | On the web | The same one for both |
|---|---|---|---|---|
| Interface | `nsh` 0.11.0 | Apache-2.0 | Yes, it has a `web` target (`website/docs/web.md` in the nsh repo) | Yes |
| Decoding video, desktop | FFmpeg through `libloading` | LGPL-3.0+ / ISC | Not used | No |
| Decoding video, web | WebCodecs through `web-sys` | An API of the browser | Yes, for the codecs the browser has | No |
| Unpacking zlib in the subtitles of MKV, and packing zips of fonts | `miniz_oxide` 0.8.9 | MIT/Zlib/Apache-2.0 | Builds | Yes |
| Splitting containers on the web | `matroska-demuxer` 0.8.3, `re_mp4` 0.6.0 | Zlib/MIT/Apache-2.0, MIT | Builds | Video on the web only. Subtitles from MKV use [our own reader](decisions/mkv-subtitles.md) |
| Decoding audio | `symphonia` 0.6.1 | MPL-2.0 | Builds | Yes; codecs it does not have (AC-3, DTS, Opus) use FFmpeg on the desktop |
| Playing audio | `cpal` 0.18.2 | Apache-2.0 | Builds | Yes |
| Changing the sample rate | `rubato` 5.1.1 | MIT/Apache-2.0 | Builds | Yes |
| FFT | `realfft` 3.5.1 | MIT | Builds | Yes |
| Drawing subtitles | libass 0.17.5 | ISC | There is JASSUB, which is libass built as WASM | Yes, through a different build |
| Spell checking | `spellbook` 0.4.2 | MPL-2.0 | Builds | Yes |
| Splitting words | `icu_segmenter` 2.4.0; Thai uses `fst` 0.4.7 with our word list | Unicode-3.0; MIT | Builds | Yes |
| Detecting the charset | `chardetng` 1.0.0, `encoding_rs` 0.8.44 | Apache-2.0/MIT; has BSD-3 | Builds | Yes; the package has a test of Thai with Windows-874 |
| Reading attached fonts | `skrifa` 0.44.0 (the version nsh uses) | MIT/Apache-2.0 | Builds | Yes; a list of the computer's fonts has to go through the Local Font Access API (Chromium) |
| regex | `fancy-regex` 0.22.0 | MIT | Builds | Yes |
| Joining letters and marks (NFC) when searching | `icu_normalizer` 2.4.0 | Unicode-3.0 | Builds | Yes |
| Lua, desktop | `mlua` 0.12.3 | MIT | Not used | No |
| Lua, web | `omnilua` 0.7.6 | MIT (no license file in the package) | Builds | Has to be tested with real scripts before it is chosen |
| Translating the interface | `rust-i18n` through `nsh` | MIT | Yes, through `nsh` | Yes |
| Icons | Lucide 1.96.0 | ISC; some are from Feather under MIT | Yes | Yes |

Choices we do not recommend for now:

- `rassa` 0.7.1 rewrites libass in pure Rust (MIT), and its drawing part builds as WASM. If it can be used, FriBidi goes away and one library serves both. But it is new and has few users, so compare its pictures with libass first.
- `ffmpeg-next` and `ffmpeg-the-third` are WTFPL. That is fine in law, but some organizations do not accept this license.
- Media Foundation means no codecs to distribute, but its support for MKV and codecs differs from computer to computer.

## LGPL conditions

For FFmpeg and FriBidi:

1. Distribute them as separate DLLs. Do not link them statically into `kanisub.exe`.
2. Build FFmpeg **without** `--enable-gpl` and `--enable-nonfree`, and keep the configure command in the repo.
3. Include the text of the LGPL, and say on the About page that FFmpeg and FriBidi are used.
4. Distribute, or point to, the source of the version really used, with the patches if there are any.
5. There must be no terms that forbid the user to replace the DLLs, or to reverse engineer in order to debug such a change.

The FFmpeg in use has `--enable-version3` on, so it is under LGPL version 3 or later. The conditions above stay the same, but the text of LGPL-3.0 and of GPL-3.0, which it refers to, must be included. The configure command and the address of the source are in `tools/ffmpeg/configure.txt`. KaniSub refuses an FFmpeg that says it is under any other license.

FriBidi is built from unchanged source with `tools/libass/fetch.ps1` as a separate `fribidi-0.dll`. The license texts and copyright lines of libass, FriBidi, HarfBuzz and FreeType are in `tools/libass/licences`. Meson and NASM are only used while building and are not distributed.

On the web, FriBidi is inside the WASM of libass. Make that a separate `.wasm` file, and distribute the source and how to build it, so that the file can be replaced.

The folder from `portable.ps1`, the portable zip and the installer all have all of this in `licences`. Start reading at `THIRD-PARTY-NOTICES.txt`, which `tools/win/notices.py` makes from the crates that are really in the program.

**The source that the LGPL wants to be available**: put `KaniSub-<version>-lgpl-sources.tar` and its SHA-256 beside the packages every time they are published, because the original addresses may disappear and whoever distributes is still responsible. `tools/lgpl_sources.py` makes this file from the commits that were really built. It holds

- **FFmpeg and the LGPL libraries in its DLLs**: FriBidi, GLib, gvdb, proxy-libintl, Cairo, Pango, librsvg with the crates it uses, GMP, libiconv with gnulib, libssh, libbluray, libudfread, Game Music Emu, aribb24, Chromaprint, LAME, TwoLAME, SoX Resampler and the headers of VapourSynth
- **The FriBidi beside libass** on Windows
- **libfuse** in the part that opens the AppImage, with the source of that part
- **Build scripts**: BtbN's with the patches, and ours in `tools`
- `README.txt`, which gives the license, version and origin of each, and `SHA256SUMS.txt`

Files from git are checked against the commit, every one of them. LAME comes from Subversion and is checked against the SHA-1 that server gives. The rest are checked by SHA-256. `licences/ffmpeg/source.txt` and the guide in the packages say where this file is.

## Libraries inside the FFmpeg DLLs

Checked on 2026-12-26 against the build in `tools/ffmpeg/fetch.ps1`, from the configure command, BtbN's scripts at the same tag, FFmpeg's `configure`, and the texts in the four DLLs. The full list is in [`tools/ffmpeg/licences/LIST.txt`](../tools/ffmpeg/licences/LIST.txt). Each library has a file of its own with the full license, the copyright lines and the address of the source, from the commit that was really built. `tools/ffmpeg/licences.py` makes them again, and stops if it finds a file that is GPL only.

- **No library is GPL only or not allowed to be distributed.** x264, x265, Xvid, Rubber Band, FFTW, vid.stab, frei0r, davs2, xavs2, AviSynth, libdvd* and FDK-AAC are turned off.
- **Where there is a choice of two licenses**: we use LGPL-3.0 for GMP, Apache-2.0 for Mbed TLS, BSD for Zstandard and FTL for FreeType.
- **Little CMS**: BtbN also builds the plugins `fast_float` and `threaded`, which are **GPL-3.0**. No code in FFmpeg, libjxl or librsvg calls them, so the linker does not pull them in, and the structure the plugins need (`acpp`) is not in the DLLs. This has to be checked again every time the build changes.
- **Game Music Emu**: uses the Nuked emulator of the YM2612 (LGPL), which is the default, not MAME's (GPL).
- **Parts of GCC** (libgcc, libstdc++, libgomp) are GPL-3.0 with an exception that allows them in any program.
- **Not fully cleared yet**: `fft.c` in LAME and TwoLAME has a note by its author from 1993, saying that it is adapted from code he once distributed under the GPL, and that his university and company may claim parts of it. Both projects have distributed this file under the LGPL for a long time, and we found no objection, but there is no document that confirms it. KaniSub does not use these two encoders. To remove the risk, FFmpeg would have to be built by ourselves without them.

**FFmpeg for Linux** is from the same release (`tools/ffmpeg/fetch.sh`). It has the same libraries, plus Implib.so, libdrm and the headers of libX11, which are all MIT. We checked that `acpp` is not in any of the four `.so` files.

The decision to stay with this build is in [release-packages.md](decisions/release-packages.md).

## The packages for Linux

- **FFmpeg and libass** are separate `.so` files in `/usr/lib/kanisub` that the user can replace. An AppImage has to be unpacked with `--appimage-extract` first. The files of a Flatpak cannot be changed in place, so `flatpak override --user --env=KANISUB_FFMPEG=<folder> io.github.steper158x.KaniSub` makes it use another FFmpeg, and `KANISUB_LIBASS` another libass.
- **GTK, FriBidi, HarfBuzz, FreeType, Fontconfig and ALSA** belong to the system. We do not distribute them. The Flatpak uses those of the GNOME runtime, which Flathub distributes and which is not in our file.
- **The Flatpak** has the licenses in `/app/lib/kanisub/licences`, with a link to them in `/app/share/licenses`, where Flatpak looks.
- **The portable `tar.gz`** has the same files as the AppImage without its runtime.
- **The AppImage runtime** is MIT, but has libfuse (LGPL-2.1), squashfuse, zstd, zlib and musl linked in statically. Their licenses and the addresses of their sources are in `licences/appimage-runtime.txt`. The source of libfuse and of the runtime is in the `KaniSub-<version>-lgpl-sources.tar` beside the packages, like everything else under the LGPL.

## MPL-2.0 conditions

For `symphonia` and `spellbook` (and `imbl` if it is chosen):

- They may be linked statically with Apache-2.0 code
- If files of the library are changed, **the changed files** must be published under MPL-2.0
- Tell users where to find the source of the libraries

## Dictionaries

| Data | License | Recommendation |
|---|---|---|
| en_US of LibreOffice (SCOWL) | BSD style and public domain | Distribute with the program |
| th_TH of LibreOffice | **LGPL** | Do not distribute; users can install it themselves |
| `words_th.txt` and `tnc_freq.txt` of PyThaiNLP | CC0-1.0 | Distribute with the program as the Thai word list |
| Thai thesaurus of LibreOffice | CC0-1.0 | Use when the thesaurus is made |
| English thesaurus from WordNet | Permissive, the notice must be kept | Use when the thesaurus is made |

How good the Thai word list is can be read in [thai-spelling-and-words.md](decisions/thai-spelling-and-words.md).

## Codec patents

The copyright licenses above do not cover the patents on H.264, HEVC and AAC. Distributing an FFmpeg that decodes these codecs carries a risk that differs by country. A way to lower the risk is to use the decoders of Windows first, and FFmpeg when there is none.

## Checklist before publishing

- [x] `cargo deny check licenses` passes, with GPL and AGPL not allowed
- [x] `avcodec_license()` is checked at run time, and has to say LGPL
- [x] `THIRD-PARTY-NOTICES` covers every crate, DLL, dictionary and icon
- [ ] Crates without a license file in their package are checked against their original repo
- [x] No file from Aegisub's installer or its `src/bitmaps/`
