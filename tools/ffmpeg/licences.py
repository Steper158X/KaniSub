"""Writes tools/ffmpeg/licences and tools/libass/licences: for each library
inside the DLLs of the two fetch.ps1 its licence and copyright lines, from the
source at the version built.

    python tools/ffmpeg/licences.py [folder for the sources [only these libraries ...]]

Only for a new build of the DLLs; the texts are in git and the packages take them
from there. The versions are those of BtbN's scripts at the tag in fetch.ps1
(scripts.d/*.sh), and which library is in which DLL comes from the options in
configure.txt, FFmpeg's own configure and what the DLLs say. Needs git, and
Cargo for the crates of rav1e and librsvg. It downloads the
sources into target/licences, and stops when a file is under the GPL alone.
"""
import concurrent.futures
import json
import pathlib
import re
import subprocess
import sys
import urllib.request

ROOT = pathlib.Path(__file__).resolve().parents[2]
GH, FD, VL, SF = "https://github.com/", "https://gitlab.freedesktop.org/", "https://code.videolan.org/", "https://git.code.sf.net/p/"
CODEC, FORMAT, UTIL, RESAMPLE = "avcodec", "avformat", "avutil", "swresample"
LGPL2, LGPL21, LGPL3 = "LGPL-2.0-or-later", "LGPL-2.1-or-later", "LGPL-3.0-or-later"

# Name, source, commit, licence, DLLs, files of the licence, folders that are
# built (all of them when empty).
LIBRARIES = [
    ("FFmpeg", GH + "FFmpeg/FFmpeg", "b19b76de5528db185d0887a931957afbb16d3194", LGPL3, (CODEC, FORMAT, UTIL, RESAMPLE),
     "LICENSE.md COPYING.LGPLv3 COPYING.GPLv3 COPYING.LGPLv2.1", "libavcodec libavformat libavutil libswresample compat"),
    ("AMF", GH + "GPUOpen-LibrariesAndSDKs/AMF", "57ee0cfb0e1a08d9041f77435653794c1b012be0", "MIT", (CODEC, UTIL), "LICENSE.txt", "amf/public/include"),
    ("aom", "https://aomedia.googlesource.com/aom", "aac27b8f291ed449fac576bcce0ad0ca189be851", "BSD-2-Clause", (CODEC,),
     "LICENSE PATENTS third_party/fastfeat/LICENSE third_party/highway/LICENSE-BSD3 third_party/x86inc/LICENSE",
     "aom aom_dsp aom_mem aom_ports aom_scale aom_util av1 third_party/fastfeat third_party/highway third_party/x86inc"),
    ("aribb24", GH + "nkoriyama/aribb24", "5e9be272f96e00f15a2f3c5f8ba7e124862aec38", LGPL3, (CODEC,), "COPYING", "src"),
    ("brotli", GH + "google/brotli", "3dce8720b74194027c7b4cf42dee5bd159786df5", "MIT", (CODEC, FORMAT), "LICENSE", "c"),
    ("cairo", FD + "cairo/cairo", "07adef44b00a9765e9bdb92c4e6f3772debc83c2", "LGPL-2.1-only OR MPL-1.1", (CODEC,), "COPYING COPYING-LGPL-2.1 COPYING-MPL-1.1", "src"),
    ("Chromaprint", GH + "acoustid/chromaprint", "3b38c100022bdfb49be7797c4828a476f1621d55", "MIT, with parts under LGPL-2.1-or-later", (FORMAT,),
     "LICENSE.md src/3rdparty/kissfft/COPYING", "src"),
    ("curl", GH + "curl/curl", "d999cc6c6bb1f73ca60593355e522f97240317ad", "curl", (FORMAT,), "COPYING", "lib include"),
    ("dav1d", VL + "videolan/dav1d", "6c7bee685677fd997a431302be4fea8ea4017606", "BSD-2-Clause", (CODEC,), "COPYING doc/PATENTS", "src include"),
    ("Fontconfig", FD + "fontconfig/fontconfig", "bb21be622280981392c0335fc22202fbba46d247", "HPND-sell-variant", (CODEC, FORMAT), "COPYING", "src fontconfig fc-case fc-lang"),
    ("FreeType", FD + "freetype/freetype", "dbb00e529e69a2be629a9ef98498e4f9b188aab1", "FTL", (CODEC, FORMAT), "LICENSE.TXT docs/FTL.TXT", "src include"),
    ("FriBidi", GH + "fribidi/fribidi", "15393e4937aa95bcf865d92143735746aeb654fa", LGPL21, (CODEC,), "COPYING", "lib"),
    ("Game Music Emu", GH + "libgme/game-music-emu", "8238afd9503a59ffcec0e2685584d5ce819ad7c6", LGPL21, (FORMAT,), "license.txt gme/ext/LICENSE", "gme"),
    ("GCC runtime", GH + "gcc-mirror/gcc", "78d4ac73dd391005b895a6148cd9831e28e1208b", "GPL-3.0-or-later WITH GCC-exception-3.1", (CODEC, FORMAT, UTIL, RESAMPLE),
     "COPYING.RUNTIME COPYING3", "libgcc libgcc/config libgcc/config/i386 libgomp libstdc++-v3/include libstdc++-v3/src libstdc++-v3/libsupc++"),
    ("GLib", GH + "GNOME/glib", "5cf924587ed152260d85c6ca8733546bcad5ee42", LGPL21, (CODEC,), "COPYING", "glib gio gobject gmodule"),
    ("GMP", GH + "BtbN/gmplib", "f9095918ead819c0a2340232891b5acac24b8085", "LGPL-3.0-or-later OR GPL-2.0-or-later", (FORMAT,), "README COPYING.LESSERv3 COPYINGv3", "mpn mpz mpq mpf rand"),
    ("gvdb", GH + "GNOME/gvdb", "93b9891602b0428e1303ba6e94b46de6a11314f8", LGPL21, (CODEC,), "COPYING", "gvdb"),
    ("HarfBuzz", GH + "harfbuzz/harfbuzz", "8f1a4e0634a35182e5dd04401edcf57acf5eb12e", "MIT-Modern-Variant", (CODEC,), "COPYING src/ms-use/COPYING", "src"),
    ("Highway", GH + "google/highway", "457c891775a7397bdb0376bb1031e6e027af1c48", "Apache-2.0 OR BSD-3-Clause", (CODEC,), "LICENSE LICENSE-BSD3", "hwy"),
    ("Kvazaar", GH + "ultravideo/kvazaar", "ec7562da7f5971f9fa3f984db358371e74bf3c7d", "BSD-3-Clause", (CODEC,), "LICENSE src/threadwrapper/LICENSE", "src"),
    ("LAME", "https://svn.code.sf.net/p/lame/svn/trunk/lame", "r7153", LGPL2, (CODEC,), "LICENSE COPYING", "libmp3lame include"),
    ("LCEVCdec", GH + "v-novaltd/LCEVCdec", "e295d8438ba554bc541fb269baa9cbd567b626a8", "BSD-3-Clause-Clear", (CODEC, FORMAT), "LICENSE.md COPYING", "src include"),
    ("libaribcaption", GH + "xqq/libaribcaption", "d59c9d6403645dd7e8098b02b887a6723b15259b", "MIT", (CODEC,), "LICENSE", "src include"),
    ("libbluray", VL + "videolan/libbluray", "4613535451af402c6d72665e8cd88be1b29c9158", LGPL21, (FORMAT,), "COPYING contrib/asm/LICENSE.txt", "src"),
    ("libffi", GH + "libffi/libffi", "de7afe7aa9e8ab7ac36429428a7222caae1e7988", "MIT", (CODEC,), "LICENSE", "src include"),
    ("libiconv", "https://git.savannah.gnu.org/git/libiconv.git", "baaba39736e3b498e1597bf0e5e899b1f753fb01", LGPL21, (CODEC, FORMAT), "COPYING.LIB", "lib libcharset/lib include"),
    ("libjxl", GH + "libjxl/libjxl", "a14f4e0ff32c07cbd19eae144c850e8bbfee2261", "BSD-3-Clause", (CODEC,), "LICENSE PATENTS", "lib/jxl lib/threads lib/include"),
    ("libogg", GH + "xiph/ogg", "06a5e0262cdc28aa4ae6797627a783b5010440f0", "BSD-3-Clause", (CODEC, FORMAT), "COPYING", "src include"),
    ("libopenmpt", GH + "OpenMPT/openmpt", "ad7ba02b3fd1212e65cca02c41476af4368491ce", "BSD-3-Clause", (FORMAT,), "LICENSE include/minimp3/LICENSE", "libopenmpt soundlib common src sounddsp include/minimp3"),
    ("libpng", GH + "glennrp/libpng", "5408ee7a2e56555cc4b0acc4051ae241fee38cf3", "libpng-2.0", (CODEC,), "LICENSE.md", ". intel"),
    ("libpsl", GH + "rockdaboot/libpsl", "88331dae18f1824ab033f7e77880cf65814fc21a", "MIT", (FORMAT,), "LICENSE src/LICENSE.chromium", "src include"),
    ("Public Suffix List", GH + "publicsuffix/list", "ee4f2faaca9387a7cf3d433e68484b82c9542543", "MPL-2.0", (FORMAT,), "LICENSE", "none"),
    ("librist", VL + "rist/librist", "a911bee8904d88beb1ccd3349ff9a3de1cadc1a6", "BSD-2-Clause", (FORMAT,), "COPYING", "src include contrib"),
    ("librsvg", GH + "GNOME/librsvg", "a6ab2529560de5e17551a9ca3ed9e8a9b9bc9a2e", LGPL21, (CODEC,), "COPYING.LIB", "rsvg librsvg-c"),
    ("libssh", "https://gitlab.com/libssh/libssh-mirror", "5138d46fd3b844d525b05938bf55a6d0d924c8d2", LGPL21, (FORMAT,), "COPYING", "src include"),
    ("libtheora", GH + "xiph/theora", "28fd5ec77f0ad0e07a371cef1047828116f6bd8a", "BSD-3-Clause", (CODEC,), "COPYING LICENSE", "lib include"),
    ("libudfread", VL + "videolan/libudfread", "b0bc6957e7e07d5f35391f210596d9eb71cffdd9", LGPL21, (FORMAT,), "COPYING", "src"),
    ("libva", GH + "intel/libva", "f052e984e0c8bf10784198cc311b23c567b1367f", "MIT", (CODEC, UTIL), "COPYING", "va"),
    ("libvorbis", GH + "xiph/vorbis", "1b75110b5a2754ba1931d82dd83cb822b266a21d", "BSD-3-Clause", (CODEC, FORMAT), "COPYING", "lib include"),
    ("libvpl", GH + "intel/libvpl", "412c5cffe3022d5ebb8a955c3b30afe7bd2e3929", "MIT", (CODEC, UTIL), "LICENSE", "libvpl api"),
    ("libvpx", "https://chromium.googlesource.com/webm/libvpx", "7e000a41a7727d5b9477dbbe5727431560d6a16c", "BSD-3-Clause", (CODEC,), "LICENSE PATENTS third_party/x86inc/LICENSE",
     "vp8 vp9 vpx vpx_dsp vpx_mem vpx_ports vpx_scale vpx_util third_party/x86inc"),
    ("libwebp", "https://chromium.googlesource.com/webm/libwebp", "67b8354c37d21f36d6d5cdd027ca0bcf94d3243d", "BSD-3-Clause", (CODEC,), "COPYING PATENTS", "src sharpyuv"),
    ("libxml2", GH + "GNOME/libxml2", "21c8223ac091b81d5914c52eb20b1b063e29cb92", "MIT", (CODEC, FORMAT), "Copyright", ". include"),
    ("Little CMS", GH + "mm2/Little-CMS", "ed288c301bd85eaabcb9e1ae0f73540c5f129e1e", "MIT", (CODEC,), "LICENSE", "src include"),
    ("Mbed TLS", GH + "Mbed-TLS/mbedtls", "v4.3.0", "Apache-2.0 OR GPL-2.0-or-later", (FORMAT,), "LICENSE", "library include"),
    ("MinGW std threads", GH + "meganz/mingw-std-threads", "c931bac289dd431f1dd30fc4a5d1a7be36668073", "BSD-2-Clause", (FORMAT,), "LICENSE", "."),
    ("MinGW-w64 runtime", SF + "mingw-w64/mingw-w64", "41eb042358a52011b35350392130dcdc94a8ead8", "MIT, BSD and ZPL-2.1", (CODEC, FORMAT, UTIL, RESAMPLE),
     "COPYING COPYING.MinGW-w64-runtime/COPYING.MinGW-w64-runtime.txt mingw-w64-libraries/winpthreads/COPYING", "mingw-w64-crt mingw-w64-libraries/winpthreads"),
    ("nghttp2", GH + "nghttp2/nghttp2", "c785bf23f9d77966085ae1b32717f3e8c8d12090", "MIT", (FORMAT,), "COPYING", "lib"),
    ("nghttp3", GH + "ngtcp2/nghttp3", "e06a63ac6a0267149b480cd7fe04c8ea9a366d9e", "MIT", (FORMAT,), "COPYING", "lib"),
    ("ngtcp2", GH + "ngtcp2/ngtcp2", "9595a0dda7990b95cc2ff728d2524d7db0a8b7f3", "MIT", (FORMAT,), "COPYING", "lib crypto"),
    ("NVIDIA codec headers", GH + "FFmpeg/nv-codec-headers", "f2053071ea93137255b6dcf42e9b4c9e0965a44e", "MIT", (CODEC, UTIL), "", "include"),
    ("OpenAPV", GH + "AcademySoftwareFoundation/openapv", "3f0291391dbb1fbc27229b2543aad4ce778b0d72", "BSD-3-Clause", (CODEC,), "LICENSE", "src inc"),
    ("OpenCL headers", GH + "KhronosGroup/OpenCL-Headers", "82f60316cc142e7b21dc1d8983b26de18858fbd9", "Apache-2.0", (UTIL,), "LICENSE", "CL"),
    ("OpenCL loader", GH + "KhronosGroup/OpenCL-ICD-Loader", "d0be526adb156de7f701024acc811182c984d4c5", "Apache-2.0", (UTIL,), "LICENSE", "loader"),
    ("OpenCORE AMR", SF + "opencore-amr/code", "7dba8c32238418ce0b316a852b2224df586ca896", "Apache-2.0", (CODEC,), "LICENSE opencore/NOTICE", "amrnb amrwb opencore/codecs_v2/audio/gsm_amr"),
    ("OpenH264", GH + "cisco/openh264", "1bca62311e447fd9c39fc93de2c4b96cd5ce971c", "BSD-2-Clause", (CODEC,), "LICENSE", "codec/common codec/decoder codec/encoder codec/processing codec/api"),
    ("OpenJPEG", GH + "uclouvain/openjpeg", "8314119b067c0fc77834731168daaebd379fdb12", "BSD-2-Clause", (CODEC,), "LICENSE", "src/lib"),
    ("OpenSSL", GH + "openssl/openssl", "openssl-3.6.5", "Apache-2.0", (FORMAT,), "LICENSE.txt", "crypto ssl providers include"),
    ("Opus", GH + "xiph/opus", "f1afc4222aff7c5456d27581ec618ae64158fbe1", "BSD-3-Clause", (CODEC,), "COPYING LICENSE_PLEASE_READ.txt", "celt silk src include"),
    ("Pango", GH + "GNOME/pango", "6bd640fdbdfe4d751cc17e0fff25caa6a372d303", LGPL2, (CODEC,), "COPYING", "pango"),
    ("PCRE2", GH + "PCRE2Project/pcre2", "49d26bca00694ae940adde6d8bd056d8bfc168fa", "BSD-3-Clause WITH PCRE2-exception", (CODEC,), "LICENCE.md", "src"),
    ("Pixman", FD + "pixman/pixman", "b88b92e512a33a222e08352e87ff90a57d33c7b5", "MIT", (CODEC,), "COPYING", "pixman"),
    ("proxy-libintl", GH + "frida/proxy-libintl", "0.5", LGPL2, (CODEC,), "COPYING", "."),
    ("rav1e", GH + "xiph/rav1e", "31435de9d76fddd38f6dcc31d4014574cebb2092", "BSD-2-Clause", (CODEC,), "LICENSE PATENTS", "src"),
    ("Rust standard library", GH + "rust-lang/rust", "0ef1bc386059596dada8fb65b50425aab2ea637a", "MIT OR Apache-2.0", (CODEC,), "COPYRIGHT LICENSE-MIT LICENSE-APACHE", "none"),
    ("sfparse", GH + "ngtcp2/sfparse", "4b313cfd2e1b389ae632b36dcd50402307289af2", "MIT", (FORMAT,), "COPYING", "."),
    ("Snappy", GH + "google/snappy", "946606459314e55d029c85f9a8c46f8809467f0f", "BSD-3-Clause", (CODEC,), "COPYING", "."),
    ("SoX Resampler", SF + "soxr/code", "945b592b70470e29f917f4de89b4281fbbd540c0", LGPL21, (RESAMPLE,), "LICENCE COPYING.LGPL", "src"),
    ("SRT", GH + "Haivision/srt", "23af65f7dafb0f65b80312b859f80aeece557924", "MPL-2.0", (FORMAT,), "LICENSE", "srtcore haicrypt common"),
    ("SVT-AV1", GH + "AOMediaCodec/SVT-AV1", "5fdf6b2f373bd96256bb6b45f892077b1b4431d9", "BSD-3-Clause-Clear", (CODEC,),
     "LICENSE.md LICENSE-BSD2.md PATENTS.md third_party/fastfeat/LICENSE third_party/safestringlib/LICENSE", "Source/Lib Source/API third_party/fastfeat third_party/safestringlib"),
    ("TF-PSA-Crypto", GH + "Mbed-TLS/TF-PSA-Crypto", "1161f3fc92b07e4d9f88a80ea735891de20308a7", "Apache-2.0 OR GPL-2.0-or-later", (FORMAT,), "LICENSE", "core drivers utilities include platform extras dispatch"),
    ("TwoLAME", GH + "njh/twolame", "6fced852d4d5cfad58cf9dbe3ea619b08e87d398", LGPL21, (CODEC,), "COPYING", "libtwolame"),
    ("uavs3d", GH + "uavs3/uavs3d", "0e20d2c291853f196c68922a264bcd8471d75b68", "BSD-3-Clause", (CODEC,), "COPYING", "source/decoder"),
    ("urlparse", GH + "ngtcp2/urlparse", "59b068a7618a256c6823b0b9801b61d1d04677a3", "MIT", (FORMAT,), "COPYING", "."),
    ("VapourSynth headers", GH + "vapoursynth/vapoursynth", "R82", LGPL21, (FORMAT,), "COPYING.LESSER", "include"),
    ("VMAF", GH + "Netflix/vmaf", "cf677baaa039723876fff8c2677164f25102e684", "BSD-2-Clause-Patent", (CODEC,), "LICENSE", "libvmaf/src libvmaf/include"),
    ("Vulkan headers", GH + "KhronosGroup/Vulkan-Headers", "v1.4.368", "Apache-2.0 OR MIT", (CODEC, UTIL), "LICENSE.md", "include/vulkan include/vk_video"),
    ("Vulkan shim loader", GH + "BtbN/Vulkan-Shim-Loader", "65b3936528cd92eb4ea3de485d03f858a3850484", "Apache-2.0", (UTIL,), "LICENSE", "."),
    ("VVenC", GH + "fraunhoferhhi/vvenc", "7804c92e133983e5d81c88d0ae642201d73ee457", "BSD-3-Clause-Clear", (CODEC,),
     "LICENSE.txt thirdparty/nlohmann_json/LICENSE.MIT thirdparty/simde/COPYING", "source/Lib include thirdparty/simde"),
    ("XZ Utils (liblzma)", GH + "tukaani-project/xz", "f54febc540607b3bdee0a0e6793355df2a7e9f61", "0BSD", (CODEC, FORMAT), "COPYING COPYING.0BSD", "src/liblzma src/common"),
    ("ZeroMQ", GH + "zeromq/libzmq", "46493370217ac135246617fa2f6ac819d8b61bfc", "MPL-2.0", (FORMAT,), "LICENSE external/sha1/license.txt external/wepoll/license.txt", "src include external/sha1 external/wepoll"),
    ("zlib", GH + "madler/zlib", "99623ef7097352da7993ba614161fd6a311e046e", "Zlib", (CODEC, FORMAT, UTIL), "LICENSE", "."),
    ("Zstandard", GH + "facebook/zstd", "de6359d7ea2949afa1407ed2fc2423777ebf1e23", "BSD-3-Clause OR GPL-2.0-only", (FORMAT,), "LICENSE", "lib"),
]
ASS, BIDI = "ass-9", "fribidi-0"
OURS = [
    ("libass", GH + "libass/libass", "0.17.5", "ISC", (ASS,), "COPYING", "libass"),
    ("FriBidi", GH + "fribidi/fribidi", "v1.0.17", LGPL21, (BIDI,), "COPYING", "lib"),
    ("HarfBuzz", GH + "harfbuzz/harfbuzz", "14.5.1", "MIT-Modern-Variant", (ASS,), "COPYING src/ms-use/COPYING", "src"),
    ("FreeType", FD + "freetype/freetype", "VER-2-14-3", "FTL", (ASS,), "LICENSE.TXT docs/FTL.TXT", "src include"),
]
SETS = {"ffmpeg": ("FFmpeg", LIBRARIES), "libass": ("libass", OURS)}
CODE = {".c", ".h", ".cc", ".cpp", ".cxx", ".hpp", ".hh", ".inc", ".asm", ".s", ".S", ".nas", ".rs", ".def", ""}
# Folders in those that are not built.
ASIDE = re.compile(r"(^|/)(tests?|testing|testcases|examples?|docs?|fuzz(ing)?|benchmarks?|tools?|scripts?|demos?|testsuite|python|java|android|arm|aarch64|arm64|neon|mips|ppc|powerpc|riscv|loongarch"
                   r"|loongson|sparc|ia64|alpha|s390x?|unix|linux|macos|jdk|jni|build|debian|po|programs?)(/|$)|(test|_unittest|demo)s?\.\w+$", re.I)
# A line that says who has the rights, and not one of a licence that speaks of them.
OWNER = re.compile(r"^\W*(\w+:\s*)?(portions |some parts |parts )?(\\?copyright|\(c\)|©|copr\.|SPDX-FileCopyrightText).{0,40}(\d{4}|\(c\)|©|\bby\b)|copyright.{0,12}\d{4}|\(c\) ?\d{4}", re.I)
GRANT = re.compile(r"permission is hereby granted|redistribution and use in source|permission to use, copy|permission to copy|freely granted|permission is granted|public domain|"
                   r"boost software license|zope public license|patented algorithms|free to use|use this (file|code|software) (freely|for any)|without restriction", re.I)
LEGAL = re.compile(r"warrant|liab|permi|licen[sc]e|redistribut|damage|notice|disclaim|public domain|copyright|algorithms|restrict|polite|Thanks", re.I)
LESSER = re.compile(r"lesser general|library general|LGPL", re.I)
GPL = re.compile(r"GNU General Public License|\bGPL", re.I)
# "GPL" is in these, but none is under it alone: the other licence of two is
# taken, or it is the exception for what a compiler puts into programs.
OTHERWISE = re.compile(r"runtime library exception|exception to the (GNU )?General|special exception|alternatively|GPL-2\.0-or-later$|dual.licen[sc]ed|GPL compatible|relicensed from GPL|"
                       r"either.*(BSD|MIT|Apache)|both the BSD-style license", re.I | re.S | re.M)
# Looked at one by one: why the GPL named there is not the licence of a DLL.
SEEN = {
    "libavcodec/x86/flac_dsp_gpl.asm": "not built without --enable-gpl",
    "libavutil/macos_kperf.c": "for macOS",
    "libavutil/macos_kperf.h": "for macOS",
    "glib/valgrind.h": "says itself that it is BSD, unlike the rest of Valgrind",
    "gio/gdbusconnection.c": "a note on where an idea could come from; the file is LGPL",
    "libmp3lame/fft.c": "its author's note of 1993, see docs/licensing.md; LAME gives it under the LGPL",
    "libtwolame/fft.c": "its author's note of 1993, see docs/licensing.md; TwoLAME gives it under the LGPL",
}


def git(*words, at=None):
    return subprocess.run(["git", *map(str, words)], cwd=at, check=True, stdout=subprocess.PIPE, encoding="utf-8", errors="replace").stdout


def slug(name):
    return re.sub(r"[^a-z0-9.+]+", "-", name.lower()).strip("-")


def fetch(store, library):
    """The source at that commit, with nothing of its history."""
    name, source, commit, *_, inside = library
    folder = store / slug(name)
    if (folder / ".whole").exists():
        return folder
    folder.mkdir(parents=True, exist_ok=True)
    if commit.startswith("r"):  # Subversion, read as a web page
        base = source.replace("/trunk", f"/!svn/bc/{commit[1:]}/trunk")
        for part in ("", "libmp3lame/", "libmp3lame/vector/", "include/"):
            page = urllib.request.urlopen(f"{base}/{part}").read().decode()
            for file in re.findall(r'href="(\w+\.(?:c|h|nas)|COPYING|LICENSE)"', page):
                (folder / part).mkdir(parents=True, exist_ok=True)
                (folder / part / file).write_bytes(urllib.request.urlopen(f"{base}/{part}{file}").read())
    else:
        git("init", "-q", at=folder)
        for key, value in (("core.autocrlf", "false"), ("core.longpaths", "true"), ("core.symlinks", "false")):
            git("config", key, value, at=folder)
        git("remote", "add", "origin", source, at=folder)
        git("fetch", "-q", "--depth", 1, "--filter=blob:none", "origin", commit, at=folder)
        wanted = {part.split("/")[0] for part in inside.split() if part != "none"}
        if "." not in wanted:
            git("sparse-checkout", "set", "--no-cone", "/*", "!/*/", *(f"/{part}/" for part in wanted), *(f"/{file}" for file in library[5].split() if "/" in file), at=folder)
        git("checkout", "-q", "FETCH_HEAD", at=folder)
    (folder / ".whole").touch()
    return folder


def read(path):
    data = path.read_bytes()
    try:
        return data.decode("utf-8").replace("\r\n", "\n")
    except UnicodeDecodeError:
        return data.decode("latin-1").replace("\r\n", "\n")


def flat(text):
    return " ".join(re.findall(r"[a-z0-9]+", text.lower()))


def comments(text):
    """Every comment that may say something of a licence, without its marks."""
    for found in re.finditer(r"/\*.*?\*/|(?:^[ \t]*(?://|;|#|dnl|@|\|).*\n)+", text, re.S | re.M):
        block = found[0]
        if len(block) < 30 or not (re.search(r"copyright|\(c\)|©", block, re.I) or GRANT.search(block) or GPL.search(block)):
            continue
        lines = [re.sub(r"^\s*(/\*+!?|\*+/|\*+|//+!?|;+|#+|dnl|@+|\|)?\s?|\s*\*+/?\s*$", "", line).rstrip() for line in block.splitlines()]
        yield "\n".join(lines).strip("\n -=*")


def heads(folder, inside, known):
    """The copyright lines of the files, and the licences that are only there."""
    lines, texts, bad = {}, {}, []
    for part in inside.split():
        if part == "none":
            continue
        place = folder / part
        for path in sorted(place.glob("*") if part == "." or part.startswith("libgcc") else place.rglob("*")):
            name = path.relative_to(folder).as_posix()
            # "t-": pieces of GCC's makefiles.
            if ".git/" in name or path.name.startswith("t-") or path.suffix not in CODE or not path.is_file() or ASIDE.search(name) or path.stat().st_size > 6_000_000:
                continue
            for block in comments(read(path)[:400_000]):
                for line in block.splitlines():
                    line = " ".join(line.split()).strip(" *|#")
                    if OWNER.search(line) and 8 < len(line) < 240:
                        lines.setdefault(flat(line), line)
                if GPL.search(LESSER.sub("", block)) and not LESSER.search(block) and not OTHERWISE.search(block) and name not in SEEN:
                    bad.append((name, block))
                if not GRANT.search(block) or LESSER.search(block) or "Runtime Library Exception" in block:
                    continue
                # From the paragraph that grants to the last that speaks of rights.
                parts = re.split(r"\n\s*\n", block)
                first = next((n for n, part in enumerate(parts) if GRANT.search(part)), 0)
                last = max((n for n, part in enumerate(parts) if LEGAL.search(part)), default=first)
                rest = "\n\n".join(parts[first:last + 1]).strip()
                key = flat(rest)[:250]
                if len(rest) < 9000 and key not in known:
                    texts.setdefault(key, (rest, []))[1].append(name)
    return list(lines.values()), list(texts.values()), bad


def crates(folder, package, features):
    """The crates in a library written in Rust, with their licence files."""
    def cargo(*words):
        return subprocess.run(["cargo", *words], cwd=folder, check=True, stdout=subprocess.PIPE, encoding="utf-8").stdout
    target = "x86_64-pc-windows-gnu"
    tree = cargo("tree", "--locked", "-p", package, *features, "-e", "normal,no-proc-macro", "--target", target, "--prefix", "none", "--format", "{p}")
    inside = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    for one in sorted(json.loads(cargo("metadata", "--locked", "--format-version", "1", "--filter-platform", target, *features))["packages"], key=lambda one: one["name"]):
        if (one["name"], "v" + one["version"]) not in inside or not one["source"]:
            continue
        home = pathlib.Path(one["manifest_path"]).parent
        texts = [read(f) for f in sorted(home.iterdir()) if f.is_file() and re.search(r"licen[sc]e|copying|copyright|notice|unlicense", f.name, re.I) and f.suffix != ".rs"]
        yield one, texts


def write(store, out, library):
    name, source, commit, licence, dlls, files, inside = library
    folder = fetch(store, library)
    texts = [(file, read(folder / file).strip("\n")) for file in files.split()]
    lines, others, bad = heads(folder, inside, flat("\n".join(text for _, text in texts)))
    whole = [f"{name}, in {', '.join(dlls)}", f"Licence: {licence}", f"Source:  {source}", f"Version: {commit}", ""]
    rule = "=" * 80
    for file, text in texts:
        whole += [rule, file, rule, "", text, ""]
    if others:
        whole += [rule, "Said in single files", rule, ""]
        for text, names in others:
            whole += [", ".join(names[:4]) + (f" and {len(names) - 4} more" if len(names) > 4 else "") + ":", "", text, "", "-" * 40, ""]
    if lines:
        whole += [rule, "Copyright lines of its files", rule, "", *sorted(lines, key=str.lower), ""]
    if name in ("rav1e", "librsvg"):
        by_text, table = {}, []
        for one, said in crates(folder, *(("rav1e", ["--features", "capi"]) if name == "rav1e" else ("librsvg-c", ["--features", "avif"]))):
            table.append(f"{one['name']} {one['version']}  {one['license']}  {one['repository'] or ''}")
            if not said:
                table[-1] += f"  by {', '.join(one['authors']) or 'its authors'}; no licence file in it"
            for text in said:
                by_text.setdefault(flat(text), (text.strip(), []))[1].append(one["name"])
        whole += [rule, "Crates in it, from https://crates.io", rule, "", *table, ""]
        for text, names in by_text.values():
            whole += [rule, "Licence of " + ", ".join(sorted(set(names))), rule, "", text, ""]
    (out / f"{slug(name)}.txt").write_text("\n".join(whole).rstrip() + "\n", "utf-8", newline="\n")
    return name, len(lines), len(others), bad


def main():
    store = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "target/licences"
    done = []
    for kind, (what, libraries) in SETS.items():
        out, sources = ROOT / "tools" / kind / "licences", store / kind
        out.mkdir(exist_ok=True)
        with concurrent.futures.ThreadPoolExecutor(4) as pool:
            done += pool.map(lambda library: write(sources, out, library), [one for one in libraries if one[0] in sys.argv[2:] or not sys.argv[2:]])
        table = [f"The libraries inside the DLLs of {what}. Each has its licence, copyright lines and the", "place of its source in a file here. Made by tools/ffmpeg/licences.py.", ""]
        table += [f"{one[0]:24}{one[3]:42}{', '.join(one[4]):40}{slug(one[0])}.txt" for one in libraries]
        (out / "LIST.txt").write_text("\n".join(table) + "\n", "utf-8", newline="\n")
    failed = False
    for name, lines, others, bad in done:
        print(f"{name}: {lines} copyright lines, {others} more licences")
        for file, text in bad:
            failed = True
            print(f"  GPL? {file}: {' '.join(text.split())[:300]}")
    sys.exit(failed)


if __name__ == "__main__":
    main()
