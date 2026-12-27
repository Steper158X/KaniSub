# The glossary of a series

A series has names and terms that have to be translated the same way in every
episode, and people who each speak in their own way. The glossary keeps both:
**words** (how a word of the original is translated, what kind it is, a note,
or that it stays as it is) and **characters** (the name as in the Actor field,
the name in the translation, what they call themselves and others, who they
speak to differently, their endings, a note).

It helps in the translation view, it marks lines that do not follow it, and an
AI app that translates gets the part of it that its lines need.

## Where it is

A file of its own beside the subtitles: `Frieren.glossary.kanisub`. The person
sees it there, copies it with the folder and sends it to another translator.
**Nothing of it is ever written into the subtitles**: a finished `.ass` goes to
others, who have no business with the notes.

The file is JSON with one entry to a row, so that it can be read, compared and
repaired by hand. What KaniSub does not know in it (from a newer version) is
kept when it is written. Limits: 5,000 words, 1,000 characters, 200 characters
in a text, 1,000 in a note, 16 MB for the file.

Not in the app's data folder, where nobody sees it and no backup of the work
has it. Not in the `.ass` as extra data, for the reason above.

## How a file finds it

In this order, and the first that is there counts:

1. What the person chose for this series in this folder (*Glossary → Choose
   File…*). That is remembered in the settings, for the 200 newest.
2. In the folder of the subtitles, the glossary whose name fits the name of the
   file. `[Group] Frieren - 03v2 [1080p].ass` and `Frieren.S01E04.th.ass` are
   both of *Frieren*: brackets, numbers of episodes and what follows them do
   not count. Of several the longest name wins.
3. The only glossary in that folder, unless its name is that of other subtitles
   there.
4. In the two folders above, one whose name fits the file or the folder that
   the file is in: series with a folder for each episode.

A new one is named after the series, or after the folder when the name of the
file is only a number. So the next episode finds the glossary by itself.

- **Subtitles that were never saved** keep theirs in the app's data folder
  (`glossaries`, the newest 50). When they are saved the glossary moves beside
  them, or its entries go into the one that is there. A recovery copy without
  a place takes the newest of those.
- **Subtitles out of a video** look beside the video.
- **A folder nobody may write to**: the glossary stays in the data folder, is
  remembered for that series, and the status line says so.
- **In a browser** it lives as long as the page, and is the same for all scripts opened there. CSV brings it in and out. Closing the page
  while something of it was not exported makes the browser ask first.

## Two files, two windows, and damage

Tabs of one window that have the same glossary share it in memory: a change in
one is there in the other at once. What follows is about two windows.

Episodes 3 and 4 may be open side by side, with the same glossary. Every change
is written about a second later, and a window looks every two seconds whether
the file is another one. Before writing, the file is read again under a lock
and the two are brought together entry by entry and field by field (`merge`):
whatever only one side changed is as it is there. Where both changed the same
field, the later one to write wins; an entry that one side deleted and the
other changed stays. Undo in the dialog is the same operation backwards, so it
takes back one's own step and nothing that the other window did.

A file that is no glossary is left as it is and never written over; a new one
gets another name. Of a damaged one everything whole is read, and a copy goes
to the data folder before anything is written.

## Finding words

One rule in one place, `kanisub_core::glossary`. The marks in the original, the
sign in the grid, the answers to an AI and later the check before handing over
all ask `Checker`.

- **Whole words** where a script has them, in any case unless the entry says
  otherwise. `'s` and `s'` belong to the word, for terms also a plural `s`.
- **Japanese, Chinese, Thai**: no limits between words.
- **The longest entry wins** where two begin in the same place or overlap:
  *Demon King* is not a *King*.
- **Tags, `\N` and `\h`** do not hide a word: `Fri{\i1}eren` is found, and marked
  from its first letter to its last.
- **Full and half width, and Thai** written with other signs for the same
  letters, count as the same, as in the spell checker. Spaces do not count when
  a translation is looked for.
- **Names of characters** are words too, in every spelling they have.

The words are looked up by their first two letters, so that 2,000 entries cost
hardly more than ten.

## A line that does not follow it

A line is marked when it is translated, a word of the glossary is in its
original, and none of the accepted translations is in the translation. Rather
no mark than a wrong one, so there is none

- on lines that still wait for their translation, comments and drawings,
- for entries without a translation, or characters without a name in it,
- when any one of several accepted translations is there,
- for the name of a character when the speaker calls them something else, and
  that is there: a brother who says พี่ where the original has his sister's name,
- for the way a character speaks: who is spoken to is not in the file, and
  Thai leaves pronouns out all the time.

The mark is a “≠” where the grid has the “✓” of a translated line, and the word
in red above the box. A sign of its own at the end of the row cost 1 ms for each
turn of the wheel, this one nothing.

Names are often replaced by a pronoun in Thai, and that is right. So the mark
can be turned off **for that line** or **for the entry**. A line is remembered
by a checksum of its original in the glossary's entry: it holds in the copy of
another translator and tells nobody what the line was.

## What an AI app gets

- `get_open_subtitles` says that there is a glossary and how large.
- `read_lines` gives, with the lines, only the entries whose word is in one of
  them and the characters who speak or are named there. The program does not
  have to know to ask, and a glossary of 2,000 entries costs no more than what
  is used.
- The answer of `propose_translations` names, among the other problems, what
  does not follow the glossary.
- `propose_glossary` hands in new words and characters. They wait in the dialog
  until the person takes them or throws them away: **beside, never in**, as
  translations do. A program cannot change or delete an entry. For one that is
  there it can fill in what is empty, also only as a proposal.

A glossary can come from a stranger, as subtitles can. So its texts go to the
program as material with the same note (see [ai-programs.md](ai-programs.md)),
tags, control characters and signs that turn text around are taken out when it
is read, and the limits above hold for a file, a table and a program alike.

What waits is kept in the data folder, by series, like proposals for lines.

## CSV

Excel and Google Sheets open it by a double click: UTF-8 with a byte order mark,
headings in the language of the interface, several values in one cell with
` | ` between them. Words and characters are a table each. Reading takes
headings in either language, `,` `;` or tab, and columns in any order. A cell
that a spreadsheet would take for a formula gets a `'` in front, which is taken
off again.

## Turning it off

*Preferences → Interface → Translating → Use a glossary while translating*, for
people who do not want one more thing in their way. It is on at first: without
a glossary only the two buttons and the menu entries are there.

- **Off, there is nothing of it**: no buttons, no words above the line, no
  marks, no menu entries. Its keys do nothing. The hotkey page still lists its
  commands, because their keys stay the person's. The menu entries are gone and
  not grey: grey is for what can be had by doing something else first.
- **It costs nothing**: no glossary is looked for, read, written or watched.
  What was not in its file yet is written at the moment it is turned off, and
  that is the last.
- **Nothing is deleted.** Turned on again, the same glossary and the same
  proposals are there, with what others wrote meanwhile. One that was waiting
  for its subtitles to be saved goes beside them then.
- **One place is asked**: `editor.glossary.is_on`. While it is off,
  `Glossaries` holds no checker, no proposals and no file, so whatever goes by
  those has nothing to show or to say. The check before handing over does the
  same.
- **An AI app** gets answers without a word of a glossary, and
  `propose_glossary` is refused with a sentence that says where it is turned on
  again. The tool itself stays in the list: programs ask for that once, often
  before any window is open.
- **All open windows** follow at once. Each is a program of its own that reads
  the settings when it starts, so the switch is also written into a small file
  in `told` in the data folder, and the system wakes the other windows when
  something changes there (`platform::others`). No timer runs for it. Other
  settings still count for the other windows from their next start.

## Not done

- **Checking pronouns and endings.** See above.
- **A glossary for several series**, or one on a server.
- **Inflected forms** other than those named. An entry can have several
  spellings.
