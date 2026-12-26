# Helping with KaniSub

**English** · [ไทย](#ไทย)

Everybody is welcome, in English or Thai, and not only with code:

- **Tell us what is wrong** in an [issue](https://github.com/Steper158X/KaniSub/issues/new/choose): your version (Help > About KaniSub) and system, what you did, what you expected, and what happened. A small subtitle file that shows it helps most, if it is yours to share. Please attach no films or fonts. A security problem goes [another way](SECURITY.md).
- **Try it on your computer.** It has hardly been tried on Linux with a real screen, on screens above 100 %, or with other graphics and sound cards. That it works is worth an issue too.
- **Translate the interface.** A language is [one file](crates/kanisub-ui/locales/en.json); [languages.md](docs/languages.md) says how: copy it under the code of your language, such as `ja.json`, translate what stands after each `:`, and leave `%{…}` as it is.
- **Change the code**, as below.

## Changing the code

Good places to start are the issues marked [good first issue](https://github.com/Steper158X/KaniSub/labels/good%20first%20issue). [docs/architecture.md](docs/architecture.md) shows where things are and follows a small change from start to end. The plans are in [docs/roadmap.md](docs/roadmap.md).

A small fix needs no issue first. For anything larger, open one, so that nobody does the work twice or for nothing.

1. Build it as [docs/building.md](docs/building.md) says. Plan about half an hour for the first build and check, and 20 GB of disk; after that it is minutes.
2. Make one change in one pull request, with a test when it changes what the program does.
3. Run the check: `powershell -ExecutionPolicy Bypass -File tools\check.ps1`, or `tools/check.sh` on Linux. It runs by itself on every pull request too, on both systems, so what you cannot run yourself is still tried. For your first pull request we have to start it by hand.
4. Say in the pull request what changes for the user. If it changes how something looks, add a picture in the light and the dark theme.

Easy to miss:

- Every text of the interface is in both `en.json` and `th.json` in `crates/kanisub-ui/locales`. If you cannot write one of the two, say so and we do it.
- `crates/kanisub-core` knows no interface and no operating system.
- No library under the GPL, and LGPL only as a file of its own beside the program. The check refuses the rest; [docs/licensing.md](docs/licensing.md) says why.
- Say so when code, icons or pictures come from another project, and leave its notice at the head of a file you port.
- A choice that others will wonder about gets a short note in [docs/decisions](docs/decisions/README.md).

Code made with the help of AI tools is welcome if you understand it, have tried it, and answer for it.

The owner of the project decides what goes in, and may say no, also to good work that does not fit. We try to say why. What you send is under the [Apache License 2.0](LICENSE), like the rest.

---

## ไทย

ช่วยได้ทุกคน เขียนไทยหรืออังกฤษก็ได้ และไม่ต้องเขียนโค้ดก็ช่วยได้:

- **แจ้งปัญหา** ใน [issue](https://github.com/Steper158X/KaniSub/issues/new/choose): รุ่นของ KaniSub (ช่วยเหลือ > เกี่ยวกับ KaniSub) ระบบที่ใช้ ทำอะไร คิดว่าจะได้อะไร แล้วเกิดอะไรขึ้น ถ้ามีไฟล์ซับเล็ก ๆ ที่ยังเกิดปัญหาและแบ่งให้คนอื่นได้ จะช่วยได้มาก อย่าแนบหนังหรือฟอนต์ ส่วนช่องโหว่ให้แจ้ง[อีกทาง](SECURITY.md#ไทย)
- **ลองบนเครื่องของคุณ** เรายังแทบไม่ได้ลองบน Linux ที่ใช้จอจริง จอที่ขยายเกิน 100 % และการ์ดจอหรือการ์ดเสียงแบบอื่น ถ้าใช้ได้ดีก็เปิด issue บอกได้เหมือนกัน
- **แปลหน้าจอเป็นภาษาอื่น** ภาษาหนึ่งคือไฟล์เดียว วิธีทำอยู่ใน [docs/languages.md](docs/languages.md)
- **แก้โค้ด** ตามข้างล่าง

### แก้โค้ด

เริ่มจาก issue ที่ติดป้าย [good first issue](https://github.com/Steper158X/KaniSub/labels/good%20first%20issue) ได้ [docs/architecture.md](docs/architecture.md) (ภาษาอังกฤษ) บอกว่าอะไรอยู่ตรงไหน และพาแก้เรื่องเล็ก ๆ ตั้งแต่ต้นจนจบ แผนงานอยู่ใน [docs/roadmap.md](docs/roadmap.md)

เรื่องเล็กส่งมาได้เลย ไม่ต้องเปิด issue ก่อน เรื่องที่ใหญ่กว่านั้นเปิดคุยกันก่อน จะได้ไม่ทำซ้ำกันหรือเสียแรงเปล่า

1. build ตาม [docs/building.md](docs/building.md) ครั้งแรกทั้ง build และตรวจเผื่อเวลาไว้ราวครึ่งชั่วโมง กับที่ว่างในดิสก์ 20 GB ครั้งต่อไปใช้ไม่กี่นาที
2. หนึ่ง pull request ทำเรื่องเดียว ถ้าเปลี่ยนการทำงานของโปรแกรมให้มี test ด้วย
3. รัน `powershell -ExecutionPolicy Bypass -File tools\check.ps1` หรือ `tools/check.sh` บน Linux ให้ผ่าน ทุก pull request มีการตรวจชุดเดียวกันนี้ให้เองทั้งสองระบบ เครื่องคุณรันอันไหนไม่ได้ก็ยังได้ตรวจ ส่วน pull request แรกของคุณ เราต้องกดเริ่มให้
4. บอกว่าผู้ใช้จะเห็นอะไรเปลี่ยน ถ้าหน้าตาเปลี่ยน แนบภาพทั้งธีมสว่างและมืด

เรื่องที่พลาดกันง่าย:

- ข้อความในหน้าจอต้องมีทั้งใน `en.json` และ `th.json` ที่ `crates/kanisub-ui/locales` ถ้าเขียนได้ภาษาเดียว บอกไว้ เราเติมให้
- `crates/kanisub-core` ต้องไม่รู้จักหน้าจอและระบบปฏิบัติการ
- ห้ามใช้ไลบรารีที่เป็น GPL ส่วน LGPL ใช้ได้เมื่อเป็นไฟล์แยกข้างโปรแกรม เหตุผลอยู่ใน [docs/licensing.md](docs/licensing.md)
- ถ้านำโค้ด ไอคอน หรือภาพมาจากโครงการอื่น ต้องบอก และคงประกาศลิขสิทธิ์ไว้ที่หัวไฟล์
- เรื่องที่คนอื่นน่าจะสงสัยว่าทำไมเลือกแบบนี้ เขียนสั้น ๆ ไว้ใน [docs/decisions](docs/decisions/README.md)

ใช้ AI ช่วยเขียนโค้ดได้ ถ้าคุณเข้าใจโค้ดนั้น ลองแล้ว และรับผิดชอบมันได้

เจ้าของโครงการเป็นคนตัดสินว่าจะรับอะไร และอาจไม่รับ แม้เป็นงานที่ดีแต่ไม่เข้ากับโปรแกรม เราจะพยายามบอกเหตุผล งานที่ส่งมาใช้ [Apache License 2.0](LICENSE) เหมือนส่วนอื่น
