#!/bin/sh
# fetch.ps1 for Linux: puts FFmpeg's libraries in .tools/ffmpeg, where
# `cargo run` and the tests look. The same build, checked against the hash
# below; its licences and options are the same as well.
set -eu
build=autobuild-2026-11-30-12-45
name=ffmpeg-n9.1-7-gb19b76de55-linux64-lgpl-shared-9.1
hash=aa4a7da5ba80ffa819dd4eed785a40a5b3e28b513d72e48670208ec8f2afbbfc
url=https://github.com/BtbN/FFmpeg-Builds/releases/download/$build/$name.tar.xz

root=$(cd "$(dirname "$0")/../.." && pwd)
folder=$root/.tools/ffmpeg
if [ "$(cat "$folder/version.txt" 2>/dev/null)" = "$name" ]; then echo "$name is there."; exit; fi

part=$folder.part
rm -rf "$part"
mkdir -p "$part/bin"
curl -sSfL -o "$part/ffmpeg.tar.xz" "$url"
if ! echo "$hash  $part/ffmpeg.tar.xz" | sha256sum -c --quiet; then rm -rf "$part"; echo "wrong hash for $name" >&2; exit 1; fi
tar xf "$part/ffmpeg.tar.xz" -C "$part"
# Only what KaniSub loads, under the names it is loaded by, the headers to
# check its structures by, and the licence.
for library in avutil avcodec avformat swresample; do
    for file in "$part/$name/lib/lib$library.so".*; do
        case ${file##*.so.} in *.*) ;; *) cp -L "$file" "$part/bin" ;; esac
    done
done
mv "$part/$name/include" "$part/$name/LICENSE.txt" "$part"
rm -r "${part:?}/$name" "$part/ffmpeg.tar.xz"
echo "$name" > "$part/version.txt"
rm -rf "$folder"
mv "$part" "$folder"
echo "$name is in $folder"
