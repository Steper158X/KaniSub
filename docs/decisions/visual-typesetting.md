# The tools on the picture

Place, drag, rotate, scale and clip subtitles with the mouse or the keyboard on the video, writing the same tags as Aegisub.

- **The part that computes** is in `kanisub-core` (`visual/`) and does not know the screen. It gets the document, the selection, the frame and the place of the picture, and answers what the text will be. Ported from `src/visual_tool*.cpp`, `spline*.cpp` (ISC), keeping the 32-bit `float` and the order of the multiplications, so the last digits in the tags agree.
- **The part that shows** is in `kanisub-ui` (`video/visual/`): the toolbar, the mouse and keys, and drawing the handles.
- **Coordinates** are converted in one place (`Frame`), from the real pixels of the panel to script coordinates. It works when zoomed, when the picture is moved, when the script resolution does not match the video, and when pixels are not square.

## What happens in a drag

- While the mouse button is down, **the script is not edited**. The text being tried goes only to the subtitle renderer, so the picture follows at once. The grid and the text box change on release.
- Releasing makes one edit. One undo brings everything back in every byte. If the text comes out the same, there is no undo step.
- `Esc` during a drag puts everything back, the selected lines too.
- The mouse wheel and the middle button do nothing during a drag. If the script or the place of the picture changes by itself, such as when the window is resized, the drag is canceled.

## Keyboard

The keys `A S D F G H J` choose a tool like in Aegisub. The arrow keys on the video still move by frames as before.

`K` (KaniSub's own key, which can be changed) or `Tab` goes to the picture and gives the keyboard to the handles: arrow keys move by 1, with `Shift` by 10, `PageUp`/`PageDown` change the point, `Enter` places or adds a point, `Delete` deletes a point, `Esc` goes back to the slider. Presses in a row count as one undo step. A pause of one second begins a new one.

Screen readers hear the name of the tool and the present value.

## The toolbar

- It is at the left of the picture, in Aegisub's order. The sub-buttons of "Drag" and "Clip to a Shape" are in the next column. A low panel gets several columns instead of overflowing.
- It can be hidden in the Video menu. When it is hidden, the picture is only for watching, so people who only translate do not edit by accident. Choosing a tool from the menu or by hotkey brings the bar back.
- Commands that cannot be pressed give the reason: no video is open, the line is not on this picture, or the browser cannot open videos yet. It is in the tooltip of the button and after the name in the menu.
- All icons are Lucide. We drew none of them.

![Every tool in both themes](../images/visual-tools.webp)

At 1280×720: [dragging the position](../images/visual-drag-1280.webp), [clipping to a shape](../images/visual-vector-clip-1280.webp)

## Compared with Aegisub 3.5.1

`tools/bench/compare_visual.py` presses, drags and releases at the same pixels in the real program (a private copy on a hidden desktop, with Aegisub's blank video), then compares the saved text.

**Of 240 cases, 236 agree in every character, and the other 4 differ on purpose.** Every case comes from the real program, not from reading the source.

| Matter | What was tried |
|---|---|
| Position | All 9 anchor points, from the style and from `\an`, the old `\a`, the margins of the line |
| Tags already there | `\pos`, `\move` with and without times, `\org`, tags in the middle of the text, repeated tags, `\t`, comments, drawings |
| Several lines | Selected with Ctrl, all selected, several drags in a row, changing the active line with a handle |
| Rotate and scale | Style values that are not the default, Shift, Ctrl, moving the point it turns around, crossing the start point, dragging again |
| Clip | `\clip`, `\iclip`, a rectangle turned into a shape, the scale of a shape, all 8 sub-tools |
| Dragging the picture with the middle button | A picture that fits the panel, dragged a little and as far as it goes in all four directions, then using the tools ([picture](../images/visual-panned.webp)) |
| Script resolution | 1280×720, 640×480, 384×288, 1920×1080 and 640×360 on a 640×360 picture |

The real program corrected two things we had understood from the source: there is no space at the end of the shape in `\clip`, and the next drag goes on from the value before rounding.

## Different on purpose

The tags come out different from Aegisub's (the four cases above):

1. **Changing `\pos` to `\move`** uses the real end time of the line. Aegisub uses the start time for both values, so the end time becomes negative.
2. **Clicking a handle without dragging** (two cases) does not silently change the time of `\move`. Aegisub remembers the shifted time and writes it on the next drag, so the start can come after the end.
3. **Deleting the last point of one shape** does not move the first point of the next shape.

Edits the text more carefully, but the values of the tags are the same:

4. **Only the tool's own tags are edited**, and everything else stays in every byte. Aegisub takes the whole block of tags apart and writes it again, so spaces and strange text are dropped.
5. **Tags inside `\t(...)` do not belong to the line**, so they are not deleted or read as the starting value.
6. Dragging a box to select points in a shape does not write `\clip` again.
7. Dragging several lines does not add up the rounding of `\org`.
8. Numbers never come out like `1e+04`.

In use:

9. Small points can be taken within a larger radius, and the nearest one is chosen. A triangle is taken right where it is seen. Aegisub takes it a little above.
10. Clicking the point of another line leaves the picture where it is, and does not jump to the start of that line.
11. Every line and point has a light and a dark edge, so it is seen on both light and dark pictures. The crosshair is white with a black edge instead of inverted colors, and the numbers have a black background.
12. Fast clicks while clipping to a shape add a point every time. Aegisub swallows the second click.
13. Choosing a sub-tool of the shape clip chooses the main tool too.

Kept as in Aegisub, though surprising: a mere click with rotate, scale or clip writes a tag at once; a click on an empty place leaves only one line selected when there are several handles (hold Alt to keep them); deleting every point leaves `\clip()`; and taking an end of `\move` gives that end the time of the frame you see.

## Colors and sizes

The four colors and the opacity have Aegisub's defaults and can be set in Preferences, on the page of colors. On the video page there is an option to show handles only while the mouse is over the picture. The size of the handles scales with the display setting of Windows, so there is no field for it.

## To check it again

- `python tools/win/visual.py` uses every tool with the mouse in a real window that is not shown, takes pictures, then applies, saves, undoes, saves, and compares the files in every byte.
- `python tools/measure.py --bench visual_drag,visual_turn,visual_clip --video <file>` measures how long the handles and the subtitles take to follow the mouse ([results](../performance.md)).

## Not checked yet

- Real screens at 125–200 %: there are only tests for the coordinates and the distance to take a handle. It has not been tried on a real screen.
- When the picture reaches the real screen: the measurement stops when the window has painted.
