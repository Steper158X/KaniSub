# SRT, plain text and SSA

- **Chosen**: every format is read into the same document as ASS. Before writing, `Format::losses` lists what the format cannot keep, with the number of lines and the first of them.
- **SRT**: `<b> <i> <u> <s>`, `<font face size color>` and `{\an}` are kept both ways. Times are exact to 1/1000 second. The tags written never cross each other.
- **What is kept, and what still opens**:
  - Lines that overlap in time are not cut, and lines with the same text are not joined, because that changes the file without the user asking.
  - Files with missing numbers, missing blank rows, or blank rows inside the text still open. Text before the first time gives a warning.
  - SRT times are not rounded to 1/100 second until they are saved as ASS.
  - Lines with no text left after taking out the tags are not written, and are in the list of what will be lost.
- **Limits**: `{...}` in the text of an SRT becomes an ASS tag or comment. A `{` without its pair may join the tag after it. Blank rows at the end of a line are not kept.
- **Plain text**: `:` after an actor and `#` before a comment, unless you choose others. No row says which program wrote the file.
- **SSA**: can be opened and saved as SSA as before, and is converted to ASS when saved as ASS.
- **Text wider than the picture**: a warning only if it is too wide even with the smallest letters of any player ([too-wide-lines.md](too-wide-lines.md)).
- **New files**: 1920×1080, Tahoma 72, because a small size such as 640×480 does not suit today's videos, nor Arial Thai vowels.
