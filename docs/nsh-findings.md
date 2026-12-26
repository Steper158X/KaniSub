# Trying nsh for KaniSub

nsh 0.11.0, Rust 1.100.1, measured on 25 December 2026

## The answer

- **nsh is fast enough to go on with.** Everything in the table below is faster than Aegisub with 100,000 lines.
- **The target on Windows is Win32/Direct2D**, which is nsh's default. GPUI is not used, because it draws Thai wrong.
- **One set of interface code works on both Windows and the web.** What has to be written separately is files and showing video.

What does not pass yet, or is not known yet:

- Scrolling the grid by a whole page takes 4.9 ms, over the limit of 4 ms (Aegisub 9.7 ms). Turning the wheel takes 2.7 ms.
- The frame rate on a real screen has not been measured, because the monitor was off the whole time.

## Our limits with 100,000 lines

| Limit | Win32 result | Passes |
|---|---:|---|
| Start the program ≤ 400 ms | 350 ms (336–443) | Yes |
| Type ≤ 4 ms | 3.82 ms (3.77–4.11) | Yes, but with little room left |
| Wheel, 3 rows ≤ 4 ms | 2.65 ms (2.53–2.66) | Yes |
| Scroll a whole page ≤ 4 ms | 4.86 ms (4.70–5.44) | **No** |

A later round of measuring gave 4.1–4.9 ms for typing, which is over the limit ([performance.md](performance.md#typing-with-media-open-the-cause-and-the-result-of-the-fix)).

**Why scrolling a whole page takes so long**: about 2.3 ms is work of nsh's engine (laying out about 75 new texts with DirectWrite), and about 2.5 ms more is painting on the window's thread. KaniSub's own code takes less than 0.3 ms. It is already down from 12.5 ms.

The choices for getting below 4 ms:

| Choice | The price |
|---|---|
| Accept this value (**chosen**) | Nothing. It is still less than a third of a frame at 60 Hz |
| Join the start and end cells into one text | Should cut the layout by about a fifth, but columns cannot be aligned and cells cannot be underlined separately |
| Draw the grid ourselves in a single Canvas | Selection, cutting text and accessibility would all have to be written, and it may not be faster |

## The numbers side by side

In ms. The middle value of the medians of all runs, with the range of the medians in brackets. A file of 100,000 lines. Aegisub's are from [performance.md](performance.md).

| Work | Aegisub | Win32 (5 runs) | GPUI (3 runs) | Web (2–3 runs) | Goal |
|---|---:|---:|---:|---:|---:|
| Start the program with the file | 856* | 350 (336–443) | 387 (384–403) | 550** | ≤ 400 |
| Start after the exe is driven out of the cache | 956* | 338 (328–364) | - | - | ≤ 600 |
| Open the file | 356 | 88 (74–105) | 75 (72–82) | - | ≤ 150 |
| Save (3 runs) | 89.9 | 37 (35–37) | - | - | ≤ 60 |
| Split lines by karaoke, whole file (1 run) | - | 264 | - | - | no freeze |
| Duplicate every other line (1 run) | - | 93 | - | - | no freeze |
| Scroll one page | 9.70 | 4.86 (4.70–5.44) | 6.69 (6.55–6.83) | 10.2 (9.9–10.3) | ≤ 4 |
| Wheel, 3 rows | - | 2.65 (2.53–2.66) | 3.59 (3.44–3.81) | 5.2 (5.1–5.2) | ≤ 4 |
| Type | 10.1 | 3.82 (3.77–4.11) | 4.29 (3.85–4.36) | 5.2 (5.1–5.3) | ≤ 4 |
| Undo typing | 86.2 | 3.60 (3.56–4.68) | - | - | ≤ 8 |
| Next line | 13.6 | 5.89 (5.78–6.57) | 9.12 (9.10–9.43) | 9.2 (8.9–9.2) | ≤ 8 |
| Select every line | - | 3.93 (3.86–4.24) | - | - | - |
| Shift the times of every line | 42.4 | 6.58 (6.12–7.61) | 11.1 (10.4–12.0) | 10.5 | ≤ 35 |
| Undo the shift | 79.4 | 5.77 (5.55–6.04) | - | - | ≤ 8 |
| Drag a marker on the waveform | - | 3.95 (3.69–3.96) | 8.25 (7.50–9.03) | 5.6 (5.5–5.6) | - |
| One 1920×1080 picture | - | 3.52 (3.35–4.24) | 3.62*** | see the section on the web | - |
| Program size | - | 39.5 MB | 52.4 MB | 6.5 MB (Brotli 2.0) | - |

Saving, splitting and duplicating run off the interface thread. The longest time the interface did not answer was 16.5, 20.6 and 18.6 ms in that order. The first save, which also keeps a copy of the old file, took 35–38 ms.

\* Aegisub was timed without opening a file, while KaniSub's time includes opening 100,000 lines
\** From starting to load the page from the same computer, without real network time
\*** GPUI's p95 jumps to 481 ms with the monitor off, so nothing can be concluded about smoothness

The slowest parts on Win32 (100,000 lines):

| Work | p95 | Mean of the slowest 1 % |
|---|---:|---:|
| Scroll one page | 6.97 | 17.1 |
| Wheel | 3.65 | 4.2 |
| Type | 5.07 | 5.5 |
| Next line | 8.15 | 17.8 |

A file of 10,000 lines on Win32: start the program 330, open the file 9.9, one page 5.08, wheel 3.07, type 4.18, undo 3.57, next line 7.32, shift the times of every line 7.58 ms. Many of these are higher than for the large file because the computer was busy (other work used up to 35–47 % of the CPU before some runs). So the number of lines hardly affects scrolling and typing.

Memory is 121–124 MB while scrolling a file of 100,000 lines, and 114 MB (private) when idle, which uses 31 ms of CPU in 10 seconds.

Core without the interface (`cargo bench -p kanisub-core --bench core`, 100,000 lines): type 0.018 ms, shift the times of every line 0.068 ms, undo 0.00006 ms, read the file 46 ms, write the file 19 ms, waveform peaks of 10 minutes of audio 5.3 ms.

## How it was measured

- Computer: Ryzen 9 5900X, RAM 32 GB, RTX 3080 Ti, monitor 1920×1080 60 Hz, Windows 11 Pro 26300, without admin rights
- Release builds, one at a time, with the files from `tools/bench/gen_samples.py` that Aegisub was measured with
- **Times** count from giving the change until the picture with the result is painted, without the keyboard, the compositor and the monitor. Each run repeats it 30–200 times (opening a file 7 times)
- The measuring tool waits until more than 88 % of the CPU is free before it starts, and warns if it cannot. Some of the runs that start the program and open a file with 100,000 lines began with 23–28 % of the CPU in use
- GPUI does not paint at all when the monitor is off, so it was asked to paint every 2 ms (`--repaint`). GPUI's values can therefore be up to 2 ms too slow, which is close to many of the differences. The main reason for not choosing GPUI is therefore Thai, not speed
- The web was measured in Chrome 159, headless, with waiting for the screen turned off, until after the paint

```
python tools/measure.py --rows 100000 --bench page,scroll,type --repeat 5
python tools/measure.py --exe target/release/kanisub-gpui.exe --rows 100000 --bench page --repaint
```

## Results one by one

### The grid

**Works.** Builds only the rows that are seen, selects several rows with Shift, Ctrl and dragging, and moves with the arrow keys, Page Up/Down, Home and End.

Gaps found in nsh:

- Every cell sends UI Automation events when a program is listening, which took 61 % of the scrolling. Solved by making the grid a single control ([why](decisions/grid-accessibility.md))
- Text with only `truncate` is measured twice. Solved with `whitespace_nowrap`
- On the web there is no scroll event before the first scroll, so the height is read from `on_layout`

### Thai

**Works on Win32 and the web.** Vowels and tone marks are in the right place, the caret moves by whole clusters, a selection does not cut through one, typing with the Kedmanee layout of Windows works, and so does the IME in the browser.

- By nsh's default, Backspace deletes a whole cluster. KaniSub changes that to one character at a time
- nsh itself breaks Thai lines in the middle of syllables. KaniSub changes `nsh-base` to break between words ([why](decisions/thai-line-breaking.md))
- Ctrl+arrow, Ctrl+Backspace and a double click work by Thai words

### Video

**Pictures can be sent fast enough on Windows, but the frame rate on the screen is not confirmed.** An RGBA picture of 1920×1080 takes 3.52 ms, including making the test picture (p95 4.8, slowest 1 % 6.5, n 1,000), against the 16.7 ms there are per frame at 60 fps. `video_play` has to be measured again at the computer itself with the monitor on. `gpu_view` has not been tried yet.

**`next_frame` stops when the computer's monitor is off, even when it is watched through Remote Desktop.** nsh takes it that nobody sees it (`presence.rs`: `GUID_CONSOLE_DISPLAY_STATE`). Work that has to go on, such as playing video, is therefore driven by time instead ([how](decisions/video-panel.md)). Pictures sent with `redraw()` still reach the screen as usual.

### Waveform

**Works.** On Windows we draw the pixels ourselves into a Direct2D bitmap. The markers and the play line are nsh views on top of it, so dragging a marker does not draw the waveform again. The measurements are in [performance.md](performance.md#kanisub-with-2-hours-of-audio).

- `on_touch` is the left button only. Dragging with the right button has to be put together from `on_context_menu`, `on_mouse_move` and `on_mouse_up`, and mouse movement is no longer received once it leaves the panel
- A picture sent with `redraw()` reaches the screen one frame before everything else. Sent as a property of the component, it appears together with the rest, and going to the next line is 2–3 ms faster

### Hotkeys, file dialogs and dialogs

| Item | Result |
|---|---|
| System-wide hotkey (Ctrl+Alt+P) | Windows lets KaniSub take the key, and gets it back when the option is turned off. It was not really pressed, because that would wake the monitor |
| The file dialog of Windows | nsh called it, but the dialog did not appear. The .NET dialog on this computer did not appear at that time either, **so this is not confirmed** |
| Dialogs in the app | The focus stays inside, Esc closes and the focus goes back to where it was, a tall dialog can be scrolled in a window of 700×330 |
| Search panel | Does not cover the editing, and can be moved between the right and the bottom |
| numpad | `keymap` cannot tell it from the number row, and nsh does not say while you type in a text box. It can be told by reading the messages of the window's thread ([hotkeys](decisions/hotkeys.md), [timing](decisions/audio-timing.md)) |

### GPUI

The same interface code compiles and runs, but **Thai text overlaps and is out of place**, with both Tahoma and Leelawadee UI. The two upper pictures are GPUI (Leelawadee UI, Tahoma), the lower one is Win32:

![Thai on GPUI beside Win32](images/gpui-thai.png)

GPUI has no system-wide hotkeys yet, and the file is over 13 MB larger.

### Web

![KaniSub in Chrome](images/web-light-th.png)

| Item | Result in Chrome |
|---|---|
| Layout, themes, languages and remembering settings | Works |
| Typing Thai, Backspace, IME | Works |
| A grid of 100,000 lines | Works |
| Audio | Files cannot be opened yet, and the audio panel says so (task W-2) |
| Dialogs in the app, focus, Esc | Works |
| Opening files | Works through the browser's file picker and by drag and drop |
| Asking for the charset (Windows-874), importing plain text, asking before work is thrown away | Works |
| Saving | Gives a downloaded file. The old file cannot be written over |
| Closing the tab with unsaved work | The browser warns |
| Opening video files | Not yet, and the video panel says so (task W-3) |
| Sending 1920×1080 pictures | **13 pictures per second, not enough**, and it slows down the whole page just as much |

Pictures are slow because nsh turns every frame into an image file on the interface thread. The way out is to let the page decode with WebCodecs and draw on a canvas of its own, which has not been tried yet.

All of `kanisub-core` and `kanisub-ui` can be shared. What has to be written twice is access to files, decoding and showing video and audio, and background work, which are in `crates/kanisub-ui/src/platform` and `web/host.js`. Supporting the web does not slow Windows down, because what differs is chosen when compiling.

To try it on your own computer (needs the `nsh` CLI 0.11.0 and LLVM/clang, with `CC_wasm32_unknown_unknown` and `AR_wasm32_unknown_unknown` set):

```
python tools/web.py
```

The page is then in `.nsh/page/KaniSub`. `nsh package` cannot be used directly, because nsh does not take apps that change `nsh-base` ([the way around it](../vendor/README.md)).

## Risks that are left

- nsh is at 0.x, so it is pinned to `=0.11.0`, and this set of measurements has to be run before moving to another version
- Typing has 0.2 ms of room before the limit. Anything added to the edit box has to be measured every time, above all the spell checker
- The program file is 39.5 MB, and nobody has looked yet at which part is large
