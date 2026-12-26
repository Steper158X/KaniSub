# The audio display

- **Chosen**: draw the pixels of the audio as two pictures, one in the colors of what is not selected and one in those of the active line, then let the second show only between the start and end markers.
- **Reason**: dragging a marker only moves the opening. The waveform is not computed or drawn again, which is the part where Aegisub is slow.
- **Colors**: the dark theme uses Aegisub's own color formulas (Green for the waveform, Icy Blue for the spectrum). The light theme keeps the meaning but turns the brightness around: loud is dark on a light ground. Aegisub has no light set.
- **Markers**: red is the start, blue the end, gray other lines, light blue dots every second, and a thin orange line the video position. While playing there is a line with the time.
- **No audio open yet**: shows a text with buttons to open a file and blank audio. Aegisub hides the whole panel. If FFmpeg is missing, it says here what is missing.
- **Web**: audio cannot be opened yet, and the panel says so. The rest works as usual. Audio on the web is task W-2.
- **Not chosen**: nsh's canvas for the waveform itself, because every pixel of the spectrum has its own color; a shader, because it would have to be written for each target separately.
