# Opening and saving files

- **Saving never leaves half a file**: the file `<name>.<process number>.kanisub-part` is written beside the real one, all of it to the disk, and only then renamed over it. If KaniSub is killed on the way, the old file is still whole, and the next start removes what was left over for the file that is opened. If the file is a link, its target is written. A read-only file is not written over.
- **A file that is opened goes into a [tab](tabs.md) of its own**, unless the script in view is empty and untouched. One that is open already comes into view. Saving under the name of a file in another tab is refused.
- **Always asks before throwing work away**: closing a tab, reopening with another charset, restoring a copy, closing the window, leaving the program, and shutting down. It does not ask if undo has come back to what was saved.
- **What the format cannot keep**: a list is shown before writing, with the choice to save as ASS, save anyway, or cancel. It asks once for each file and kind of loss. A new kind added later is asked about again.
- **Charset**: asks when the guess is not sure, showing sample text for each choice. Another can be chosen later from the File menu. Always saved as UTF-8, because old charsets cannot hold every character.
- **Plain text**: asks for the sign after an actor's name, the sign before a comment, and whether to skip empty rows, every time one is opened. The last values are remembered.
- **Unknown extensions**: decided by the content. A file that is not text, or has no subtitles, gives the reason and does not touch the open work. The system's file dialog has no "all files" filter, because nsh 0.11 cannot do it. Drag and drop is the way instead.
- **Recent files**: 16. Files that can no longer be opened are taken out.
- **Not possible in a browser**: files have no place, so there are no recent files, no saving over the same file and no recovery copies. Saving is a download, and KaniSub does not know whether the user really kept it. Opening, drag and drop, charsets, plain text and the question before throwing work away do work.
