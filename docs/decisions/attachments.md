# Attachments in a script

- **Chosen**: the files in `[Fonts]` and `[Graphics]` are handled in the "Attachments" window, which shows the files attached to the MKV in the same list.
- **Reason**: users ask one question, "which fonts came with this work?", so they need not look in two places. Files in the MKV can be extracted but not deleted, because KaniSub does not change videos.

## The format

- **Format**: three bytes become four letters, 80 to a row. The names of `.ttf` files get `_0`, which is cut off again when extracting.
- **Checked against Aegisub**, so that each program can read what the other attached: `python tools/bench/compare_attachments.py <Aegisub source> <empty folder> "C:\Program Files\Aegisub"` builds its attachment code and compares 206 files from 1 byte to 5 MB, the written text the same in every letter, and each side extracts the files of the other complete to the byte. A script by KaniSub that was opened and saved there kept its attachments unchanged.
- **Not tried yet**: the attach and extract buttons in the window of that program, because the test computer has a program that replaces the file dialog of Windows.

## How it behaves

- **Several files**: several can be attached, extracted or deleted at once. Each time is a single undo step.
- **Unsafe names**: the name is corrected and the file saved, instead of skipped. See [attached-fonts.md](attached-fonts.md).
- **Files that exist already**: asks once with a list of names instead of file by file, and does not ask if the content is the same.
- **Size**: shows the real size of the file, not that of the text in the script, which is about a third larger.
- **Cut names**: only an ending that is a real code is cut, such as `_0`, `_B0`, `_BI222`. A font named `My_Font.ttf` does not become `My.ttf`.
- **Kinds of fonts**: takes `.otf .ttc .otc` too. A file whose content is not a font cannot be attached as one.
- **At most 100 MB per file**, because most programs cannot open a script with more text than that.
- **Damaged files**: the list says they are damaged. The part that can be read can still be extracted, with a warning every time.

## Shared text

The sections of the script keep their text shared (`Arc`), so the copies for undo and for background work do not copy megabytes of fonts. Attaching or deleting changes only the rows of that file. Other rows and other sections stay the same in every byte. The list is read off the UI thread.

## In a browser

Attaching works the same. Extracted files go to the downloads folder, because a browser does not let you choose a folder.
