# Find, replace and select lines

- **Chosen**: the search engine is `search.rs` in core, shared by both panels. Regular expressions use `fancy-regex`. Plain text is compared letter by letter without regard to case.
- **Checked against Aegisub**, so that a script is edited alike in both: `python tools/bench/compare_tools.py` ran 40 cases of replacing and 15 of selecting, on 66 lines with tags inside words, Thai vowels and tone marks, comments and empty lines. Every line came out the same, except in two cases that differ on purpose.
- **One panel for find and replace**, on the right or at the bottom. It remembers its place and works alongside the grid. `Ctrl+F` hides the replace field, and `F3` finds the next one with the panel closed.
- **Does not freeze**: searches the whole file off the UI thread, stops by itself at 10 seconds (2 seconds on the web), and limits the number of regex steps. If that is exceeded, it says it is too slow and does not change the file. A wrong regex gives the reason under the field as you type.
- **Replace all** is a single undo step. If the user edits something else before it is done, it is done again on the latest text.

## Cases that need care

| Matter | What KaniSub does | Reason |
|---|---|---|
| Replace all with a regex, skipping tags | Changes only what is outside tags | The user chose to skip tags, and a broken tag cannot be seen in the grid |
| Letters and marks stored apart (NFD) | Compares both sides as NFC, so words typed either way are found, and lines without a match are not touched | Lines that have nothing to do with it must stay the same in every byte |
| A regex that matches nothing at the cursor | Goes on to the next place | Find next has to move on |
| Search that wraps around to the line it began in | Looks up to the cursor | Never says "not found" when there still is one |
| `\n` in the replacement | Puts `\N` | A line of an ASS file cannot be split in the middle |
| Lookaround and groups when finding one at a time | Sees the whole line | The same result wherever it starts |
| A selection that gives no lines | Keeps the old selection and says nothing was found | KaniSub always has a line being edited |

The regex syntax is Rust's, not ICU's. The common parts (groups, named groups, lookaround, group references `$1` `\1` `$&` `\U…\E`) are the same.

`icu_normalizer` does the NFC, because `icu_segmenter` already brings it in.
