#!/bin/sh
# Makes the packages of KaniSub for Linux, and their SHA-256 sums for
# tools/sign.py, in dist/release:
#   tools/linux/release.sh [folder]
# kanisub_<version>_amd64.deb, kanisub-<version>-1.x86_64.rpm,
# KaniSub-<version>-x86_64.AppImage, KaniSub-<version>-x86_64.flatpak and
# KaniSub-<version>-linux-x64-portable.tar.gz have the same program in them; the
# version is the one in Cargo.toml. They run on systems at least as new as the one they are
# made on, so make them on the oldest one wanted: Ubuntu 24.04. Besides what a
# build needs it wants dpkg-dev, rpm, squashfs-tools, appstream,
# desktop-file-utils, librsvg2-common (its compose reads the icon with that),
# python3 and flatpak-builder, with org.gnome.Platform and
# org.gnome.Sdk of the version in the manifest from Flathub. It publishes nothing
# and installs nothing.
set -eu
root=$(cd "$(dirname "$0")/../.." && pwd)
to=${1:-$root/dist/release}
work=$root/target/release-packages
stage=$work/stage
made=$work/made
cd "$root"
stop() { echo "$1" >&2; exit 1; }
# Of the desktop file, the icons and the window. A test compares it with APP_ID.
id=io.github.steper158x.KaniSub

# What is published can be found again: only a whole commit is packed.
[ -z "$(git status --porcelain)" ] || stop 'There are changes that are not committed. Commit them first.'
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
# The files are as old as the commit, so that it makes the same packages again.
SOURCE_DATE_EPOCH=$(git log -1 --format=%ct)
export SOURCE_DATE_EPOCH
date=$(date -u -d "@$SOURCE_DATE_EPOCH" +%Y-%m-%d)

tools/ffmpeg/fetch.sh
tools/libass/fetch.sh
# Without the places on this computer it was built from.
crates=${CARGO_HOME:-$HOME/.cargo}
separator=$(printf '\037')
CARGO_ENCODED_RUSTFLAGS="--remap-path-prefix=$crates=cargo$separator--remap-path-prefix=$root=KaniSub" \
    cargo build --release --locked -p kanisub --bin kanisub --target-dir target/release-build

rm -rf "$work"
umask 022
own=$stage/usr/lib/kanisub
mkdir -p "$own/ffmpeg" "$own/libass" "$own/licences/ffmpeg/linux" "$own/licences/libass" "$made" \
    "$stage/usr/bin" "$stage/usr/share/applications" "$stage/usr/share/metainfo"
install -m 755 target/release-build/release/kanisub "$own/kanisub"
ln -s ../lib/kanisub/kanisub "$stage/usr/bin/kanisub"
install -m 644 .tools/ffmpeg/bin/*.so.* "$own/ffmpeg"
install -m 644 .tools/libass/bin/*.so.* "$own/libass"
install -m 644 LICENSE "$own/licences/KaniSub.txt"
install -m 644 .tools/ffmpeg/LICENSE.txt "$own/licences/ffmpeg/LGPL-3.0.txt"
install -m 644 tools/ffmpeg/GPL-3.0.txt tools/ffmpeg/licences/*.txt "$own/licences/ffmpeg"
install -m 644 tools/ffmpeg/configure.txt "$own/licences/ffmpeg/source.txt"
for text in LIST implib-so libdrm libx11; do install -m 644 "tools/linux/licences/$text.txt" "$own/licences/ffmpeg/linux"; done
install -m 644 tools/libass/licences/libass.txt "$own/licences/libass"
install -m 644 tools/win/licences/CC0-1.0.txt tools/win/licences/Aegisub.txt tools/linux/licences/appimage-runtime.txt "$own/licences"
install -m 644 crates/kanisub-core/data/README_en_US.txt "$own/licences/en_US.txt"
install -m 644 "$(rustc --print sysroot)/share/doc/rust/COPYRIGHT-library.html" "$own/licences/rust-standard-library.html"
python3 tools/win/notices.py "$own/licences/THIRD-PARTY-NOTICES.txt"

install -m 644 "tools/linux/share/$id.desktop" "$stage/usr/share/applications"
sed "s/{version}/$version/; s/{date}/$date/" "tools/linux/share/$id.metainfo.xml" > "$stage/usr/share/metainfo/$id.metainfo.xml"
for picture in crates/kanisub-ui/assets/logo/linux/*.png; do
    side=$(basename "$picture" .png)
    install -D -m 644 "$picture" "$stage/usr/share/icons/hicolor/${side}x$side/apps/$id.png"
done
install -D -m 644 crates/kanisub-ui/assets/logo/kanisub.svg "$stage/usr/share/icons/hicolor/scalable/apps/$id.svg"
desktop-file-validate "$stage/usr/share/applications/$id.desktop"
appstreamcli validate --no-net "$stage/usr/share/metainfo/$id.metainfo.xml"

# Nothing of the computer it is built on. The user is known by the home folder:
# the name alone may be a common word.
LOGNAME=$HOME COMPUTERNAME=$(hostname) python3 tools/win/private.py "$stage" || stop 'Something of this computer is in the files, see above.'
find "$stage" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
size=$(du -sk --apparent-size "$stage" | cut -f1)

# --- deb ---
deb=$work/deb
cp -a "$stage" "$deb"
mkdir -p "$deb/DEBIAN" "$deb/usr/share/doc/kanisub"
{
    printf 'Format: https://www.debian.org/doc/packaging-manuals/copyright-format/1.0/\nUpstream-Name: KaniSub\n'
    printf 'Comment: The full texts, and all other parts, are in /usr/lib/kanisub/licences.\n\n'
    printf 'Files: *\nCopyright: 2026 KaniSub contributors\nLicense: Apache-2.0\n On Debian systems the text is in /usr/share/common-licenses/Apache-2.0.\n\n'
    printf 'Files: usr/lib/kanisub/ffmpeg/*\nCopyright: 2000-2026 the FFmpeg developers\nLicense: LGPL-3.0-or-later\n On Debian systems the text is in /usr/share/common-licenses/LGPL-3.\n\n'
    printf 'Files: usr/lib/kanisub/libass/*\nCopyright: 2006-2026 the libass contributors\nLicense: ISC\n The text is in /usr/lib/kanisub/licences/libass/libass.txt.\n'
} > "$deb/usr/share/doc/kanisub/copyright"
# Which packages have the libraries it is linked with, and from which version.
# FFmpeg is left out: it needs only libgcc and a glibc older than the program does,
# and has a part of glibc's resolver in it, for which the deb would refuse every
# glibc but the one it is made on.
for library in "$own"/ffmpeg/*.so.*; do
    other=$(objdump -p "$library" | sed -n 's/^ *NEEDED *//p' | grep -Ev '^(lib(c|m|mvec|dl|rt|pthread|gcc_s)|ld-linux-x86-64|lib(av[a-z]*|swresample))\.so\.[0-9]*$' || true)
    [ -z "$other" ] || stop "$library needs $other, which the deb does not declare."
done
mkdir -p "$work/shlibdeps/debian"
printf 'Source: kanisub\n\nPackage: kanisub\nArchitecture: amd64\n' > "$work/shlibdeps/debian/control"
needs=$(cd "$work/shlibdeps" && dpkg-shlibdeps -O --ignore-missing-info -l"$own/libass" \
    -xkanisub "$own/kanisub" "$own"/libass/*.so.* 2>"$work/shlibdeps/said" | sed -n 's/^shlibs:Depends=//p')
# nsh asks for a newer GTK than what is linked with shows.
needs=$(echo "$needs" | sed 's/libgtk-4-1 ([^)]*)/libgtk-4-1 (>= 4.14)/')
[ -n "$needs" ] || { cat "$work/shlibdeps/said" >&2; stop 'What the deb depends on was not found.'; }
case $needs in *libgtk-4-1*) ;; *) stop "GTK is not among what the deb depends on: $needs" ;; esac
{
    printf 'Package: kanisub\nVersion: %s\nArchitecture: amd64\nMaintainer: KaniSub contributors\n' "$version"
    printf 'Installed-Size: %s\nDepends: %s\n' "$size" "$needs"
    printf 'Recommends: xdg-desktop-portal, fonts-noto-core | fonts-thai-tlwg\nSection: video\nPriority: optional\n'
    printf 'Description: Edit, time and translate subtitles\n'
    printf ' KaniSub is a subtitle editor: it opens ASS, SSA and SRT, times lines against\n'
    printf ' the waveform, plays the video with the subtitles on it, and shows a\n'
    printf ' translation beside its original. In Thai and English.\n'
} > "$deb/DEBIAN/control"
(cd "$deb" && find usr -type f -print0 | sort -z | xargs -0 md5sum) > "$deb/DEBIAN/md5sums"
find "$deb" -newermt "@$SOURCE_DATE_EPOCH" -exec touch -h -d "@$SOURCE_DATE_EPOCH" {} +
dpkg-deb --root-owner-group -Zxz --build "$deb" "$made/kanisub_${version}_amd64.deb" >/dev/null

# --- rpm ---
rpmbuild -bb --quiet --target x86_64 --define "_topdir $work/rpm" --define "_rpmdir $made" --define "_build_name_fmt %%{NAME}-%%{VERSION}-%%{RELEASE}.%%{ARCH}.rpm" \
    --define "version $version" --define "stage $stage" --define '_binary_payload w19.zstdio' --define '_buildhost kanisub' \
    --define 'use_source_date_epoch_as_buildtime 1' --define 'clamp_mtime_to_source_date_epoch 1' tools/linux/kanisub.spec

# --- AppImage ---
# The part that opens it, as its authors built it.
runtime=$root/.tools/appimage-runtime-20251108
hash=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
if [ ! -f "$runtime" ]; then
    curl -sSfL -o "$runtime.part" https://github.com/AppImage/type2-runtime/releases/download/20251108/runtime-x86_64
    echo "$hash  $runtime.part" | sha256sum -c --quiet || { rm "$runtime.part"; stop 'wrong hash for the AppImage runtime'; }
    mv "$runtime.part" "$runtime"
fi
app=$work/AppDir
cp -a "$stage" "$app"
install -m 755 tools/linux/AppRun "$app/AppRun"
ln -s "usr/share/applications/$id.desktop" "$app/$id.desktop"
cp "$app/usr/share/icons/hicolor/256x256/apps/$id.png" "$app/$id.png"
ln -s "$id.png" "$app/.DirIcon"
image=$made/KaniSub-$version-x86_64.AppImage
mksquashfs "$app" "$work/app.squashfs" -root-owned -noappend -comp zstd -Xcompression-level 19 -b 1M -quiet -no-progress
cat "$runtime" "$work/app.squashfs" > "$image"
chmod 755 "$image"

# --- portable ---
# One folder, with the file in it that says that the data is beside the program.
portable=$work/KaniSub-$version
cp -a "$own" "$portable"
install -m 755 tools/linux/AppRun "$portable/KaniSub.sh"
install -m 644 tools/portable.txt "$portable"
commit=$(git rev-parse --short HEAD)
for text in tools/linux/portable/*.txt; do
    sed "s/{version}/$version/; s/{commit}/$commit/" "$text" > "$portable/$(basename "$text")"
done
tar -C "$work" --sort=name --owner=0 --group=0 --numeric-owner --mtime="@$SOURCE_DATE_EPOCH" -cf - "KaniSub-$version" |
    gzip -9n > "$made/KaniSub-$version-linux-x64-portable.tar.gz"

# --- Flatpak ---
# Built from the same folder, and with nothing from the network. The file says
# where the runtime comes from, so that installing it brings that too.
flat=$work/flatpak
mkdir -p "$flat"
cp "tools/linux/$id.json" "$flat"
ln -s "$stage" "$flat/stage"
flatpak-builder --force-clean --disable-download --disable-cache --disable-rofiles-fuse --override-source-date-epoch="$SOURCE_DATE_EPOCH" \
    --default-branch=stable --state-dir="$flat/state" --repo="$flat/repo" "$flat/app" "$flat/$id.json"
flatpak build-bundle --runtime-repo=https://dl.flathub.org/repo/flathub.flatpakrepo \
    "$flat/repo" "$made/KaniSub-$version-x86_64.flatpak" "$id" stable
LOGNAME=$HOME COMPUTERNAME=$(hostname) python3 tools/win/private.py "$flat/app/files" || stop 'Something of this computer is in the Flatpak, see above.'
LOGNAME=$HOME COMPUTERNAME=$(hostname) python3 tools/win/private.py "$portable" || stop 'Something of this computer is in the portable one, see above.'

sums=KaniSub-$version-linux-x64.sha256
(cd "$made" && sha256sum -- *.AppImage *.deb *.flatpak *.rpm *.tar.gz > "$sums")
mkdir -p "$to"
cp "$made"/* "$to"
cat "$made/$sums"
echo "They are in $to, made from $(git rev-parse --short HEAD)."
