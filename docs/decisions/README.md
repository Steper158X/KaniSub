# Decisions

Why KaniSub is as it is: what was chosen, what was not, and what would change it.

**What it is built on**

| Note | |
|---|---|
| [Scope of the first version](first-release-scope.md) | What 0.1.0 has: translating and timing, and all that this work needs |
| [Staying on nsh](stay-on-nsh.md) | Why the interface is written with Native Shell (nsh), and what that costs |
| [The target on Windows](windows-target.md) | Windows: Direct2D and not GPUI, which draws Thai wrongly |
| [KaniSub on Linux](linux.md) | Linux: GTK 4, the video, sound, fonts and folders there, and what nobody has tried yet |
| [The document model and undo](document-snapshots.md) | How a script is kept in memory, and how undo works |
| [The program's ID](app-id.md) | The program's id, and every place it is written in |
| [Where the program keeps its data](data-folder.md) | Where settings and recovery copies are kept, and what moved there from older versions |

**Files**

| Note | |
|---|---|
| [Reading and writing ASS](reading-and-writing-ass.md) | ASS: all that is not edited is written back as it was |
| [SRT, plain text and SSA](srt-text-and-ssa.md) | SRT, plain text and SSA, and the warning about what they cannot hold |
| [Guessing the charset](charset-detection.md) | Guessing the encoding of a file, and asking when it is not certain |
| [Opening and saving files](opening-and-saving.md) | Saving never leaves half a file, and nothing unsaved is thrown away unasked |
| [Recovering work after a crash](recovery.md) | When recovery copies are written, kept and deleted |
| [Subtitles in MKV](mkv-subtitles.md) | Our own reader for the subtitles in MKV files |
| [Files linked to the script](linked-media.md) | The video, sound, timecodes and keyframes that open with a script |
| [Timecode and keyframe files](timecode-files.md) | Timecode and keyframe files, and how frames are rounded |
| [Script Properties](script-properties.md) | The dialog for what a script says of itself |

**Editing**

| Note | |
|---|---|
| [The subtitle grid](grid.md) | The list of lines: columns, colors, selecting |
| [Row height of the grid](grid-row-height.md) | Why a row is 1.7 times as high as its letters |
| [The grid and screen readers](grid-accessibility.md) | Why screen readers get one control and not every cell |
| [The edit box](edit-box.md) | The text and the other fields of a line, and what Backspace deletes in Thai |
| [Editing lines](line-editing.md) | The commands on whole lines, copying and pasting |
| [Find, replace and select lines](find-and-replace.md) | Finding, replacing and selecting lines by what is in them |
| [Shift Times and the Timing Post-Processor](shift-and-post-processor.md) | Shifting times, and the timing post-processor |
| [Splitting tags and counting characters](tag-parsing.md) | Taking override tags apart, counting characters, finding mistakes in tags |
| [Style storages and the Style Editor](styles.md) | The Styles Manager, stored styles and the Style Editor |
| [The translation view, and where the original is kept](translation-view.md) | Translating beside the original, and where the original is kept |
| [The glossary of a series](glossary.md) | How names and terms are translated and how characters speak: where that is kept, how a file finds it, and which lines are marked |
| [AI programs that propose translations](ai-programs.md) | How an AI program reads the open script and hands in proposals, and what it can never do |
| [Checking before handing over](check-before-handing-over.md) | The list of what is still wrong: what counts, when lines overlap, and where "fine as it is" is kept |

**Thai and languages**

| Note | |
|---|---|
| [Splitting Thai words and checking Thai spelling](thai-spelling-and-words.md) | Where Thai words end, the word lists and the dictionaries |
| [The spell checker](spell-checker.md) | What the user sees of the spell checker |
| [Breaking Thai lines on nsh](thai-line-breaking.md) | Rows that break between Thai words, and the changed copy of `nsh-base` |
| [Lines wider than the picture](too-wide-lines.md) | Lines wider than the picture: how they are found and broken |
| [The language of the interface](language.md) | The languages of the interface, the rules for its wording, and the Thai terms to use |

**Sound**

| Note | |
|---|---|
| [Decoding audio right to the sample](audio-decoding.md) | Decoding to the exact sample: which formats Symphonia and which FFmpeg reads |
| [Reading the waveform and the spectrum in the background](waveform-and-spectrum.md) | Reading a sound in the background, and the cache on disk |
| [The audio display](audio-display.md) | How waveform, spectrum and marks are drawn, and their colors |
| [Timing on the audio display](audio-timing.md) | Timing lines with the mouse and the keys |
| [Playing audio, and the clock](playback.md) | Playing, and the clock that the video follows |
| [Karaoke](karaoke.md) | Splitting and timing syllables, also Thai and Japanese, and the Kanji Timer |

**Video**

| Note | |
|---|---|
| [Decoding video and audio](media-decoding.md) | Which libraries decode video and sound, and why |
| [Loading FFmpeg while the program runs](ffmpeg-loading.md) | Loading FFmpeg while running, and which build of it |
| [Decoding video right to the frame](video-decoding.md) | The exact frame, on the graphics card or the processor |
| [How video pictures get to the screen](video-picture-path.md) | How a picture gets to the screen |
| [The video display](video-panel.md) | The panel: zoom, slider, enlarging it |
| [Instead of a detached video window](detached-video.md) | Why there is no second window for the video |
| [The subtitle renderer](subtitle-renderer.md) | Why libass draws the subtitles |
| [Drawing subtitles on the picture](subtitle-drawing.md) | Building libass, and drawing with it |
| [Fonts attached to an MKV](attached-fonts.md) | Using the fonts attached to an MKV |
| [The tools on the picture](visual-typesetting.md) | The tools on the picture: move, rotate, scale, clip |

**Window and settings**

| Note | |
|---|---|
| [Several files in one window](tabs.md) | What belongs to a tab and what to the window, resting in the background, handing files over |
| [Layouts](layouts.md) | The five layouts, and the edges that can be dragged |
| [Menus and dialogs](menus-and-dialogs.md) | Why menus and dialogs are drawn in the window |
| [Hotkeys](hotkeys.md) | Keys by panel, the number pad, a Thai keyboard, copying the keys of Aegisub |
| [The preferences](settings.md) | The settings dialog, made from one table |
| [Changing colors](colour-settings.md) | Why single colors cannot be changed yet |
| [Attachments in a script](attachments.md) | Files attached to a script |
| [Collecting fonts](font-collector.md) | Finding and copying the fonts of a script |
| [KaniSub's icon](icon.md) | The icon, and how its sizes are made |

**Packages**

| Note | |
|---|---|
| [The folder that can be used at once](portable-folder.md) | The folder that runs without installing |
| [Portable versions](portable-data.md) | The two that keep their data beside the program, and what is still written elsewhere |
| [The installer and the zip](release-packages.md) | The installer and the portable zip for Windows |
| [The packages for Linux](linux-packages.md) | The deb, the rpm, the AppImage and the portable archive |
| [The Flatpak](flatpak.md) | Its runtime, what it may do on the computer, and what Flathub would ask |
| [Hearing of a new version](updates.md) | When KaniSub asks GitHub for its versions, what is sent, and why it installs nothing |
| [Signatures](signatures.md) | Why every file has an OpenPGP signature, and what that does not do |
