# Decoding video and audio

- **Chosen**: an LGPL FFmpeg as DLLs for video ([how it is loaded](ffmpeg-loading.md)); `symphonia` first for audio ([how it shares the work with FFmpeg](audio-decoding.md)); WebCodecs for video on the web.
- **Reason**: many files can be opened, and frames can be controlled exactly. `symphonia` alone serves both the desktop and the web.
- **Not chosen**: FFMS2, because its binary is GPL; Media Foundation alone, because which files open depends on the computer; nsh's `Video`, because it does not guarantee exact frames.
- **To change it later**: everything is behind `VideoSource` and `AudioSource`.
- **Still to be decided**: the patents on H.264, HEVC and AAC, before publishing. See [licensing.md](../licensing.md#codec-patents).
