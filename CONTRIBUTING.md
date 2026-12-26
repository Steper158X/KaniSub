# Helping with KaniSub

**English** · [ไทย](#ไทย)

## Something is wrong

Open an [issue](https://github.com/Steper158X/KaniSub/issues/new/choose), in English or Thai. What helps most:

- the version (Help > About KaniSub) and your system
- what you did, what you expected, and what happened
- the smallest subtitle file that shows it, if it is yours to share

Please do not attach films, episodes or fonts you may not give away. A few seconds of video you made yourself, or the details from Video > Video Details, are usually enough. A security problem goes [another way](SECURITY.md).

## You want to change something

For more than a small fix, open an issue first, so that nobody does the work twice.

1. Build it as [docs/building.md](docs/building.md) says.
2. Make one change in one pull request, with a test when it changes what the program does.
3. Run the check. The same has to pass before anything is taken:

   ```
   powershell -ExecutionPolicy Bypass -File tools\check.ps1
   ```

   On Linux: `tools/check.sh`.
4. Say in the pull request what changes for the user. If it changes how something looks, add a picture in the light and the dark theme.

Some rules that are easy to miss:

- Every text of the interface is in both `crates/kanisub-ui/locales/en.json` and `th.json`. If you cannot write one of the two, say so and we do it.
- `crates/kanisub-core` knows no interface and no operating system.
- No library under the GPL. LGPL only as a file of its own beside the program. [docs/licensing.md](docs/licensing.md) says why; the check refuses the rest.
- Do not copy code, icons or pictures from another project without saying so in the pull request.
- A choice that others will wonder about gets a short note in [docs/decisions](docs/decisions). English is fine.

What you send is under the [Apache License 2.0](LICENSE), like the rest.

---

## ไทย

### เจอปัญหา

เปิด [issue](https://github.com/Steper158X/KaniSub/issues/new/choose) เขียนเป็นไทยหรืออังกฤษก็ได้ สิ่งที่ช่วยได้มาก:

- รุ่นของ KaniSub (ช่วยเหลือ > เกี่ยวกับ KaniSub) และระบบที่ใช้
- ทำอะไร คิดว่าจะได้อะไร แล้วเกิดอะไรขึ้น
- ไฟล์ซับที่เล็กที่สุดที่ยังเกิดปัญหา ถ้าเป็นไฟล์ที่คุณแบ่งให้คนอื่นได้

อย่าแนบหนัง ซีรีส์ หรือฟอนต์ที่ไม่มีสิทธิ์แจก วิดีโอไม่กี่วินาทีที่ถ่ายเอง หรือข้อมูลจาก วิดีโอ > รายละเอียดวิดีโอ มักพอแล้ว ส่วนช่องโหว่ให้แจ้ง[อีกทาง](SECURITY.md#ไทย)

### อยากแก้หรือเพิ่มอะไร

ถ้าไม่ใช่เรื่องเล็ก เปิด issue คุยกันก่อน จะได้ไม่ทำซ้ำกัน

1. build ตาม [docs/building.md](docs/building.md)
2. หนึ่ง pull request ทำเรื่องเดียว ถ้าเปลี่ยนการทำงานของโปรแกรมให้มี test ด้วย
3. รัน `powershell -ExecutionPolicy Bypass -File tools\check.ps1` ให้ผ่าน บน Linux ใช้ `tools/check.sh`
4. บอกว่าผู้ใช้จะเห็นอะไรเปลี่ยน ถ้าหน้าตาเปลี่ยน แนบภาพทั้งธีมสว่างและมืด

เรื่องที่พลาดกันง่าย:

- ข้อความในหน้าจอต้องมีทั้งใน `en.json` และ `th.json` ที่ `crates/kanisub-ui/locales` ถ้าเขียนได้ภาษาเดียว บอกไว้ เราเติมให้
- ห้ามใช้ไลบรารีที่เป็น GPL ส่วน LGPL ใช้ได้เมื่อเป็นไฟล์แยกข้างโปรแกรม เหตุผลอยู่ใน [docs/licensing.md](docs/licensing.md)
- ถ้านำโค้ด ไอคอน หรือภาพมาจากโครงการอื่น ต้องบอกใน pull request
- เรื่องที่คนอื่นน่าจะสงสัยว่าทำไมเลือกแบบนี้ เขียนสั้น ๆ ไว้ใน [docs/decisions](docs/decisions)

งานที่ส่งมาใช้ [Apache License 2.0](LICENSE) เหมือนส่วนอื่น
