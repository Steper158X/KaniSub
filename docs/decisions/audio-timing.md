# Timing on the audio display

- **Chosen**: all mouse gestures, keys and defaults of Aegisub that are in [ux.md](../aegisub/ux.md), including auto commit, which is off, and going to the next line on commit, which is on. All the rules are in `kanisub-core/src/timing.rs` and can be tested without a screen.
- **Reason**: people coming from Aegisub can keep their habits.
- **One drag is one undo**: what commits by itself is joined until you commit with a key or go to another line.
- **Letter keys**: the letter on the key counts. If the keyboard is in Thai, the position of the key counts instead, so there is no need to switch the language before timing. In Aegisub there is.
- **Numeric keypad**: times lines even with the cursor in a text box, like Aegisub, but only when audio is open and no dialog or find panel is. nsh does not say which part of the keyboard a digit is from, so the program on Windows reads the messages of its own window thread (`crates/kanisub/src/windows/keys.rs`). It does not listen to other programs.
- **Different from Aegisub**: the track is chosen in the Audio menu. Options that Aegisub hides in its preferences (snapping, other lines, the mouse wheel) are in the Audio menu too.
- **To change it later**: keys can be set on the page for changing keys, which came later ([hotkeys.md](hotkeys.md)).
