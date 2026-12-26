# Karaoke

- **Chosen**: `karaoke.rs`, `kanji.rs` and `syllables.rs` in core hold all the rules and can be tested without a screen. The first two are ported from `libaegisub/ass/karaoke.cpp`, `src/audio_timing_karaoke.cpp`, `libaegisub/common/karaoke_matcher.cpp` and `src/dialog_kara_timing_copy.cpp`, so the files have the ISC and BSD-3-Clause notices.
- **The sum is always the length of the line**: only the start time of each syllable is kept, and a syllable ends when the next one starts or the line ends. The `\k` values are computed when written, so they cannot add up wrong. There is a test with random edits too.
- **The old commands** to join as karaoke and split by karaoke now use the same reader. The results still agree in all 48 cases kept in the tests.

## Compared with Aegisub

`python tools/bench/compare_karaoke.py <Aegisub folder> <work folder>` drives Aegisub on a desktop that is not shown, with mouse and keys, using blank audio and playing no sound, then compares the saved text with KaniSub's. Of 326 cases 321 are equal, and the other 5 differ on purpose.

- Karaoke mode, 310 cases: no `\k`; `\k \kf \ko \K` mixed; `\pos` and `\t` between syllables; empty syllables; one `\k` with spaces; lines without times; a first syllable that starts late; spaces at the edges; `\kt`; Thai, Japanese and English; and line times that change. Splitting, joining, dragging, changing the length, changing the kind of tag, accepting and canceling.
- Kanji Timer, 16 cases, with Thai, going back and skipping lines.
- Aegisub's own tests for `karaoke_matcher` are in `kanji.rs`, and every one gives the same answer.
- Only read in the source, not driven for real: right-click to play a syllable, the order of playing when going to the next syllable, and the display scrolling during a drag.
- Aegisub drops spaces at the end of a line when it reads a file. KaniSub keeps them, so the compared cases have no spaces at the end of a line.

## Nothing is lost

| Matter | What KaniSub does | Reason |
|---|---|---|
| Two sets of tags in the same place when syllables are joined | Both are kept | No tags are lost |
| Splitting by hand, then pressing commit times (G) | They are written to the line | A commit button must not throw work away |
| Kanji Timer and the tags of the destination line | Kept at the same letters, except the old `\k` | No tags are lost |
| Kanji Timer with text left over in the destination | Goes to the last syllable | No lyrics are lost |
| Kanji Timer with two lines of different lengths | The sum is that of the destination line | The rule about the sum above |
| Splitting a syllable inside a character | `\N`, `\h`, and Thai consonants with the vowels, marks and letters that belong to them cannot be split | No tone marks left hanging |

### Karaoke mode in the audio panel

The switch is at the end of the audio toolbar and in the Audio menu. People who do not use it see only this switch.

| Matter | What KaniSub does | Reason |
|---|---|---|
| Dragging with auto commit on | The line follows the mouse, then it is written once on release, and the picture changes then | One drag is one undo |
| Esc during a drag | The line goes back to where it was | A wrong drag can be taken back |
| Cancel button | Takes back splits, joins and times that are not accepted yet | The line is as before in every byte |
| Dragging with Ctrl | Counted from where the drag began, so dragging back brings back the old distance | A drag that went too far can be corrected |
| The same line is read again | Stays on the same syllable | You can undo and go on |
| Using the row of syllables with the keyboard | `K` goes to the row, arrow keys choose a place, Enter splits, Delete joins, Esc goes back | Everything can be done without a mouse |
| Kind of tag | Right-click, and a button that shows the kind in use | It can be seen |
| Splitting by language | A button at the end of the row | See the next section |
| No audio | The buttons are gray and give the reason | You know what to do |

- A line that is read as a single syllable is split at the spaces, even if it has a `\k` already (`Karaoke::SetLine`), and an empty syllable without time does not count as one. So when `{\k0}{\k100}one two` has been written, coming back to the line shows `one ` and `two`. The text in the file does not change until it is accepted. In all other cases the syllables seen before accepting are the same as those read back.
- The lines do not snap to keyframes, other subtitle lines are not shown, the mode is off every time the program opens, and `\kt` is read as 0.
- A negative `\k` is read as 0.
- The lines between syllables are dark yellow in the light theme, because bright yellow cannot be seen on white.

### Kanji Timer

It is a dialog inside the program. It is in the Timing menu and not on the main toolbar, so that people who do not do karaoke see no extra button. It works without audio.

| Matter | What KaniSub does | Reason |
|---|---|---|
| Closing the window | Closing and Esc write; a cancel button does not | You can try it and throw it away |
| Pressing Start again | Accepted lines stay | No work is thrown away |
| Going back | Goes back the last step, accepted or skipped | After skipping a line, the same pair comes back |
| Enter when the source is used up but the destination is not, and nothing is selected | Accepts the line, and the text left over goes to the last syllable | Words such as 咲く can be done with the keyboard |
| Telling about an error | A text in the same window | Nothing to close each time |

## Splitting syllables by language

Splitting only at spaces leaves a Thai or Japanese line as a single syllable. A button splits it further; nothing happens by itself when it is not pressed.

- **Thai**: splits at **syllables**. Words are split with the same dictionary as before, then the most likely pattern of syllables is found in each word. Words that are not written as they sound are in a short list in `syllables.rs`.
- **Measured** on lyrics we wrote ourselves, with the answers (`tests/data/lyrics`), two sets measured for the first time before they were used to tune the rules:

| Set | Places split right / found / really there | Lines right as a whole |
|---|---|---|
| held, 30 lines | 247 / 249 / 251 | 25 |
| last, 20 lines | 161 / 163 / 161 | 19 |

- After correcting what was found, it is 249 / 250 / 251 and 161 / 161 / 161. The numbers after the correction are therefore better than should be expected with new songs. The sets are small and all written by us. Names and loanwords are probably wrong more often than this.
- **Japanese**: kana one by one with the small ones that follow, and kanji one by one, because their reading is not known.
