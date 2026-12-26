# Reading the waveform and the spectrum in the background

- **Chosen**: waveform peaks at several levels are made on a thread of their own, piece by piece, beginning with the visible range, and kept on disk. The spectrum is computed in tiles 128 pixels wide, only for what is seen and one screen on each side.
- **Reason**: the first stretch of the waveform is seen at once without waiting for the whole file, decoded audio is not kept in RAM (2 hours are 1.4 GB), and opening again needs no decoding.
- **Kept in**: `audio-cache` in KaniSub's data folder, limited to 500 MB in all, deleting what was not used for the longest time first. The key is the path, size, modification time and track, so a file that changed is always read again. The whole folder can be deleted at any time.
- **The audio that is drawn**: the average of all channels, like Aegisub.
- **Not chosen**: keeping the spectrum on disk, because computing a whole screen is too fast to be worth the space; decoding the whole file into RAM like Aegisub.
- **To change it later**: decode several parts of an Opus file at once, because it is the only one that takes over 6 seconds for 2 hours.
