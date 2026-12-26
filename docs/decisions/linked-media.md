# Files linked to the script

## Opening with the script

- **Chosen**: a script that remembers a video, audio, timecodes or keyframes asks once for all the files together, with a box "Do this every time". It can be changed in the preferences (ask, open them, do not open them).
- **Never more than one question**: if opening the file already asked for the charset, or it comes from a recovery copy, the linked files are opened without another question. Opening a video cannot lose work.
- **Files that are not found** are named in the same question or in the status bar, with no question more. Files that moved together with the script, whose old path no longer works, are looked for by name in the script's folder.
- **Files on other computers** (`\\server\...` that is not the script's own computer) are not touched before the user answers, even when set to always open, because merely asking whether a file is there makes Windows send the account name to that computer. A script from somebody else cannot use this opening.
- **When the user opens a video or audio with the script** (dragged in together, or on the command line), what the user gave is used, and there is no question about what the script remembers.
- **The panels appear by themselves** when a video or audio is opened in a layout without that panel, also when it is opened from a script, like Aegisub.
- **Different from Aegisub**: a script without a linked video does not close the video that is open.

## Kept in the script

- **Aegisub's format** (`[Aegisub Project Garbage]`), so each program can go on with the other's files, including blank video (`?dummy:`), blank audio (`dummy-audio:`) and the frame it was left at. The old format in `[Script Info]` can be read.
- **Paths are relative to the script's folder**. When it is saved somewhere else, the paths are corrected to point to the same files.
- **Written only on saving**. Opening a video does not count as a change to the script. They are not in SRT and plain text.
- **Only what was opened for this script is written**. A video left open from the episode before is not written into the next one, and a script whose files the user chose not to open keeps what it remembered.

## The resolution of the script

- **Chosen**: a warning in a bar under the picture, not a question box, and only when the **aspect ratio** differs by more than 1 % (Aegisub's rule). It has two buttons: correct it, or leave it.
- **A different size with the same ratio gives no warning** (such as 1920×1080 and 1280×720), because the subtitles come out the same. Aegisub asks in this case too. The size can be seen in Video Details.
- **The button that corrects it keeps the height and changes the width**, such as 640×480 to 853×480, so the letters stay the same size. If it were set to 1920×1080 like the video, the letters would shrink by more than half until a whole file can be converted to another resolution, which is later work. It can be undone.
- **A script that gives no size** counts as 384×288, as libass and VSFilter have it. Aegisub sets it to the size of the video without saying so, which changes the size of the letters.

## Timecode and keyframe files

- **Used in place of the video's everywhere**: frame numbers, snapping, playing, the subtitles drawn on the picture and the keyframe lines on the waveform. Close them and the video's are used again. Opening a new video drops them, like Aegisub.
- **Can be dropped on the window or opened from the File menu.** Files `.txt` `.log` `.pass` `.stats` are tried as timecodes and then as keyframes before they are taken for a script.
- **Work without a video**, for people who time from audio: with a timecode file, keyframe lines appear on the waveform. With neither a video nor timecodes there are no lines, because the time of a frame is not known.

## Commands

- **Snap to Scene** (`Ctrl+5`), **next and previous keyframe** (`Shift` with the arrow keys) and **Select Visible Lines** work like Aegisub in every case, also before the first keyframe and after the last.
- **The keyframe lines on the waveform** can be turned off in the Audio menu. The edge of a subtitle line stops at a line that can be seen. The line is at the time a subtitle has to start to appear with the scene.
