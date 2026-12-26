# Lines wider than the picture

libass does not know Thai words, so long Thai text without spaces is not broken and [runs out of the picture](subtitle-drawing.md). KaniSub tells the translator which lines do that.

## The rule: which line is wider than the picture

**A visible letter goes past the left or right edge of the picture by more than 0.1 %** (2 pixels at a width of 1920) when that line is drawn alone with libass.

- Only letters count, not borders, shadows and blur. If the letters are transparent and only the border is left, the border counts.
- Past the margin but still inside the picture gives no warning, because viewers can still read it all.
- **libass is asked; we do not compute it ourselves**: that brings the style, tags, margins, line breaks, script resolution and the font really used, attached ones too, all at once.

A wrong warning is worse than none, so these lines are **not judged**:

| Not judged | Because |
|---|---|
| Comments and empty lines | They are not on the picture |
| `\pos` `\move` `\org` `\clip` `\iclip` | Signs placed on purpose |
| `\frx` `\fry` `\frz` `\fax` `\fay`, or a tilted style | They are signs |
| Drawings (`\p1`) | Not text |
| `\t` that changes size, rotation or clip; the effects `Banner` and `Scroll` | The width or the place changes with time |
| A negative left or right margin | Meant to go out of the picture |
| Vertical fonts (`@`) | Not laid out sideways |
| A font that is not on this computer | Viewers who have the font will see another width |

## How it is measured

libass draws nothing outside the picture, so an ordinary picture does not show how far past it a line goes. The option `use_margins` changes how lines break, so it cannot be used.

`Ruler` makes the picture and `PlayResX` 17 times as wide, and adds 8 pictures to the left and right margins of the line on each side. The room for the text (`PlayResX` minus the margins) is therefore the same. The size of the letters depends on the height, which does not change. So the text is laid out exactly as before, but nothing is cut off.

## Compared with real pictures

`cargo run --release -p kanisub-media --example width` makes 21,756 lines from Thai without spaces, Thai with spaces, English and long German words, with 7 styles and 7 patterns of tags, on 4 kinds of pictures (including a `PlayRes` that does not match the video, `LayoutRes` and a 4:3 picture). It then draws them the way the program shows subtitles, moving the line with `\pos` until each end is seen on an ordinary picture. This way does not use the widened picture at all.

| | Result |
|---|---|
| Really wider than the picture | 5,247 lines |
| Wrong warnings | **0** |
| Not warned | **0** |
| Largest difference at the end of a line | 1 pixel |

It takes about 0.15 milliseconds per line. A smaller picture is not much faster, so it is always measured at the real size.

## Showing it

- **Grid**: a warning triangle and the words "Too wide" at the right of the row, so it can be seen without telling colors apart. Screen readers say "wider than the picture". In the translation view it is in the column of the translation.
- **Edit box and translation view**: a button of the same kind beside the number of characters. Press it to break that line. While you type, the mark stays until the new answer is known, so it does not flicker.
- **Menus**: Subtitle > Too-Wide Lines, and the right-click menu of the grid. They are in a submenu because the Subtitle menu had become too long for a low window.
- **Keys**: `F4` goes to the next line that is too wide, `Ctrl+Shift+Enter` breaks the selected lines. Aegisub's defaults use neither, and both work while typing.
- **Can be turned off**: Preferences > "Mark lines that are wider than the picture". It is on at first.
- **Without a video**: the script resolution is used.
- **Web**: there is no libass yet, so there is no warning and the commands cannot be pressed.

## Breaking lines

1. Use the fewest rows that fit, then choose the places where the rows are most equal in length.
2. Break only between words where the [Thai word splitter](thai-line-breaking.md) allows a new row. Words in the user's dictionary are not split. Never break inside a tag, and never start a row with `ๆ` or `ฯ`.
3. Prefer places with a space and before words that begin a clause (such as "แต่" (but), "เพราะ" (because)), and avoid unknown words. The space at the break is replaced by `\N`.
4. A name of several Latin words, such as John Smith, stays together and is separated only when there is no other way. A single Latin word is never split.
5. The `\N` and the tags that were there all stay.
6. The text stays inside the margins of the style if possible, and libass checks the result once more before it is used.

Each command is a single undo step. A line that was edited while it was being worked out is not written over.

**When 3 rows or more are needed**: most viewers cannot read that in time, and the line should be shortened or split. But text that runs out of the picture and cannot be read is worse.

- Breaking the selected lines: breaks them, then says how many have more than two rows, because the user is looking at those lines.
- Breaking the whole file: does not break these lines and leaves them marked, unless "Break these too" is ticked. The window gives their number before you press.
- A single word that is wider than the picture is not broken, and the number of such lines is given.

### How often it breaks in the wrong place

Measured on 1,000 sentences of [UD Thai-PUD](https://github.com/UniversalDependencies/UD_Thai-PUD) (CC BY-SA 3.0, kept outside the repo), whose words were divided by people, with `cargo run --release -p kanisub-media --example breaks <.conllu file> [dense]`

| Text | Breaks | Inside a word | Before `ๆ` `ฯ` |
|---|---:|---:|---:|
| As in the original | 355 | 3 (0.85 %) | 0 |
| With all spaces taken out | 840 | 15 (1.79 %) | 0 |

Nearly all that are wrong are foreign names written in Thai letters. **The limit for rare words was chosen on this same text**, so the real values for other texts may be higher. Before there was this limit, it was 1.13 % and 3.57 %.

## Files without styles (SRT and plain text)

- **Chosen**: warn only about lines that are wider than the picture even with the smallest letters any player starts with: Arial at a height of 38 of 720 (mpv's present default; FFmpeg uses 40, and mpv before 2024 used 55), with no margins. Without a video the picture is taken to be 16:9.
- **Reason**: the player chooses the font. Warning by the style KaniSub shows would be wrong for people who use smaller letters. A line warned about by this rule is too wide in nearly every player.
- **Drawback**: lines that are too wide only with large letters get no warning.
- **The command to break**: breaks to fit the style KaniSub shows, which is larger, so there is room left in other players too. Users can select lines without a mark and have them broken.

## Work in the background

- One thread that lets other work go first. It measures the rows on the screen first, then goes through the whole file 5 ms at a time, and stops while a file opens or while you type or scroll.
- Answers are remembered by text, style, margins and effect. Equal lines are measured only once, and editing a line measures only that line again. It starts over for the whole file when styles, fonts or the resolution change.
- The measurements are in [performance.md](../performance.md).

## Seen in Aegisub 3.5.1

`python tools/bench/compare_widths.py <private copy>/aegisub.exe <empty folder>` lets KaniSub break and save with the keyboard, then lets Aegisub draw every line: of 8 lines, 7 were too wide before and **0 after**. The line that fitted already did not change.

`python tools/win/wide.py` does every step in the real window with the keyboard alone: one undo and a save give the old file in every byte, for files with both CRLF and LF line endings.
