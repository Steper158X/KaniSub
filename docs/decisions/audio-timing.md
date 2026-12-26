# Timing on the audio display

- **Chosen**: the left button sets the start and the right one the end. Edges can be dragged, `Alt` drags the whole line, `Ctrl` drags edges that touch, `Shift` turns snapping around, and the middle button moves the video. Auto commit is off and going to the next line on commit is on. All the rules are in `kanisub-core/src/timing.rs`, ported from Aegisub's `audio_timing_dialogue.cpp`, and can be tested without a screen.
- **Reason**: one hand stays on the keyboard and the other on the mouse, and people who time subtitles already have these habits.
- **One drag is one undo**: what commits by itself is joined until you commit with a key or go to another line.
- **Letter keys**: the letter on the key counts. If the keyboard is in Thai, the position of the key counts instead, so there is no need to switch the language before timing.
- **Numeric keypad**: times lines even with the cursor in a text box, but only when audio is open and no dialog or find panel is. nsh does not say which part of the keyboard a digit is from, so the program on Windows reads the messages of its own window thread (`crates/kanisub/src/windows/keys.rs`). It does not listen to other programs.
- **In the Audio menu**: the track, and the options for snapping, other lines and the mouse wheel, so that they are at hand while timing.
- **To change it later**: keys can be set on the page for changing keys, which came later ([hotkeys.md](hotkeys.md)).
