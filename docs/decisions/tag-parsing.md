# Splitting tags and counting characters

- **Chosen**: split into tokens and count characters with rules ported from Aegisub, together with its whole set of test cases, and add a list of faults with their places.
- **Changed from the original**:
  - `\K` is a tag and not a comment, because the renderer knows it.
  - A `}` without its pair does not make the characters after it count twice.
  - CPS is shown also for lines whose tags are longer than their length in milliseconds.
- **Reason**: these three were faults or shortcuts for speed, not behavior that users depend on.
