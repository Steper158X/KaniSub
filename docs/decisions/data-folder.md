# Where the program keeps its data

- **Place**: `%APPDATA%\io.github.steper158x.KaniSub` ([where the name comes from](app-id.md)). It has the preferences and hotkeys (`storage.json`, `storage.log`), `recovery`, `video-index` and `audio-cache`. Set `KANISUB_DATA` to use another folder when testing.
- **The name comes from `Root::app_id`**, not from `AppOptions::app_id`, which nsh uses only for the taskbar. If it is not set on `Root`, nsh uses the name `default`, shared with every program that does not set it. Version 165afee was like that, and the tests did not see it because they always set `KANISUB_DATA`.
- **Moving from the old ID**: test versions before 0.1.0 kept it in `%APPDATA%\app.kanisub.editor`. The first time the new version opens, `crates/kanisub/src/windows/before.rs` copies over the preferences, hotkeys, added words, recovery copies and the cache, only if `KANISUB_DATA` is not set:
  - It does not write over files that are already there, and does not change or delete anything in the old folder. If the new version already has preferences of its own, the old ones are not taken.
  - `carried-over.txt` notes the names that were copied, so each file comes only once. What was deleted does not come back, and work the old version adds later can still follow.
  - If the old version is open (its `.lock` file is locked), its session is not taken yet but next time. Otherwise the open work would be offered for recovery.
  - The cache is limited to 64 MB, newest first. The rest can be made again.
- **To check it again**: the test `its_data_is_in_a_folder_of_its_own` starts the app without naming a folder; `python tools/win/try_folder.py dist/KaniSub own` opens the real exe with an `%APPDATA%` of its own and no `KANISUB_DATA`; `… moved` tries moving from the old ID with unsaved work.
- **To change it later**: the old ID was only ever used on our own computer, and every published version uses the new one. `before.rs` and the line that calls it in `windows/mod.rs` can be deleted once that computer has moved.
