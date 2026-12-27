# Changed copies of other projects' code

## `nsh-base`

`nsh-base` 0.11.0 of [Native Shell](https://github.com/longbridge/nsh), Copyright 2026 Longbridge, Apache-2.0 (`nsh-base/LICENSE`).

KaniSub changed it: an editor asks the app where the rows of a text end and which word a double click takes, because nsh knows no
words in scripts without spaces, such as Thai. Everything changed is in `nsh-base.patch`:

- `src/editor/words.rs` is new
- `src/editor/mod.rs`, `display.rs` and `movement.rs` call it
- `src/plot.rs` stands in for the charts with nothing in it, because `nsh package` may ask for them by itself
- `Cargo.toml` has no `[[test]]`, because the tests are not here

Left out without other changes: `tests`, `fonts` and the modules KaniSub does not build (`rich_editor`, `plot`, `term`, `emoji_picker`).

`nsh package` guesses from the words in KaniSub's sources which of these it needs, comments too. If the web page stops at `file not
found for module term`, somebody wrote "terminal" there: use another word. `tools/web_words.py`, a part of the checks, finds such words.

`[patch.crates-io]` in `Cargo.toml` puts it in place of the published crate. `nsh package` refuses such an app, so `tools/web.py` builds the
web page from a copy of the sources without the patch and gives the patch to Cargo itself.

For the next version of nsh:

1. Copy the new `nsh-base` here without what is left out above.
2. Run `git apply vendor/nsh-base.patch` and settle what does not fit.
3. Write the patch again: commit the untouched copy first, then `git diff` against it.
4. Put the new version and checksum in `tools/web.py`.

To drop it: once nsh takes row ends from the app itself, delete this folder, `[patch.crates-io]` and `tools/web.py`, and hand
`words::row_end` (`crates/kanisub-core/src/tags/words.rs`) to nsh's own interface in `teach_words` (`crates/kanisub-ui/src/edit_box.rs`).
