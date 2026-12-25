# หน้าตั้งค่า

- **เลือก**: หน้าต่างย่อยเดียวในหน้าต่างหลัก (`Alt+O`) มีหน้าเรียงตาม Aegisub อยู่ซ้าย ช่องค้นหาอยู่บน ทุกข้อมาจากตารางเดียวใน `crates/kanisub-ui/src/preferences.rs` หน้าจอ การค้นหา การคืนค่า และการทดสอบใช้ตารางนี้ เพิ่มข้อใหม่คือเพิ่มหนึ่งแถว
- **มีผลเมื่อไร**: ทันทีทุกข้อ ยกเว้น “เปิดเสียงมาพร้อมวิดีโอ” ซึ่งหน้าจอบอกว่ามีผลกับวิดีโอที่เปิดครั้งต่อไป ไม่มีปุ่ม Apply
- **คืนค่า**: ปุ่มย้อนกลับอยู่ข้างข้อที่ถูกเปลี่ยน ปุ่มล่างซ้ายคืนค่าทุกข้อหลังถามหนึ่งครั้ง ปุ่มลัดคืนค่าในหน้าของมันเอง ขนาดแผงและคอลัมน์ที่ซ่อนไม่ใช่การตั้งค่า จึงไม่ถูกคืน
- **ค้นหา**: หาชื่อข้อ ชื่อหัวข้อ ชื่อหน้า และคำอธิบายในทุกภาษาที่มีพร้อมกัน พิมพ์ไทยขณะหน้าจอเป็นอังกฤษก็พบ
- **ไฟล์เสีย**: ค่าที่อ่านไม่ได้หรือเกินขอบเขตใช้ค่าเริ่มต้น เก็บของเดิมทั้งหมดไว้ใน `settings-old.json` ข้างไฟล์ตั้งค่า แล้วบอกในแถบสถานะ ไฟล์จาก KaniSub ที่ใหม่กว่าทำแบบเดียวกัน แต่ค่าที่อ่านได้ยังใช้ต่อ ถ้าทั้งไฟล์ไม่ใช่ JSON nsh ย้ายไปเป็น `storage.json.corrupt` แล้วเริ่มใหม่ ในเบราว์เซอร์ของเดิมเก็บเป็นค่าชื่อ `settings_old`
- **สี**: มีธีมสว่างขาว ธีมมืดเทากลาง และตามระบบ เพิ่มชุดสีของสเปกตรัมกับคลื่นเสียง (เขียวหรือฟ้า ตาม Green และ Icy Blue ของ Aegisub) และสวิตช์สีแท็ก การแก้สีทีละค่ายังรอตาม [colour-settings.md](colour-settings.md)
- **เหตุผล**: ผู้ที่ย้ายมาหาข้อเดิมเจอในหน้าเดิม และข้อที่ไม่มีผลไม่ควรอยู่บนหน้าจอ
- **ไม่เลือก**: ลอกทุกข้อของ Aegisub มาแสดงแล้วปิดไว้; ปุ่ม OK/Cancel/Apply เพราะเห็นผลทันทีดีกว่าและย้อนกลับได้ทีละข้อ
- **หน้าต่างเล็ก**: หน้าต่างย่อยไม่กว้างเกินหน้าต่างหลัก และเลื่อนได้เมื่อเตี้ย ใช้ได้ที่ 1280×720 เมื่อ Windows ขยาย 200 % ลองกับข้อความที่ยาวขึ้น 40 % แล้วไม่มีป้ายใดถูกตัด
- **เปลี่ยนทีหลัง**: เพิ่มแถวในตาราง ถ้าความหมายของค่าเดิมเปลี่ยนให้เพิ่ม `VERSION` ใน `settings.rs`

## ทุกข้อของ Aegisub

อ่านจาก `src/preferences.cpp` ที่ commit `b8896988`

| หน้า | ข้อ | ผล | เหตุผล |
|---|---|---|---|
| General | Show main toolbar | มี | |
| General | Save UI state in subtitles files | ไม่มี | KaniSub จำมุมมองของแต่ละไฟล์ไว้เอง ไม่เขียนลงสคริปต์ |
| General | Toolbar icon size | ภายหลัง | แถบเครื่องมือมีขนาดเดียว ขยายตามการแสดงผลของ Windows |
| General | Automatically load linked files | มี | ถาม เปิด หรือไม่เปิด |
| General | Undo levels | ไม่มี | จำกัดด้วยหน่วยความจำ 256 MB แทนจำนวนขั้น |
| General | Files (recently used) | มี | |
| General | Find/Replace (recently used) | มี | ใช้กับช่องค้นหา แทนที่ และเลือกบรรทัด |
| Default styles | คลัง style ต่อรูปแบบไฟล์ | ภายหลัง | คลังมีแล้ว ([styles.md](styles.md)) เหลือการเลือกคลังต่อรูปแบบ |
| Audio | Default mouse wheel to zoom | มี | |
| Audio | Lock scroll on cursor | ภายหลัง | จอเสียงยังไม่เลื่อนตามขณะเล่น |
| Audio | Snap markers by default | มี | |
| Audio | Auto-focus on mouse over | มี | |
| Audio | Play audio when stepping in video | ภายหลัง | ยังไม่เล่นเสียงทีละเฟรม |
| Audio | Left-click-drag moves end marker | ไม่มี | ทำแบบค่าเริ่มต้นของ Aegisub เสมอ |
| Audio | Default timing length, lead-in, lead-out | มี | |
| Audio | Marker drag-start sensitivity | ไม่มี | เส้นตามเมาส์ทันที ไม่มีระยะหน่วง |
| Audio | Line boundary thickness | ไม่มี | เส้นขยายตามการแสดงผลแล้ว |
| Audio | Maximum snap distance | มี | เป็นระยะจับเส้นด้วย |
| Audio | Show inactive lines | มี | |
| Audio | Include commented inactive lines | ภายหลัง | ยังไม่แสดงบรรทัด comment |
| Audio | Show keyframes in dialogue/karaoke mode | มี | ข้อเดียว karaoke พักไว้ |
| Audio | Show cursor time, video position, seconds boundaries | ไม่มี | แสดงเสมอ ไม่บังเสียง |
| Audio | Waveform style | ภายหลัง | มีแบบเดียว |
| Audio | Audio label font | ไม่มี | ไม่มีป้ายบนเสียง |
| Video | Show keyframes in slider | มี | |
| Video | Only show visual tools when mouse is over video | มี | |
| Video | Seek video to line start on selection change | มี | |
| Video | Automatically open audio when opening video | มี | |
| Video | Mouse wheel / Ctrl scroll action, reverse zoom | ไม่มี | ล้อซูมที่ภาพ เลื่อนเฟรมที่แถบเลื่อน |
| Video | Default zoom | ไม่มี | ภาพพอดีกับแผงและจำขนาดแผง |
| Video | Fast jump step | มี | |
| Video | Screenshot save path | ภายหลัง | ยังไม่มีการบันทึกภาพ |
| Video | Script/Layout resolution, match video resolution, matrix | ภายหลัง | ตั้งต่อไฟล์ใน[คุณสมบัติสคริปต์](script-properties.md) และเอาจากวิดีโอได้เมื่อกด ยังไม่ถามเองเมื่อไม่ตรงกับวิดีโอ |
| Interface | Enable call tips | ภายหลัง | ยังไม่มีคำใบ้ของแท็ก |
| Interface | Overwrite in time boxes | ไม่มี | พิมพ์ทับเสมอ ตามค่าเริ่มต้น |
| Interface | Shift+Enter adds \n | มี | |
| Interface | Enable syntax highlighting | มี | อยู่ในหน้าสี |
| Interface | Dictionaries path | ภายหลัง | มากับพจนานุกรมภาษาอื่น ไทยและอังกฤษอยู่ในโปรแกรมแล้ว |
| Interface | ฟอนต์ช่องแก้ไข | มี | ฟอนต์และขนาด |
| Interface | Maximum characters per line, CPS warning/error | มี | |
| Interface | Ignore whitespace, ignore punctuation | มี | ถามกลับด้านว่า “นับ” |
| Interface | Focus grid on click | มี | |
| Interface | Highlight visible subtitles | มี | |
| Interface | Hide overrides symbol | ไม่มี | ใช้ ◦ เสมอ เลือกแสดงหรือซ่อนแท็กได้ |
| Interface | ฟอนต์ตาราง | มี | ฟอนต์และขนาด |
| Interface | Skip over whitespace (translation) | ไม่มี | ข้ามเสมอ |
| Interface | Visual tools size, colours | มี | สี่สีและความทึบ อยู่ในหน้าสี ขนาดขยายตามการแสดงผลของ Windows |
| Colors | สีทีละค่า 40 ค่า | ภายหลัง | [colour-settings.md](colour-settings.md) |
| Colors | Spectrum/Waveform colour scheme | มี | สองชุดที่วาดได้ตอนนี้ |
| Hotkeys | รายการปุ่ม | มี | [hotkeys.md](hotkeys.md) |
| Backup | Automatic save, automatic backup, โฟลเดอร์ | ไม่มี | ทำเสมอตาม [recovery.md](recovery.md) ปิดแล้วเสี่ยงงานหาย |
| Backup | Save after every change | ภายหลัง | ข้อ 35 ใน features.md |
| Automation | ทั้งหน้า | ภายหลัง | มากับ Lua |
| Advanced | ทั้งสามหน้า (provider, cache, ไดรเวอร์) | ไม่มี | KaniSub เลือกตัวถอดรหัส ขนาด cache และเสียงเอง |

ข้อที่ Aegisub ไม่มี: ภาษา (ใน Aegisub เป็นคำสั่งแยก) ธีม การแสดงแท็กในตาราง ยืนยันแล้วไปบรรทัดถัดไป แสดงต้นฉบับ ภาพและเสียงระหว่างแปล ปุ่มเล่นจากทุกโปรแกรม และตารางละเอียดสำหรับโปรแกรมอ่านหน้าจอ
