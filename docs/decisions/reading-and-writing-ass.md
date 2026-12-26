# Reading and writing ASS

- **Chosen**: everything outside `[Events]` is kept as its original text. Changing a value or a style rewrites only that row, and in a style row only the field that changed.
- **Reason**: a file that is not edited is written back the same as a whole, except numbers in the lines that can be written in several ways, such as `0000`, which becomes `0`.
- **Different from Aegisub**:
  - Keeps comments, the order of the sections, unknown sections, `Picture:` and `Sound:` rows, and Extradata that no line uses. Aegisub drops or reorders them.
  - Uses the `Format:` row like libass. Unknown columns are kept and written before `Text`. If the order is not the standard one, it is written in the standard order, because most programs do not read this row.
  - A broken line does not keep the file from opening. A line that cannot be read is kept where it is, with a warning that gives the row number.
  - Times over 10 hours are not cut.
- **Same as Aegisub**: writes UTF-8 with a BOM and CRLF (files with LF stay LF); commas in the names of styles, actors and effects become `;`; times are rounded to 1/100 second.
- **Strange rows in `[Events]`** stay with the line after them. When that line is deleted they move on to the next one. Copying a line does not copy these rows.
