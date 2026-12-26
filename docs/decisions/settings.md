# The preferences

- **Chosen**: a single dialog in the main window (`Alt+O`), with pages in Aegisub's order on the left and a search field on top. Every setting comes from one table in `crates/kanisub-ui/src/preferences.rs`. The screen, the search, the reset and the tests all use it, so a new setting is one new row.
- **When it takes effect**: at once, for every setting except "Open the sound of a video with it", where the screen says that it counts from the next video you open. There is no Apply button.
- **Resetting**: a back button beside each setting that was changed. The button at the bottom left resets everything after asking once. Hotkeys are reset on their own page. Panel sizes and hidden columns are not settings, so they are not reset.
- **Search**: looks for names of settings, sections and pages, and in the descriptions, in every language at once. Typing Thai while the interface is in English works too.
- **Damaged file**: values that cannot be read or are out of range get the default. Everything old is kept in `settings-old.json` beside the settings file, and the status bar says so. A file from a newer KaniSub is treated the same, but the values that can be read are still used. If the whole file is not JSON, nsh moves it to `storage.json.corrupt` and starts fresh. In a browser the old content is kept as a value named `settings_old`.
- **Colors**: there are a white light theme, a neutral gray dark theme, and the system's. New are color schemes for the spectrum and the waveform (green or blue, after Aegisub's Green and Icy Blue), and a switch for the colors of tags. Changing single colors still waits, as in [colour-settings.md](colour-settings.md).
- **Reason**: people who move over find a setting on the page they know, and a setting that does nothing should not be on the screen.
- **Not chosen**: showing all of Aegisub's settings with some turned off; OK/Cancel/Apply buttons, because it is better to see the result at once and each setting can be taken back.
- **Small windows**: the dialog is never wider than the main window, and scrolls when it is short. It works at 1280×720 with Windows scaled to 200 %. With texts made 40 % longer, no label was cut off.
- **To change it later**: add a row to the table. If the meaning of an old value changes, raise `VERSION` in `settings.rs`.

## Every setting of Aegisub

Read from `src/preferences.cpp` at commit `b8896988`.

| Page | Setting | Result | Reason |
|---|---|---|---|
| General | Show main toolbar | yes | |
| General | Save UI state in subtitles files | no | KaniSub remembers the view of each file itself and does not write it into the script |
| General | Toolbar icon size | later | The toolbar has one size and scales with the display setting of Windows |
| General | Automatically load linked files | yes | Ask, open, or do not open |
| General | Undo levels | no | Limited by memory, 256 MB, instead of a number of steps |
| General | Files (recently used) | yes | |
| General | Find/Replace (recently used) | yes | For the fields to find, replace and select lines |
| Default styles | Style storage for each file format | later | There are storages already ([styles.md](styles.md)); choosing one for each format is left |
| Audio | Default mouse wheel to zoom | yes | |
| Audio | Lock scroll on cursor | later | The audio display does not scroll along while playing yet |
| Audio | Snap markers by default | yes | |
| Audio | Auto-focus on mouse over | yes | |
| Audio | Play audio when stepping in video | later | Audio is not played frame by frame yet |
| Audio | Left-click-drag moves end marker | no | Always works like Aegisub's default |
| Audio | Default timing length, lead-in, lead-out | yes | |
| Audio | Marker drag-start sensitivity | no | The line follows the mouse at once, without a delay |
| Audio | Line boundary thickness | no | The lines already scale with the display |
| Audio | Maximum snap distance | yes | Is also the distance for taking hold of a line |
| Audio | Show inactive lines | yes | |
| Audio | Include commented inactive lines | later | Comment lines are not shown yet |
| Audio | Show keyframes in dialogue/karaoke mode | yes | One setting for each mode, since karaoke came ([karaoke.md](karaoke.md)) |
| Audio | Show cursor time, video position, seconds boundaries | no | Always shown; they do not cover the audio |
| Audio | Waveform style | later | There is only one |
| Audio | Audio label font | no | There are no labels on the audio |
| Video | Show keyframes in slider | yes | |
| Video | Only show visual tools when mouse is over video | yes | |
| Video | Seek video to line start on selection change | yes | |
| Video | Automatically open audio when opening video | yes | |
| Video | Mouse wheel / Ctrl scroll action, reverse zoom | no | The wheel zooms on the picture and moves by frames on the slider |
| Video | Default zoom | no | The picture fits the panel, and the panel size is remembered |
| Video | Fast jump step | yes | |
| Video | Screenshot save path | later | Pictures cannot be saved yet |
| Video | Script/Layout resolution, match video resolution, matrix | later | Set for each file in [Script Properties](script-properties.md), and taken from the video when pressed. It does not ask by itself yet when it does not match the video |
| Interface | Enable call tips | later | There are no hints for tags yet |
| Interface | Overwrite in time boxes | no | Always types over, as the default does |
| Interface | Shift+Enter adds \n | yes | |
| Interface | Enable syntax highlighting | yes | On the page of colors |
| Interface | Dictionaries path | later | Comes with dictionaries for other languages. Thai and English are in the program already |
| Interface | Font of the edit box | yes | Font and size |
| Interface | Maximum characters per line, CPS warning/error | yes | |
| Interface | Ignore whitespace, ignore punctuation | yes | Asked the other way round, as "count" |
| Interface | Focus grid on click | yes | |
| Interface | Highlight visible subtitles | yes | |
| Interface | Hide overrides symbol | no | Always ◦. Tags can be shown or hidden |
| Interface | Font of the grid | yes | Font and size |
| Interface | Skip over whitespace (translation) | no | Always skipped |
| Interface | Visual tools size, colours | yes | Four colors and the opacity, on the page of colors. The size scales with the display setting of Windows |
| Colors | 40 single colors | later | [colour-settings.md](colour-settings.md) |
| Colors | Spectrum/Waveform colour scheme | yes | The two that can be drawn now |
| Hotkeys | List of keys | yes | [hotkeys.md](hotkeys.md) |
| Backup | Automatic save, automatic backup, folders | no | Always done, as in [recovery.md](recovery.md). Turning it off would risk losing work |
| Backup | Save after every change | later | Number 35 in features.md |
| Automation | The whole page | later | Comes with Lua |
| Advanced | All three pages (provider, cache, drivers) | no | KaniSub chooses the decoder, the cache size and the audio itself |

Settings Aegisub does not have: the language (a separate command in Aegisub), the theme, how tags show in the grid, going to the next line after commit, showing the original, picture and sound while translating, a play key from any program, and the detailed grid for screen readers.
