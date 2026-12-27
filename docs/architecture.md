# How the code is laid out

For somebody who wants to change something and does not know where. The comment at the top of nearly every file says what is in it, and [decisions](decisions/README.md) says why things are as they are. How to build is in [building.md](building.md).

## The crates

| Crate | What belongs there |
|---|---|
| `crates/kanisub-core` | What subtitles are and what is done to them: reading and writing files, editing, undo, search, times, tags, Thai words, karaoke. It knows no interface and no operating system, reads no files by itself, and is built for the web too. |
| `crates/kanisub-media` | Sound and video: decoding with Symphonia and FFmpeg, peaks and spectrum, playing, and the subtitles libass draws. No interface. |
| `crates/kanisub-ui` | The interface, written with [Native Shell](https://github.com/longbridge/nsh) (nsh). All that differs between machines is behind `src/platform`. |
| `crates/kanisub` | The program: starts the interface in a window. Direct2D, keys and fonts of Windows in `src/windows`, GTK 4 in `src/linux`. |
| `crates/kanisub-gpui` | The same interface on another backend, for comparison. Not built unless named. |

A rule goes into `kanisub-core` with a test, and the interface only calls it. `vendor/nsh-base` is a changed copy of nsh's text editor ([why](../vendor/README.md)).

## Where things are

Paths are from `crates/kanisub-ui`.

| | |
|---|---|
| Texts | `locales/en.json` and `th.json`, shown with `t!("key")`. Write the whole key in the code: tests look for it there. [Adding a language](languages.md) takes one new file. |
| Commands | `src/command.rs`: name, label, icon, first keys, when it is on, what it does. Those of sound, video, the tools on the picture and translation are in `src/audio/command.rs`, `src/video/command.rs`, `src/video/visual/command.rs` and `src/translation.rs`. |
| Menus and toolbar | `src/menu.rs`, lists of commands |
| Hotkeys | `src/hotkeys.rs`: which keys work where, and what the user changed. Their page in the settings is `src/hotkey_list.rs`. |
| Settings | Values in `src/settings.rs` and in the `Options` of a panel, each a `Kept` that saves itself. The table of the settings dialog is in `src/preferences.rs`. |
| Dialogs | An entry in `Modal` (`src/editor.rs`), shown by `dialogs` in `src/dialogs.rs`. Large ones have a file of their own, such as `src/properties.rs`. Panels that stay open are in `src/tool.rs`. |
| Colors and sizes | `src/theme.rs`, light and dark. No color is written elsewhere. |
| Several files | `src/tabs.rs`: `Window` has what there is once, `Editor` what belongs to a file. Each tab has an `Editor`, and the view is made for the one in view. `signal()` is of the file, `kept()` and `once()` are of the window. `tabs/row.rs` is the row, `open.rs` and `close.rs` are what happens to files, `given.rs` takes those from Explorer. [Why it is so](decisions/tabs.md) |
| What is still wrong | `src/check`: `mod.rs` looks at the lines beside the interface, goes to findings and keeps what was marked as fine, `view.rs` is the list. What counts as wrong is `check.rs` in `kanisub-core`, for the grid and AI apps too. [Why it is so](decisions/check-before-handing-over.md) |
| Main window | `src/app.rs`, and `src/layout.rs` for which panels show |
| Grid | `src/grid.rs`. Only the rows in view exist. |
| Edit box | `src/edit_box.rs`, `src/fields.rs` |
| Sound | `src/audio/panel.rs` (the panel and the mouse), `src/audio/paint.rs` (the pixels). The numbers come from `wave.rs` and `spectrum.rs` in `kanisub-media`. |
| Video | `src/video/panel.rs`, and `src/video/visual` for the tools on the picture. Pictures are made by the threads in `kanisub-media/src/video/engine.rs`. |
| Pixels to the screen | `src/platform/media.rs` hands them to `screen.rs` in `crates/kanisub/src/windows` or `linux` |
| Opening and saving | `src/scripts.rs`, with `src/platform/files.rs`. The formats are in `kanisub-core`. |
| MCP, for AI apps | `src/programs`: `mcp.rs` speaks the protocol, `apps.rs` says what each app needs to connect, `tools.rs` says what an AI can ask for and answers, `serve.rs` is the thread for each program, `mod.rs` and `view.rs` what the user sees and does. The proposals themselves are `proposals.rs` in `kanisub-core`, the pipe or socket is `programs.rs` in `crates/kanisub/src/windows` or `linux`. [Why it is so](decisions/ai-programs.md) |
| New versions | `src/updates`: `mod.rs` says when GitHub is asked, `view.rs` what the user sees. What all windows know of it is `src/platform/updates.rs`, the question itself `updates.rs` and `web.rs` in `crates/kanisub`, and which version is news and what its text says `releases.rs` in `kanisub-core`. [Why it is so](decisions/updates.md) |
| Glossary | `src/glossary`: `mod.rs` finds, keeps and changes the one of the series, `here.rs` says what it has for the line being translated, `view.rs` shows that, `dialog.rs` and `entry.rs` are the dialogs. What a glossary is, how words are found and which lines do not follow it is `glossary` in `kanisub-core`, the file beside the subtitles `src/platform/glossary.rs`. [Why it is so](decisions/glossary.md) |

## From a key to the screen

What happens on `Alt+Up`, **Move Lines Up**:

1. `hotkeys::bind` has bound the keys that work where the keyboard is now. A menu item (`item` in `src/menu.rs`) and a toolbar button do the same from here on.
2. `Command::run` looks whether the command is `enabled` and calls `editor.run(…)` with `edit::shift_rows` from `kanisub-core/src/edit.rs`. That gets the document and the selection and changes both.
3. `Editor::run` (`src/editor.rs`) hands it to `History::edit` (`kanisub-core/src/history.rs`), which keeps the document from before as a step to undo. A document shares all that did not change with its copies, so a copy costs little. With very many selected lines the work is done on another thread.
4. `Editor` is a bundle of signals. Whatever read `history` or `selection` is worked out again by itself: the rows of the grid, the edit box, the title. Nobody tells a panel to redraw.
5. An effect in `src/video/mod.rs` sends the new script to the thread of the video, which has libass draw it over the same picture and hands that to the screen.

Typing goes the same way from step 3, through `Editor::type_text`: typing on in one line stays one step.

The interface's thread reads no files, decodes nothing and does not go through every line for a key press. Longer work goes to `platform::work::run`.

## A small change from start to end

**Swap Lines** in the Subtitle menu is a command to copy from. To make one like it:

1. **The rule**: `edit::swap` in `kanisub-core/src/edit.rs`, a function on `&mut Document` and `&mut Selection` that does nothing when there is nothing to do.
2. **Its test**: the row with `"swap"` in `kanisub-core/tests/edit.rs`.
3. **The command**, all in `src/command.rs`: `Swap` in `enum Command`; its name in `Command::ALL`, Aegisub's if it has one (`grid/swap`); then `label`, `icon`, `enabled` (two lines are selected) and `run`. Keys, if any, go into `shortcuts`. The list of hotkeys finds it by itself.
4. **The menu**: `Do(Swap)` in `SUBTITLE` in `src/menu.rs`, and in the menu of the right button there.
5. **The texts**: `command.swap` in `locales/en.json` and `th.json`.
6. **The icon**: `Swap` in `src/icons.rs`, a file of [Lucide](https://lucide.dev) in `assets/icons`. Many are there already.
7. **Try it**: `cargo run`, then `cargo test -p kanisub-core -p kanisub-ui`. `tests/app.rs` uses the whole interface without a window, by the names on its buttons; add to it when a command does more than call a rule.
8. **The check**: `tools/check.ps1` or `tools/check.sh`, then the pull request.

A new setting needs three places: a `Kept` value, a row in `table` in `src/preferences.rs`, and its texts.

For trying things without touching your own settings, `KANISUB_DATA` names another folder for them, and `KANISUB_AUDIO=nowhere` plays in silence.
