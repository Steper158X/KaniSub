# The installer and the zip

- **One command**: `powershell -ExecutionPolicy Bypass -File tools\win\release.ps1`, from a checkout with everything committed, gives in `dist\release`: `KaniSub-<version>-windows-x64-portable.zip`, `KaniSub-<version>-windows-x64-setup.exe` and `KaniSub-<version>-windows-x64.sha256`, which `tools/sign.py` takes into the one file of sums. The version comes from `Cargo.toml` alone. Nothing is published or installed.
- **One list of files**: both are made from the folder of `portable.ps1` ([the folder that can be used at once](portable-folder.md)), made new in `target\release-packages`, from where the program was never opened. `zip.py` stops if a file is extra, missing or changed, so there is no `NVIDIA Corporation`, which NVIDIA's driver makes beside a program that has been opened.
- **Nothing from the computer that builds**: `private.py` looks for the user name, the computer name, folders, and the name and email in git, in every file, and stops if it finds any.
- **zip**: a single folder named `KaniSub-<version>`, so that a new version can be unpacked beside the old one. `portable.txt` in it makes it [keep its data beside the program](portable-data.md). There is no zip without that, because two that look alike would only confuse. Thai file names are marked as UTF-8, which Explorer reads correctly. The date of the files is the date of the commit.

## The installer

- **Inno Setup 6 was chosen** (`tools/win/setup.iss`): it installs per user without asking for administrator rights, has Thai and English, can be uninstalled, and is a single file. **Not chosen**: `nsh package`, because on Windows it can only make zip and MSIX and does not take apps that change `nsh-base`. An MSIX has to be signed before it can be installed outside the Store.
- **Installed in**: `%LOCALAPPDATA%\Programs\KaniSub`
- **Language**: follows Windows, and lets you choose before it starts.
- **The Thai is our own**: `tools/win/thai.isl` replaces Inno Setup's translation in every text that can be met in this installer and uninstaller. The buttons of ordinary message boxes (Yes, No, OK) usually have the words of Windows, so they are changed when the box opens. Causes given by Windows itself, such as a file being in use, are still in the language of Windows.
- **Dark theme**: follows Windows, and the logo has to be given separately (`…DynamicDark`), or it would be the box picture of Inno Setup.
- **When KaniSub is open**: asks you to save and close it yourself, then tries again, both when installing over it and when uninstalling. It looks at whether the exe is in use. Windows is not left to close it (`CloseApplications=no`), because unsaved work could be lost.
- **When an AI app uses KaniSub**: it keeps `KaniSub.exe mcp` running, which shows no window, so nobody could see what to close. This one has nothing to save, and the installer ends it: it waits for an event of Windows whose name has the path of the exe (`end_when_told` in `crates/kanisub/src/windows/programs.rs`, `EndsForAI` in `setup.iss`). The AI app has the tools again when it is opened again. An older KaniSub does not know the event, so the question to close KaniSub names AI apps too. **Not chosen**: ending by itself after some time without a question, because the tools would be gone in the middle of a conversation. Who replaces a portable folder by hand gets the message of Windows, and the read-me file says what it means.
- **Installing over an old version**: deletes the licenses, guides and DLLs of the old version before putting in the new ones. Other files the user put there are not touched.
- **"Open with"**: `.ass`, `.ssa`, `.srt` through `OpenWithProgids`, which does not change the program that opens the files now. `.txt` is only under "Choose another app", because most text files are not subtitles.
- **Default program for `.ass`**: a checkbox that is not ticked. If it is ticked, the old program is remembered and put back when uninstalling. If the user has chosen a program in Windows, that choice always wins, and the installer says how to change it instead of forcing it. When there is a new program that can open a file, Windows itself asks once which one to use, even if this box is not ticked. If the computer has no program at all for `.ass`, `.ssa` or `.srt`, Windows uses KaniSub.
- **Uninstalling**: deletes everything that was put there, with the empty log folder of the NVIDIA driver. It keeps `%APPDATA%\io.github.steper158x.KaniSub` and says so in the texts before and after.
- **The publisher** is `KaniSub contributors`, without a personal name, email or address.
- **`AppId` must not change**, because a new version finds the old one by it. To try it on a computer in real use, use `/DId`, `/DName` and `/DNoFiles`, which touch no file types.
- **Not signed for Windows yet** (Authenticode). The [OpenPGP signature](signatures.md) is another thing. The explanation for users is in [windows-warning.md](../windows-warning.md). Never advise turning off SmartScreen, Smart App Control or an antivirus program. The Thai button names in it have not been compared with a Thai Windows yet.

## Tried

- **Windows Sandbox** (Windows 11 in English, an ordinary user who is not an administrator, no window on the real computer): unpacking the zip with Explorer, installing in both Thai and English, installing over it with KaniSub open, both checkboxes, putting back the old program for `.ass`, and uninstalling. After uninstalling, no file, shortcut or registry value of KaniSub was left except the settings folder. For 0.2.0 also: over 0.1.0 with changed settings, words and hotkeys, which stayed byte for byte the same.
- **KaniSub's own window cannot open in a Sandbox without a window**, because that session has no Desktop Window Manager. So a second installer was used (with its own name, folder and `AppId`, touching no file types) on a computer in real use, on a desktop that is not shown.

## The present FFmpeg, or a small one of our own

- **Chosen**: stay with BtbN's LGPL build.
- **Reason**: no library in its DLLs is GPL only or not allowed to be distributed ([what was checked](../licensing.md#libraries-inside-the-ffmpeg-dlls)), all the licenses are there already, and everything in the program was measured and tested with this one.
- **The price**: 116 MB of about 180 MB in all, and the licenses of over 80 parts have to come with it. KaniSub does not use most of the encoders and network protocols.
- **To change it later**: if the size, or a hole in a library that is not used, becomes a problem, build our own with only the demuxers and decoders in use. The list of licenses would shrink to a few.
