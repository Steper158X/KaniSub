# Checking before handing over

One list shows what is still wrong in the subtitles, and leads to each line to put it right: Tools > "Check Before Handing Over" (`Ctrl+F7`).

- **Chosen**: a tool that stays open beside the lines, like finding and shifting. Whatever is put right leaves the list by itself. It never changes a line.
- **Reason**: what is wrong is found line by line and corrected in the edit box or the grid. A dialog would have to be closed for every single line.

## What it finds

| Kind | When | The limit, and where else it holds |
|---|---|---|
| Faulty lines | ends before it starts, or lasts no time; names a style the script does not have, also with `\r`; a `{` is never closed | |
| Overlapping times | see below | how much is allowed, 20 ms at first |
| Not translated | has no text; says the same as the original; a proposal still waits | the same rule as the translation view |
| Not as in the glossary | the same `Checker` as the "≠" in the grid | the same switch as the glossary |
| Wider than the picture | [measured with libass](too-wide-lines.md) | the same switch as the mark in the grid |
| Too many rows | more `\N` than that | 2 rows at first |
| Too fast to read | above the limit for warnings | the same number that colors the reading speed in the grid |
| Shown too briefly | speech that is shown for less time than that | 500 ms at first |

Comment lines are left out of all of them.

**One rule in one place.** They live in `kanisub-core/src/check.rs` and `width.rs`, know nothing of an interface, and the grid, the list and the answer for [AI programs](ai-programs.md) all ask there. Two marks of the grid had rules of their own that differed: it colored the reading speed of comments, and it underlined the times of every line shown together with the active one, signs too. Both now follow the rule here. Where a proposal stands in place of the text of a line, the marks in the grid are about the proposal, and the list is about the text, which is what would be handed over.

### When lines overlap

A wrong warning is worse than none: whoever sees fifty of them for signs stops reading the list. So two lines count only when **both** are speech **and** they compete for the same place:

- **Speech** is what [may be told to be too wide](too-wide-lines.md) (not placed, moved, turned or cut, no drawing), without karaoke tags, and with an empty Effect field. Scripts that make effects write into that field.
- **The same place** is the same layer, the same alignment (`\an` or that of the style) and the same vertical margin. A line at the top does not disturb one at the bottom. Another *style* in the same place does: "Main" running into "Italics" is a common mistake.
- **Lines with exactly the same start and end are meant to be together**: two people at once, or a text and its shadow.
- **More than 20 ms.** That is what rounding leaves when a file goes from SRT or frames to the hundredths of ASS. An overlap of one frame is a mistake already, since the lower line jumps for that frame.

The later of the two lines is listed, with the number of the other: usually one of the two times has to move, and this way one mistake is one entry. If it runs into several, the one that lasts longest is named.

What this does not see: two signs without tags in the same style, and a second voice that somebody put on a layer of its own by mistake.

### What was thought of and left out

- Kinds: words spelled wrong (the [spell checker](spell-checker.md) has its own way through them), gaps so small that they flicker, times off the scenes, rows longer than a number of characters (the edit box shows that), unknown tags, punctuation. Each would find a lot in good subtitles, or needs a taste of its own.
- **Rows that the player makes itself** when a line without `\N` is too long are not counted. How many there are depends on the font of the viewer.
- **Correcting** anything from the list. The commands for that are there already, one key away.

## Going to a line

- A click, or Enter in the list, selects the line as choosing it in the grid does: grid, edit box and video go there. After Enter the list keeps the keyboard, so that the arrow keys go on. Enter a second time at the same finding puts it into the text.
- **`F7` and `Shift+F7`** go to the next and the previous finding from the line one is at, past the end to the other end. They work while typing, and open the list without taking the keyboard to it. They go **by the order of the lines**, whatever the kind, because the work goes through the file. If a line has several findings, each is one step.
- The place is remembered as the line and the kind, not as a number in the list. So it does not matter how many disappear meanwhile.

## Fine as it is

- **A finding can be marked as fine**: the button beside it, `Delete` in the list, or `Ctrl+Shift+F7` while typing. It leaves the list and is not counted. "Show those marked as fine" brings them back in the list, pale, each with a button that takes the mark back.
- **A mark holds for one kind at one line, as that line is.** It has a sum of the text, the style, the layer, the margins, the actor, the effect and how long the line shows; an overlap also of where the other line lies from it, and the glossary of the words that were missing. When any of that changes the finding is back, and when it is undone the mark holds again.
- **Shifting the whole script keeps all marks**: the sum has how long a line is, not when it starts.
- **Kept in `checked` in [the folder with the app's data](data-folder.md)**, a JSON file for each script, called by a sum of its path, as [proposals](ai-programs.md) are. The subtitles get nothing of it, neither inside nor beside the file: whoever receives them has no use for it, and nobody has to remember to take it out. It has the kind, two sums, the row number and the start time of each, and no text.
- When a file is opened again a mark goes to the line with the same sum. If there are several, to the one with the same start, or else the nearest to its old row. If another program changed the line, the mark is gone, as it should be.
- What this costs: a file that is moved or renamed outside of KaniSub loses its marks, and they do not go along to another computer. At most 200 scripts are kept.
- Marking is no step of the undo: it changes nothing in the script. That is why there is a way to take it back in the same place.

## Switches and limits

They are at the top of the list, with the number of findings of each kind, and hold for the whole window and the next start. Where a mark in the grid has a switch or a limit already it is the same one, not a second: "Too fast to read" sets the limit for warnings of the preferences, "Wider than the picture" the mark in the grid, "Not as in the glossary" the glossary.

## When it finds nothing

It says so, and names what it did **not** look at and why: switched off, no original is known (then only lines without text can be told), no glossary, no way to measure how wide lines are, or still measuring.

## When an original counts as known

KaniSub gives every script it opens what it was at first as its original, so that a translation can begin at once. For a file that was translated elsewhere that would make every line "still the same as the original". So the original counts only for a file that is a translation here: one that is kept with an original, or that was opened in the Translation view. That is what `File::is_translation` says already, and what decides whether an original is saved.

## How it works

- `check::Check` keeps the findings of one version of the script. For the next version it asks `Document::changes` what is different and looks again at those lines and at every line that overlapped them before or does now. A change of the styles, the original, the glossary, the proposals or a limit looks at everything anew. A test makes random edits and compares with looking at everything each time.
- It runs beside the interface on a snapshot, a moment after the last change, and only while the list is open, for the tab in view.
- How wide lines are is known later, from the thread that measures them. The list shows the rest at once and says that it is still measuring.
- The open tool is the window's, so it follows the tab, without taking the keyboard when the tab changes. What was found, and the marks, are of the file.

## Programs

`check_subtitles` gives an AI program the same findings, a page at a time: the kind, the line, the figure and the limit. What the person marked as fine is left out and only counted. It reads only; to correct something there is `propose_translations` as before.
