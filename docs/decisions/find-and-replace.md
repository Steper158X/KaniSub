# Find, replace and select lines

- **Chosen**: the search engine is `search.rs` in core, shared by both panels. Regular expressions use `fancy-regex`. Plain text is compared letter by letter without regard to case.
- **Same as Aegisub**: compared with the real Aegisub 3.5.1 by `python tools/bench/compare_tools.py`: 40 cases of replacing and 15 of selecting, on 66 lines with tags inside words, Thai vowels and tone marks, comments and empty lines. Every line came out the same, except in two cases that differ on purpose. Defaults, field names and their order are as before.
- **One panel for find and replace**, on the right or at the bottom. It remembers its place and works alongside the grid. `Ctrl+F` hides the replace field, and `F3` finds the next one with the panel closed.
- **Does not freeze**: searches the whole file off the UI thread, stops by itself at 10 seconds (2 seconds on the web), and limits the number of regex steps. If that is exceeded, it says it is too slow and does not change the file. A wrong regex gives the reason under the field as you type.
- **Replace all** is a single undo step. If the user edits something else before it is done, it is done again on the latest text.

## Different from Aegisub on purpose

| Matter | Aegisub | KaniSub | Reason |
|---|---|---|---|
| Replace all with a regex, skipping tags | Replaces inside tags too | Changes only what is outside tags | The user chose to skip tags, and a broken tag cannot be seen in the grid |
| Letters and marks stored apart (NFD) | Rewrites every line in scope as NFC even when nothing is found, and does not find words typed that way | Compares both sides as NFC, and lines without a match are not touched | Lines that have nothing to do with it must stay the same in every byte |
| A regex that matches nothing at the cursor | Finds the same place every time | Goes on to the next place | Find next has to move on |
| Search that wraps around to the line it began in | Does not look at the part before the cursor | Looks up to the cursor | Never says "not found" when there still is one |
| `\n` in the replacement | Puts a line feed character into the file | Puts `\N` | A line of an ASS file cannot be split in the middle |
| Lookaround and groups when finding one at a time | Sees only the text from the starting point | Sees the whole line | The same result wherever it starts |
| A selection that gives no lines | The selection becomes empty | Keeps the old selection and says nothing was found | KaniSub always has a line being edited |

The regex syntax is Rust's, not ICU's. The common parts (groups, named groups, lookaround, group references `$1` `\1` `$&` `\U…\E`) are the same.

`icu_normalizer` does the NFC, because `icu_segmenter` already brings it in.
