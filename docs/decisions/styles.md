# Style storages and the Style Editor

- **Chosen**: `styles.rs` in core reads and writes `.sty`, renames and sorts. The Styles Manager is a panel on the right. The Style Editor is a dialog in the middle of the window over a dimmed background, like every other dialog. It used to be at the right without dimming, so that the video was seen beside it. This was changed on 2026-12-26.
- **The result is seen at once**: the video draws the script with the style being tried in place of the old one, without touching the document. So canceling gives back the old one in every byte. OK or Apply is a single undo step.
- **Renaming**: changes the name in the lines and in `\r` (also inside `\t`) in the same step.
- **Storages are kept with the settings** (`style_storages`), so that they work the same on the web. Aegisub's files are read only when the user asks and are never written over. A single storage can be opened or saved as `.sty`.
- **Several styles at once**: ordering, deleting, copying and pasting work on all selected styles. Rows that are not edited keep their text in the file.

## Different from Aegisub on purpose

| Matter | Aegisub | KaniSub | Reason |
|---|---|---|---|
| Renaming a style that lines use | Asks after OK | A checkbox under the name that gives the number of lines, ticked at first | You see the effect before pressing, and are not asked again |
| Deleting or sorting the styles of the script | Asks first | Does it | It can be undone. In a storage it cannot, so there it still asks |
| Copying over a name that exists | Asks for each name | Asks once: replace, keep the old ones, or cancel | Copying many styles does not need many answers |
| The storage used last | Written into the script | Read from the script but not written | Looking at the panel must not change the file |
| Fonts in the list | The name only | A sample in Thai and English beside the name | You see which fonts have Thai letters |

## Not there yet

- Picking a color from the screen on Windows: nsh has it only on macOS and in browsers. The button is hidden where it cannot be used.
- The preview in the Style Editor on the web: there is no subtitle renderer in the browser yet.
- A default storage for each file format (the Default styles page)
