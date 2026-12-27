# Changes

**English** · [ไทย](#ไทย)

## 0.2.0 (2026-12-27)

**Several files in one window**

- Each file opens in a tab with its own undo, video, sound and place. Ctrl+Tab goes to the next tab, Ctrl+W closes one, and tabs can be dragged into another order. A long name is cut so that the number of the episode stays in view.
- Open takes several files at once. A file you open in Explorer or a file manager goes to the KaniSub that is open (not in the Flatpak).
- A dot marks unsaved work. Closing the window names all unsaved files in one question, and File > Save All saves them.
- With one file the window looks as before. If you prefer a window for each file: Preferences > General > Another file opens.

**A glossary for the series you translate**

- It has names, places and terms with their translation, and for each character what they call themselves and others, and their endings, also by who they speak to.
- In the translation view the words of the line are underlined, a click or Alt+G puts the translation in, and the way the speaker talks is shown beside it.
- A “≠” in the list marks a line that does not follow the glossary. You can turn it off for that line or for the word.
- It is one file beside the subtitles, which the next episodes find by themselves. Nothing of it gets into the subtitles.
- Begin with Tools > Glossary (F6), or select a word and press Ctrl+Shift+G. It goes to and comes from Excel and Google Sheets as CSV.
- If you do not want one, turn it off in Preferences > Interface > Translating. No file is deleted.

**Check before handing over**

- Tools > Check Before Handing Over (Ctrl+F7) lists everything still wrong beside your lines: times that overlap, lines too fast to read, too short or wider than the picture, too many rows, lines not translated or not as in the glossary, and faults such as a style that does not exist.
- Click one to go there; once put right it leaves the list. F7 and Shift+F7 go through them while you type.
- Each kind can be switched off and its limit changed in the list. What you mark as fine stays so until that line changes.

**MCP: translations proposed by an AI app**

- Through MCP, an AI app such as Claude, Codex or Gemini CLI can read the subtitles you have open and propose translations. Each stands beside its line until you take it, change it or throw it away. Nothing changes in the subtitles by itself.
- It is off to begin with. Preferences > MCP has the switch. Choose your app there, and it shows what to copy and where it goes. Not in the Flatpak yet.
- **When you use it, the app gets the text of the subtitles and sends it to its AI service**, unless its AI runs on your computer. Leave MCP off for work you may not pass on.
- The app also gets the glossary entries its lines need, can propose new ones, and can ask for the list of what is still wrong.
- AI apps in a browser, such as the web pages of ChatGPT, Gemini and Claude, cannot connect.

**Hearing of new versions**

- KaniSub asks you once whether it may check for a new version every day, and sends nothing until you say yes. It then asks GitHub for the list of versions, and tells it nothing about you or your files. It downloads and installs nothing by itself. Not in the Flatpak.
- Help > Check for Updates… checks at once. The switch is in Preferences > General.

**Put right**

- The name of your user on this computer no longer gets into the subtitles you hand on. Where the path of the video has it, the file gets only the name of the video, and KaniSub remembers where it is. Aegisub then does not find that video by itself.
- When another program changed a file that is open here, saving keeps that version with the recovery copies and says so. Until now it was written over without a word.
- A recovery copy that cannot be opened is offered again the next time.
- The grid no longer colors the reading speed of comments, and underlines a line shown together with the active one only when the two are in each other's way.
- In a dialog, Enter does what the main button does also when the keyboard is on a list that is closed. Space and the arrow keys open the list.
- The installer can update and remove KaniSub while an AI app is connected to it.
- On Ubuntu 24.04, subtitles on the video are no longer blurred, a little too wide and cut off at the end.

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

### 0.2.0 (2026-12-27)

**เปิดหลายไฟล์ในหน้าต่างเดียว**

- แต่ละไฟล์เปิดเป็นแท็บ มีการเลิกทำ วิดีโอ เสียง และตำแหน่งที่ดูอยู่เป็นของตัวเอง กด Ctrl+Tab ไปแท็บถัดไป Ctrl+W ปิดแท็บ และลากแท็บเพื่อเรียงใหม่ได้ ชื่อที่ยาวจะย่อโดยยังเห็นเลขตอน
- เปิดทีละหลายไฟล์ได้ ไฟล์ที่เปิดจาก Explorer หรือตัวจัดการไฟล์จะไปอยู่ใน KaniSub ที่เปิดไว้แล้ว (ยกเว้นใน Flatpak)
- จุดบนแท็บบอกว่ายังไม่ได้บันทึก ตอนปิดหน้าต่างจะถามครั้งเดียวพร้อมชื่อทุกไฟล์ที่ยังไม่ได้บันทึก และ ไฟล์ > บันทึกทั้งหมด ใช้บันทึกทุกไฟล์
- ถ้าเปิดไฟล์เดียวหน้าตาจะเหมือนเดิม ถ้าอยากให้แต่ละไฟล์มีหน้าต่างของตัวเอง ตั้งได้ที่ การตั้งค่า > ทั่วไป > เมื่อเปิดไฟล์อื่น

**คลังศัพท์สำหรับซีรีส์ที่แปล**

- เก็บชื่อ สถานที่ และศัพท์พร้อมคำแปล และตัวละครแต่ละคนว่าเรียกตัวเองและคนอื่นว่าอะไร ลงท้ายอย่างไร พูดกับใครต่างไปอย่างไร
- ในมุมมองแปล คำที่อยู่ในคลังศัพท์จะมีเส้นใต้ คลิกหรือกด Alt+G เพื่อใส่คำแปล และเห็นวิธีพูดของตัวละครอยู่ข้าง ๆ
- บรรทัดที่แปลไม่ตรงกับคลังศัพท์จะมี “≠” ในตาราง ปิดได้เฉพาะบรรทัดหรือทั้งคำ
- เป็นไฟล์เดียวอยู่ข้างซับ ตอนถัดไปจะเจอเอง และไม่มีอะไรจากคลังศัพท์เข้าไปในไฟล์ซับ
- เริ่มได้ที่ เครื่องมือ > คลังศัพท์ (F6) หรือเลือกคำแล้วกด Ctrl+Shift+G นำเข้าและส่งออกเป็น CSV กับ Excel และ Google Sheets ได้
- ถ้าไม่อยากใช้ ปิดได้ที่ การตั้งค่า > หน้าตาโปรแกรม > การแปล ไม่มีไฟล์ไหนถูกลบ

**ตรวจงานก่อนส่ง**

- เครื่องมือ > ตรวจงานก่อนส่ง (Ctrl+F7) รวมทุกจุดที่ควรแก้ไว้ข้าง ๆ ตาราง ทั้งเวลาซ้อนกัน บรรทัดที่อ่านไม่ทัน ขึ้นสั้นเกินไป หรือล้นภาพ หลายแถวเกินไป ยังไม่ได้แปล ไม่ตรงกับคลังศัพท์ และบรรทัดที่ผิดปกติ เช่น ใช้สไตล์ที่ไม่มีอยู่
- คลิกแล้วไปที่บรรทัดนั้นทันที แก้แล้วก็หายไปจากรายการเอง ระหว่างพิมพ์กด F7 กับ Shift+F7 เพื่อไปจุดถัดไปหรือก่อนหน้า
- ปิดการตรวจแต่ละอย่างหรือปรับเกณฑ์ได้ในรายการเลย จุดที่บอกว่าไม่ต้องแก้จะไม่เตือนอีกจนกว่าบรรทัดนั้นจะเปลี่ยน

**MCP: คำแปลที่แอป AI เสนอ**

- แอป AI เช่น Claude, Codex หรือ Gemini CLI อ่านซับที่คุณเปิดอยู่แล้วเสนอคำแปลผ่าน MCP ได้ แต่ละคำแปลอยู่ข้างบรรทัดนั้นจนกว่าคุณจะรับ แก้ หรือทิ้ง ซับจะไม่เปลี่ยนเอง
- ตอนแรกปิดไว้ เปิดได้ที่ การตั้งค่า > MCP เลือกแอปที่ใช้ แล้วจะบอกว่าต้องคัดลอกอะไรไปใส่ที่ไหน ใน Flatpak ยังใช้ไม่ได้
- **เมื่อใช้ แอปจะได้ข้อความในซับและส่งไปยังบริการ AI ของแอปนั้น** ยกเว้น AI ที่ทำงานในเครื่องของคุณ ถ้าเป็นงานที่ห้ามส่งต่อ อย่าเปิด MCP
- แอปได้รายการในคลังศัพท์ที่บรรทัดนั้นต้องใช้ เสนอรายการใหม่ได้ และขอดูรายการจุดที่ควรแก้ได้ด้วย
- แอป AI ในเบราว์เซอร์ เช่นหน้าเว็บของ ChatGPT, Gemini และ Claude เชื่อมต่อไม่ได้

**บอกเมื่อมีรุ่นใหม่**

- KaniSub จะถามครั้งเดียวว่าให้ดูวันละครั้งไหมว่ามีรุ่นใหม่หรือยัง ถ้ายังไม่ตอบว่าได้ก็จะไม่ส่งอะไรออกไป สิ่งที่ทำคือถามรายการรุ่นจาก GitHub ไม่บอกอะไรเกี่ยวกับคุณหรือไฟล์ของคุณ และไม่ดาวน์โหลดหรือติดตั้งเอง ใน Flatpak ไม่มี
- ถ้าอยากดูทันที ไปที่ ช่วยเหลือ > ตรวจหารุ่นใหม่… ส่วนที่เปิดปิดอยู่ใน การตั้งค่า > ทั่วไป

**ที่แก้ไข**

- ชื่อผู้ใช้ของเครื่องคุณจะไม่ติดไปกับไฟล์ซับที่ส่งให้คนอื่นอีก ถ้าที่อยู่ของวิดีโอมีชื่อนั้นอยู่ ในไฟล์ซับจะมีแค่ชื่อวิดีโอ แล้ว KaniSub จำไว้เองว่าอยู่ที่ไหน ส่วน Aegisub จะหาวิดีโอนั้นเองไม่เจอ
- ถ้าโปรแกรมอื่นแก้ไฟล์ที่เปิดอยู่ ตอนบันทึกจะเก็บฉบับนั้นไว้กับสำเนากู้คืนและบอกให้รู้ เดิมจะเขียนทับไปเลยโดยไม่บอก
- สำเนากู้คืนที่เปิดไม่ได้จะมีให้เลือกอีกครั้งตอนเปิดโปรแกรมครั้งหน้า
- ตารางไม่ใส่สีความเร็วในการอ่านให้บรรทัดคอมเมนต์แล้ว และจะขีดเส้นใต้เวลาเฉพาะบรรทัดที่ซ้อนกับบรรทัดที่เลือกอยู่จริง
- ในหน้าต่างย่อย กด Enter จะได้ผลเหมือนปุ่มหลัก แม้กำลังอยู่ที่ช่องตัวเลือกที่ยังไม่เปิด เปิดรายการได้ด้วย Space หรือปุ่มลูกศร
- ตัวติดตั้งอัปเดตและถอน KaniSub ได้แม้มีแอป AI เชื่อมต่ออยู่
- บน Ubuntu 24.04 ซับบนวิดีโอไม่เบลอ ไม่กว้างเกินจริง และท้ายบรรทัดไม่ขาดแล้ว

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
