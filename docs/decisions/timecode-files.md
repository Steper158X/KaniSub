# Timecode and keyframe files

- **Chosen**: round frames like Aegisub in every case, including dropping the fractions of milliseconds in v2 files.
- **Different from Aegisub**: a time row in v2 that cannot be read is an error with its row number. Aegisub skips it silently, and every frame after it shifts by one.
- **Different from Aegisub**: computes with 128-bit numbers, so very large times or frames do not overflow. Reads every kind of keyframe file with Windows line endings.
- **Different from Aegisub**: the logs of x264 and x265 have their rows in the order of encoding, so the frame number after `in:` is used instead of counting rows. A real x265 log with open GOP has frame 92 in row 88, so Aegisub gets the wrong frame.
- **Not proven with real logs yet**: DivX (`##map version`) and WWXD were only tested with samples from Aegisub's test set.
- **Reason**: a time that is off by one frame cannot be seen when the file opens, but puts the subtitles of the whole film off.
- **How it is used in the main window**: see [files linked to the script](linked-media.md).
