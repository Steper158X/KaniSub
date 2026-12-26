# Decisions

Why KaniSub is as it is: what was chosen, what was not, and what would change it.

**What it is built on**

| Note | |
|---|---|
| [first-release-scope](first-release-scope.md) | What 0.1.0 has: translating and timing, and all that this work needs |
| [stay-on-nsh](stay-on-nsh.md) | Why the interface is written with Native Shell (nsh), and what that costs |
| [windows-target](windows-target.md) | Windows: Direct2D and not GPUI, which draws Thai wrongly |
| [linux](linux.md) | Linux: GTK 4, the video, sound, fonts and folders there, and what nobody has tried yet |
| [document-snapshots](document-snapshots.md) | How a script is kept in memory, and how undo works |
| [app-id](app-id.md) | The program's id, and every place it is written in |
| [data-folder](data-folder.md) | Where settings and recovery copies are kept, and what moved there from older versions |

**Files**

| Note | |
|---|---|
| [reading-and-writing-ass](reading-and-writing-ass.md) | ASS: all that is not edited is written back as it was |
| [srt-text-and-ssa](srt-text-and-ssa.md) | SRT, plain text and SSA, and the warning about what they cannot hold |
| [charset-detection](charset-detection.md) | Guessing the encoding of a file, and asking when it is not certain |
| [opening-and-saving](opening-and-saving.md) | Saving never leaves half a file, and nothing unsaved is thrown away unasked |
| [recovery](recovery.md) | When recovery copies are written, kept and deleted |
| [mkv-subtitles](mkv-subtitles.md) | Our own reader for the subtitles in MKV files |
| [linked-media](linked-media.md) | The video, sound, timecodes and keyframes that open with a script |
| [timecode-files](timecode-files.md) | Timecode and keyframe files, and how frames are rounded |
| [script-properties](script-properties.md) | The dialog for what a script says of itself |

**Editing**

| Note | |
|---|---|
| [grid](grid.md) | The list of lines: columns, colours, selecting as in Aegisub |
| [grid-row-height](grid-row-height.md) | Why a row is 1.7 times as high as its letters |
| [grid-accessibility](grid-accessibility.md) | Why screen readers get one control and not every cell |
| [edit-box](edit-box.md) | The text and the other fields of a line, and what Backspace deletes in Thai |
| [line-editing](line-editing.md) | The commands on whole lines, copying and pasting |
| [find-and-replace](find-and-replace.md) | Finding, replacing and selecting lines by what is in them |
| [shift-and-post-processor](shift-and-post-processor.md) | Shifting times, and the timing post-processor |
| [tag-parsing](tag-parsing.md) | Taking override tags apart, counting characters, finding mistakes in tags |
| [styles](styles.md) | The Styles Manager, stored styles and the Style Editor |
| [translation-view](translation-view.md) | Translating beside the original, and where the original is kept |

**Thai and languages**

| Note | |
|---|---|
| [thai-spelling-and-words](thai-spelling-and-words.md) | Where Thai words end, the word lists and the dictionaries |
| [spell-checker](spell-checker.md) | What the user sees of the spell checker |
| [thai-line-breaking](thai-line-breaking.md) | Rows that break between Thai words, and the changed copy of `nsh-base` |
| [too-wide-lines](too-wide-lines.md) | Lines wider than the picture: how they are found and broken |
| [language](language.md) | The languages of the interface, the rules for its wording, and the Thai terms to use |

**Sound**

| Note | |
|---|---|
| [audio-decoding](audio-decoding.md) | Decoding to the exact sample: which formats Symphonia and which FFmpeg reads |
| [waveform-and-spectrum](waveform-and-spectrum.md) | Reading a sound in the background, and the cache on disk |
| [audio-display](audio-display.md) | How waveform, spectrum and marks are drawn, and their colours |
| [audio-timing](audio-timing.md) | Timing lines with the mouse and the keys, as in Aegisub |
| [playback](playback.md) | Playing, and the clock that the video follows |
| [karaoke](karaoke.md) | Splitting and timing syllables, also Thai and Japanese, and the Kanji Timer |

**Video**

| Note | |
|---|---|
| [media-decoding](media-decoding.md) | Which libraries decode video and sound, and why |
| [ffmpeg-loading](ffmpeg-loading.md) | Loading FFmpeg while running, and which build of it |
| [video-decoding](video-decoding.md) | The exact frame, on the graphics card or the processor |
| [video-picture-path](video-picture-path.md) | How a picture gets to the screen |
| [video-panel](video-panel.md) | The panel: zoom, slider, enlarging it |
| [detached-video](detached-video.md) | Why there is no second window for the video |
| [subtitle-renderer](subtitle-renderer.md) | Why libass draws the subtitles |
| [subtitle-drawing](subtitle-drawing.md) | Building libass, and drawing with it |
| [attached-fonts](attached-fonts.md) | Using the fonts attached to an MKV |
| [visual-typesetting](visual-typesetting.md) | The tools on the picture: move, rotate, scale, clip |

**Window and settings**

| Note | |
|---|---|
| [layouts](layouts.md) | The five layouts, and the edges that can be dragged |
| [menus-and-dialogs](menus-and-dialogs.md) | Why menus and dialogs are drawn in the window |
| [hotkeys](hotkeys.md) | Keys by panel, the number pad, a Thai keyboard, copying the keys of Aegisub |
| [settings](settings.md) | The settings dialog, made from one table |
| [colour-settings](colour-settings.md) | Why single colours cannot be changed yet |
| [attachments](attachments.md) | Files attached to a script |
| [font-collector](font-collector.md) | Finding and copying the fonts of a script |
| [icon](icon.md) | The icon, and how its sizes are made |

**Packages**

| Note | |
|---|---|
| [portable-folder](portable-folder.md) | The folder that runs without installing |
| [release-packages](release-packages.md) | The installer and the zip for Windows |
| [linux-packages](linux-packages.md) | The deb, the rpm and the AppImage |
