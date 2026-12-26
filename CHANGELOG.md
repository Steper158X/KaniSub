# Changes

**English** · [ไทย](#ไทย)

## 0.1.0 (2026-12-26, test version)

The first version for others to try, on Windows 10 and 11 and on 64-bit Linux (Ubuntu 24.04, Debian 13, Fedora 40 and later).

**Subtitles**

- Opens and saves ASS, SSA, SRT and plain text, and says before saving what a format cannot keep
- Takes subtitles and fonts out of MKV files
- Recognizes older Thai files (Windows-874) and other charsets
- Styles manager, script properties, attachments and a fonts collector
- Find and replace, select lines by text, shift times, timing post-processor
- Spell checker for Thai and English that learns your words
- Marks lines wider than the picture and breaks them between words

**Sound and video**

- Waveform and spectrum, with timing on them by mouse and keyboard
- Video with the subtitles on the picture, frame by frame, with keyframes and timecodes from the video or a file
- Tools on the picture: position, rotate, scale, clip to a rectangle or a drawn shape
- Karaoke: split and time syllables, and copy the times to kanji

**Working**

- Translation view with the original beside the translation
- Recovery copies of unsaved work
- Light and dark theme, menus in Thai and English
- Familiar hotkeys, which can be changed or copied from Aegisub

**Ways to get it**

- Windows: an installer that asks for no administrator, or a portable zip
- Linux: AppImage, deb, rpm, Flatpak, or a portable archive
- The portable ones keep settings and recovery copies in their own folder
- Every file has a signature to [check it](docs/verify-downloads.md) with

**Not there yet**: Lua scripts and karaoke templates, changing the resolution of a script, MicroDVD, TTXT and EBU STL. The [README](README.md#what-it-does-not-do-yet) has the whole list.

---

## ไทย

### 0.1.0 (2026-12-26 รุ่นทดลอง)

รุ่นแรกที่เปิดให้ลอง ใช้กับ Windows 10 และ 11 และ Linux แบบ 64 บิต (Ubuntu 24.04, Debian 13, Fedora 40 หรือใหม่กว่า)

**ซับ**

- เปิดและบันทึก ASS, SSA, SRT และข้อความธรรมดา ถ้าแบบไหนเก็บอะไรไม่ได้ จะบอกก่อนบันทึก
- ดึงซับและฟอนต์ออกจากไฟล์ MKV
- เปิดไฟล์ไทยเก่า (Windows-874) และชุดอักขระอื่นได้
- ตัวจัดการสไตล์ คุณสมบัติสคริปต์ ไฟล์แนบ และรวบรวมฟอนต์
- ค้นหาและแทนที่ เลือกบรรทัดตามข้อความ เลื่อนเวลา และปรับเวลาอัตโนมัติ
- ตรวจคำสะกดไทยและอังกฤษ เพิ่มคำของตัวเองได้
- บอกบรรทัดที่ล้นภาพ และตัดให้พอดีโดยไม่ตัดกลางคำ

**เสียงและวิดีโอ**

- คลื่นเสียงและสเปกตรัม จับเวลาบนนั้นได้ทั้งเมาส์และแป้นพิมพ์
- วิดีโอพร้อมซับบนภาพ ไปทีละเฟรมได้ ใช้ keyframe และ timecode จากวิดีโอหรือจากไฟล์
- เครื่องมือบนภาพ: ตำแหน่ง หมุน ย่อขยาย ตัดขอบเป็นสี่เหลี่ยมหรือตามรูปที่วาด
- คาราโอเกะ: แยกพยางค์ จับเวลา และคัดลอกเวลาไปยังคันจิ

**การทำงาน**

- มุมมองแปล ต้นฉบับอยู่ข้างคำแปล
- สำเนากู้คืนของงานที่ยังไม่บันทึก
- ธีมสว่างและมืด เมนูภาษาไทยและอังกฤษ
- ปุ่มลัดที่คุ้นมือ เปลี่ยนเองหรือคัดลอกจาก Aegisub ได้

**ไฟล์ที่ให้โหลด**

- Windows: ตัวติดตั้งที่ไม่ขอสิทธิ์ผู้ดูแล หรือ zip แบบพกพา
- Linux: AppImage, deb, rpm, Flatpak หรือแบบพกพา
- แบบพกพาเก็บการตั้งค่าและสำเนากู้คืนไว้ในโฟลเดอร์ของตัวเอง
- ทุกไฟล์มีลายเซ็นไว้[ตรวจ](docs/verify-downloads.md#ไทย)

**ยังไม่มี**: สคริปต์ Lua และเทมเพลตคาราโอเกะ การเปลี่ยนความละเอียดของซับทั้งไฟล์ MicroDVD, TTXT และ EBU STL รายการทั้งหมดอยู่ใน [README](README.th.md#ยังทำอะไรไม่ได้)
