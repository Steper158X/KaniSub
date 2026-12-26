# Layouts

- **Chosen**: five: subtitles only, video and subtitles, audio and subtitles, everything, and translation. The first four have the order and the command names of Aegisub (`app/display/…`). They are in the View menu and on Ctrl+Shift+1 to 5.

## Reasons

- **Hotkeys**: Aegisub has no keys for layouts, and its Alt+1 to 4 are for colors, so those are left free. F keys cannot be used, because browsers use Ctrl+F4 and Ctrl+F5.
- **Dragging the borders**: there are three: under the upper panels, beside the video, and under the audio. A double click brings back the default size. The height of the upper panels and the width of the video are kept as parts of the window, and the height of the audio in points, like Aegisub. Each layout has its own sizes.
- **Small windows**: panels have a smallest size that cuts nothing off. At least 110 points are left for the grid. The audio shrinks before the edit box. The values the user set do not change, so a larger window brings the same sizes back.
- **Remembered for each file**: the layout, the sizes and the line you were on, for the latest 200 files, in the program's own settings and not in the subtitle file. The command that clears the recent files deletes these too. A file never opened before gets the layout and sizes chosen last. A recovery copy gets those of its original.
- **A video linked to the script**: if it opens by itself without asking, the screen is as that file was left. If the user answered to open it, or opens that file for the first time, the video panel is shown.
- **Video**: to the layouts the video is one panel. They do not know what is inside.
- **In a browser**: a web page does not know where a file is, so only the latest layout and sizes are remembered, not those of each file.
