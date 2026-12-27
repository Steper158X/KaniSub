#!/bin/sh
# tools/check.ps1 for Linux: what has to pass there before a change lands.
#   tools/check.sh
# The licences, the patch of nsh-base and the web are the same everywhere:
# check.ps1 looks at them.
set -u
cd "$(dirname "$0")/.." || exit 1
failed=
check() {
    name=$1
    shift
    echo "== $name"
    "$@" || failed="$failed, $name"
}
# The tests need these libraries; nothing happens when they are there.
check FFmpeg tools/ffmpeg/fetch.sh
check libass tools/libass/fetch.sh
check format cargo fmt --all --check
check lints cargo clippy --all-targets -- -D warnings
check tests cargo test --no-fail-fast
check notices python3 tools/win/notices.py target/THIRD-PARTY-NOTICES.txt
check 'folders of users' python3 tools/paths.py
check 'words for the web page' python3 tools/web_words.py
if [ -n "$failed" ]; then echo "Failed: ${failed#, }"; exit 1; fi
echo 'All checks passed.'
