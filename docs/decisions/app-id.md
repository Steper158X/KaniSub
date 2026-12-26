# The program's ID

- **Chosen**: `io.github.steper158x.KaniSub`, on 2026-12-26. Spelled exactly like this, capitals included. The name users see is still KaniSub.
- **Reason**: it can be proven to be ours through the GitHub account, as Flathub asks. The old `app.kanisub.editor` would need the domain `kanisub.app`, which is not ours.
- **What it is for**: the name of the data folder ([where data is kept](data-folder.md)), grouping windows on the Windows taskbar, the names of the desktop file, metainfo and icons on Linux ([packages](linux-packages.md)), and the ID of the web page.
- **Where it is written**: `APP_ID` in `crates/kanisub-ui/src/lib.rs`. The other places, which cannot read it from Rust, are `nsh.json`, `setup.iss`, `thai.isl` and the files in `tools/linux`; the test `the_id_is_the_same_wherever_it_is_written` compares them. The guide in the folder gets it from `nsh.json` when the package is made.
- **nsh 0.11.0 and capitals**: it uses the folder name as written, and only refuses `/`, `\`, `:` and an empty name. nsh's web page and packages do not change the case either.
- **Not changed**: the installer's `AppId`, because a new version finds the old one by it.
- **To change it later**: it should not change once published. Every user's data folder would have to be moved, and Flathub would count it as a new program.
