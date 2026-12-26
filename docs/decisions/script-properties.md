# Script Properties

- **Chosen**: a single dialog (File → Script Properties…) with every field of Aegisub's `src/dialog_properties.cpp`, in the same order and groups, plus Collisions. Pressing OK is one edit that can be undone.
- **Writes only what changed**: rows whose value did not change stay the same in every byte, even if they are not in the usual form, such as `ScaledBorderAndShadow: Yes` or `WrapStyle: 9`. Rows KaniSub does not know, and comments, stay where they are. An empty field means to take that row out, like Aegisub.
- **Different from Aegisub**: on OK, Aegisub adds `WrapStyle`, `PlayResX: 0` and others that the file does not have. KaniSub does not, and shows an empty resolution field instead of 0.
- **From Video**: the size takes the pixel aspect into account like Aegisub, stretching one side and never shrinking. The matrix is what libass recommends, 601 or 709 as in the video. For anything else, and for blank video, it is `None`. It happens only when pressed, and does not change when a video opens.
- **Values that do nothing in KaniSub**: the matrix (KaniSub shows the video in its true colors and does not convert them for the script) and Collisions (libass does not read it, and Aegisub deletes this row when it opens a file, because a wrong value crashes VSFilter). The screen says so for both. Collisions can only be Normal or Reverse, so there is no wrong value.
- **Reason**: the resolution of the script decides the size and place of the subtitles. A translator has to be able to change it without fear that something else in the file changes.
- **Not chosen**: hiding the matrix and Collisions, because files passed on still need them; fitting the existing subtitles to the new resolution in this dialog, because that is another command in Aegisub (Resample Resolution).
- **To change it later**: the list of rows is in `crates/kanisub-core/src/properties.rs`, and the screen in `crates/kanisub-ui/src/properties.rs`.
