# Decoding audio right to the sample

- **Chosen**: Symphonia decodes WAV, FLAC, Ogg Vorbis and MP3. FFmpeg does the rest (AAC, Opus, AC-3, DTS, and the audio in MKV, MP4 and TS).
- **Reason**: Symphonia is used only where it matched `ffmpeg` in every sample and reads correctly from the middle of a file. Its MP4 reader ignores the edit list and the delay of the encoder, so the sound is shifted by 1024 samples. Without FFmpeg, KaniSub says what is missing, which is better than a waveform in the wrong place.
- **MP3**: we read the frame headers of the whole file ourselves, once, when opening, because Symphonia has to go through the file from the start every time it seeks back. Delay and padding are cut as the encoder's tag says. Aegisub leaves the delay in, so the same sound has a slightly different time there.
- **Time zero**: the first picture of the video. A file without pictures uses the file's own zero, so audio that starts later has silence in front. Files whose clock can start anywhere (TS, bare AAC and AC-3) start at the first sample.
- **Rounded times**: MKV keeps times in milliseconds, so audio is laid right after the piece before it, unless the time in the file is more than 2 time units and another 1 ms away. That counts as a real gap and is filled with silence. The first reading from start to end notes positions every 0.25 seconds; after that, reading from anywhere gives the same position. Before that first pass ends, a part jumped to may be off by no more than half a millisecond.
- **Several tracks**: the one the file sets is opened, and another can be chosen in the menu, instead of a question before anything opens.
- **To check it again**: `tools/bench/compare_audio.py` compares with `ffmpeg` sample by sample.
