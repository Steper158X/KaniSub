# Breaking Thai lines on nsh

- **Chosen**: the edit box asks KaniSub where a row ends, through a changed `nsh-base` in `vendor/`. The words come from `thai.rs`. Text that is only shown gets U+200B at the word edges when it is shown.
- **Reason**: nsh has no public way to add places to break. The change is about 40 lines, works the same on Windows and the web, and puts no character into the text.
- **Rules**: breaks between Thai words, between Thai and English, and after `\N`. A row never starts with `ๆ` (the repeat sign) or `ฯ` (the abbreviation sign). A word longer than the row breaks between consonants, without separating vowels and tone marks.
- **Moving and deleting by word**: KaniSub takes the keys itself and uses nsh's public API. A double click selects one word through the changed part.
- **Not chosen**:
  - Changing `unicode-linebreak`, which is much smaller, because nsh gives it the text only up to the edge of the row. Tried with 7,865 sentences, 2–3 % of the rows broke in the wrong place.
  - Putting U+200B into the edit box, because caret positions and copied text would be wrong.
- **Trade-off**: a copy of `nsh-base` in the repo, 5 MB, that has to be compared again every time nsh is moved to another version; and the web page has to be built through `tools/web.py`, because `nsh package` does not take apps that change `nsh-base`. How to do it is in [vendor/README.md](../../vendor/README.md).
- **To change it later**: delete the copy when nsh itself can take places to break from the app.
- **Not done yet**: sending the patch to the nsh project.
