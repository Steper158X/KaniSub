# ข้อความสำหรับหน้าดาวน์โหลด

KaniSub ยังไม่ได้เซ็นชื่อดิจิทัล Windows จึงเตือนตอนเปิดครั้งแรก ใช้ข้อความข้างล่างได้เลย ห้ามแนะนำให้ปิด SmartScreen, Smart App Control หรือโปรแกรมป้องกันไวรัส

ข้อความบนปุ่มภาษาไทยของ Windows ยังไม่ได้เทียบกับเครื่องที่เป็นภาษาไทย ให้ดูของจริงก่อนเผยแพร่ ปุ่มภาษาอังกฤษใส่ไว้ในวงเล็บแล้ว

## ไทย

**Windows เตือนตอนเปิด KaniSub เพราะอะไร**

KaniSub ยังไม่มีลายเซ็นดิจิทัล และยังมีคนดาวน์โหลดไม่มาก Windows จึงไม่รู้จักและเตือนไว้ก่อน คำเตือนนี้ไม่ได้แปลว่าพบไวรัส

ดาวน์โหลดจากหน้านี้เท่านั้น แล้วทำตามนี้:

1. ถ้าเบราว์เซอร์บอกว่าไฟล์นี้มีคนดาวน์โหลดไม่มาก: เลือก **เก็บไว้ (Keep)** ใน Microsoft Edge อยู่ในเมนู **…** ข้างชื่อไฟล์ จากนั้นกด **แสดงเพิ่มเติม (Show more)** และ **เก็บไว้ (Keep anyway)**
2. ถ้าเปิดแล้วขึ้นหน้าต่างสีน้ำเงิน **Windows protected your PC**: กด **ข้อมูลเพิ่มเติม (More info)** ตรวจว่าชื่อไฟล์ตรงกับที่ดาวน์โหลด แล้วกด **Run anyway** ช่องผู้เผยแพร่จะเขียนว่า Unknown publisher
3. ถ้าใช้ zip ให้แตกไฟล์ออกมาก่อน คำเตือนเดียวกันขึ้นเมื่อเปิด `KaniSub.exe` ครั้งแรก

ตัวติดตั้งไม่ขอสิทธิ์ผู้ดูแล ถ้ามีหน้าต่างขอสิทธิ์ผู้ดูแล ให้กดไม่ แล้วดาวน์โหลดใหม่จากหน้านี้

**ถ้าไม่มีปุ่ม Run anyway**: เครื่องนั้นเปิด Smart App Control หรือมีผู้ดูแลกำหนดไว้ ซึ่งไม่ยอมให้เปิดโปรแกรมที่ไม่มีลายเซ็น ไม่ต้องปิดการป้องกัน ให้รอรุ่นที่มีลายเซ็น

**ตรวจว่าไฟล์ครบและไม่ถูกแก้** (ไม่บังคับ): เปิด PowerShell ในโฟลเดอร์ที่ดาวน์โหลด แล้วพิมพ์

```
Get-FileHash .\KaniSub-0.1.0-windows-x64-setup.exe
```

ค่าที่ได้ต้องตรงกับใน `KaniSub-0.1.0-windows-x64-SHA256SUMS.txt` ไม่สนตัวพิมพ์เล็กใหญ่ ถ้าไม่ตรง อย่าเปิดไฟล์นั้น

## English

**Why Windows warns about KaniSub**

KaniSub has no digital signature yet and few people have downloaded it, so Windows does not know it. The warning does not mean that a virus was found.

Download it only from this page, then:

1. If the browser says the file isn't commonly downloaded, choose **Keep**. In Microsoft Edge it is in the **…** menu beside the file, followed by **Show more** and **Keep anyway**.
2. If a blue window says **Windows protected your PC**, choose **More info**, check that the file name is the one you downloaded, and choose **Run anyway**. The publisher is shown as unknown.
3. With the zip, extract it first. The same warning comes when `KaniSub.exe` is opened for the first time.

The installer never asks for an administrator. If something does, choose No and download it from this page again.

**No "Run anyway"?** Smart App Control or the administrator of that computer allows no programs without a signature. Leave the protection on and wait for a signed version.

**To check the file** (optional), open PowerShell in the download folder:

```
Get-FileHash .\KaniSub-0.1.0-windows-x64-setup.exe
```

The value has to be the one in `KaniSub-0.1.0-windows-x64-SHA256SUMS.txt`; upper and lower case do not matter. If it is not, do not open the file.

## Linux ไทย

ใช้ได้กับ Ubuntu 24.04, Fedora 40, Debian 13 และรุ่นที่ใหม่กว่า บนเครื่อง x86-64 ลองจริงแล้วบน Ubuntu 24.04 และ Fedora 45

- **Ubuntu, Debian**: `sudo apt install ./kanisub_0.1.0_amd64.deb` ถอนด้วย `sudo apt remove kanisub`
- **Fedora**: `sudo dnf install ./kanisub-0.1.0-1.x86_64.rpm` ถอนด้วย `sudo dnf remove kanisub`
- **AppImage** ไม่ต้องติดตั้ง: `chmod +x KaniSub-0.1.0-x86_64.AppImage` แล้วเปิดไฟล์นั้น ต้องมี GTK 4.14 ขึ้นไปในเครื่อง ถ้าไม่มี โปรแกรมบอกคำสั่งติดตั้ง

ถ้าภาษาไทยเป็นกล่องสี่เหลี่ยม เครื่องนั้นไม่มีฟอนต์ไทย: `sudo apt install fonts-noto-core` หรือ `sudo dnf install google-noto-sans-thai-fonts`

การถอนไม่ลบการตั้งค่า คำที่เพิ่ม และสำเนากู้คืน ซึ่งอยู่ใน `~/.local/share/io.github.steper158x.KaniSub`

ตรวจว่าไฟล์ครบและไม่ถูกแก้ (ไม่บังคับ): `sha256sum --ignore-missing -c KaniSub-0.1.0-linux-x64-SHA256SUMS.txt`

## Linux English

For Ubuntu 24.04, Fedora 40, Debian 13 and later, on x86-64. Tried on Ubuntu 24.04 and Fedora 45.

- **Ubuntu, Debian**: `sudo apt install ./kanisub_0.1.0_amd64.deb`, and `sudo apt remove kanisub` to remove it
- **Fedora**: `sudo dnf install ./kanisub-0.1.0-1.x86_64.rpm`, and `sudo dnf remove kanisub` to remove it
- **AppImage**, without installing: `chmod +x KaniSub-0.1.0-x86_64.AppImage`, then open it. The system has to have GTK 4.14 or later; if it does not, KaniSub says how to install it.

If Thai shows as boxes, the system has no Thai font: `sudo apt install fonts-noto-core` or `sudo dnf install google-noto-sans-thai-fonts`.

Removing it keeps your settings, words and recovery copies, in `~/.local/share/io.github.steper158x.KaniSub`.

To check the file (optional): `sha256sum --ignore-missing -c KaniSub-0.1.0-linux-x64-SHA256SUMS.txt`
