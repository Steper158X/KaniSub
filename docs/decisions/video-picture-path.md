# How video pictures get to the screen

- **Chosen**: on Windows a native component of our own that writes into the same Direct2D bitmap again and again. Elsewhere they are sent as nsh images.
- **Reason**: no new picture has to be made for every frame, and nsh's interface thread need not touch the pixels.
- **Not chosen**: nsh's `Video`, because it does not guarantee exact frames; `gpu_view`, because every frame at 1080p is already sent in time, and [colors are computed on the CPU](video-decoding.md).
- **Two layers**: the opaque picture and the transparent subtitles are separate bitmaps, so editing a text sends only the subtitles again. Shrinking to less than half averages several points, so thin lines do not flicker.
- **To change it later**: the way pictures are sent is behind `media::Screen`. It can become a texture without changing the video panel.
