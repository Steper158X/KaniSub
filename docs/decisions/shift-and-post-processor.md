# Shift Times and the Timing Post-Processor

- **Chosen**: `shift.rs` and `post.rs` in core give the number and the list of what will change before it is applied. `post.rs` is ported from `dialog_timing_processor.cpp`, so the file has the BSD-3-Clause notice.
- **Same as Aegisub**: compared with the real Aegisub 3.5.1 by `python tools/bench/compare_tools.py`: 12 cases of shifting and 11 of post-processing with 120 lines each, including lines at time zero, lines of no length, comments, overlapping lines, constant frame rates, variable ones (24, 30, 60 and 5 fps in turn) and keyframes. Every line came out the same.
- **Defaults** are all Aegisub's, with shifting backward as the first choice, and the values used last are remembered.
- **Says how many lines will change** before OK is pressed. After Cancel or Esc nothing has changed.
- **The post-processor** counts off the UI thread, again every time a value changes.

## Different from Aegisub on purpose

| Matter | Aegisub | KaniSub | Reason |
|---|---|---|---|
| History of shifts | Double-click to load the values | A single click | Works with the keyboard |
| Shifting by frames without a video | The field is gray | The field is not shown, and the post-processor panel says what has to be opened | Fewer things that cannot be pressed |
| Lines that start at the same time | Their order is not certain | In the order of the file | The same result every time |
| Times over 9:59:59.99 | Cut at the limit | No limit | A long file can be shifted and shifted back to the same values |
| Times that are not shifted, such as the end when only the start is shifted | Rounded to 10 ms | Kept | Nothing is touched that was not asked for |
| A line that ends before it starts | Its number is given after OK is pressed | Said at once in the panel, and a click goes to that line | It can be corrected right away |

**F10** goes to the menu bar, as is the custom in Windows (the key can be changed). The arrow keys walk through the menus, and Esc goes back. So tools without a hotkey can be opened with the keyboard.
