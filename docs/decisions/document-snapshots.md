# The document model and undo

- **Chosen**: the document is a snapshot that cannot be changed and shares its data. Lines are in chunks of at most 256 behind an `Arc`, with times apart from the texts. The other parts of the file (script info, styles, attachments) are in the same snapshot, so undo brings back the whole file.
- **Reason**: editing one line of 100,000 takes 0.0065 ms; 1,000 undo steps add 32.5 MB; and it can be given to background work without copying.
- **Not chosen**: `imbl`, because chunks like these are shorter to write, add no dependency, and shift the times of a whole file without touching the texts; copying the whole file like Aegisub, because it gets slower with the size of the file; keeping reverse commands, because that easily goes wrong with many commands.
- **Different from Aegisub**: the number of steps is not limited, but all of them together hold at most 256 MB, and the oldest step is dropped first (about 300 steps of shifting 100,000 lines).
- **To change it later**: the chunk size is `CHUNK` in `document.rs`, and the ceiling is `MOST_BYTES` in `history.rs`.
