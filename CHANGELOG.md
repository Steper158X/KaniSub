# Changes

**English** · [ไทย](#ไทย)

## 0.2.0 (not released yet)

- **Several files in one window, each in a tab.** Every tab keeps its own lines, undo, video, sound and place, and is as you left it when you come back. Open takes several files at once, and a file you open in Explorer or a file manager goes to the KaniSub that is open (not in the Flatpak). Ctrl+Tab goes to the next tab, Ctrl+W closes one, and tabs can be dragged into another order. A dot marks unsaved work; closing the window names all unsaved files in one question, and File > Save All saves them. With one file the window looks as before. To have a window for each file as until now: Preferences > General > Another file opens.
- **An AI program such as Claude can propose translations.** It reads the subtitles you have open, and each proposal stands beside its line in the translation view until you take it, change it or throw it away. Nothing changes in the subtitles by itself. It is off at first: Preferences > AI Programs has the switch, and what to enter in Claude Code or Claude Desktop. The text of the subtitles then goes to the AI service you use. Not in the Flatpak yet.
- **A glossary for the series you translate**: names, places and terms with their translation, and for each character what they call themselves and others, their endings and how that differs by who they speak to. In the translation view the words of the line are underlined, a click or Alt+G puts the translation in, and the way the speaker talks is shown beside it. A “≠” in the list marks a line that does not follow the glossary; turn it off for that line or for the word. The glossary is one file beside the subtitles that the next episodes find by themselves, and nothing of it gets into them. Begin with Tools > Glossary (F6), or select a word and press Ctrl+Shift+G. It goes to and comes from Excel and Google Sheets as CSV.
- **Check before handing over**: one list of everything still wrong in the subtitles, beside your lines. It finds times that overlap, lines too fast to read or shown too briefly, lines wider than the picture or with too many rows, lines not translated or not as in the glossary, and faulty lines such as a style that does not exist. Click one to go there; once put right it leaves the list. F7 and Shift+F7 go through them while you type. Each kind can be switched off and its limit changed in the list. What is fine as it is can be marked so, and stays marked until that line changes; none of this is written into the subtitles. When nothing is found, the list also names what it could not check. Open it with Tools > Check Before Handing Over (Ctrl+F7). An AI program can ask for the same list.
- The button at the end of the tabs shows an arrow also while a proposal waits in one of them.
- The grid no longer colors the reading speed of comments, and underlines a line shown together with the active one only when the two are in each other's way.
- An AI program gets the glossary entries that its lines need, is told which of its translations do not follow them, and can propose new entries for you to take.
- Whoever does not want a glossary turns it off in Preferences > Interface > Translating. Nothing of it is shown then, no file is read, and an AI program hears nothing of it. No file is deleted, and all is there again when it is turned on.
- The installer can update and remove KaniSub while an AI program is connected to it.
- In a dialog, Enter does what the main button does also when the keyboard is on a list that is closed. Space and the arrow keys open the list.
- **KaniSub can tell you when there is a new version.** It asks you once whether it may check every day, and sends nothing until you say yes. It only asks GitHub for the list of versions, and downloads and installs nothing by itself. Help > Check for Updates… checks at once, and the switch is in Preferences > General. Not in the Flatpak.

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

### 0.2.0 (ยังไม่ออก)

- **เปิดหลายไฟล์ในหน้าต่างเดียว ไฟล์ละแท็บ** แต่ละแท็บมีบรรทัด การเลิกทำ วิดีโอ เสียง และตำแหน่งที่ดูอยู่เป็นของตัวเอง กลับมาเมื่อไรก็เหมือนตอนที่ออกไป เปิดทีละหลายไฟล์ได้ และไฟล์ที่เปิดจาก Explorer หรือตัวจัดการไฟล์จะไปอยู่ใน KaniSub ที่เปิดไว้แล้ว (ยกเว้นใน Flatpak) กด Ctrl+Tab ไปแท็บถัดไป Ctrl+W ปิดแท็บ และลากแท็บเพื่อเรียงใหม่ได้ จุดบนแท็บบอกว่ายังไม่ได้บันทึก ตอนปิดหน้าต่างจะถามครั้งเดียวพร้อมชื่อทุกไฟล์ที่ยังไม่ได้บันทึก และ ไฟล์ > บันทึกทั้งหมด ใช้บันทึกทุกไฟล์ ถ้าเปิดไฟล์เดียวหน้าตาจะเหมือนเดิม ถ้าอยากให้แต่ละไฟล์มีหน้าต่างของตัวเองแบบเดิม ตั้งได้ที่ การตั้งค่า > ทั่วไป > เมื่อเปิดไฟล์อื่น
- **ให้โปรแกรม AI เช่น Claude เสนอคำแปลได้** โปรแกรมจะอ่านซับที่เปิดอยู่ แล้วคำแปลที่เสนอจะขึ้นข้างบรรทัดนั้นในมุมมองแปล จนกว่าคุณจะรับ แก้ หรือทิ้ง ซับจะไม่เปลี่ยนเอง ตอนแรกปิดไว้ เปิดได้ที่ การตั้งค่า > โปรแกรม AI ซึ่งมีข้อความให้คัดลอกไปใส่ใน Claude Code หรือ Claude Desktop เมื่อเปิดแล้ว ข้อความในซับจะถูกส่งไปยังบริการ AI ที่คุณใช้ ใน Flatpak ยังใช้ไม่ได้
- **คลังศัพท์สำหรับซีรีส์ที่แปล** เก็บชื่อ สถานที่ และศัพท์พร้อมคำแปล และตัวละครแต่ละคนว่าเรียกตัวเองและคนอื่นว่าอะไร ลงท้ายอย่างไร พูดกับใครต่างไปอย่างไร ในมุมมองแปล คำที่อยู่ในคลังศัพท์จะมีเส้นใต้ คลิกหรือกด Alt+G เพื่อใส่คำแปล และเห็นวิธีพูดของตัวละครอยู่ข้าง ๆ บรรทัดที่แปลไม่ตรงกับคลังศัพท์จะมี “≠” ในตาราง ปิดได้เฉพาะบรรทัดหรือทั้งคำ คลังศัพท์เป็นไฟล์เดียวอยู่ข้างซับ ตอนถัดไปจะเจอเอง และไม่มีอะไรจากคลังศัพท์เข้าไปในไฟล์ซับ เริ่มได้ที่ เครื่องมือ > คลังศัพท์ (F6) หรือเลือกคำแล้วกด Ctrl+Shift+G นำเข้าและส่งออกเป็น CSV กับ Excel และ Google Sheets ได้
- **ตรวจงานก่อนส่ง** รวมทุกจุดที่ควรแก้ในซับไว้ในรายการเดียวข้าง ๆ ตาราง ทั้งเวลาซ้อนกัน บรรทัดที่อ่านไม่ทันหรือขึ้นสั้นเกินไป ล้นภาพหรือหลายแถวเกินไป ยังไม่ได้แปล ไม่ตรงกับคลังศัพท์ และบรรทัดที่ผิดปกติ เช่น ใช้สไตล์ที่ไม่มีอยู่ คลิกแล้วไปที่บรรทัดนั้นทันที แก้แล้วก็หายไปจากรายการเอง ระหว่างพิมพ์กด F7 กับ Shift+F7 เพื่อไปจุดถัดไปหรือก่อนหน้า ปิดการตรวจแต่ละอย่างหรือปรับเกณฑ์ได้ในรายการเลย จุดไหนตั้งใจให้เป็นแบบนั้น บอกได้ว่าไม่ต้องแก้ แล้วจะไม่เตือนอีกจนกว่าบรรทัดนั้นจะเปลี่ยน ไม่มีอะไรจากการตรวจเข้าไปในไฟล์ซับ และถ้าไม่พบอะไรเลย ก็จะบอกด้วยว่ามีอะไรที่ตรวจไม่ได้ เปิดที่ เครื่องมือ > ตรวจงานก่อนส่ง (Ctrl+F7) โปรแกรม AI ก็ขอดูรายการเดียวกันนี้ได้
- ปุ่มท้ายแถวแท็บมีลูกศรให้เห็นเสมอ แม้ตอนที่มีคำแปลเสนอรออยู่ในแท็บอื่น
- ตารางไม่ใส่สีความเร็วในการอ่านให้บรรทัดคอมเมนต์แล้ว และจะขีดเส้นใต้เวลาเฉพาะบรรทัดที่ซ้อนกับบรรทัดที่เลือกอยู่จริง
- โปรแกรม AI ได้รายการในคลังศัพท์ที่บรรทัดนั้นต้องใช้ รู้ว่าคำแปลไหนไม่ตรง และเสนอรายการใหม่ให้คุณเลือกรับได้
- ไม่อยากใช้คลังศัพท์ก็ปิดได้ที่ การตั้งค่า > หน้าตาโปรแกรม > การแปล ปิดแล้วจะไม่มีอะไรของคลังศัพท์ให้เห็น ไม่มีการอ่านไฟล์ และโปรแกรม AI ก็ไม่รู้เรื่องคลังศัพท์ ไม่มีไฟล์ไหนถูกลบ เปิดใหม่เมื่อไรก็กลับมาครบ
- ตัวติดตั้งอัปเดตและถอน KaniSub ได้แม้มีโปรแกรม AI เชื่อมต่ออยู่
- ในหน้าต่างย่อย กด Enter จะได้ผลเหมือนปุ่มหลัก แม้กำลังอยู่ที่ช่องตัวเลือกที่ยังไม่เปิด เปิดรายการได้ด้วย Space หรือปุ่มลูกศร
- **KaniSub บอกได้เมื่อมีรุ่นใหม่** โปรแกรมจะถามครั้งเดียวว่าให้ดูวันละครั้งไหม ถ้ายังไม่ตอบว่าได้ก็จะไม่ส่งอะไรออกไป สิ่งที่ทำคือถามรายการรุ่นจาก GitHub เท่านั้น ไม่ดาวน์โหลดหรือติดตั้งเอง ถ้าอยากดูทันที ไปที่ ช่วยเหลือ > ตรวจหารุ่นใหม่… ส่วนที่เปิดปิดอยู่ใน การตั้งค่า > ทั่วไป ใน Flatpak ไม่มี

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
