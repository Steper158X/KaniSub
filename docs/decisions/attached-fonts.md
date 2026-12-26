# Fonts attached to an MKV

- **Chosen**: read the fonts from the MKV file into memory and give them to libass (`ass_add_font`). They are used for the open file only, not installed in Windows and not written to disk.
- **Reason**: translators often get an MKV whose subtitles use fonts the computer does not have. Without the fonts in the file, the picture is wrong from the moment it opens.

## When the fonts are used

- **The open video** and **the video the subtitles were taken from**: the fonts of both are used together, and equal fonts count once. The fonts of the video the subtitles came from stay until another subtitle file is opened.
- **Order**: libass looks at the fonts in the script's `[Fonts]`, then at those of the video, then at those of the computer.
- **Missing fonts**: while fonts are being read, nothing is said to be missing yet, so there is no wrong warning.
- **What the user is told**: the status bar says how many fonts are used and how many cannot be. Video Details always has the number.

## Reading

- **Not the whole file**: the place of the attachments is found from the index (SeekHead), and only the fonts are read. Only if there is no index, or it is wrong, are the headers of all blocks in the file gone through, off the UI thread.
- **What counts as a font**: the type the file states, or the extension `.ttf .otf .ttc .otc`; and the content has to begin like TrueType or OpenType.
- **Limits**: no more than 256 MB in all per video, and no more than 4,096 files in the list. What is over that, or damaged, is skipped and counted for the user.

## Saving to a folder

- **File names come from strangers**: `/ \ : * ? " < > |`, control characters and characters that reverse the direction of text become `_`; dots and spaces at the end are cut; `_` goes in front of device names such as `CON`; and the length is limited. So a name can never lead out of the chosen folder. Equal names get a number at the end.
- **Different from Aegisub**: Aegisub does not save files with unsafe names. KaniSub saves them under the corrected name, because the user still gets the font.
- **Files that exist already**: left alone if the content is the same. If it differs, KaniSub asks first, and the main button leaves them as they are.
- What is in an attachment is **never run and never installed**, in any case.

## Measured

`python tools/bench/compare_fonts.py <empty folder>` compares the pictures of an installed font (Sarabun, OFL) with those of a renamed copy that is only attached to the MKV: 36 pictures in 3 sizes, equal in every byte, and the list of fonts in Windows unchanged.
