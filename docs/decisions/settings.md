# The preferences

- **Chosen**: a single dialog in the main window (`Alt+O`), with its pages on the left and a search field on top. Every setting comes from one table in `crates/kanisub-ui/src/preferences.rs`. The screen, the search, the reset and the tests all use it, so a new setting is one new row.
- **When it takes effect**: at once, for every setting except "Open the sound of a video with it", where the screen says that it counts from the next video you open. There is no Apply button. All [tabs](tabs.md) of a window share the settings. In other windows that are open a setting counts from their next start; [the switch for the glossary](glossary.md#turning-it-off) counts there at once too (`Kept::in_all_windows`).
- **Resetting**: a back button beside each setting that was changed. The button at the bottom left resets everything after asking once. Hotkeys are reset on their own page. Panel sizes and hidden columns are not settings, so they are not reset.
- **Search**: looks for names of settings, sections and pages, and in the descriptions, in every language at once. Typing Thai while the interface is in English works too.
- **Damaged file**: values that cannot be read or are out of range get the default. Everything old is kept in `settings-old.json` beside the settings file, and the status bar says so. A file from a newer KaniSub is treated the same, but the values that can be read are still used. If the whole file is not JSON, nsh moves it to `storage.json.corrupt` and starts fresh. In a browser the old content is kept as a value named `settings_old`.
- **Colors**: there are a white light theme, a neutral gray dark theme, and the system's. New are color schemes for the spectrum and the waveform (green or blue), and a switch for the colors of tags. Changing single colors still waits, as in [colour-settings.md](colour-settings.md).
- **Reason**: a setting is found by its page or by searching, and one that does nothing should not be on the screen.
- **Not chosen**: showing settings that do nothing yet, turned off; OK/Cancel/Apply buttons, because it is better to see the result at once and each setting can be taken back.
- **Small windows**: the dialog is never wider than the main window, and scrolls when it is short. It works at 1280×720 with Windows scaled to 200 %. With texts made 40 % longer, no label was cut off.
- **To change it later**: add a row to the table. If the meaning of an old value changes, raise `VERSION` in `settings.rs`.

## Settings that are not there

The settings of Aegisub were gone through one by one, and these are not in KaniSub. "No" is a decision, "later" is work still to do.

| Page | Setting | | Reason |
|---|---|---|---|
| General | Save UI state in subtitles files | no | KaniSub remembers the view of each file itself and does not write it into the script |
| General | Toolbar icon size | later | The toolbar has one size and scales with the display setting of Windows |
| General | Undo levels | no | Limited by memory, 256 MB, instead of a number of steps |
| Default styles | Style storage for each file format | later | There are storages already ([styles.md](styles.md)); choosing one for each format is left |
| Audio | Lock scroll on cursor | later | The audio display does not scroll along while playing yet |
| Audio | Play audio when stepping in video | later | Audio is not played frame by frame yet |
| Audio | Left-click-drag moves end marker | no | It always sets the start, and dragging sets the end |
| Audio | Marker drag-start sensitivity | no | The line follows the mouse at once, without a delay |
| Audio | Line boundary thickness | no | The lines already scale with the display |
| Audio | Include commented inactive lines | later | Comment lines are not shown yet |
| Audio | Show cursor time, video position, seconds boundaries | no | Always shown; they do not cover the audio |
| Audio | Waveform style | later | There is only one |
| Audio | Audio label font | no | There are no labels on the audio |
| Video | Mouse wheel / Ctrl scroll action, reverse zoom | no | The wheel zooms on the picture and moves by frames on the slider |
| Video | Default zoom | no | The picture fits the panel, and the panel size is remembered |
| Video | Screenshot save path | later | Pictures cannot be saved yet |
| Video | Script/Layout resolution, match video resolution, matrix | later | Set for each file in [Script Properties](script-properties.md), and taken from the video when pressed. It does not ask by itself yet when it does not match the video |
| Interface | Enable call tips | later | There are no hints for tags yet |
| Interface | Overwrite in time boxes | no | Always types over, as the default does |
| Interface | Dictionaries path | later | Comes with dictionaries for other languages. Thai and English are in the program already |
| Interface | Hide overrides symbol | no | Always ◦. Tags can be shown or hidden |
| Interface | Skip over whitespace (translation) | no | Always skipped |
| Colors | 40 single colors | later | [colour-settings.md](colour-settings.md) |
| Backup | Automatic save, automatic backup, folders | no | Always done, as in [recovery.md](recovery.md). Turning it off would risk losing work |
| Backup | Save after every change | later | Recovery copies are frequent enough for now |
| Automation | The whole page | later | Comes with Lua |
| Advanced | All three pages (provider, cache, drivers) | no | KaniSub chooses the decoder, the cache size and the audio itself |
