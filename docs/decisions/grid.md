# The subtitle grid

- **Chosen**: the columns, the ways of selecting and the marked states that people know from subtitle editors, in the colors of our own themes.
- **Reason**: people who move over can go on at once, and it is readable in both the light and the dark theme.
- **Not chosen**: letting users set the colors in the first version.
- **To change it later**: column widths are worked out from the widest text. They cannot be dragged yet.

## Columns and selecting

- **Columns**: one that is empty in every line hides itself. Right-click the header to hide or show them. Remembered the next time the program opens.
- **Selection**: clicking, dragging, `Ctrl`, `Shift`, `Alt` and the arrow keys select. Dragging past the edge scrolls the grid along.
- **Tags**: shown in full, shown as a sign, or hidden.
- **CPS**: the background shades from the warning value to the highest value. They can be set.

## How lines are shown

- **CPS at the highest value or above** is bold too, so it does not depend on color alone.
- **The sign for a tag** is `◦`, because it is narrow and in most fonts.
- **A `{` that is not closed** is shown as it is, so users see that something was left out.
- **A line whose text is wider than the picture** has an icon and the words "Too wide" at the right ([too-wide-lines.md](too-wide-lines.md)).
- **Comments** are in italics, and do not count as on the picture or as overlapping, because they are never shown.
- **Making times continuous** does not make any line end before it starts.

## Measured (100,000 lines, 2026-12-25, 5 times per round)

Medians, with the range in brackets, in ms.

| | First round | Second round | Before (first round) | Ceiling |
|---|---|---|---|---|
| Scroll one page | 4.69 (4.68–5.01) | 5.18 (5.00–5.32) | 5.14 (4.67–5.35) | 4.86 |
| Type one letter | 3.93 (3.86–4.10) | 4.47 (4.42–5.01) | 3.87 (3.66–4.28) | 4 |
| Go to the next line | 6.29 (6.09–6.39) | 6.67 (6.16–6.86) | 5.89 (5.80–6.35) | 8 |

Measured while other programs were using the computer. The first round is under every ceiling. The second is over it in scrolling and typing, so it has to be measured again on an idle computer.
