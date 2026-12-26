# The subtitle renderer

- **Chosen**: libass (ISC) as a DLL on the desktop and built as WASM on the web, behind the trait `SubtitleRenderer`.
- **Reason**: players such as mpv and VLC draw with it, so the picture is what viewers see. That the subtitles are right comes before anything else.
- **Trade-off**: libass needs FriBidi, which is LGPL, so it has to be distributed as a separate DLL.
- **Not chosen**: `rassa` (pure Rust, MIT), which is still new and whose pictures have not been compared yet; VSFilter, which is GPL.
- **To change it later**: write the trait for the new one, then compare the pictures with `tools/bench/compare_subtitles.py`. The way it is really done is in [drawing subtitles on the picture](subtitle-drawing.md).
