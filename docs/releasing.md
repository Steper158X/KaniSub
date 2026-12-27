# Releasing a new version

Follow the order. Every package has to come from the same commit. The scripts on this page publish nothing by themselves. The examples use version 0.2.0.

## 1. Texts and version number

- The version number is in `Cargo.toml` and `crates/kanisub-ui/nsh.json`. File names with the version in them are in `README.md`, `README.th.md`, `docs/linux-install.md`, `docs/windows-warning.md`, `docs/verify-downloads.md` and `.github/ISSUE_TEMPLATE/problem.yml`.
- Write `CHANGELOG.md` in both languages, saying for now that it is not published yet, and write `docs/release/<version>.md`.
- **A test version** says so in the text of the release, in both READMEs, and in `Read me.txt` and `อ่านก่อนใช้.txt` in `tools/win/portable`, and asks people to work on a copy of their subtitles. **A finished version** has nothing of that anywhere: take out what the last test version left. What KaniSub cannot do yet is said either way.

### The text that KaniSub shows

KaniSub [tells its users of a new version](decisions/updates.md) and shows them a part of the text of the release. So that this works:

- **In English**, what comes first, with a heading `What is new` and the news under it as points.
- **In Thai**, after a heading `ไทย`, with a heading `มีอะไรใหม่` in it. Another language gets its own name for itself as the heading.
- Only what is under these headings is shown, up to the next heading of the same level. Points, plain sentences and small headings look right there. Links lose their address, and pictures are left out.
- A test looks for these headings in every file of `docs/release` after 0.1.0. The text of 0.1.0 has none, and is shown whole.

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

Put all files together in one `dist\release`, with nothing else in it. If the published files of an older version are still there, use another folder: all three take one (`-To <folder>` on Windows, just the folder for the other two), and so does step 7. There have to be eleven: the installer and the portable zip; the AppImage, the deb, the rpm, the Flatpak and the portable `tar.gz`; `lgpl-sources.tar`; and three `.sha256`, which step 7 makes into one file of sums. Write down the commit for step 8.

## 4. Look at the files

- The first line of `Read me.txt` in the portable zip has the right version and commit.
- The sizes match the table in `docs/release/<version>.md` in both languages. If they do not, correct it in the next commit; the packages need not be made again.
- New packages always need an `lgpl-sources.tar` made from the same commit beside them ([why](licensing.md#lgpl-conditions)).

## 5. Try them

- **The installer and the portable zip**: in Windows Sandbox. Do not try the real installer on a computer in use ([how](decisions/release-packages.md#tried)).
- **What the zip writes, and where**: `python tools/win/try_folder.py <zip> portable` opens it on a desktop that is not shown, moves it, and closes its folder to writing.
- **The deb** on Ubuntu, **the rpm** on Fedora, **the AppImage, the portable `tar.gz` and the Flatpak** on both: `tools/linux/try_package.py`

## 6. Put in the date

In `CHANGELOG.md`, in both languages, put the date in place of the words saying it is not published yet. If it is a test version, say so too. Only texts may be changed. Then run `tools\check.ps1` once more before this commit goes into `main`.

## 7. Sign

The last step, because no byte of a file may change after it.

```
python tools/sign.py --home <the folder of the key> dist\release
```

It checks that no file is missing, extra or changed since it was made, puts all sums into `KaniSub-<version>-SHA256SUMS.txt`, writes a `.sig` beside every file, and checks each with nothing but [the public key](kanisub-release-key.asc). `dist\release` then has 18 files: nine and their signatures.

### The key

- It is called `KaniSub releases` (ed25519, valid until 2031-12-25), with the fingerprint `06D3CD1FD8099A063F607F9501ED079BFE28641A`.
- **Whoever makes the releases keeps it** in a folder of its own, which is its GnuPG home. Whoever has that folder can sign as KaniSub, so it never goes into the repository, a package, a log or WSL, and into a cloud folder only encrypted.
- **Keep a copy** on something that is not connected to the computer, such as a USB drive in a drawer. Without a copy, a broken disk means a new key.
- **Before it ends**, make its time longer with `gpg --homedir <folder> --quick-set-expire <fingerprint> 5y`, and put the new public part into `docs/kanisub-release-key.asc` with `gpg --homedir <folder> --armor --export <fingerprint>`. The fingerprint stays the same.
- **If it is lost, but nobody else has it**: the old signatures stay good. Make a new key, and put the new public part and fingerprint into `docs/kanisub-release-key.asc`, `docs/verify-downloads.md` and `tools/sign.py`. Say in the next release that the key is a new one, and why.
- **If somebody else may have it**: do the same at once, and also revoke the old one. Its certificate is in the folder, in `openpgp-revocs.d`: take away the colon before `-----BEGIN` as the file says, and publish it in the repository beside the new key. Import it into the old public part, so that whoever takes that key again sees that it is revoked. Say on the releases page from which day signatures of the old key are not to be trusted, and compare the files there with your own copies.

## 8. By hand on GitHub

1. Push only `main` and the tag, and do not use `--all` or `--mirror`: `git push origin main`, then put the tag on the commit of the packages, not on the latest commit: `git tag v0.2.0 <commit>` and `git push origin v0.2.0`
2. Releases > Draft a new release: choose that tag, paste the text from `docs/release/<version>.md`, and attach all 18 files from step 7.
3. The mark says who hears of this version, and also [what those who run it hear of](decisions/updates.md#who-hears-of-what) later. Do not take it away or add it afterwards without a reason.
   - **A test version**: tick **Set as a pre-release**. KaniSub tells only those who run a test version themselves of it.
   - **A finished version**: leave that empty, and tick **Set as the latest release**. KaniSub tells everybody of it, and those who run it hear only of finished ones from then on.
4. Check in the draft that all files are there, then press Publish release.
5. Open every link on that page from a private window that is not signed in. Download one file again with its `.sig` and check it as [verify-downloads.md](verify-downloads.md) says.

**The tag** has to be `v` and the version in `Cargo.toml`, as `v0.2.0` or, for a test version, `v0.3.0-beta.1`: KaniSub finds nothing under another name, and compares the numbers. Every KaniSub that may look hears of a published release within about a day, so publish it only when all files are there. The repository has to keep its name.

**Links to the download page** use only `https://github.com/Steper158X/KaniSub/releases`. Do not use GitHub's "latest release" address (`/releases/latest`), because it does not lead to a version ticked as a pre-release.

Files that are published must never be changed or swapped. If one is wrong, publish a new version number.
