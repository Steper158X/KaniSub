# Hotkeys

- **Chosen**: one key does different things depending on the panel that has the keyboard, as in Aegisub's defaults. Every command with its name, icon and keys is in one table in `command.rs`.
- **Reason**: the arrow keys in the grid and at the video move the picture, but in a text box they move the cursor. People coming from Aegisub can keep their habits.
- **Not chosen**: one set of keys used everywhere, because `Ctrl` with an arrow key means something else in the grid.
- **To change it later**: a command is added with one line in `Command::ALL` and one in `shortcuts`. The menus, the tooltips and the page for changing keys follow by themselves.

## Numeric keypad

- `Ctrl` with the keypad does something else than `Ctrl` with the number row. `Ctrl+Num 2` goes to the next line, but `Ctrl+2` takes the picture to the end of the line.
- nsh sees these two as the same key, so the program on Windows reads the key messages of its own window thread before nsh does (`crates/kanisub/src/windows/keys.rs`). It does not listen to other programs. `Ctrl+Q`, which nsh keeps for closing the program, is read the same way, so it can be changed.
- `Ctrl` with a keypad key that has no command does nothing. It does not turn into `Ctrl` with the number row.
- For a command with several keys, menus and tooltips show the one every keyboard has first, such as `Ctrl+Down` rather than `Ctrl+Num 2`, because many small keyboards have no keypad. The others still work and are in the list.
- On the web the two cannot be told apart yet, so the page for changing keys and the menus there do not show keypad keys, and `Ctrl+Q` belongs to the browser.
- The keypad without `Ctrl` is for timing. See [timing on the audio display](audio-timing.md).

## The grid and the audio panel

- Letter keys and `Space`, which the grid does not use, work there as in the audio panel, as in Aegisub. So you can play and commit without taking the keyboard away from the grid.
- `Enter` in the grid still goes to the text box, and the left and right arrows still move the picture.
- `Num +` and `Num -` without `Ctrl` work in the audio panel and in the grid.

## Changing the keys

- **Chosen**: a single list in the preferences, divided by panel like Aegisub's contexts. Every command is in it even if it has no key. Search by name (Thai or English) or by pressing a key, then change, add or remove in one row under the list.
- **Reason**: commands and keys are seen together, and it works with the keyboard alone: arrow keys to choose, `Enter` and then the new key, `Tab` to the "Change" button, `Delete` to remove.
- **Not chosen**: a table where you type the names of commands and keys, like Aegisub's, because it can be typed wrong and does not tell when a key is taken twice.
- **To change it later**: only what the user changed is stored, by panel and command name. New defaults in a later version therefore reach people who already use it, and names this version does not know stay in the file.

The order in which a command is looked for is Aegisub's: "Always, before the panels", then the panel that has the keyboard, then "Everywhere". The grid passes on to the audio panel before "Everywhere". The translation view uses the keys of the edit box too.

- One key in one place can have only one command. If it is taken, the page first names the command that has it. When you confirm, that command loses the key. Aegisub keeps both and runs only one of them without telling.
- The same key can be used in different places. The page says in which panel the key belongs to another command.
- These cannot be changed: `Esc`, `Tab`, `F11`, `Alt+F4`, the keys for moving and editing in text boxes, and the keys for moving between lines in the grid. They belong to the box or to Windows. They cannot be set in Aegisub either.
- A key that types a letter cannot be given to the edit box. It has to be held with `Ctrl` or `Alt`.
- `Shift+Enter`, `Ctrl+Shift+Space`, `Enter` and `Ctrl+Enter` in the edit box are commands now. In Aegisub the first two cannot be changed.
- Keys from any program are another place in the list. The default is `Ctrl+Alt+P`, and it only works when it is ticked on.

### Copying from Aegisub

- Reads the user's `hotkey.json` from `%APPDATA%\Aegisub`, or lets you choose a file if there is none. Nothing is written back.
- Keys of commands that KaniSub has replace the old ones. Keys that KaniSub added stay if they do not clash. Commands KaniSub does not have yet are skipped.
- Commands whose whole entry the user deleted from the file keep their old keys, because the file does not say that they were deleted.

## Different from Aegisub

- `Ctrl` with the up and down arrows outside the grid, and `Ctrl+R` to play the line, are keys KaniSub added.
- `F4` to go to the next line that is wider than the picture, and `Ctrl+Shift+Enter` to break the selected lines to fit, are keys KaniSub added ([too-wide-lines.md](too-wide-lines.md)).
- Going to the end of a line shows the last frame on which the line is seen, like Aegisub. KaniSub used to show the frame after that.

## Keys of the first version that wait for other parts

| Key | Command | Comes with |
|---|---|---|
| `F1` | Manual | The manual, which does not exist yet |

## Icons

All icons are from Lucide 1.96.0, unchanged, except ten we drew: set start and end from the picture, take the picture to the start and to the end of the line, lead-in and lead-out, and play the stretch before, after, at the start of and at the end of the line. A test checks that the files match the names.

## Measured (100,000 lines, 2026-12-25)

Medians, with the range in brackets, in ms, 5 times per round, measured in turn after the audio panel was merged.

| | With these keys | main before the merge | Ceiling |
|---|---|---|---|
| Scroll one page | 5.50 (5.09–6.16), 5.13 (4.87–5.42), 4.74 (4.66–5.15), 5.06 (4.68–5.22) | 5.22 (4.94–5.82), 4.93 (4.70–5.75) | 4.86 |
| Type one letter | 4.19 (3.99–4.98), 4.41 (4.28–4.73), 4.33 (4.06–4.45), 4.21 (4.04–4.67) | 4.43 (3.99–5.03), 4.35 (4.17–4.56) | 4 |
| Go to the next line | 7.51 (6.65–7.94), 6.25 (6.14–6.95) | not measured | 8 |

- These keys do not slow anything down by more than can be measured.
- **Scrolling and typing are still a little over the ceiling.** Measured over Remote Desktop with other work on the computer. The old program, which once typed at 4.00, gave 4.53 in the same period, so it has to be measured again at the computer itself when it is idle, before saying whether it passes.
