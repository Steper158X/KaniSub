# Portable versions

- **Chosen**: `KaniSub-<version>-windows-x64-portable.zip` and `KaniSub-<version>-linux-x64-portable.tar.gz` keep all they write in `data` beside the program: settings, hotkeys, words, recovery copies, and the caches of video and sound.
- **What makes one portable** is the file `portable.txt` beside the program, and nothing else. Only these two archives have it. The program is the same as in the installer and the other packages, and the folder of [portable.ps1](portable-folder.md) has none, so it uses the folder of the user.
- **`KANISUB_DATA` wins** over that file.
- **One rule for the place**, in `crates/kanisub/src/data.rs`, found before anything is read or written.

## When the folder cannot be written

As on a disc, under Program Files, or on a drive that is locked.

- KaniSub starts all the same and says so once in its window, with the folder it uses instead: `io.github.steper158x.KaniSub.portable` in the place for the data of programs, and in it one folder for each place a portable KaniSub was started from. If even that is not possible, it uses the folder for temporary files, and after that none, and then says at every start that nothing is kept.
- The settings and recovery copies in `data` are taken along. When `data` can be written again, recovery copies made elsewhere come back into it, and settings do not, because those in `data` may be newer.

## Moving and updating

- **Recent files** that were in the same tree as the program are found again after it moved, also under another drive letter. Others keep their full path.
- **What keeps the old path**: where a recovery copy came from, and the place in a script one was at. A copy is offered as before, only without knowing its file.
- **To update**, copy `data` into the folder of the new version. The read-me file in the archive says so. Unpacking the new version over the old one also works, but leaves files the new one no longer has.

## Beside others

- An installed KaniSub and a portable one know nothing of each other. The portable one takes nothing from the folder of an installed one or from the [old id](data-folder.md), and changes nothing there.
- Files opened in the file manager go to a window from the same folder, never to that of an installed one or of another copy ([tabs](tabs.md)).
- Two windows from the same folder are as two windows of an installed one: each has recovery copies of its own, and the settings are those of the one closed last.

## What is still written outside

Nothing of KaniSub itself, unless its folder cannot be written. What the system does by itself cannot be kept out:

- **Windows**: the graphics driver keeps compiled shaders in `%LOCALAPPDATA%` (seen: `NVIDIA\DXCache`; Direct3D has its own in `D3DSCache`). Windows remembers which programs were started and which files were chosen in its dialogs. NVIDIA's driver may also make a folder `NVIDIA Corporation`, but beside the program.
- **Linux**: `KaniSub` sets `XDG_CACHE_HOME` to `data/cache` for itself, so the caches of Mesa, GTK and Fontconfig are there too, and in the trials the home folder had nothing new. Where the desktop has no portal, GTK's own file dialog keeps the size of its window in dconf and the files chosen in `~/.local/share/recently-used.xbel`.

Nothing in these holds text of the subtitles, but paths and names of files can be in the lists of the system.

## Tried

- **Windows**: `python tools/win/try_folder.py <zip> portable` with an `%APPDATA%` of its own that has settings of an installed one and of the old id: neither is read or changed. Used, moved, and with its folder closed to writing.
- **Linux**: `tools/linux/try_package.py` on Ubuntu 24.04 and Fedora 45, the same three.
- **Not tried**: a real USB drive that gets another letter, a disc, and a drive formatted as FAT on Linux.

## Not chosen


- **A switch in the preferences**: the answer has to be known before the preferences are read.
- **Looking whether a folder `data` exists**: an update without it would silently go elsewhere.
