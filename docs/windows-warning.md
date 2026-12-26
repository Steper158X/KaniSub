# Why Windows warns about KaniSub

**English** · [ไทย](#ไทย)

Few people have downloaded KaniSub yet, and it has no signature of the kind Windows looks for (Authenticode), so Windows does not know it. The warning does not mean that a virus was found.

Download it only from the [releases page of KaniSub](https://github.com/Steper158X/KaniSub/releases), then:

1. If the browser says the file isn't commonly downloaded, choose **Keep**. In Microsoft Edge it is in the **…** menu beside the file, followed by **Show more** and **Keep anyway**.
2. If a blue window says **Windows protected your PC**, choose **More info**, check that the file name is the one you downloaded, and choose **Run anyway**. The publisher is shown as unknown.
3. With the portable zip, extract it first. The same warning comes when `KaniSub.exe` is opened for the first time.

The installer never asks for an administrator. If something does, choose No and download it from there again.

**No "Run anyway"?** Smart App Control or the administrator of that computer allows no programs without a signature. Leave the protection on and wait for a signed version.

**To check the file** (optional), open PowerShell in the download folder:

```
Get-FileHash .\KaniSub-0.1.0-windows-x64-setup.exe
```

The value has to be the one in `KaniSub-0.1.0-SHA256SUMS.txt`; upper and lower case do not matter. If it is not, do not open the file.

Each file also has an OpenPGP signature (`.sig`), which shows that it comes from this project. [How to check it](verify-downloads.md). Windows does not read that kind, so the warning comes either way.

---

## ไทย

**Windows เตือนตอนเปิด KaniSub เพราะอะไร**

ยังมีคนดาวน์โหลด KaniSub ไม่มาก และยังไม่มีลายเซ็นแบบที่ Windows ใช้ตรวจ (Authenticode) Windows จึงไม่รู้จักและเตือนไว้ก่อน คำเตือนนี้ไม่ได้แปลว่าพบไวรัส

ดาวน์โหลดจาก[หน้าดาวน์โหลดของ KaniSub](https://github.com/Steper158X/KaniSub/releases) เท่านั้น แล้วทำตามนี้:

1. ถ้าเบราว์เซอร์บอกว่าไฟล์นี้มีคนดาวน์โหลดไม่มาก: เลือก **เก็บไว้ (Keep)** ใน Microsoft Edge อยู่ในเมนู **…** ข้างชื่อไฟล์ จากนั้นกด **แสดงเพิ่มเติม (Show more)** และ **เก็บไว้ (Keep anyway)**
2. ถ้าเปิดแล้วขึ้นหน้าต่างสีน้ำเงิน **Windows protected your PC**: กด **ข้อมูลเพิ่มเติม (More info)** ตรวจว่าชื่อไฟล์ตรงกับที่ดาวน์โหลด แล้วกด **Run anyway** ช่องผู้เผยแพร่จะเขียนว่า Unknown publisher
3. ถ้าใช้ zip แบบพกพา ให้แตกไฟล์ออกมาก่อน คำเตือนเดียวกันขึ้นเมื่อเปิด `KaniSub.exe` ครั้งแรก

ตัวติดตั้งไม่ขอสิทธิ์ผู้ดูแล ถ้ามีหน้าต่างขอสิทธิ์ผู้ดูแล ให้กดไม่ แล้วดาวน์โหลดใหม่จากหน้านั้น

**ถ้าไม่มีปุ่ม Run anyway**: เครื่องนั้นเปิด Smart App Control หรือมีผู้ดูแลกำหนดไว้ ซึ่งไม่ยอมให้เปิดโปรแกรมที่ไม่มีลายเซ็น ไม่ต้องปิดการป้องกัน ให้รอรุ่นที่มีลายเซ็น

**ตรวจว่าไฟล์ครบและไม่ถูกแก้** (ไม่บังคับ): เปิด PowerShell ในโฟลเดอร์ที่ดาวน์โหลด แล้วพิมพ์

```
Get-FileHash .\KaniSub-0.1.0-windows-x64-setup.exe
```

ค่าที่ได้ต้องตรงกับใน `KaniSub-0.1.0-SHA256SUMS.txt` ไม่สนตัวพิมพ์เล็กใหญ่ ถ้าไม่ตรง อย่าเปิดไฟล์นั้น

ทุกไฟล์มีลายเซ็น OpenPGP (`.sig`) ด้วย ไว้ดูว่ามาจากโครงการนี้จริง [วิธีตรวจ](verify-downloads.md#ไทย) แต่ Windows ไม่อ่านลายเซ็นแบบนี้ จึงยังเตือนเหมือนเดิม
