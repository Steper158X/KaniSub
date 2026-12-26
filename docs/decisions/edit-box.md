# The edit box

- **Chosen**: use the Editor of `nsh-base`.
- **Reason**: IME, undo in the box, selecting and the caret positions in Thai are right on both Windows and the web.
- **What we changed**: Backspace deletes one character at a time (a single vowel or tone mark), as Thai programs usually do. The default deleted the whole cluster.
- **Not chosen**: writing an edit box of our own.
- **To change it later**: Thai line breaking follows [thai-line-breaking.md](thai-line-breaking.md).

## Behavior taken from Aegisub

- **Several selected lines**: every field, the text too, is written to all selected lines, and so are the buttons B I U S. One undo takes it all back.
- **Time fields**: digits are typed over the old ones. Backspace only steps back, and Delete does nothing. Thai digits work. A whole time can be pasted. A start time past the end time takes the end time with it.
- **Values take effect as they are typed**, without waiting for you to leave the field, so they are not lost when you save. Typing on in one field is a single undo step.
- **Changing lines**: the caret stays after the same number of characters and does not jump to the end of the line.
- **Time or frame**: can be switched, but is not remembered the next time the program opens.
- **Show original**: the text the line had when editing it began, with buttons for Revert, Clear, Clear Text and Insert Original. Remembered the next time the program opens.
- **Row length**: over 40 characters it is bold and red. The number can be set.

## Different from Aegisub

- **Colors of tags** are of the same tones, adjusted to be readable in both themes.
- **Actors and effects** are looked up in the whole script only when the list opens, so they do not hold up typing.
- **Not there yet**: the font button and the four color buttons (not in the first version). The button to edit the style is now beside the style field; see [styles.md](styles.md).

## Measured (100,000 lines, 2026-12-25)

| | This version | Before | Ceiling |
|---|---|---|---|
| Type one letter | 4.07 ms (3.95–4.62) over 5 runs; 3.73 and 3.96 ms in the runs in turn with the old one | 4.63 and 4.24 ms | 4 ms |
| Go to the next line | 6.21 ms (5.76–7.03) | 7.07 and 5.84 ms | 8 ms |

Measured while other programs were using the computer, so compare it with the old one measured in turn. It has to be measured again on an idle computer. The Japanese IME could only be checked in tests without a screen, because it is not installed on this computer.
