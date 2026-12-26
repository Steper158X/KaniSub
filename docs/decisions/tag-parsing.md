# Splitting tags and counting characters

- **Chosen**: split into tokens and count characters like Aegisub, using Aegisub's whole set of test cases, and add a list of faults with their places.
- **Different from Aegisub**:
  - `\K` is a tag. Aegisub colors it as a comment, although the renderer knows it.
  - A `}` without its pair does not make the characters after it count twice.
  - CPS is shown also for lines whose tags are longer than their length in milliseconds. Aegisub leaves it empty to save time.
- **Reason**: these three are faults or shortcuts for speed, not behavior that users depend on.
