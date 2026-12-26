# Subtitles in MKV

- **Chosen**: a Matroska reader of our own (`kanisub-core/src/matroska.rs`), written from RFC 9559 and RFC 8794, not from the code of another program and without a ready-made crate.

## Reasons

- **Not FFmpeg**: subtitles have to open even without FFmpeg's DLLs, and core has to build on the web.
- **Not `matroska-demuxer`**, once planned in [licensing.md](../licensing.md): that crate gives out the data of every track, the video pictures too. We read only the headers of the blocks we do not want and skip them, so the memory used is the same however large the file is.
- **Not the index (Cues)**: many files have no index of the subtitles, or not a complete one. Going through the whole file always gives every line.
- **zlib**: uses `miniz_oxide` (MIT/Zlib/Apache-2.0), which is already in Cargo.lock.

## Behavior

- **Kinds that can be taken out**: ASS, SSA and SRT. The others are in the list but cannot be chosen, such as PGS and VobSub, which are pictures.
- **Order of the lines**: ASS lines are sorted by their original numbers in the script. In a file joined from several episodes the numbers repeat, so the order in the file is used instead.
- **Two ways**: open them as subtitles, or use them as the original in the [translation view](translation-view.md), which pairs lines by time. They can be reached from File, the open dialog and the command that chooses the original.
- **Does not write a file by itself**: subtitles taken out have no file yet. The first save asks for a place, starting in the folder of the video.
- **The open video**: the command uses that video without asking, and the subtitles are [linked to the video](linked-media.md) when saved.
- **Large files**: read on another thread. Progress is shown after 0.3 seconds, and it can be canceled.
- **Files that are cut short or damaged**: the lines before the damage are there, and the status bar says so.
- **Attached fonts** are used to draw the subtitles of this file. See [fonts attached to an MKV](attached-fonts.md).
- **In a browser**: not possible, because a web page gets the file in one piece. The command says so.
