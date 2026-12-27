# Files linked to the script

## Opening with the script

- **Chosen**: a script that remembers a video, audio, timecodes or keyframes asks once for all the files together, with a box "Do this every time". It can be changed in the preferences (ask, open them, do not open them).
- **Never more than one question**: if opening the file already asked for the charset, or it comes from a recovery copy, the linked files are opened without another question. Opening a video cannot lose work.
- **Files that are not found** are named in the same question or in the status bar, with no question more. Files that moved together with the script, whose old path no longer works, are looked for by name in the script's folder.
- **Files on other computers** (`\\server\...` that is not the script's own computer) are not touched before the user answers, even when set to always open, because merely asking whether a file is there makes Windows send the account name to that computer. A script from somebody else cannot use this opening.
- **When the user opens a video or audio with the script** (dragged in together, or on the command line), what the user gave is used, and there is no question about what the script remembers.
- **The panels appear by themselves** when a video or audio is opened in a layout without that panel, also when it is opened from a script.
- **A script without a linked video** does not close the video that is open.

## Kept in the script

- **In the format of Aegisub** (`[Aegisub Project Garbage]`), so each program can go on with the other's files, including blank video (`?dummy:`), blank audio (`dummy-audio:`) and the frame it was left at. The old format in `[Script Info]` can be read.
- **Paths are relative to the script's folder**. When it is saved somewhere else, the paths are corrected to point to the same files.
- **Written only on saving**. Opening a video does not count as a change to the script. They are not in SRT and plain text.
- **Only what was opened for this script is written**. A video left open from the episode before is not written into the next one, and a script whose files the user chose not to open keeps what it remembered.

## No name of a user in the script

- **Why**: people hand their scripts on, and the path of a video is mostly one such as `C:\Users\<name>\Videos\…` or `/home/<name>/…`. Until 0.1.0 it was written like that whenever the video was on another drive, or the way from the script went through the folder of the user.
- **Chosen**: a path that would name the folder of a user is not written. The script gets the name of the file alone, and KaniSub keeps the whole path with its own data (`linked` in the [data folder](data-folder.md)). Paths that name nobody are written as before, so that other programs go on finding the files.
- **How it is found again**: the script gets a row `KaniSub Files:` with a number made up at random. The number says nothing about the person or the computer. With it the video is found also when the script was moved or renamed. Where another program left the row out, the place of the script finds it. A script saved under another name gets a number of its own.
- **A script from somebody else** keeps the paths it came with, also when it is saved, because they are not ours to change, unless other files are opened with it. A path with the name of the person at this computer is put right with the next save, so files of 0.1.0 lose it too.
- **What it costs**: another program, and KaniSub on another computer, does not find such a video by itself, unless it lies beside the script. Before, the path did not lead anywhere on another computer either; what is lost is only the way from KaniSub to another program on the same computer. Whoever needs that can put the video beside the script, or on a drive outside the folder of the user.
- **Not hidden**: a name that the person gave a folder or a file themselves, such as `D:\Somchai\ep 1.mkv`. Nothing tells it from any other.

## The resolution of the script

- **Chosen**: a warning in a bar under the picture, not a question box, and only when the **aspect ratio** differs by more than 1 %. It has two buttons: correct it, or leave it.
- **A different size with the same ratio gives no warning** (such as 1920×1080 and 1280×720), because the subtitles come out the same. The size can be seen in Video Details.
- **The button that corrects it keeps the height and changes the width**, such as 640×480 to 853×480, so the letters stay the same size. If it were set to 1920×1080 like the video, the letters would shrink by more than half until a whole file can be converted to another resolution, which is later work. It can be undone.
- **A script that gives no size** counts as 384×288, as libass and VSFilter have it. It is not set to the size of the video by itself, because that would change the size of the letters.

## Timecode and keyframe files

- **Used in place of the video's everywhere**: frame numbers, snapping, playing, the subtitles drawn on the picture and the keyframe lines on the waveform. Close them and the video's are used again. Opening a new video drops them.
- **Can be dropped on the window or opened from the File menu.** Files `.txt` `.log` `.pass` `.stats` are tried as timecodes and then as keyframes before they are taken for a script.
- **Work without a video**, for people who time from audio: with a timecode file, keyframe lines appear on the waveform. With neither a video nor timecodes there are no lines, because the time of a frame is not known.

## Commands

- **Snap to Scene** (`Ctrl+5`), **next and previous keyframe** (`Shift` with the arrow keys) and **Select Visible Lines** work also before the first keyframe and after the last.
- **The keyframe lines on the waveform** can be turned off in the Audio menu. The edge of a subtitle line stops at a line that can be seen. The line is at the time a subtitle has to start to appear with the scene.
