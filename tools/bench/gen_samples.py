#!/usr/bin/env python3
"""Generate the benchmark samples shared by the Aegisub baseline and KaniSub.

    python tools/bench/gen_samples.py [output_dir]

Needs ffmpeg on PATH for the audio/video samples. Output is deterministic for
the .ass files (fixed seed); media bytes depend on the ffmpeg build, but the
duration, codec and frame count do not. Existing files are kept, so delete a
file to rebuild it.
"""
import pathlib
import random
import subprocess
import sys

OUT = pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else pathlib.Path(__file__).parent / "samples"

HEADER = """[Script Info]
; Synthetic benchmark script, not a real work
Title: KaniSub bench {n}
ScriptType: v4.00+
WrapStyle: 0
ScaledBorderAndShadow: yes
PlayResX: 1920
PlayResY: 1080
LayoutResX: 1920
LayoutResY: 1080
YCbCr Matrix: TV.709

[V4+ Styles]
Format: Name, Fontname, Fontsize, PrimaryColour, SecondaryColour, OutlineColour, BackColour, Bold, Italic, Underline, StrikeOut, ScaleX, ScaleY, Spacing, Angle, BorderStyle, Outline, Shadow, Alignment, MarginL, MarginR, MarginV, Encoding
Style: Default,Arial,60,&H00FFFFFF,&H000000FF,&H00000000,&H00000000,0,0,0,0,100,100,0,0,1,3,1,2,60,60,50,1
Style: Thai,Tahoma,64,&H00FFFFFF,&H000000FF,&H00203040,&H00000000,-1,0,0,0,100,100,0,0,1,3,0,2,60,60,50,1
Style: Sign,Arial,48,&H0000D7FF,&H000000FF,&H00000000,&H80000000,0,0,0,0,100,100,0,0,1,2,0,8,20,20,20,1

[Events]
Format: Layer, Start, End, Style, Name, MarginL, MarginR, MarginV, Effect, Text
"""

EN = "the quick brown crab walks over a quiet beach while morning light keeps rising and nobody says a word".split()
TH = ["สวัสดีตอนเช้า", "ปูตัวนี้เดินไปทางไหน", "ฉันไม่รู้เหมือนกัน", "ช่วยรอสักครู่นะ", "เรากลับบ้านกันเถอะ", "ทะเลวันนี้สงบดี", "อย่าลืมปิดไฟ"]
JA = ["おはようございます", "今日は海へ行こう", "ちょっと待って", "どこへ行くの"]


def ts(ms):
    cs = ms // 10
    return f"{cs // 360000}:{cs // 6000 % 60:02}:{cs // 100 % 60:02}.{cs % 100:02}"


def make_ass(path, n):
    rnd = random.Random(20261225)
    # Spread the lines over at most 9 h so the h:mm:ss.cc field stays valid.
    step = min(2400, 9 * 3600_000 // n)
    with open(path, "w", encoding="utf-8-sig", newline="\r\n") as f:
        f.write(HEADER.format(n=n))
        for i in range(n):
            start = i * step // 10 * 10
            end = start + max(step - 100, 200) + rnd.randrange(0, 800, 10)
            r = rnd.random()
            style, text = "Default", " ".join(rnd.choice(EN) for _ in range(rnd.randint(3, 14))).capitalize() + "."
            if r < 0.40:
                style, text = "Thai", " ".join(rnd.sample(TH, rnd.randint(1, 3)))
            elif r < 0.50:
                text = rnd.choice(JA)
            elif r < 0.65:
                text = "{\\i1}" + text + "{\\i0}\\N" + rnd.choice(TH)
            elif r < 0.75:
                style = "Sign"
                text = (f"{{\\pos({rnd.randint(0, 1920)},{rnd.randint(0, 1080)})\\frz{rnd.randint(-45, 45)}"
                        f"\\fad(200,200)\\c&H{rnd.randrange(1 << 24):06X}&}}" + text)
            kind = "Comment" if rnd.random() < 0.03 else "Dialogue"
            actor = rnd.choice(["", "Kani", "Ebi", "Tako", "ปู"])
            f.write(f"{kind}: {rnd.choice([0, 0, 0, 1])},{ts(start)},{ts(end)},{style},{actor},0,0,0,,{text}\n")


def ff(*args):
    subprocess.run(["ffmpeg", "-hide_banner", "-loglevel", "error", "-y", *map(str, args)], check=True)


def looped(path, part, times, codec="copy"):
    ff("-stream_loop", times - 1, "-i", part, "-c", codec, path)


def main():
    OUT.mkdir(parents=True, exist_ok=True)
    for n in (1_000, 10_000, 100_000):
        p = OUT / f"lines_{n}.ass"
        if not p.exists():
            make_ass(p, n)

    # Speech-like bursts over noise: gives the waveform and spectrum real detail.
    a10 = OUT / "part_audio_10min.flac"
    if not a10.exists():
        ff("-f", "lavfi", "-i",
           "aevalsrc='0.35*sin(2*PI*(180+60*sin(2*PI*0.7*t))*t)*gt(sin(2*PI*0.31*t),-0.2)"
           "+0.12*sin(2*PI*2400*t)*gt(sin(2*PI*1.7*t),0.6)+0.02*(random(0)*2-1)':s=48000:d=600",
           "-ac", 2, "-sample_fmt", "s16", a10)
    audio = OUT / "audio_2h_48k_stereo.flac"
    if not audio.exists():
        looped(audio, a10, 12, "flac")  # re-encode: a stream copy keeps the 10 min header

    # 1080p23.976 H.264, 10 s GOP and B-frames, like a common web release.
    v1 = OUT / "part_video_1min.mkv"
    if not v1.exists():
        ff("-f", "lavfi", "-i", "testsrc2=s=1920x1080:r=24000/1001:d=60,noise=alls=12:allf=t",
           "-t", 60, "-i", a10, "-shortest", "-c:v", "libx264", "-preset", "veryfast", "-crf", 23,
           "-pix_fmt", "yuv420p", "-g", 240, "-bf", 3,
           "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709",
           "-c:a", "aac", "-b:a", "160k", v1)
    video = OUT / "video_20min_1080p.mkv"
    if not video.exists():
        looped(video, v1, 20)

    for p in sorted(OUT.iterdir()):
        print(f"{p.stat().st_size:>12,}  {p.name}")


if __name__ == "__main__":
    main()
