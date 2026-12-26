# Editing lines

- **Chosen**: every command in `edit.rs` takes a document and a selection and changes both. A command that changes nothing adds no undo step and does not clear the redo.
- **Same as Aegisub**: the results of 48 cases run in the real Aegisub 3.5.1 are kept in `tests/data/aegisub/edits` and agree in every line. Pasted lines go before the active line. A new line is 3 seconds long, or as long as the gap. Splitting at the cursor with estimated times uses the length in bytes.
- **Different from Aegisub**:
  - Lines with the same start time keep their order when split lines are recombined (Recombine). Aegisub does not guarantee the order.
  - After a split or a join, if the active line is gone, the first line of the selection is used.
  - A cursor inside a character splits before that character.
  - A negative `\k` counts as 0.
- **Text from other programs**: pasting gives one line per row, with times from 0 to 0 like Aegisub, so it is seen that they are not timed yet.
- **Rows KaniSub does not know** in `[Events]` are not lost by any command.
- **In the interface**: the hotkeys are Aegisub's defaults, so `Ctrl+D` splits before the current frame, and "Duplicate Lines" no longer has a hotkey. `Delete` in the grid still deletes lines, besides `Ctrl+Delete`.
- **Right-clicking a line that is not selected** selects it. Aegisub does not, so its menu commands act on other lines, which may be off the screen.
- **Paste over** has only the text ticked by default, like Aegisub, and remembers what was chosen.
- **Commands with more than 10,000 selected lines** run off the UI thread. If the user edits something else before they are done, they are done again on the latest text.
