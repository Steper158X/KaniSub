# The spell checker

- **Chosen**: a wavy line under misspelled words in the edit box and the translation box, a right-click menu with the suggestions on top, and a panel on the right that goes through the whole file. All three use the one `Speller` in core. Thai and English are checked together, so there is no choice of language.
- **The panel** has Aegisub's field names, order and buttons. It starts at the cursor, wraps around to the top of the file and stops when it has gone round. "Replace all" is a single undo step.
- **Fast**: the dictionaries are read off the UI thread, 0.3 seconds after the window is up. A key press checks only one line, about 0.03 ms, plus about 0.1 ms for each Thai word that is not known. Going through the whole file and looking for suggestions are off the UI thread.
- **The word being typed is not underlined** until you are past it, have stopped typing for 0.8 seconds, or leave the box.
- **The user's words** are kept with the settings under the name `spell_words`, in the format of Aegisub's `user_en_US.dic`, so they work on the web too. KaniSub neither reads nor writes Aegisub's file.

## Different from Aegisub on purpose

| Matter | Aegisub | KaniSub | Reason |
|---|---|---|---|
| Suggestions for Thai | Correct only the word that is marked | May replace the words beside it too | A misspelled Thai word is split into several pieces, but only one of them looks wrong |
| Add to dictionary | Adds the word that is marked | If you type a longer word that is in the line, or select text before the right-click, that word is added. The button always says which word it will add | Only one piece of a name may be marked |
| Replace all | Replaces the word wherever it is met from here on, until the window is closed | Replaces in the whole file at once | You see the result and the number at once, and one undo takes it back |
| When all is checked | A message box, then the window closes | Said in the panel | No extra window |

Dictionaries for other languages and importing word lists have no screen yet. Core supports them already (`set_latin`, `add_list`).
