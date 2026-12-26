# Releasing a new version

Follow the order. Every package has to come from the same commit. The scripts on this page publish nothing by themselves. The examples use version 0.1.0.

## 1. Texts and version number

- The version number is in `Cargo.toml` and `crates/kanisub-ui/nsh.json`. File names with the version in them are in `README.md`, `README.th.md`, `docs/linux-install.md`, `docs/windows-warning.md` and `.github/ISSUE_TEMPLATE/problem.yml`.
- Write `CHANGELOG.md` in both languages, saying for now that it is not published yet, and write `docs/release/<version>.md`.

## 2. Check

Commit everything, then run these on that commit. Both have to pass. If anything is changed after this, start this step again.

```
powershell -ExecutionPolicy Bypass -File tools\check.ps1
xvfb-run -a tools/check.sh
```

## 3. Make the packages

On Windows and on Ubuntu 24.04, in clones at the same commit ([what the computer needs](building.md#the-packages)):

```
powershell -ExecutionPolicy Bypass -File tools\win\release.ps1
tools/linux/release.sh
python tools/lgpl_sources.py
```

Put all files together in one `dist\release`. There have to be nine: the installer, the zip, the AppImage, the deb, the rpm, `lgpl-sources.tar` and three `SHA256SUMS.txt`. Write down the commit for step 7.

## 4. Look at the files

- The sums of all files match, and the first line of `Read me.txt` in the zip has the right version and commit.
- The sizes match the table in `docs/release/<version>.md` in both languages. If they do not, correct it in the next commit; the packages need not be made again.
- New packages always need an `lgpl-sources.tar` made from the same commit beside them ([why](licensing.md#lgpl-conditions)).

## 5. Try them

- **The installer and the zip**: in Windows Sandbox. Do not try the real installer on a computer in use ([how](decisions/release-packages.md#tried)).
- **The deb** on Ubuntu, **the rpm** on Fedora, **the AppImage** on both: `tools/linux/try_package.py`

## 6. Put in the date

In `CHANGELOG.md`, in both languages, put the date in place of the words saying it is not published yet. If it is a test version, say so too. Only texts may be changed. Then run `tools\check.ps1` once more before this commit goes into `main`.

## 7. By hand on GitHub

1. Push only `main` and the tag, and do not use `--all` or `--mirror`: `git push origin main`, then put the tag on the commit of the packages, not on the latest commit: `git tag v0.1.0 <commit>` and `git push origin v0.1.0`
2. Releases > Draft a new release: choose that tag, paste the text from `docs/release/<version>.md`, and attach all nine files from step 3.
3. **A test version**: tick **Set as a pre-release**
4. Check in the draft that all files are there, then press Publish release.
5. Open every link on that page from a private window that is not signed in. Download one file again and compare its sum.

**Links to the download page** use only `https://github.com/Steper158X/KaniSub/releases`. Do not use GitHub's "latest release" address (`/releases/latest`), because it does not lead to a version ticked as a pre-release.

Files that are published must never be changed or swapped. If one is wrong, publish a new version number.
