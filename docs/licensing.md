# สัญญาอนุญาต

KaniSub เผยแพร่ภายใต้ Apache-2.0 เอกสารนี้บอกว่าใช้โค้ดของ Aegisub ได้แค่ไหน และไลบรารีใดใช้ได้

ผู้เขียนอ่านสัญญาจากไฟล์ในแพ็กเกจจริง แต่ไม่ใช่นักกฎหมาย ควรให้ผู้เชี่ยวชาญดูหัวข้อ LGPL และสิทธิบัตร codec ก่อนเผยแพร่รุ่นแรก

## สรุป

- **พอร์ตโค้ดหลักของ Aegisub ได้** ส่วนใหญ่เป็น ISC และ BSD-3-Clause แต่ต้องคงประกาศลิขสิทธิ์
- **ห้ามใช้** `src/avisynth.h`, FFTW, ไฟล์ binary ของ FFMS2 และ FFmpeg ที่ build ด้วย `--enable-gpl` เพราะเป็น GPL
- **FFmpeg และ FriBidi เป็น LGPL** ใช้ได้เมื่อแยกเป็น DLL ที่ผู้ใช้เปลี่ยนเองได้
- **ห้ามใช้ชื่อ โลโก้ และไอคอนของ Aegisub**
- พจนานุกรมไทยของ LibreOffice เป็น LGPL แนะนำให้ใช้รายการคำ CC0 ของ PyThaiNLP แทน

## โค้ดของ Aegisub

นับจากหัวไฟล์ใน source ที่ commit `b8896988`:

| สัญญา | จำนวนไฟล์ | ใช้กับ Apache-2.0 |
|---|---:|---|
| ISC | 326 | ได้ ต้องคงประกาศ |
| BSD-3-Clause | 182 | ได้ ต้องคงประกาศ และห้ามใช้ชื่อเพื่อโฆษณา |
| ไม่มีหัวไฟล์ | 71 | ได้ ไฟล์ `LICENCE` ระบุว่าอยู่ใต้ BSD-3-Clause |
| cajun "License: BSD" | 5 | ได้ ต้องคงประกาศ |
| MIT | 3 | ได้ ต้องคงประกาศ |
| BSD-2-Clause | 2 | ได้ ต้องคงประกาศ (`src/MatroskaParser.c` และ `.h`) |
| GPL | 2 | **ไม่ได้** |

ไฟล์ GPL สองไฟล์คือ `src/avisynth.h` และ `tools/osx-dmg.sh` ห้ามคัดลอกหรือพอร์ต

โค้ดที่มาพร้อม source แต่ไม่ใช่ของ Aegisub: LPeg (แบบ MIT), luabins (MIT), CSRI (แบบ BSD-3)

`LICENCE` ยังระบุ universalchardet ใต้ MPL 1.1 แต่ source ปัจจุบันใช้ uchardet จากภายนอกแทนแล้ว และข้อความในตัวติดตั้งบางภาษาบอกว่า binary อยู่ใต้ GPLv2 จึงไม่ควรนำ **binary** ใดจากตัวติดตั้งของ Aegisub มาใช้

### ประกาศที่ต้องแนบถ้าพอร์ตโค้ด

แยกตามชนิดไฟล์ต้นทาง:

1. **ไฟล์ ISC**: คัดลอกบรรทัดลิขสิทธิ์และข้อความ ISC จากหัวไฟล์นั้นมาไว้ในไฟล์ Rust ที่พอร์ต
2. **ไฟล์ BSD-3 หรือไม่มีหัวไฟล์**: คัดลอกข้อความจาก `LICENCE` และบรรทัดลิขสิทธิ์ในหัวไฟล์ถ้ามี

หัวของไฟล์ที่พอร์ต:

```rust
// Copyright <ปี> KaniSub contributors
// SPDX-License-Identifier: Apache-2.0 AND ISC
//
// Ported from Aegisub src/<file>.cpp (commit b8896988).
// Copyright (c) <ปีและชื่อตามหัวไฟล์เดิม>
// <ข้อความ ISC เต็มจากหัวไฟล์เดิม>
```

รวมทุกประกาศไว้ใน `THIRD-PARTY-NOTICES` ที่มากับโปรแกรมและแสดงในหน้า About สำหรับ BSD-3 ต้องมีข้อความนี้พร้อมเงื่อนไขและข้อความปฏิเสธความรับผิดเต็มจาก `LICENCE`:

> Copyright (c) 2004-2012, Aegisub Project. All rights reserved.

การอ่าน source เพื่อเข้าใจพฤติกรรมแล้วเขียนใหม่เองไม่ถือเป็นการพอร์ต แต่ถ้าแปลโค้ดทีละส่วนให้ถือว่าพอร์ตและแนบประกาศ

### สิ่งที่ห้ามนำมาใช้

- ชื่อ Aegisub ในชื่อโปรแกรมหรือคำอธิบายสั้นของโปรแกรม ที่อื่นใช้ได้เมื่อบอกข้อเท็จจริง เช่น "เปิดไฟล์จาก Aegisub ได้" หรือผลวัดพร้อมวิธีวัด โดยต้องบอกว่า KaniSub ไม่เกี่ยวข้องกับโครงการนั้น
- โลโก้ ไอคอน และภาพใน `src/bitmaps/`

## Dependency ของ Aegisub และสิ่งที่ KaniSub ใช้แทน

รุ่นมาจาก `subprojects/*.wrap` และ `meson.build` สัญญาอ่านจากไฟล์สัญญาในโครงการต้นทาง ยกเว้นแถวที่มีเครื่องหมาย † ซึ่งยังไม่ได้เปิดไฟล์สัญญาอ่าน

| Dependency | รุ่น | สัญญา | KaniSub ใช้แทน | สัญญาของตัวแทน | ใช้ได้ |
|---|---|---|---|---|---|
| wxWidgets | 3.2 | wxWindows Licence † | `nsh` 0.11.0 | Apache-2.0 | ได้ |
| FFMS2 | git HEAD | source MIT, **binary GPL** | ทำ index เองบน FFmpeg | - | ได้ |
| FFmpeg | meson-8.1 | LGPL-2.1+; GPL ถ้าเปิด `--enable-gpl` | FFmpeg shared build แบบ LGPL เปิดผ่าน `libloading` 0.9.1 | LGPL-3.0+ (ดูด้านล่าง) / ISC | ได้ มีเงื่อนไข |
| dav1d | 1.5.5 | BSD-2-Clause | ผ่าน FFmpeg | BSD-2-Clause | ได้ |
| libass | 0.17.5 | ISC | ตัวเดิม | ISC | ได้ |
| FriBidi | 1.0.17 | **LGPL-2.1** | ตัวเดิม (libass บังคับใช้) | LGPL-2.1 | ได้ มีเงื่อนไข |
| HarfBuzz | 14.5.1 | Old MIT | ตัวเดิมใน libass | Old MIT | ได้ |
| FreeType | 2.14.3 | FTL หรือ GPLv2 | ตัวเดิมใน libass โดยเลือก FTL | FTL | ได้ ต้องให้เครดิต |
| FFTW | ไม่บังคับ | **GPL-2.0+** | `realfft` 3.5.1 | MIT | ได้; **FFTW ห้ามใช้** |
| Hunspell | 1.7.2 | MPL 1.1 / GPL 2 / LGPL 2.1 | `spellbook` 0.4.2 | MPL-2.0 | ได้ |
| uchardet | 0.0.8 | MPL 1.1 | `chardetng` 1.0.0 และ `encoding_rs` 0.8.44 | Apache-2.0/MIT; `encoding_rs` มี BSD-3 ด้วย | ได้ |
| iconv | มากับ source | LGPL † | `encoding_rs` | เหมือนแถวบน | ได้ |
| ICU | 67.1 | ICU † | `icu_segmenter` 2.4.0 | Unicode-3.0 | ได้ |
| LuaJIT | 2.1 | MIT | `mlua` 0.12.3 กับ LuaJIT (ภายหลัง) | MIT | ได้ |
| Boost | 1.83.0 | BSL-1.0 † | ไลบรารีมาตรฐาน และ `fancy-regex` 0.22.0 | MIT | ได้ |
| zlib, libpng | 1.3.1, 1.6.55 | zlib, libpng † | ไม่ใช้โดยตรง | - | - |
| expat, fontconfig | 2.7.4, ไม่บังคับ | MIT † | DirectWrite ผ่าน `windows` 0.101.0; บน Linux คือ fontconfig ของระบบ | MIT/Apache-2.0; MIT | ได้ |
| curl | 8.12.1 | curl † | ไม่ใช้ในรุ่นแรก | - | - |
| AviSynth | ไม่บังคับ | **GPL-2.0+** | ตัดออก | - | **ไม่ได้** |
| CSRI / VSFilter | มากับตัวติดตั้ง | VSFilter เป็น GPL † | ตัดออก | - | **ไม่ได้** |
| DirectSound, ALSA, PulseAudio, OpenAL, PortAudio | - | แล้วแต่ตัว | `cpal` 0.18.2; บน Linux ใช้ `pulseaudio` 0.3.2 ผ่านตัวนี้ | Apache-2.0; MIT | ได้ |
| GoogleTest | 1.17.0 | BSD-3 † | `cargo test` | - | ได้ |

## ไลบรารีที่แนะนำ และการใช้บนเว็บ

"build ผ่าน" หมายถึงผู้ศึกษา build เป็น `wasm32-unknown-unknown` สำเร็จบนเครื่องนี้ ยังไม่ได้ลองทำงานในเบราว์เซอร์

| งาน | ไลบรารี | สัญญา (จากแพ็กเกจ) | บนเว็บ | ตัวเดียวทั้งสองแบบ |
|---|---|---|---|---|
| หน้าจอ | `nsh` 0.11.0 | Apache-2.0 | ได้ มี target `web` (`website/docs/web.md` ใน repo ของ nsh) | ใช่ |
| ถอดวิดีโอ เดสก์ท็อป | FFmpeg ผ่าน `libloading` | LGPL-3.0+ / ISC | ไม่ใช้ | ไม่ |
| ถอดวิดีโอ เว็บ | WebCodecs ผ่าน `web-sys` | API ของเบราว์เซอร์ | ได้ตาม codec ที่เบราว์เซอร์มี | ไม่ |
| คลาย zlib ในซับของ MKV และบีบ zip ของฟอนต์ | `miniz_oxide` 0.8.9 | MIT/Zlib/Apache-2.0 | build ผ่าน | ใช่ |
| แยก container บนเว็บ | `matroska-demuxer` 0.8.3, `re_mp4` 0.6.0 | Zlib/MIT/Apache-2.0, MIT | build ผ่าน | วิดีโอบนเว็บเท่านั้น ซับจาก MKV ใช้[ตัวอ่านของเราเอง](decisions/mkv-subtitles.md) |
| ถอดเสียง | `symphonia` 0.6.1 | MPL-2.0 | build ผ่าน | ใช่; codec ที่ไม่มี (AC-3, DTS, Opus) ใช้ FFmpeg บนเดสก์ท็อป |
| เล่นเสียง | `cpal` 0.18.2 | Apache-2.0 | build ผ่าน | ใช่ |
| แปลงอัตราเสียง | `rubato` 5.1.1 | MIT/Apache-2.0 | build ผ่าน | ใช่ |
| FFT | `realfft` 3.5.1 | MIT | build ผ่าน | ใช่ |
| วาดซับ | libass 0.17.5 | ISC | มี JASSUB ซึ่งเป็น libass ที่ build เป็น WASM | ใช่ ผ่านคนละ build |
| ตรวจสะกด | `spellbook` 0.4.2 | MPL-2.0 | build ผ่าน | ใช่ |
| ตัดคำ | `icu_segmenter` 2.4.0; ไทยใช้ `fst` 0.4.7 กับรายการคำของเรา | Unicode-3.0; MIT | build ผ่าน | ใช่ |
| ตรวจ charset | `chardetng` 1.0.0, `encoding_rs` 0.8.44 | Apache-2.0/MIT; มี BSD-3 | build ผ่าน | ใช่; มี test ภาษาไทยกับ Windows-874 ในแพ็กเกจ |
| อ่านฟอนต์ที่แนบมา | `skrifa` 0.44.0 (รุ่นที่ nsh ใช้) | MIT/Apache-2.0 | build ผ่าน | ใช่; รายชื่อฟอนต์ในเครื่องต้องผ่าน Local Font Access API (Chromium) |
| regex | `fancy-regex` 0.22.0 | MIT | build ผ่าน | ใช่ |
| รวมตัวอักษรกับเครื่องหมาย (NFC) ตอนค้นหา | `icu_normalizer` 2.4.0 | Unicode-3.0 | build ผ่าน | ใช่ |
| Lua เดสก์ท็อป | `mlua` 0.12.3 | MIT | ไม่ใช้ | ไม่ |
| Lua เว็บ | `omnilua` 0.7.6 | MIT (ไม่มีไฟล์สัญญาในแพ็กเกจ) | build ผ่าน | ต้องทดสอบกับสคริปต์จริงก่อนเลือก |
| แปลข้อความ | `rust-i18n` ผ่าน `nsh` | MIT | ได้ผ่าน `nsh` | ใช่ |
| ไอคอน | Lucide 1.96.0 | ISC; บางส่วนจาก Feather เป็น MIT | ได้ | ใช่ |

ทางเลือกที่ไม่แนะนำในตอนนี้:

- `rassa` 0.7.1 เขียน libass ใหม่ด้วย Rust ล้วน (MIT) และส่วนวาด build เป็น WASM ผ่าน ถ้าใช้ได้จะตัด FriBidi และใช้ตัวเดียวทั้งสองแบบ แต่ยังใหม่และมีผู้ใช้น้อย ให้เทียบภาพกับ libass ก่อน
- `ffmpeg-next`, `ffmpeg-the-third` เป็น WTFPL ใช้ได้ทางกฎหมาย แต่บางองค์กรไม่รับสัญญานี้
- Media Foundation ไม่ต้องแจก codec เอง แต่รองรับ MKV และ codec ได้ต่างกันตามเครื่อง

## เงื่อนไข LGPL

ใช้กับ FFmpeg และ FriBidi:

1. แจกเป็น DLL แยก ห้าม link แบบ static เข้า `kanisub.exe`
2. build FFmpeg โดย **ไม่มี** `--enable-gpl` และ `--enable-nonfree` เก็บคำสั่ง configure ไว้ใน repo
3. แนบข้อความ LGPL และบอกในหน้า About ว่าใช้ FFmpeg และ FriBidi
4. แจกหรือชี้ไปยัง source ของรุ่นที่ใช้จริง พร้อม patch ถ้ามี
5. ห้ามมีข้อกำหนดที่ห้ามผู้ใช้เปลี่ยน DLL หรือ reverse engineer เพื่อแก้การเปลี่ยนนั้น

FFmpeg ที่ใช้อยู่เปิด `--enable-version3` จึงเป็น LGPL รุ่น 3 ขึ้นไป เงื่อนไขข้างบนยังเหมือนเดิม แต่ต้องแนบข้อความ LGPL-3.0 และ GPL-3.0 ที่มันอ้างถึง คำสั่ง configure และที่อยู่ของ source อยู่ใน `tools/ffmpeg/configure.txt` KaniSub ไม่ยอมใช้ FFmpeg ที่บอกว่าตัวเองเป็นสัญญาอื่น

FriBidi build จาก source ที่ไม่แก้ด้วย `tools/libass/fetch.ps1` เป็น `fribidi-0.dll` แยก ข้อความสัญญาและบรรทัดลิขสิทธิ์ของ libass, FriBidi, HarfBuzz และ FreeType อยู่ใน `tools/libass/licences` Meson และ NASM ใช้ตอน build เท่านั้น ไม่ได้แจก

บนเว็บ FriBidi อยู่ใน WASM ของ libass ให้ทำเป็นไฟล์ `.wasm` แยก และแจก source กับวิธี build เพื่อให้เปลี่ยนไฟล์นั้นได้

ทั้งโฟลเดอร์จาก `portable.ps1`, ไฟล์ zip และตัวติดตั้งแนบทั้งหมดนี้ไว้ใน `licences` เริ่มอ่านที่ `THIRD-PARTY-NOTICES.txt` ซึ่ง `tools/win/notices.py` สร้างจาก crate ที่อยู่ในโปรแกรมจริง

**source ที่ LGPL ให้หาได้**: วาง `KaniSub-<รุ่น>-lgpl-sources.tar` กับ SHA-256 ของมันไว้ข้างแพ็กเกจทุกครั้งที่เผยแพร่ เพราะที่อยู่เดิมอาจหายไป ซึ่งผู้แจกยังรับผิดชอบ `tools/lgpl_sources.py` ทำไฟล์นี้จาก commit ที่ build จริง ข้างในมี

- **FFmpeg และไลบรารี LGPL ใน DLL ของมัน**: FriBidi, GLib, gvdb, proxy-libintl, Cairo, Pango, librsvg กับ crate ที่มันใช้, GMP, libiconv กับ gnulib, libssh, libbluray, libudfread, Game Music Emu, aribb24, Chromaprint, LAME, TwoLAME, SoX Resampler และหัวไฟล์ของ VapourSynth
- **FriBidi ข้าง libass** บน Windows
- **libfuse** ในส่วนเปิดของ AppImage กับ source ของส่วนนั้น
- **สคริปต์ build**: ของ BtbN พร้อม patch และของเราใน `tools`
- `README.txt` บอกสัญญา รุ่น และที่มาของแต่ละตัว และ `SHA256SUMS.txt`

ไฟล์จาก git เทียบกับ commit ทุกไฟล์ LAME มาจาก Subversion เทียบกับ SHA-1 ที่เซิร์ฟเวอร์นั้นบอก ที่เหลือเทียบ SHA-256 `licences/ffmpeg/source.txt` และคู่มือในแพ็กเกจบอกว่าไฟล์นี้อยู่ที่ไหน

## ไลบรารีใน DLL ของ FFmpeg

ตรวจเมื่อ 2026-12-26 กับ build ใน `tools/ffmpeg/fetch.ps1` จากคำสั่ง configure, สคริปต์ของ BtbN ที่ tag เดียวกัน, `configure` ของ FFmpeg และข้อความใน DLL ทั้งสี่ รายชื่อครบอยู่ใน [`tools/ffmpeg/licences/LIST.txt`](../tools/ffmpeg/licences/LIST.txt) แต่ละตัวมีไฟล์ของตัวเองที่มีสัญญาเต็ม บรรทัดลิขสิทธิ์ และที่อยู่ของ source จาก commit ที่ build จริง ทำใหม่ด้วย `tools/ffmpeg/licences.py` ซึ่งหยุดถ้าพบไฟล์ที่เป็น GPL อย่างเดียว

- **ไม่มีไลบรารีที่ใช้ได้เฉพาะ GPL หรือแจกไม่ได้** x264, x265, Xvid, Rubber Band, FFTW, vid.stab, frei0r, davs2, xavs2, AviSynth, libdvd* และ FDK-AAC ถูกปิดไว้
- **สัญญาสองแบบให้เลือก**: ใช้ LGPL-3.0 ของ GMP, Apache-2.0 ของ Mbed TLS, BSD ของ Zstandard และ FTL ของ FreeType
- **Little CMS**: BtbN build ปลั๊กอิน `fast_float` และ `threaded` ซึ่งเป็น **GPL-3.0** ไว้ด้วย แต่ไม่มีโค้ดใดใน FFmpeg, libjxl หรือ librsvg เรียก ตัวเชื่อมจึงไม่ดึงเข้ามา และโครงสร้างที่ปลั๊กอินต้องมี (`acpp`) ไม่อยู่ใน DLL ต้องตรวจซ้ำทุกครั้งที่เปลี่ยน build
- **Game Music Emu**: ใช้ตัวจำลอง YM2612 ของ Nuked (LGPL) ซึ่งเป็นค่าเริ่มต้น ไม่ใช่ของ MAME (GPL)
- **ส่วนของ GCC** (libgcc, libstdc++, libgomp) เป็น GPL-3.0 พร้อมข้อยกเว้นที่ให้ใส่ในโปรแกรมใดก็ได้
- **ยังเคลียร์ไม่ได้เต็มที่**: `fft.c` ใน LAME และ TwoLAME มีบันทึกของผู้เขียนปี 1993 ว่าดัดแปลงจากโค้ดที่เขาเคยแจกแบบ GPL และมหาวิทยาลัยกับบริษัทของเขาอาจอ้างสิทธิ์บางส่วน ทั้งสองโครงการแจกไฟล์นี้แบบ LGPL มานาน และเราไม่พบการคัดค้าน แต่ไม่มีเอกสารที่ยืนยัน KaniSub ไม่ใช้ตัวเข้ารหัสสองตัวนี้ ถ้าต้องการตัดความเสี่ยงต้อง build FFmpeg เองโดยไม่มีมัน

**FFmpeg สำหรับ Linux** มาจาก release เดียวกัน (`tools/ffmpeg/fetch.sh`) มีไลบรารีชุดเดียวกัน เพิ่ม Implib.so, libdrm และหัวไฟล์ของ libX11 ซึ่งเป็น MIT ทั้งหมด ตรวจแล้วว่าไม่มี `acpp` ในไฟล์ `.so` ทั้งสี่

ที่ตัดสินใจใช้ build นี้ต่ออยู่ใน [release-packages.md](decisions/release-packages.md)

## แพ็กเกจสำหรับ Linux

- **FFmpeg และ libass** เป็นไฟล์ `.so` แยกใน `/usr/lib/kanisub` ผู้ใช้เปลี่ยนเองได้ ใน AppImage ต้องแตกด้วย `--appimage-extract` ก่อน
- **GTK, FriBidi, HarfBuzz, FreeType, Fontconfig และ ALSA** เป็นของระบบ เราไม่ได้แจก
- **runtime ของ AppImage** เป็น MIT แต่มี libfuse (LGPL-2.1), squashfuse, zstd, zlib และ musl อยู่ข้างในแบบ static สัญญาและที่อยู่ของ source อยู่ใน `licences/appimage-runtime.txt` source ของ libfuse และ runtime อยู่ใน `KaniSub-<รุ่น>-lgpl-sources.tar` ที่วางข้างแพ็กเกจ เหมือนตัวอื่นที่เป็น LGPL

## เงื่อนไข MPL-2.0

ใช้กับ `symphonia` และ `spellbook` (และ `imbl` ถ้าเลือก):

- link แบบ static กับโค้ด Apache-2.0 ได้
- ถ้าแก้ไฟล์ของไลบรารี ต้องเผยแพร่ **ไฟล์ที่แก้** ภายใต้ MPL-2.0
- บอกผู้ใช้ว่าหา source ของไลบรารีได้ที่ไหน

## พจนานุกรม

| ข้อมูล | สัญญา | คำแนะนำ |
|---|---|---|
| en_US ของ LibreOffice (SCOWL) | แบบ BSD และ public domain | แจกพร้อมโปรแกรม |
| th_TH ของ LibreOffice | **LGPL** | ไม่แจก ให้ผู้ใช้ติดตั้งเองได้ |
| `words_th.txt` และ `tnc_freq.txt` ของ PyThaiNLP | CC0-1.0 | แจกพร้อมโปรแกรมเป็นรายการคำไทย |
| คำพ้องไทยของ LibreOffice | CC0-1.0 | ใช้เมื่อทำคำพ้อง |
| คำพ้องอังกฤษจาก WordNet | อนุญาตกว้าง ต้องคงประกาศ | ใช้เมื่อทำคำพ้อง |

คุณภาพของรายการคำไทยอยู่ใน [thai-spelling-and-words.md](decisions/thai-spelling-and-words.md)

## สิทธิบัตร codec

สัญญาลิขสิทธิ์ข้างบนไม่ครอบคลุมสิทธิบัตรของ H.264, HEVC และ AAC การแจก FFmpeg ที่ถอด codec เหล่านี้มีความเสี่ยงต่างกันตามประเทศ ทางลดความเสี่ยงคือใช้ตัวถอดของ Windows ก่อน แล้วใช้ FFmpeg เมื่อไม่มี

## รายการตรวจก่อนเผยแพร่

- [x] `cargo deny check licenses` ผ่าน โดยไม่อนุญาต GPL และ AGPL
- [x] ตรวจ `avcodec_license()` ตอนรัน ต้องขึ้นว่า LGPL
- [x] `THIRD-PARTY-NOTICES` ครบทุก crate, DLL, พจนานุกรม และไอคอน
- [ ] crate ที่ไม่มีไฟล์สัญญาในแพ็กเกจ ถูกตรวจกับ repo ต้นทาง
- [x] ไม่มีไฟล์ใดจากตัวติดตั้งหรือ `src/bitmaps/` ของ Aegisub
