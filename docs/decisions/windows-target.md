# The target on Windows

- **Chosen**: nsh's Win32/Direct2D backend (`crates/kanisub`) is the one that is distributed.
- **Reason**: it draws Thai correctly, is faster in nearly everything that was measured, has a smaller program file, and has system-wide hotkeys. The numbers are in [nsh-findings.md](../nsh-findings.md).
- **Not chosen**: GPUI, because Thai glyphs overlap and are out of place, which will not do for Thai subtitles.
- **To change it later**: both use the same `kanisub-ui`, so it can be changed by distributing `crates/kanisub-gpui` instead. That crate is kept for comparison when nsh has a new version.
