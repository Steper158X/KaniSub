# Drawing subtitles on the picture

- **Chosen**: build libass 0.17.5 with FriBidi 1.0.17 ourselves with `tools/libass/fetch.ps1`, from the source versions Aegisub uses, checking the SHA-256 of every file. That gives `ass-9.dll` (with HarfBuzz and FreeType inside) and a separate `fribidi-0.dll`, as the LGPL asks.
- **How it is loaded**: like [FFmpeg](ffmpeg-loading.md), from the `libass` folder beside the program or from `KANISUB_LIBASS`. Without it videos still open, and KaniSub says what is missing.
- **Only the lines on the picture are given**: the thread that shows the picture gets a copy of the `Document` (sharing its data with the original) and finds the lines of that time itself. Editing a line that is not on the picture draws nothing again.
- **Lines once given stay**: libass places lines that collide in the order in which they were shown. So while playing, new lines are added to the same track, and the picture is the same as from a libass that got the whole file. After a text is edited a new track begins, like in Aegisub.
- **The subtitles are a layer of their own**: a rectangle as large as the subtitles. Editing a text sends only this layer to the graphics card, and the picture is not sent again.
- **Missing fonts**: looks for every name in the styles and `\fn` of the whole file, not only of the lines seen, by asking libass itself, so the answer is what the picture really uses. It also names letters that no font on the computer can draw.
- **One difference from Aegisub**: fonts embedded in the file (`[Fonts]`) are used, because players usually do. Aegisub does not use them.

## Pictures compared with Aegisub 3.5.1

`tools/bench/compare_subtitles.py` lets a private copy of Aegisub save pictures of 26 cases and compares them with KaniSub's pixel by pixel: Thai, English, Japanese, Korean, Arabic; four Thai fonts; a missing font; karaoke; rotation; blur; clip; drawings and an opaque box.

**In every case the difference is at most 2 of 255.** Shapes and positions agree in every pixel. The difference comes from rounding: Aegisub rounds down each time a piece is blended into the picture, while KaniSub blends into one layer first and rounds to the nearest.

## Where Thai lines break

The result is the same in both programs, because libass is the same version:

| Text | Result |
|---|---|
| Long Thai without spaces | **Does not break**; runs out of the picture on the left and the right |
| Thai with spaces | Breaks only at spaces, dividing so that the two rows are about equally long (`\q0`) |
| A zero width space (U+200B) between words | **Does not help**; still does not break |
| With `\N` | Breaks there |

libass has an option to break by the rules of Unicode (`libunibreak`), but Aegisub and most players do not turn it on, and those rules do not know Thai words anyway. So it is off, to let translators see what viewers see.
