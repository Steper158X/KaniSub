# Recovering work after a crash

- **Chosen**: `recovery.rs` makes every decision without a clock and without touching files. The caller gives it the time and the list of files, so it works on both Windows and the web.
- **When**: a copy is written 50 seconds after the first edit that has no copy yet, leaving 10 seconds for a slow disk. If it cannot be written, it is tried again every 5 seconds. When nothing changed, nothing is written.
- **Copies, originals and crashes**:
  - The name of a copy has a code of the file's path, so files of the same name in different folders do not mix. The time in the name is UTC.
  - The original is copied before it is first saved over, not when it opens, and is kept in every byte with its extension.
  - It knows that the last run crashed from the session file that is still there, so work can be recovered even if the process was killed or the power went out.
- **Deleting old ones**: of copies older than 10 minutes, one per 10 minutes stays. Then the oldest are deleted when there are more than 100 MB or 1,000 files. The latest version of each file is deleted last. A copy that a session needs is not deleted, and neither are files whose names are not those of copies.
- **What the caller has to do**: finish writing a file under another name and then rename it, and open recovered work as unsaved work, never writing over the user's file by itself.

## In the program

- **Knowing that the last run crashed**: every running KaniSub holds a lock on the file `recovery/<process>-<time>.lock`. The system lets go of it when the process ends, however it ends. A session whose lock nobody holds is one that crashed. So with several open at once, none restores the work of another by mistake.
- **Recovered work**: opens as unsaved work with the old name but not tied to the old file, so the first save asks for a place, starting in the old folder. If it crashes again before there is a new copy, the old copy comes back.
- **Several files in one window**: each [tab](tabs.md) keeps copies of its own, all under the one lock. After a crash they are offered together, and each that is ticked opens in a tab.
- **Several crashed**: after restoring one, the others are offered at the next start. If the answer is "Later", they are not offered again by themselves, but they can still be opened from the File menu.
- **The original**: copied before each opened file is first saved over, while the text is being made, so it adds almost no time.
