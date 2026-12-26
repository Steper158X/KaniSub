# The Flatpak

- **Chosen**: one file, `KaniSub-<version>-x86_64.flatpak`, made by `tools/linux/release.sh` from `tools/linux/io.github.steper158x.KaniSub.json`. In it is the same built program, with the same FFmpeg, libass and licenses, as in the deb and the rpm. Nothing is built or fetched while it is made.
- **The runtime** is `org.gnome.Platform` 51, the newest on Flathub on 2026-12-26, with GTK 4.24. It is not in the file. The file names Flathub as its source, so Flatpak fetches it. A GNOME runtime is looked after for about a year, so raise the number with every release.
- **Why at all**: it works where the system has no GTK 4.14, such as Debian 12, and on systems that cannot install a deb or an rpm.

## What it may do, and why

| Permission | Reason |
|---|---|
| `wayland`, `fallback-x11`, `ipc` | The window. X11 only where there is no Wayland, and `ipc` belongs to X11 |
| `dri` | GTK draws with the graphics card |
| `pulseaudio` | Sound, also with PipeWire |
| `filesystem=home` | See below |
| `/media`, `/run/media`, `/mnt` | The same on drives that are plugged in or mounted, where videos often are |

- **No network.** KaniSub needs none; [looking for a new version](updates.md#where-it-is-absent) is left out here. Nothing else on D-Bus either: the dialogs for files, the theme and the input method come through the portals.
- **Why the file dialog is not enough**: through the portal, a program gets just the one file that was chosen, under another path. But a script names its video, sound, timecodes and keyframes by where they are, and those have to open with it. KaniSub also writes a file beside the script and renames it, so that saving never leaves half a file, offers recent files again, and collects fonts into a folder. The hotkeys of Aegisub are copied from its folder in the home folder.
- **Why not `filesystem=host`**: that is also the rest of the system, which no subtitle work needs. Whoever keeps files elsewhere can allow that one folder ([how](../linux-install.md#flatpak)).
- **Fonts**: Flatpak shows a program the fonts of the system and the user without a permission, so the subtitles and the fonts collector find them. The runtime's own fonts have Thai only in FreeSerif, so a system without a Thai font shows Thai in that.

## Tried

`tools/linux/try_package.py` on Ubuntu 24.04 and Fedora 45, from their published root file systems, with the runtime from Flathub: install, open a Thai script with its video, edit, save, close, start again, open the script alone, remove.

- The script finds its video by itself, the settings are found by the next start, and they remain in `~/.var/app/io.github.steper158x.KaniSub` after it is removed.
- Inside it are the fonts of the system, the hotkeys file of Aegisub in the home folder, and no network but the computer itself.
- Thai is readable also on a system without a Thai font, unlike with the other packages.
- **Not tried**: a real desktop, so neither its menu nor its "Open with", its portals for files, the dark theme and Thai input through IBus or Fcitx.

## If it were to go to Flathub

It has not been sent there. What [the requirements](https://docs.flathub.org/docs/for-app-authors/requirements) and [the submission](https://docs.flathub.org/docs/for-app-authors/submission) asked on 2026-12-26:

- **Built from the source, without the network.** Our manifest puts in a finished program, which is not accepted. Another one would need FFmpeg, libass and every crate as sources with their sums, and an FFmpeg of our own instead of BtbN's.
- **No generated content**: a manifest and a submission made with an AI are not accepted, even when that is disclosed, and AI in the code or the texts has to be disclosed. So a person would have to write the manifest and the pull request. This has to be thought through first.
- **A stable version with some history.** Very new programs and test versions are generally not taken.
- **Screenshots** in the metainfo, at an address on the web that stays, and no fault from their linter.
- **An explained exception** for the access to the home folder, with the reasons above.
- **The id** needs the repository at `github.com/Steper158X/KaniSub` to be public. The license files are where they want them already.
- **A pull request** to the branch `new-pr` of their repository, reviewed by people. Afterwards the program has a repository there, and each new version is a change in it.
