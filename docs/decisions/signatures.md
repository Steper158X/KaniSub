# Signatures

- **Chosen**: an OpenPGP signature in a file of its own (`<file>.sig`) for every package, for the archive of sources and for the one file of sums. `tools/sign.py` makes and checks them as the last step of a release ([releasing.md](../releasing.md#7-sign)), and people check them as [verify-downloads.md](../verify-downloads.md) says.
- **Reason**: sums only show that a file is complete. Whoever could change a file on the page could change the sums beside it. The signature needs a key that is not on GitHub, and GnuPG is already on most Linux systems, in their package managers and with Git for Windows.
- **What it does not do**: Windows asks for Authenticode, another kind that needs a certificate from an authority. The [warning of Windows](../windows-warning.md) comes as before, and no text may say otherwise.
- **The key** is an ed25519 one that is only for this, called `KaniSub releases` without a person's name or email. Its public part is in the repository, not on a key server, because the page and the repository are where people already are.
- **One file of sums** for all systems instead of three: it is signed itself, so its one signature covers all files.
- **Checked by itself**: the script verifies every signature in a new GnuPG home that has only the public key of the repository. It refuses when a file is missing or extra, when one differs from its sum, and when a `.sig` that is there belongs to other contents or another key.
- **Not chosen**: signing the deb, the rpm and the Flatpak from inside. Package managers check those only against a repository of packages, which KaniSub does not have, and the rpm would change after its sum was taken. **minisign** and **Sigstore** need a program that hardly anybody has.
- **To change it later**: with a certificate for Windows, `release.ps1` would sign the exe and the installer, before these signatures are made.
