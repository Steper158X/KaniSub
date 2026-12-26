#!/bin/sh
# fetch.ps1 for Linux: builds libass into .tools/libass, where `cargo run` and
# the tests look. The same release, checked against the same hash. FreeType,
# FriBidi, HarfBuzz and Fontconfig are the system's: GTK has them loaded
# already, and a program with two HarfBuzz mixes them up. Needs a C compiler,
# meson, ninja, nasm, pkg-config and the development files of those four.
set -eu
name=libass-0.17.5
hash=2dca25c0e0c837ddf00b52011b3f82cac1e4ddd3ad018227806b0c2288864acc
url=https://github.com/libass/libass/releases/download/0.17.5/$name.tar.xz

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
folder=$root/.tools/libass
# Another version of this file makes it again.
recipe=$(sha256sum "$here/fetch.sh" | cut -d' ' -f1)
if [ "$(cat "$folder/version.txt" 2>/dev/null)" = "$recipe" ]; then echo 'libass is there.'; exit; fi

part=$folder.part
rm -rf "$part"
mkdir -p "$part/bin" "$part/licences"
curl -sSfL -o "$part/libass.tar.xz" "$url"
if ! echo "$hash  $part/libass.tar.xz" | sha256sum -c --quiet; then rm -rf "$part"; echo "wrong hash for $name" >&2; exit 1; fi
tar xf "$part/libass.tar.xz" -C "$part"
# Without the folder it was built in.
if ! (cd "$part/$name" &&
    CFLAGS="-ffile-prefix-map=$part/$name=libass" meson setup ../build --buildtype=release --wrap-mode=nodownload \
        -Ddefault_library=shared -Dfontconfig=enabled -Dasm=enabled -Dlibunibreak=disabled &&
    ninja -C ../build) > "$part/log.txt" 2>&1; then
    tail -40 "$part/log.txt" >&2
    echo 'libass does not build' >&2
    exit 1
fi
cp -L "$(find "$part/build" -name 'libass.so.9' | head -1)" "$part/bin/libass.so.9"
strip --strip-unneeded "$part/bin/libass.so.9"
mkdir "$part/include"
cp "$part/$name"/libass/*.h "$part/include"
cp "$part/$name/COPYING" "$part/licences/libass.txt"
rm -r "${part:?}/$name" "$part/build" "$part/libass.tar.xz" "$part/log.txt"
echo "$recipe" > "$part/version.txt"
rm -rf "$folder"
mv "$part" "$folder"
echo "libass is in $folder"
