# The video display

- **No video**: commands that need a frame cannot be pressed, and the panel says that a file or a blank video can be opened. It does not pretend to have a timeline. Like Aegisub.
- **Opening a video opens its audio too** and closes the audio of the video before, but audio that was opened separately is not touched unless the new file has audio.
- **Size of the picture**: fits the panel by default. The mouse wheel zooms at the pointer by 12.5 % at a time. The middle button drags the picture at any size, even when it fits the panel, as far as in Aegisub: at least a tenth of the panel is left showing it. So handles outside the picture can be reached. Zooming with the wheel leaves no gap by itself unless the picture was dragged first, and "Fit the Panel" in the zoom menu puts the picture back in the middle. The % counts from the real pixels of the video, so 100 % is the sharpest. In Aegisub the size of the panel follows the zoom. In KaniSub the panel stays, because it is one of several that can be resized.
- **Enlarging** ([instead of a detached window](detached-video.md)) has two steps: enlarging the video, which leaves the text box and the grid for translating, and filling the window, which leaves the picture and the slider. `Esc` leaves it, and the picture says so for the first five seconds.
- **Narrow panel**: the less important buttons go first. Play, the time and the frame number always stay.
- **Going to the selected line by itself** is on by default like in Aegisub. It does not happen while playing or when a file opens.
- **Before the index is done**, the frame rate the file states is used and pictures are asked for by time. So the frame number shown may move when the index is done, but the picture is right from the start.
- **Blank video** remembers its last values in Aegisub's `?dummy:` format, so it can be written into the script for Aegisub to read.
- **Placing subtitles on the picture**, and copying coordinates, are in [visual-typesetting.md](visual-typesetting.md).
- **Left for later**, as in [features.md](../aegisub/features.md): forcing the aspect ratio, overscan, and saving pictures.

## Beside Aegisub

With the same script open, both programs go to the saved frame (100) and show the same time, distances from the line, subtitles and keyframe lines. KaniSub is above, Aegisub 3.5.1 below:

![KaniSub beside Aegisub](../images/video-beside-aegisub.webp)

Aegisub ran on a hidden desktop, where OpenGL cannot be captured. The video area of Aegisub in the picture is therefore one it saved itself with "Save PNG snapshot", shrunk to 25 %. The rest is captured from the real window.

Pictures of the whole window: [Thai, dark](../images/video-th-dark.webp), [Thai, light](../images/video-th-light.webp), [English, dark](../images/video-en-dark.webp), [English, light](../images/video-en-light.webp)

## Playing on time

- **nsh's frame signal is not used** (`next_frame`). nsh stops sending it when the monitor of the computer is off, even when somebody is watching through Remote Desktop, and the video would hang on the first frame.
- **Chosen**: work out from [the clock of the audio](playback.md) when the next picture is due, and set an alarm for that. So VFR video is right too, and there is no work while the picture does not change.
- **The alarm is a thread that uses `sleep`** (`platform/work.rs`), because nsh's timer on Windows can be up to 16 ms late, which made 60 fps video miss 0.6 % of its pictures. The timer resolution of Windows is not changed.
- **A busy computer**, such as one building a program: the thread that shows the video and the thread of the window go before ordinary work (above normal). That does not slow other work much, because they mostly wait. The color conversion always uses the same threads and splits the picture into small strips. Starting new threads for every picture made pictures up to 36 ms late.
- **Seeking while playing** goes on playing from the new point, like Aegisub.

## Web

The panel says that video cannot be opened in the browser yet. The rest works as usual ([picture in Chrome](../images/web-video-th.webp)). Task W-3 adds it later.
