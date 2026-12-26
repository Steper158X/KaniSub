# Timecode and keyframe files

- **Chosen**: round frames exactly like Aegisub, including dropping the fractions of milliseconds in v2 files, so that a script means the same frames in both.
- **A time row in v2 that cannot be read** is an error with its row number. Skipped silently, it would shift every frame after it by one.
- **No overflow**: computes with 128-bit numbers, so very large times or frames do not overflow. Reads every kind of keyframe file with Windows line endings.
- **Logs in the order of encoding**: the logs of x264 and x265 have their rows in the order of encoding, so the frame number after `in:` is used instead of counting rows. A real x265 log with open GOP has frame 92 in row 88, so counting rows gives the wrong frame.
- **Not proven with real logs yet**: DivX (`##map version`) and WWXD were only tested with samples from Aegisub's test set.
- **Reason**: a time that is off by one frame cannot be seen when the file opens, but puts the subtitles of the whole film off.
- **How it is used in the main window**: see [files linked to the script](linked-media.md).
