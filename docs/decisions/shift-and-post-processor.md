# Shift Times and the Timing Post-Processor

- **Chosen**: `shift.rs` and `post.rs` in core give the number and the list of what will change before it is applied. `post.rs` is ported from `dialog_timing_processor.cpp`, so the file has the BSD-3-Clause notice.
- **Checked against Aegisub**: `python tools/bench/compare_tools.py` ran 12 cases of shifting and 11 of post-processing with 120 lines each, including lines at time zero, lines of no length, comments, overlapping lines, constant frame rates, variable ones (24, 30, 60 and 5 fps in turn) and keyframes. Every line came out the same.
- **Defaults**: shifting backward is the first choice, and the values used last are remembered.
- **Says how many lines will change** before OK is pressed. After Cancel or Esc nothing has changed.
- **The post-processor** counts off the UI thread, again every time a value changes.

## Choices

| Matter | What KaniSub does | Reason |
|---|---|---|
| History of shifts | A single click | Works with the keyboard |
| Shifting by frames without a video | The field is not shown, and the post-processor panel says what has to be opened | Fewer things that cannot be pressed |
| Lines that start at the same time | In the order of the file | The same result every time |
| Times over 9:59:59.99 | No limit | A long file can be shifted and shifted back to the same values |
| Times that are not shifted, such as the end when only the start is shifted | Kept | Nothing is touched that was not asked for |
| A line that ends before it starts | Said at once in the panel, and a click goes to that line | It can be corrected right away |

**F10** goes to the menu bar, as is the custom in Windows (the key can be changed). The arrow keys walk through the menus, and Esc goes back. So tools without a hotkey can be opened with the keyboard.
