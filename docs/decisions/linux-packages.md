# The packages for Linux

- **One command**: `tools/linux/release.sh`, from a checkout with everything committed, gives in `dist/release`: `kanisub_<version>_amd64.deb`, `kanisub-<version>-1.x86_64.rpm`, `KaniSub-<version>-x86_64.AppImage`, `KaniSub-<version>-linux-x64-portable.tar.gz`, `KaniSub-<version>-x86_64.flatpak` and `KaniSub-<version>-linux-x64.sha256`, which `tools/sign.py` takes into the one file of sums. The version comes from `Cargo.toml` alone. Nothing is published or installed.
- **One set of files**: all are made from the same folder. What is special about two of them is in [portable-data.md](portable-data.md) and [flatpak.md](flatpak.md). The program is in `/usr/lib/kanisub` with `ffmpeg`, `libass` and `licences` beside it, as on Windows. `/usr/bin/kanisub` is a link.
- **Made on Ubuntu 24.04**, because the program needs a glibc at least as new as that of the computer that builds it. It works on Ubuntu 24.04, Fedora 40 and newer, which are also the first with the GTK 4.14 that nsh needs.
- **Not used**: `nsh package`, because it does not take apps that change `nsh-base`; and `appimagetool`, because an AppImage is only the runtime followed by a squashfs, which the system's `mksquashfs` can make.

## What comes in the package and what from the system

| Part | From | Reason |
|---|---|---|
| FFmpeg | The package, all of them | The distributions' is GPL, which KaniSub refuses, and of other versions. We use BtbN's LGPL build from the same release as on Windows |
| libass | The package, all of them | Subtitles have to be drawn the same on every computer, and it is the version used on Windows |
| FreeType, FriBidi, HarfBuzz, Fontconfig | The system | GTK already uses them, and two sets in one process would clash |
| GTK 4 | The system, even for the AppImage | It has to fit the graphics driver, the theme and the Thai input of that computer. If it is missing, the AppImage gives the command to install it, in Thai and English |

- **The deb** states what it needs with `dpkg-shlibdeps`, and **the rpm** with rpm's own finder, so they agree with what the program really calls. Both recommend a portal and Thai fonts without requiring them.
- **The FFmpeg and libass inside are not announced** as something other programs can use.

## The identity of the program

- **The ID** is `io.github.steper158x.KaniSub`. It is the name of the desktop file, the metainfo and the icons, the `StartupWMClass`, the app id on Wayland and the name on D-Bus that GTK takes. If any of them differed, the window would have no icon, so a test compares them ([app-id.md](app-id.md)).
- **File types**: it states that it can open `text/x-ssa` and `application/x-subrip`, so it is in "Open with". It does not make itself the default program. If the computer has no other program that can open them, the desktop may use KaniSub.
- **The metainfo** passes `appstreamcli validate` every time the packages are made, and Flathub's rules as of 2026-12-26 **except for screenshots**, which Flathub requires, but which must be an address on the web, so they can only be added after publishing. The address of the repo in the file has to open too.
- **The name Aegisub is not used** in the description, as [licensing.md](../licensing.md) says.

## AppImage

- **The runtime** is `type2-runtime` version 20251108, checked by SHA-256. `libfuse2` need not be installed. If the computer has no FUSE at all, open it with `--appimage-extract-and-run`.
- **Thai fonts** are not inside, so on a bare system without any, Thai is seen as boxes. The deb and the rpm recommend fonts, so that the package manager installs them too. The AppImage cannot, so it is told in [linux-install.md](../linux-install.md).
- **It does not add itself to the menu.** A program such as Gear Lever is needed for that.

## Licenses

The texts are the same set as on Windows. What only Linux has is in `tools/linux/licences`: Implib.so, libdrm and the headers of libX11 in FFmpeg, and what is in the AppImage runtime. The script `private.py` looks for the names and folders of the computer that builds, as on Windows.

## Tried

`tools/linux/try_package.py` uses the root file systems that Ubuntu and Fedora publish, which have no development tools: it installs, opens a Thai script with a video, edits, saves, closes, removes, and then looks that the settings are still there.

| | Ubuntu 24.04 | Fedora 45 |
|---|---|---|
| deb | passes | - |
| rpm | - | passes |
| AppImage through FUSE and unpacked | passes | passes |
| Portable: used, moved, and where it cannot write | passes | passes |
| Flatpak | passes | passes |
| AppImage before GTK is there | says what is missing and the command to install it | says what is missing and the command to install it |

- **These systems run in a mount namespace** on the kernel of WSL 2, with an invisible X server outside. That is not a full desktop, so the icon in the menu and the "Open with" of GNOME or KDE have not been seen yet.
- **Later versions of glibc**: BtbN's `libavcodec` has a piece of glibc that calls internal names (`GLIBC_PRIVATE`). If `dpkg-shlibdeps` read it too, the deb would refuse to install on glibc 2.40 and up. So it is not read, and `release.sh` stops if FFmpeg needs anything other than glibc and libgcc. Opening a video was tried with the glibc of both Ubuntu 24.04 and Fedora 45.
