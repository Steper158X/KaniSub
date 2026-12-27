# Hearing of a new version

- **Chosen**: KaniSub asks GitHub once a day for the list of its versions, if the user said yes, and shows a small sign in the status bar when there is a newer one. A click opens a dialog with what is new, and a button that opens the page of that version in the browser.
- **It downloads and installs nothing.** The dialog says in one sentence how this kind of copy is updated, when KaniSub knows which it is: an uninstaller beside it means the installer, `portable.txt` a portable one, `APPIMAGE` an AppImage, and in `/usr/lib/kanisub` the lists of dpkg or rpm say which. Nothing is said when it knows none, as after `cargo run`.
- **Reason**: whoever tries a test version should hear of the next one, and installing by itself would need a trust, a server and a repair for each kind of package that this project does not have.

## Asking

- **The question** is one line above the status bar, about 20 seconds after the start, and not at the very first start. It is in nobody's way and can be left alone; it is there again at the next start until it is answered, and never after that. Until a yes, KaniSub sends nothing by itself.
- **The switch** is in Preferences > General. **Help > Check for Updates…** always asks at once, because then the user wants it.
- **What is sent**: `GET https://api.github.com/repos/Steper158X/KaniSub/releases?per_page=20`, with `User-Agent: KaniSub` and the ETag of the last answer. No version, no system, no identifier, no cookie. As with every connection, GitHub sees the IP address.
- **Once a day for all windows**: what they know is in `updates.json` in the folder of the data: the answer of the user, the skipped version, the time of the last question, and the last list with its ETag. A window writes the time before it asks, under a lock, so another one does not. This is not among the settings, because each window writes all of those when it closes, and a no would be lost.
- **Clocks that jump**: a last time that is more than a day away, also in the future, counts as over. Beside that each window counts by a clock nobody can set.
- **When it fails**: the look by itself is silent. Without a way to GitHub it tries again after four hours, otherwise the next day. By hand it says why in plain words. When GitHub takes no more questions (403 or 429), KaniSub waits as long as GitHub says, at most an hour, also by hand.
- **Never on the interface's thread**, and at the start only a timer.

## Who hears of what

- **Whoever runs a test version hears of all versions, whoever runs a finished one only of finished ones.** A version is a test when GitHub has the mark of a pre-release on it, or when its number has an ending such as `-beta.1`. The mark of the running one is looked up in the same list, because 0.1.0 was a test without having that in its number. One that is not in the list counts as a test below 1.0.0. 0.2.0 is the first finished one, so whoever runs it hears only of finished ones after it.
- **`releases/latest` is not used**: it leaves out pre-releases. Drafts and tags that are no version are left out. Versions are compared by the rules of Semantic Versioning, with `semver`.
- **Skipped** means silent until there is a newer one. By hand it is shown all the same.

## What comes from outside

- **Size and time**: at most 4 MB, 10 seconds for each step and 30 for the whole answer, no redirects.
- **The address** is put together here from the version, which can have only letters, digits, dots and dashes. No address of the answer is used, so nothing but a page of this repository can be opened.
- **The text** is shown as headings, points and plain rows. Links are only their words, pictures and HTML are left out, and so are control characters and signs that turn text around. Its parts are found as [releasing.md](../releasing.md#the-text-that-kanisub-shows) says.

## What asks

| | License | Crates more | Program larger by | |
|---|---|---:|---:|---|
| **WinHTTP** (Windows) | Part of Windows | 0 | under 1 KB | The proxy, the certificates and the TLS of the system, with its updates |
| **`ureq`** 3.5 with `rustls` (Linux) | MIT or Apache-2.0; `ring` also ISC | 17 | 2.3 MB | Certificates of the system through `rustls-platform-verifier` |
| `minreq` 2 with `rustls` | ISC | 11 | 1.3 MB | An old `rustls`, and only certificates that are in the program |
| `attohttpc` | MPL-2.0 | 50 | 3.1 MB | Not smaller |
| libcurl of the system (Linux) | curl | 0 | - | Not on every system, and another name on some |
| The `fetch` of nsh | Apache-2.0 | as `ureq` | as `ureq` | No limit on the size, and it would let the whole interface load from the network |

Measured with a program that asks one question, built as our releases are: `ureq` on Linux, the others on Windows.

- **Certificates are always checked**, and there is no way to turn that off.
- **For tests** the address of a server on the same computer is only in the tests of `crates/kanisub/src/updates`. No environment variable changes who the finished program asks.

## Where it is absent

- **In a Flatpak**: it has [no permission for the network](flatpak.md), and this is no reason to ask for one: Flatpak looks after new versions itself where the program came from a repository, and with a single file its user has decided to do it by hand. The menu, the switch and the question are not there.
- **On the web**: a page is always the version that the server has.
- **Where the data cannot be kept**, nobody asks by itself, because it would be again and again.

## To change it later

- The repository must keep its name: old versions ask under this one and follow no redirect.
- If more than twenty test versions come after a finished one, `per_page` in `crates/kanisub/src/updates.rs` has to grow.
