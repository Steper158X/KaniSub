# The translation view, and where the original is kept

- **Chosen**: the translation view is a layout of the main window, not a dialog. The grid has a column with the original beside the translation. Above it are the original of the line being translated and the box to type in. The whole original is in a file of its own beside the subtitle file. Nothing is added to the subtitle file.

## In memory

- **The original**: the whole script as it was opened (`original::Source`). It shares its chunks of data with the document, so no text is there twice, and no edit can change it.
- **Lines know where they come from**: every line holds the row number of the original (`Line::origin`), so moving, sorting, duplicating and undo take it along by themselves. After a split both parts point to the same row. After a join the line points to every row that was joined. A line that was added points nowhere. When a line is deleted, its old text is still in the original.
- **Copy and paste**: the clipboard cannot hold the original, so KaniSub remembers what was copied last, and gives it back if the clipboard still has the same text.

## In files

- **Where**: `file-name.ass.kanisub` beside the subtitle file. It is the original as an ordinary readable ASS script, followed by a section `[KaniSub Translation]` that says which line comes from which row. With the extension changed to `.ass`, it opens even without KaniSub.
- **Why not another way**:
  - Hidden in the subtitle file (extradata or comment lines): users do not know it is there, SRT cannot hold it, and whoever receives the work gets the original with it.
  - Kept in the program's folder: lost when the file is moved or sent, and users cannot find it.
  - Named `.original.ass`: mpv and VLC load subtitles whose name is like that of the video by themselves, so the original would come up instead.
- **When it begins**: when the user enters the translation view, or when this file is there already. People who do not use the translation view get no extra file. Under the translation box it always says where the original is.
- **Order of saving**: always the subtitles first, then the original. If the original cannot be written, the subtitles are still saved and the status bar warns. Saving under another name gives a new file for the original with that name.
- **A file edited elsewhere**: lines are paired by time and text first, then by time, then by text, and last by overlapping in time with the original, and it says how many lines had to be guessed. A file that is missing or damaged does not stop opening or saving. A damaged one is copied to the recovery copies before it is written over.
- **Recovery**: the recovery copy of a translation has a `.kanisub` file with it. They are deleted together, and their sizes are counted together.
- **Finishing the translation**: a separate command that asks first, deletes the file of the original and keeps a copy with the recovery copies.
- **In a browser**: a web page cannot write a file beside another. The original is only in the page, and the translation view says so.

## Translating

- **Piece by piece**: the box has only the text between tags. Braces that are typed are taken out, so tags can be neither lost nor added.
- **Written at once**: what you type goes into the script at once, without pressing Enter first, so it can be recovered and undone, and is seen on the picture while you type. A box that is emptied gets the old text back, so an empty translation has to be made in the ordinary edit box.
- **Keys**: Enter, F8, Insert, PageUp, PageDown, Home, End and Shift+Enter do what they do in the Translation Assistant of Aegisub. Ctrl+PageDown goes to the next line that is not translated.
- **Proposals from an AI program** stand between the original and the box, and in the column of the translation, until they are taken ([ai-programs.md](ai-programs.md)). That box is there only for lines that have one.
- **The glossary** of the series shows the words of the line and how its speaker talks in the two rows of captions, so nothing moves when a line has none ([glossary.md](glossary.md)).
- **Entering the view**: a button on the toolbar, the View menu or Ctrl+Shift+5.
- **A translation wider than the picture**: the mark is in the column of the translation and beside the box ([too-wide-lines.md](too-wide-lines.md)).
- **Counts as translated**: when no piece is the same as the original. A piece that is the same because the user typed or inserted it (such as a person's name) counts as translated. Comment lines, drawings and lines without letters are not counted. Only the chunks that changed are counted again.
- **The original from another file**: paired by time. The same time (within 50 ms) comes first. If there is none, every line that overlaps by at least half of the shorter one is used, and then the line that overlaps most. It can be undone.
- **Columns**: the translation view remembers its hidden columns apart from the ordinary grid. At first only the row number, the start time, CPS and the actor are left, so that both texts have room.
