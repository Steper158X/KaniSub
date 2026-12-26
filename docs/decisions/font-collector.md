# Collecting fonts

- **Chosen**: the "Fonts Collector" window does five things. The first four are Aegisub's: check, copy to a folder, copy to the script's folder, and make a zip. The fifth attaches the fonts to the script, as a single undo step.
- **Reason**: people who use Aegisub know this job already. To attach the fonts to the script, they used to have to copy them out first and attach them one by one.

## How fonts are found

- **In the script**: every line that is not a comment is read, following styles, `\fn` `\r` `\b` `\i`, noting which characters each kind uses and in which lines.
- **Order**: the fonts in `[Fonts]`, then those of the video, then those in Windows, the same order in which libass draws.
- **In Windows**: GDI chooses the font, then DirectWrite is asked where its file is and which characters it has. Ported from Aegisub's `font_file_lister_gdi.cpp` (ISC, the notice is at the top of `crates/kanisub/src/windows/font_files.rs`).
- **Fonts that are not installed**: read with the same version of `skrifa` that nsh uses, so the program does not hold two versions.

## Different from Aegisub

- **Checks as soon as it opens**, so the result is there before any button is pressed. The "Start!" button checks again and does what is chosen.
- **The result is a list, not a log**: fonts with problems are on top. Choose one to see its place, styles, missing characters and every line that uses it. Press Enter on a line to go there. The table can show only the lines with missing characters. Aegisub only gives the numbers of the lines that use a tag.
- **Can be canceled** while it works. Aegisub's cannot.
- **Attached fonts** count as found. Aegisub looks only at the fonts in Windows and says they were not found.
- **Styles that are not in the script**: gives the name and the lines, then looks for the font of the style that players use instead (Default, or the first style). Aegisub skips that line, so the font really used may not be collected.
- **`\r` to a style that does not exist**: goes back to the style of the line, like libass. Aegisub looks for a font without a name and says it was not found.
- **Names that begin with `@`** (vertical fonts) count as the same font as the name without the `@`.
- **Case**: `Arial` and `ARIAL` are one entry.
- **Tags inside `\t`** count too, because libass changes the font, bold and italic in there.
- **Characters that cannot be seen**, such as the zero width space, are not counted as missing, because they do not make the picture wrong.
- **Files that exist already**: asks before replacing, zip files too. Aegisub writes over an old zip without asking.
- **zip**: written to a temporary file first, so canceling leaves no half zip.

## In a browser

A browser does not say which fonts are installed, so only the fonts in the script can be checked. Others are shown as "Not known", not as "not found". Three of the five work: check, make a zip, which goes to the downloads folder, and attach to the script.

## Licenses of the fonts

Under the choices there is one line saying that whether a font may be passed on depends on its license. KaniSub does not judge that, because the values in the font file do not always agree with the real license.

## Compared and measured

- **Against Aegisub 3.5.1** with `tools/bench/compare_collector.py`: a script that uses every font on the computer in four faces each (952 lines) gave the same set of 359 files, equal in every byte, the same 16 fonts not found and the same 880 entries of missing characters. A script that joins many kinds of tags (16 lines) agreed completely too. What does not agree are three cases, on purpose: tags in `\t`, styles that do not exist, and `\r` to a style that does not exist, for the reasons above.
- **100,000 lines** (release, 10 times): the check is done in 0.09–0.13 seconds, and with copying in 0.13–0.16 seconds. The window did not answer for at most 7.1 ms. The ceiling is one frame, 16.7 ms.
- **Other work is no slower** (100,000 lines, medians, measured in turn with the program from before this work, in the same round): starting the program 396 ms against 403, opening the file 69 against 81, typing 5.0 against 5.1 (5 times each), and paging 5.7 against 6.0 (3 times)
