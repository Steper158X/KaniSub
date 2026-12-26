"""Makes the videos the tests read. Every picture shows its number: eight
columns, white for the bits that are set, the highest on the left.

    python make_video.py

Needs ffmpeg with x264, x265, SVT-AV1 and libvpx on PATH.
"""

import subprocess
from pathlib import Path

HERE = Path(__file__).resolve().parent
NUMBER = "color=size=160x96:rate=24000/1001,format=gray,geq=lum='if(bitand(N\\,pow(2\\,7-floor(X/20)))\\,235\\,16)'"
# A pause of a second after picture 30, and two pictures one tick apart in ms.
VARIABLE = "settb=1/24000,setpts='N*1001+24000*gte(N\\,30)-960*eq(N\\,41)'"
X265 = "log-level=none:info=0:"


def make(name, *options, chain=NUMBER, frames=90):
    subprocess.run(
        ["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", chain, "-frames:v", str(frames), "-pix_fmt", "yuv420p",
         *options, "-fps_mode", "passthrough", "-enc_time_base", "1:24000", "-map_metadata", "-1",
         "-fflags", "+bitexact", "-flags:v", "+bitexact", str(HERE / name)], check=True)


make("h264.mp4", "-c:v", "libx264", "-g", "24", "-sc_threshold", "0", "-bf", "3")
make("variable.mkv", "-c:v", "libx264", "-g", "24", "-sc_threshold", "0", "-bf", "3", "-x264-params", "open-gop=1", chain=f"{NUMBER},{VARIABLE}")
make("hevc.mkv", "-c:v", "libx265", "-g", "24", "-x265-params", X265 + "bframes=4:open-gop=1")
make("av1.mp4", "-c:v", "libsvtav1", "-preset", "10", "-g", "24")
make("vp9.mkv", "-c:v", "libvpx-vp9", "-g", "24", "-b:v", "50k", "-auto-alt-ref", "1", "-lag-in-frames", "16")
make("counted.avi", "-c:v", "mpeg4", "-g", "24", "-bf", "2", "-q:v", "6")
# Starts in the middle of an open group: the first pictures lack what they
# are made from, and nobody shows them.
subprocess.run(["ffmpeg", "-v", "error", "-y", "-ss", "1.5", "-i", str(HERE / "hevc.mkv"), "-c", "copy",
                "-fflags", "+bitexact", str(HERE / "cut.mkv")], check=True)
# On its side, as a telephone writes it.
subprocess.run(["ffmpeg", "-v", "error", "-y", "-display_rotation", "-90", "-i", str(HERE / "h264.mp4"), "-c", "copy",
                "-fflags", "+bitexact", str(HERE / "sideways.mp4")], check=True)
# With a font, before the pictures and at the end. Its name is given, or
# FFmpeg writes the whole path into the file.
subprocess.run(["ffmpeg", "-v", "error", "-y", "-i", str(HERE / "variable.mkv"), "-c", "copy", "-attach", str(HERE / "box.ttf"),
                "-metadata:s:t", "mimetype=font/ttf", "-metadata:s:t", "filename=box.ttf", "-fflags", "+bitexact", str(HERE / "attached.mkv")], check=True)


def moved_to_the_end(file):
    """The attached files, with their entry in the table of contents, as mkvpropedit adds them."""
    segment = file.index(bytes.fromhex("18538067")) + 12
    size, start = int.from_bytes(file[segment - 7:segment]), file.index(bytes.fromhex("1941A469"), 200)
    width = 8 - file[start + 4].bit_length() + 1
    length = 4 + width + (int.from_bytes(file[start + 4:start + 4 + width]) & (1 << 7 * width) - 1)
    files = file[start:start + length]
    entry = file.index(bytes.fromhex("53AB841941A46953AC")) + 9
    digits = file[entry] & 0x7F
    assert segment + int.from_bytes(file[entry + 1:entry + 1 + digits]) == start and segment + size == len(file)
    file[start:start + length] = b"\xEC" + (length - 9 | 1 << 56).to_bytes(8) + bytes(length - 9)
    file[entry + 1:entry + 1 + digits] = (len(file) - segment).to_bytes(digits)
    file[segment - 7:segment] = (size + length).to_bytes(7)
    return file + files


(HERE / "attached-last.mkv").write_bytes(moved_to_the_end(bytearray((HERE / "attached.mkv").read_bytes())))
