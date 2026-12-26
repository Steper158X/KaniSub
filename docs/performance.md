# Performance: what was measured, and KaniSub's goals

KaniSub has to be faster than Aegisub. This document records how fast the installed Aegisub 3.5.1 is, which places in its source make it slow, and the numbers KaniSub has to reach.

## Summary

- Aegisub is already fast with files of ordinary size. Scrolling the grid, typing and saving a file of 10,000 lines take less than 20 ms.
- The clear places to win are starting the program (0.86 seconds), opening long audio (4.3 seconds until the audio display is seen), seeking in video (114–166 ms), undo in a large file (86 ms) and the memory audio takes (785 MB).
- Typing takes 8–10 ms per key before counting the keyboard and the screen. The goal is to halve that, and to be no slower with video and audio open.

## The computer and how it was measured

| Item | Value |
|---|---|
| Program | Aegisub 3.5.1, a private portable copy; the MD5 of its `aegisub.exe` is that of the installed one |
| Computer | Ryzen 9 5900X, RAM 31.9 GB, NVIDIA GeForce graphics card, Windows 11 Pro build 26300, 96 dpi |
| Samples | Made with `tools/bench/gen_samples.py` |
| Measuring tool | `tools/bench/measure_aegisub.py` |

The tool sends a command to Aegisub's UI thread, waits until it is done, then forces what changed to be painted. The numbers are therefore **processing time plus painting time**. They leave out the keyboard, the Windows compositor and the monitor. KaniSub has to be measured by the same definition for the two to be compared.

Limits to know about:

- The values come from one computer with other programs running. 6–12 % of the CPU was in use before each set. Audio and video runs during which the computer was busy were thrown away and measured again.
- "Cold start" means the program's files were driven out of the Windows cache, not a reboot. After a real reboot it is probably slower than this.
- Video seek times were read from screenshots every 33 ms, so each value can be off by about 33 ms.
- The subtitle set was measured without video or audio open. With media open it is slower than this, but that has not been measured.

Sample files:

| File | Size (bytes) | Content |
|---|---:|---|
| `lines_10000.ass` | 1,306,443 | 10,000 lines |
| `lines_100000.ass` | 13,072,426 | 100,000 lines |
| `audio_2h_48k_stereo.flac` | 497,700,838 | 2 hours, 48 kHz stereo |
| `video_20min_1080p.mkv` | 2,372,125,834 | 20 minutes, H.264 1080p 23.976 fps, a keyframe every 10 seconds, AAC audio |

To repeat it (needs Python, `pywin32`, `psutil`, `Pillow`, and ffmpeg in PATH; the media take about 3 GB of free space):

```
python tools/bench/gen_samples.py
python tools/bench/measure_aegisub.py <private copy>/aegisub.exe start 15
python tools/bench/measure_aegisub.py <private copy>/aegisub.exe subs 100000 5
```

The private copy needs a `config.json` beside the exe, so that Aegisub runs as portable and does not touch the user's settings.

## Measured values and goals

Values are medians. The range is the lowest to the highest value, and n is the number of times. Goals are medians on the same computer with the same files.

### Starting the program

| Item | Aegisub | Range | n | KaniSub's goal |
|---|---:|---:|---:|---:|
| Start again until usable | 856 ms | 772–1,104 | 15 | ≤ 400 ms |
| Cold start until usable | 956 ms | 803–1,579 | 7 | ≤ 600 ms |
| Memory after starting | 87 MB | - | 1 | ≤ 120 MB |

The goal for memory after starting is higher than Aegisub's because KaniSub draws with the GPU. Where it has to win is memory with audio open and when editing large files.

### Subtitle files

| Item | 10,000 lines | Range | n | Goal | 100,000 lines | Range | n | Goal |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Open the file | 65.4 ms | 63–78 | 7 | ≤ 30 ms | 356.5 ms | 345–359 | 5 | ≤ 150 ms |
| Scroll the grid by one page | 8.95 ms (p95 11.5) | 7–14 | 150 | ≤ 4 ms | 9.70 ms (p95 13.0) | 7–17 | 150 | ≤ 4 ms |
| Move to the next line | 17.8 ms (p95 30.1) | 11–33 | 60 | ≤ 8 ms | 13.6 ms (p95 16.2) | 12–17 | 60 | ≤ 8 ms |
| Type the first key in a line | 11.6 ms | - | 1 | ≤ 4 ms | 24.2 ms | - | 1 | ≤ 4 ms |
| Type the next key | 7.94 ms (p95 11.7) | 7–12 | 60 | ≤ 4 ms | 10.1 ms (p95 12.9) | 9–15 | 60 | ≤ 4 ms |
| Undo typing | 35.4 ms | 32–44 | 7 | ≤ 8 ms | 86.2 ms | 83–103 | 5 | ≤ 8 ms |
| Shift the times of every line | 17.1 ms | 16–28 | 7 | ≤ 10 ms | 42.4 ms | 40–59 | 5 | ≤ 35 ms |
| Undo the shift | 41.5 ms | 39–69 | 7 | ≤ 8 ms | 79.4 ms | 75–109 | 5 | ≤ 8 ms |
| Save | 16.3 ms | 14–18 | 7 | ≤ 12 ms without blocking the UI | 89.9 ms | 82–92 | 5 | ≤ 60 ms without blocking the UI |
| Memory after editing | 101.7 MB | - | 1 | ≤ 140 MB | 174 MB | - | 1 | ≤ 174 MB |

"Type the first key" has a single value for each file size, so it only shows a direction.

### Effect of the translation view and the layouts

A file of 100,000 lines, median of each run, measured in turn with the build before this work (`c32ba48`), 150 pages or 100 characters in each run.

| Item | New | Before this work | Runs | Goal |
|---|---:|---:|---:|---:|
| Open the file | 68.4 ms (65–73) | 93.4 ms (80–111) | 8 | no slower |
| Type | 4.88 ms (4.0–5.1) | 4.93 ms (4.7–5.3) | 8 | ≤ 4 ms |
| Scroll one page | 5.65 ms (5.5–6.5) | 5.71 ms (5.1–7.2) | 8 | ≤ 4.86 ms |

Typing in the translation view against the edit box: 4.68 to 4.58 ms from 16 pairs, and 4.95 to 4.52 and 4.69 to 4.95 from two times of 8 pairs each. The results fall on either side, so the difference is smaller than can be measured apart (the runs differ by up to 1 ms). Typing and paging are still a little over the goal, as they were before this work.

### Effect of the preferences and the hotkeys that can be changed

A file of 100,000 lines, measured in turn with the build before this work (`810ec13`). Median and range over the runs. Other work was running on the computer while this was measured (33–55 %), so it only shows that nothing got slower and is not to be held against the goals.

| Item | New | Before this work | Runs |
|---|---:|---:|---:|
| Start the program | 430 ms (385–755) | 431 ms (403–893) | 9 |
| Open the file | 64.8 ms (59.8–73.7) | 72.6 ms (62.5–76.7) | 9 |
| Type | 4.95 ms (4.69–5.58) | 5.19 ms (4.70–5.80) | 8 |
| Scroll one page | 5.79 ms (5.12–7.43) | 5.88 ms (5.04–6.43) | 8 |

One run gave a p95 for paging of 12.5 ms against 9.0 ms, so it was measured again on an idle computer (6–12 %), in turn, 12 runs per build with 1,800 pages each. **It was noise in the measurement, not a slowdown.**

| Scroll one page | With the preferences (`9c97377`) | Before this work (`810ec13`) |
|---|---:|---:|
| Median (range over the runs) | 5.29 ms (4.68–6.02) | 5.39 ms (4.84–6.90) |
| p95, median over the runs (range) | 7.71 ms (6.5–12.9) | 7.53 ms (7.0–15.6) |
| Slowest 1 % | 17.37 ms | 17.66 ms |

A single run of either build can give a p95 of up to 11–16 ms, so many runs have to be compared.

### Effect of checking for lines wider than the picture

A file of 100,000 lines (96,971 that are not comments, 48,402 different texts). Three builds measured in turn on 26 December 2026, 7 runs per build, counting only runs with no other build going on on the computer. Median and range over the runs, in ms.

| Item | With the check | main with attached fonts (`bc6022f`) | Before this work (`987fec9`) |
|---|---:|---:|---:|
| Start the program | 392 (368–411) | 395 (375–699) | 395 (368–419) |
| Open the file | 73.8 (63.6–79.4) | 74.4 (60.3–81.9) | 69.8 (61.7–81.9) |
| Type | 4.79 (4.29–5.29) | 4.92 (4.33–5.23) | 4.77 (4.01–5.19) |
| Scroll one page | 6.28 (5.87–6.53) | 6.12 (5.89–6.59) | 5.92 (5.65–6.70) |

The ranges overlap in every row, so there is no slowdown that can be measured apart. Typing and paging are still over the old goals in all three builds.

- **Checking a whole file**: 1.9 seconds (1.8–3.8, 9 times). Long Thai lines that do not repeat take about 0.15 ms each, so a file of 100,000 lines all like that should take about 15 seconds (an estimate, not measured).
- **Memory**: 33–38 MB more (163 MB while typing, against 125 MB; the ceiling is 174 MB). It is for the second libass that does the measuring, and for the answers.
- **What keeps it from slowing things down**: at first, opening a file slowed to 85 ms because the old file was still being checked, and typing slowed by 0.28 ms. So the check stops while a file opens, waits until the frame that shows the letter is painted, and goes through the whole file only when there has been no typing or scrolling for 0.2 seconds.

### Getting subtitles out of MKV

A file made for this, 5.99 GB, with video, audio and 3 subtitle tracks of 908 lines each. Measured with `python tools/bench/compare_mkv.py --big <folder>`, which deletes the file itself when done.

| Item | KaniSub | FFmpeg |
|---|---:|---:|
| Lines found | 908, every line the same in all 3 tracks | 908 |
| Get one track while Windows still remembers the file | 0.43–0.50 s | 1.54–1.58 s |
| Peak memory | 5 MB (the same as for a 2-minute file) | 22 MB |

The first time from a spinning hard disk took 57.3 s (measured once, with a file of 5.8 GB). That is about 110 MB/s, the speed of the disk. Meanwhile the interface was busy for at most 20.3 ms at a time, against 16.5 ms when doing nothing, which is the resolution of the timer.

### Find, replace, shift times and the timing post-processor

A file of 100,000 lines, from giving the command until the result is on the screen. Measured with `python tools/measure.py --rows 100000 --bench find,replace_all,shift,shift_frames,post`. Median of 40 times (`shift`: 80 times). Shifting by frames was measured with a video open.

| Item | Median | p95 | Goal |
|---|---:|---:|---:|
| Find a word that is not in the file (reads every line) | 71 ms | 94 ms | ≤ 100 ms |
| Replace in every line | 118 ms | 142 ms | - |
| Shift the times of every line | 12.0 ms | 14.5 ms | ≤ 35 ms |
| Shift every line by frames | 23.5 ms | 27.8 ms | ≤ 35 ms |
| Timing post-processor on every line | 23.7 ms | 28.5 ms | - |
| Check the spelling of every line | 342 ms | 391 ms | - |

Typing with the spell checker on, measured in turn with the program from before the checker, on a computer that had other work too: 5.21 ms (4.42–5.38) against 5.00 ms (4.94–5.35), and 4.96 ms when the line has a misspelled word. The ranges overlap, so the checker does not slow typing in any way that could be measured.

The UI does not stop during find and replace, because they run off the UI thread. The part on the UI thread is 0.7 and 2.8 ms each time.

### With all the tools in (find, shift times, post-processor, spell checker, styles)

Build `015dcd3` against the build from before this work began. A file of 100,000 lines, measured in turn with no compiler running (2026-12-25). Typing was measured with the spell checker on.

| Item | Before | Now | p95 before | p95 now | Count | Goal |
|---|---:|---:|---:|---:|---:|---:|
| Type | 5.06 ms (4.90–5.13) | 4.11 ms (4.07–4.95) | 7.4 ms | 6.1 ms | 300 | ≤ 4 ms |
| Type in a line with a misspelled word | - | 5.58 ms (5.49–5.67) | - | 9.3 ms | 300 | ≤ 4 ms |
| Type with video and audio open | 5.85 ms (5.75–5.96) | 5.89 ms (5.53–5.94) | 14.0 ms | 12.1 ms | 300 | ≤ 4 ms |
| Scroll one page | 4.91 ms (4.78–5.19) | 5.01 ms (4.98–5.36) | 7.5 ms | 6.9 ms | 450 | no slower |
| Open the file | 80.0 ms (74.6–84.1) | 76.8 ms (70.2–90.3) | 84.5 ms | 85.3 ms | 42 | no slower |
| Start the program | 498 ms (451–529) | 472 ms (458–509) | - | - | 6 | no slower |

Typing is still over 4 ms in every form, for the reasons in "Typing with media open" below. A line with a misspelled word was about 1.5 ms slower than an ordinary line in this round, but no different in earlier measurements, so the cause cannot be concluded yet. Paging differs by 0.1 ms and the ranges overlap.

The tools in the same round: find in every line 78.9 ms (p95 95.0), replace all 117 ms (p95 137), shift times 9.0 ms (p95 12.0), shift by frames 23.8 ms (p95 27.4), post-processor 28.4 ms (p95 32.7), spelling of the whole file 434 ms (p95 456)

### Long audio, 2 hours

The times for opening audio and video count from starting the program with that file, so they include the program's own start.

| Item | Aegisub | Range | n | KaniSub's goal |
|---|---:|---:|---:|---:|
| First open until the audio display is seen | 4.27 s | - | 1 | ≤ 1.0 s, with the first stretch of the waveform seen |
| First open until all audio is decoded | 9.59 s | - | 1 | ≤ 6 s |
| Open again until the audio display is seen | 1.51 s | 1.14–1.57 | 3 | ≤ 0.7 s from the cache |
| Open again until complete | 4.98 s | 4.92–5.15 | 3 | ≤ 1.0 s from the cache |
| Switch to the waveform | 12.6 ms | 10.6–17.1 | 10 | ≤ 8 ms |
| Switch to the spectrum | 40.5 ms | 38.7–41.4 | 10 | ≤ 16 ms without blocking the UI |
| Memory | 785 MB | - | 1 | ≤ 250 MB |

### KaniSub with 2 hours of audio

Measured on the same computer with a release build (opening and drawing at commit `50c0b60`), a 2-hour FLAC file on an SSD, with `tools/measure.py --audio`. The sound was sent nowhere, not to the speakers. Opening counts from starting the program. For "first open" KaniSub's cache was deleted before every time, but Windows may have remembered the file already.

| Item | Aegisub | KaniSub | Range | n | Goal |
|---|---:|---:|---:|---:|---:|
| First open until the waveform is seen | 4.27 s | 0.41 s | 0.38–0.77 | 7 | ≤ 1.0 s |
| First open until complete | 9.59 s | 0.62 s | 0.59–1.05 | 7 | ≤ 6 s |
| Open again until the waveform is seen, and complete | 1.51 and 4.98 s | 0.37 s | 0.35–0.39 | 7 | ≤ 0.7 and 1.0 s |
| Switch to the waveform | 12.6 ms | 1.25 ms | 1.23–1.26 | 5 | ≤ 8 ms |
| Switch to the spectrum | 40.5 ms | 1.92 ms (p95 26.5) | 1.77–1.99 | 5 | ≤ 16 ms |
| Peak memory | 785 MB | 161 MB | - | 7 | ≤ 250 MB |

The rest was measured with 100,000 subtitle lines. n is 5 runs, and the range is over the median of each run:

| Item | KaniSub | Range | Goal |
|---|---:|---:|---:|
| Scroll the waveform | 1.46 ms | 1.44–1.53 | ≤ 8 ms |
| Zoom the waveform | 1.63 ms | 1.61–1.81 | ≤ 8 ms |
| Scroll the spectrum | 2.14 ms | 2.05–2.20 | ≤ 8 ms |
| Zoom the spectrum | 2.28 ms (slowest 1 %: 32) | 2.16–2.41 | ≤ 8 ms |
| Drag the edge of a line with auto commit | 1.49 ms (p95 6.2, slowest 1 %: 27.6) | 1.43–1.66 | ≤ 8 ms |
| Go to the next line with audio open | 7.80 ms (without audio 6.10) | 7.28–8.10 | ≤ 8 ms |
| Type while audio is loading | 4.42 ms (without audio 4.40) | 4.30–4.94 | no slower |

Playing was measured with a real device at zero volume, 5 runs of 20 times each, with `cargo run --release -p kanisub-media --example silent`. All times are by the clock of the device:

| Item | KaniSub | Range | Goal |
|---|---:|---:|---:|
| From play until the device takes the first sample | 3.0 ms | 0.6–13.4 | - |
| From play until it is heard | 52 ms | 24–70 | ≤ 50 ms |
| Distance of the stop from the right point | 0.8 ms | 0.0–1.6 | ≤ 10 ms |
| Clock error after playing 10 seconds | 0.01 ms | 0.00–0.02 | - |

**Goals not reached yet**

- **Opus of 2 hours takes 10.5 s until complete** (n 3), over the 6 s. The first stretch of the waveform is seen in 0.40 s. The first pass has to go from beginning to end on one thread to find the exact sample positions. The other formats are complete in 1.0 s (MP3), 4.98 s (M4A) and 4.89 s (MKA)
- **Starting to play takes 52 ms**, 2 ms over. About 48 ms is the queue of Windows and the device. Asking for a smaller buffer changed nothing.
- Switching to and zooming the spectrum are over the goal now and then. The medians pass.
- FLAC on a spinning disk that Windows does not remember yet takes about 6.5 s until complete, most of it reading from the disk.

### 1080p video

| Item | Aegisub | Range | n | KaniSub's goal |
|---|---:|---:|---:|---:|
| First open (no index yet) | 2.42 s | - | 1 | first picture ≤ 1.0 s; index done ≤ 2.4 s |
| Open again (with an index) | 1.38 and 1.57 s | - | 2 | ≤ 0.8 s |
| Seek to a far point | 166 ms | 117–302 | 20 | ≤ 100 ms |
| Seek by 2.4 seconds | 114 ms | 90–149 | 20 | ≤ 60 ms |
| Memory | 442 MB | - | 1 | ≤ 400 MB |

Keyframes in the sample are 10 seconds apart, so a seek has to decode up to 240 frames. This goal needs hardware or multithreaded decoding, and nearby frames kept.

### The video decoder

The decoder alone, measured with `cargo run --release -p kanisub-media --example look`, with the same file as above, which Windows remembered already, and an RTX 3080 Ti. Starting the program and painting the screen are not in it yet.

| Item | Graphics card | Range | CPU | Range | n |
|---|---:|---:|---:|---:|---:|
| Open until the first picture | 307 ms | 307–336 | 61 ms | - | 2 and 1 |
| Full index of 28,760 pictures | 775 ms | 775–822 | 555 ms | - | 2 and 1 |
| Seek to a far point | 60 ms | 19–285 | 67 ms | 31–202 | 39 |
| Seek by 2.4 seconds | 41 ms | 17–177 | 31 ms | 25–147 | 25 |
| Next or previous picture | 1.3 ms | - | 1.1 ms | - | 59 |

### KaniSub with 1080p video

The whole program, measured with `tools/measure.py --video`, with the same file as above on an SSD and its audio open too. Opening counts from starting the program. Seeking counts from the command until the window has painted the right frame. The seeking and text editing sets used 100,000 subtitle lines. Measured over Remote Desktop with other work on the computer.

| Item | Aegisub | KaniSub | Range | n | Goal |
|---|---:|---:|---:|---:|---:|
| First open until the picture is seen | 2.42 s | 0.40 s | 0.38–0.41 | 5 | ≤ 1.0 s |
| First open until the index is done | 2.42 s | 1.27 s | 1.24–2.77 | 5 | ≤ 2.4 s |
| Open again until the picture is seen | 1.38 and 1.57 s | 0.41 s | 0.39–0.41 | 5 | ≤ 0.8 s |
| Seek to a far point | 166 ms | 60 ms (p95 95) | 58–66 | 100 | ≤ 100 ms |
| Seek by 2.4 seconds | 114 ms | 53 ms (p95 108) | 52–61 | 100 | ≤ 60 ms |
| Next picture | - | 4.4 ms (p95 35) | 3.9–5.4 | 1,000 | - |
| Edit the text until it is seen on the picture | - | 2.8 ms (p95 8) | 2.8–3.1 | 300 | ≤ 33 ms |
| Peak memory while opening | 442 MB | 343 MB | - | 5 | ≤ 400 MB |

Playing 1080p60 for ten minutes, one run, with sound (silence was sent to the speakers):

| Item | KaniSub | Goal |
|---|---:|---:|
| Pictures not sent to the window | 0 of 35,970 | ≤ 0.1 % |
| Picture behind the sound | 1.7 ms (p95 2.4, highest 9.5), never ahead of the sound | ≤ 16.7 ms |
| Memory | about 410 MB, highest 436 MB | ≤ 400 MB, **still over** |

- **Memory is still over, and we found no part that is cheap to reduce.** Measured again for a full ten minutes, it was 405–459 MB, median 438 MB. Cutting the spectrum store from 64 to 32 MB gave 409–471 MB, which is no different, so the old value was put back. Pictures decoded ahead are already limited to 64 MB. Going lower would be paid for with stuttering when the computer is busy.
- **The frame rate on the screen is not confirmed yet.** Remote Desktop takes about 32 pictures per second, so the window painted only about half of them. It has to be measured again at the computer itself.
- **With a program being built at the same time, so that the CPU was full**, 0.7–1.0 % of the pictures were missing (two runs of one minute each), because the thread of the window had to wait its turn.

Typing with 100,000 lines, measured in turn, 5 runs of each with 100 keys per run:

| State | Median | Range | p95 |
|---|---:|---:|---:|
| No media open | 4.2 ms | 4.0–4.5 | 5.7 ms |
| Video and audio open, line not on the picture | 4.7 ms | 4.2–4.9 | 5.8 ms |
| Video and audio open, line on the picture | 4.8 ms | 4.7–5.2 | 12.8 ms |

The table above is from before the fix. The new measurement after it is in the next section.

### Typing with media open: the cause, and the result of the fix

**The window does not paint twice per key.** The measurement in `bench.rs` now counts frames per key: 1.00 with no media open or with the line not on the picture, and 1.02–1.11 with the line on the picture. The time of one key goes like this:

| Part | Time | Whose |
|---|---:|---|
| Change the document and tell what changed | 0.35 ms | KaniSub |
| nsh updates components and lays out text | 1.4–1.7 ms | nsh and our components |
| Paint the frame with Direct2D | 2.0–2.5 ms | nsh and the driver |

- **The median that rises with media open** comes from that one frame costing more, because the area of the picture has to be painted again too. The work of the picture itself takes about 2 % of the window's thread.
- **The high p95** comes from subtitles on the picture that are not ready in time for the first frame and appear in the next one. The letters in the edit box are no later.
- **Our own part is fixed:** finding the lines on the picture used to go through all 100,000 lines on every key (7 % of the engine's time). It now skips the chunks that are outside the time. Column widths no longer hash every chunk again (4 %), and the interface thread got the same priority as the media threads.

Measured in turn with the build from before the fix (`9e77126`) in the same round:

| State | Before | After | p95 before | p95 after | n |
|---|---:|---:|---:|---:|---:|
| No media open | 4.57 ms | 4.55 ms | - | - | 500 |
| Video and audio open, line on the picture | 4.98 ms | 4.79 ms | 14.6 ms | 8.8 ms | 400 |

**Still over 4 ms.** One and the same build gave 4.1–4.9 ms depending on the round, so only values measured in turn can be compared. Almost all that is left is in nsh and Direct2D. To go lower, nsh's painting would have to be changed, which is not worth the 0.1–0.8 ms that are missing.

On a spinning disk, with Windows not remembering this 2.4 GB file yet, the index takes about 14 s because the whole file has to be read. The first picture still comes in 0.76 s.

### The tools on the picture

Dragging on a 1080p video with `tools/measure.py --bench visual_drag,visual_turn,visual_clip`, 10,000 subtitle lines, from the mouse moving until the window has painted, without the wait for the screen.

| Tool | Handle | p95 | Goal | Subtitle | p95 | Goal | n |
|---|---:|---:|---:|---:|---:|---:|---:|
| Drag the position | 1.5 ms | 2.6 ms | ≤ 16.7 ms | 1.4 ms | 2.5 ms | ≤ 33.3 ms | 100 |
| Rotate on the X and Y axes | 2.1 ms | 3.7 ms | ≤ 16.7 ms | 2.1 ms | 9.6 ms | ≤ 33.3 ms | 100 |
| Clip to a rectangle | 1.3 ms | 2.1 ms | ≤ 16.7 ms | 1.1 ms | 1.8 ms | ≤ 33.3 ms | 99 |

The work that was there before, measured in turn with `c861f4d` (median over the runs, range):

| Item | c861f4d | Now | Runs |
|---|---:|---:|---:|
| Start the program with a file of 10,000 lines | 371 ms (334–666) | 357 ms (341–389) | 5 |
| Open a file of 10,000 lines | 8.5 ms (7.4–9.0) | 8.1 ms (7.5–9.1) | 5 |
| Type, 10,000 lines | 4.5 ms (4.3–4.6) | 4.6 ms (4.4–4.9) | 5 |
| Scroll one page | 5.6 ms (5.4–6.3) | 5.6 ms (4.9–6.2) | 5 |
| Type, 100,000 lines, video open | 5.6 ms (5.4–6.0) | 5.9 ms (5.0–6.5) | 4 |
| Edit the text until it is seen on the picture | 2.9 ms (2.8–3.0) | 3.1 ms (2.9–3.3) | 4 |
| Pictures missing while playing | 0 of 2,340 | 0 of 2,340 | 5 |

The values that differ lie within each other's ranges. The first, shorter playing set missed 2 of 696 pictures, but it did not happen again when repeated. Memory rose by about 28–42 MB, which is what checking the width of lines uses (33–38 MB), and that is in this build too.

### Karaoke timing

Dragging the line between syllables with `tools/measure.py --rows 100000 --bench syllable_drag,syllable_write --video`, 100,000 subtitle lines, a video open with its audio, from the mouse moving until the window has painted, without the wait for the screen, 5 runs.

| Item | Median (range over the runs) | p95 | Goal | n |
|---|---:|---:|---:|---:|
| Drag the line | 1.96 ms (1.81–2.20) | 4.93 ms | ≤ 8 ms | 1,000 |
| Drag the line, writing the tags into the subtitle line every time | 4.50 ms (4.39–5.06) | 6.44 ms | ≤ 8 ms | 500 |

The work that was there before, measured in turn with `5c27740`, 100,000 subtitle lines, 5 runs (median over the runs, range):

| Item | 5c27740 | Now |
|---|---:|---:|
| Start the program with the file | 708 ms (578–763) | 626 ms (548–1,035) |
| Open the file | 82.4 ms (80.6–85.9) | 83.7 ms (77.0–83.9) |
| Type | 5.98 ms (5.53–6.55) | 6.19 ms (5.63–8.00) |
| Scroll one page | 8.12 ms (7.83–9.05) | 7.79 ms (7.72–8.62) |

- Measured at `a48dee4`. Nothing was being built while measuring, but the computer had other work: up to 39–55% of the CPU was in use before each run. The values are therefore higher than on an idle computer, above all the start of the program, whose range is very wide.
- The ranges of the two versions overlap in every row, so no slowdown is seen, but a difference smaller than these ranges cannot be told yet.
- Runs during which something was being built are not counted. An earlier round of the dragging, on a computer with up to 100% of the CPU in use, gave a median of 1.86 ms and a p95 of 5.22 ms.

### Drawing subtitles

Measured with `cargo run --release -p kanisub-media --example draw`: a 1080p picture, two subtitle lines in Thai and English, 77 characters typed, from getting the new document until the subtitle layer is there, 3 runs. Painting the screen is not in it yet.

| Item | Time | Range | Goal |
|---|---:|---:|---:|
| Edit the text with 100,000 lines | 1.3 ms | 0.7–2.1 | 33 ms |
| First subtitle after opening, with starting libass | 29 ms | 29–30 | - |
| Find the fonts of all 100,000 lines | 10 ms | 10 | - |

### What is left blank

| Item | Reason |
|---|---|
| Time from pressing a key to light on the screen | Needs a high-speed camera or a light sensor |
| Start after a reboot | Not measured yet, because the computer has to be rebooted every time |
| Typing with video open in Aegisub | Aegisub's side has not been measured yet, neither with video open nor with audio open too |
| Dropped frames in Aegisub | A measuring tool from outside cannot count the frames really shown |

## Evidence that the goals can be reached

Small Rust prototypes, written for this study on the same computer (release build, no UI), gave:

| Work | 10,000 lines | 100,000 lines |
|---|---:|---:|
| Read and parse ASS | 6.4 ms | 66.7 ms |
| Snapshot, then edit one line | 0.001 ms | 0.001 ms |
| Shift the times of every line into a new snapshot | 1.0 ms | 27.9 ms |

1,000 FFTs of 2,048 points on one thread take 1.8 ms. Finding the waveform peaks of 2 hours of decoded mono audio with all threads takes 26–29 ms.

These numbers only prove the computing part. Starting the program, painting the screen and seeking in video on nsh were measured apart, in [nsh-findings.md](nsh-findings.md).

## What makes Aegisub slow, and how KaniSub will avoid it

All paths are in the source of Aegisub at commit `b8896988`. The licenses of all the libraries are in [licensing.md](licensing.md).

| Slow place | Evidence in the source | KaniSub's way | Library (license) |
|---|---|---|---|
| Undo copies the whole file on every edit, and undoing builds every line again | `src/subs_controller.cpp` (`UndoInfo`, 50 levels) | Keep lines in shared `Arc` chunks and copy only the chunk that is edited; undo is swapping a pointer | `std` or `imbl` (MPL-2.0+) |
| Repaints the whole grid when selecting, editing or moving the video | `src/base_grid.cpp:93`, `:141`, `:427` | Paint only rows that are visible and changed | `nsh` DataTable (Apache-2.0) |
| Measures column widths from every line | `src/grid_column.cpp:189` | Keep the largest value per chunk and update only the chunk that is edited | None needed |
| Fills the Actor and Effect lists by reading every line | `src/subs_edit_box.cpp:378` | An index of counts, updated with each edit | None needed |
| Repaints the whole audio display when a marker moves, and builds the markers of every line again | `src/audio_display.cpp:1218`, `src/audio_timing_dialogue.cpp:706` | Separate layers for the waveform and the markers; find only the lines in the visible range from a time index | `nsh` Canvas or `gpu_view` (Apache-2.0) |
| Computes the spectrum on the UI thread while painting | `src/audio_renderer_spectrum.cpp:204`, `:255` | Compute it as tiles in a worker and show a coarse picture first | `realfft` (MIT), `rayon` (MIT/Apache-2.0) |
| Decodes the whole audio into RAM, and waits for an index before showing anything | `libaegisub/audio/provider_ram.cpp`, `src/ffmpegsource_common.cpp:63` | Decode in stretches, starting with the visible one, and keep waveform peaks at several levels on disk | `symphonia` (MPL-2.0) |
| Every edit copies the whole file for the video thread, then turns it into text for libass to read again | `src/async_video_provider.cpp:173`, `src/subtitles_provider.cpp:71` | Send a snapshot without copying; give the renderer only the lines that overlap the current time | `libass` (ISC) |
| Blends subtitles into a BGRA frame on the CPU | `src/subtitles_provider_libass.cpp` | Send the YUV frame and the subtitles as textures in separate layers and blend them on the GPU | `wgpu` (MIT/Apache-2.0) |
| Save and autosave copy the file on the UI thread | `src/subs_controller.cpp:269` | Use a snapshot, write the file in a worker, then rename it over the old one | `std` |

The one value whose cause is not known for sure is the start of the program, because it was not profiled. KaniSub's way is to show the window first, and load fonts, dictionaries, media decoders and the audio device when they are needed.

## Rules for all work

1. The UI thread must not read files, decode media, do an FFT, check the spelling of a whole file, or loop over every line for a single keystroke.
2. Work that affects the numbers above must come with measurements on the same samples, at least 5 times, with the median and the range.
3. If the result is slower than the goal but faster than Aegisub, the work can be accepted, with a follow-up task opened to fix it. If it is slower than Aegisub, it is not accepted.
4. On the web, the goals for typing and scrolling the grid are the same. Opening files and media may be up to 2 times slower.
