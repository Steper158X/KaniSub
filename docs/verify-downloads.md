# Checking a download

**English** · [ไทย](#ไทย)

You do not have to do this to use KaniSub. It shows that a file is complete and comes from this project. All files are on the [releases page](https://github.com/Steper158X/KaniSub/releases).

## Is it complete?

Put `KaniSub-0.2.0-SHA256SUMS.txt` in the same folder as the download.

- **Linux**: `sha256sum --ignore-missing -c KaniSub-0.2.0-SHA256SUMS.txt` has to say `OK`
- **Windows**, in PowerShell: `Get-FileHash .\KaniSub-0.2.0-windows-x64-setup.exe` has to give the value that is in the text file

## Does it come from this project?

Every file has a signature of the same name with `.sig` at the end. Checking it needs GnuPG: most Linux systems have it, and for Windows there is [Gpg4win](https://www.gpg4win.org).

1. Download the file, its `.sig`, and [the public key](kanisub-release-key.asc) (the button **Download raw file**).
2. Import the key, once: `gpg --import kanisub-release-key.asc`
3. Check the file:

```
gpg --verify KaniSub-0.2.0-windows-x64-setup.exe.sig KaniSub-0.2.0-windows-x64-setup.exe
```

It has to say **Good signature from "KaniSub releases"** and show this fingerprint:

```
06D3 CD1F D809 9A06 3F60  7F95 01ED 079B FE28 641A
```

The warning that the key is not certified is normal: it only says that you have not told GnuPG that you trust this key. If it says **BAD signature** or shows another fingerprint, do not open the file.

**Windows still warns** when you open KaniSub. This signature is for people to check. Windows looks for another kind, which KaniSub does not have yet ([about the warning](windows-warning.md)).

---

## ไทย

**ตรวจไฟล์ที่ดาวน์โหลด**

ไม่ต้องทำก็ใช้ KaniSub ได้ การตรวจนี้บอกว่าไฟล์ครบและมาจากโครงการนี้จริง ทุกไฟล์อยู่ที่[หน้าดาวน์โหลด](https://github.com/Steper158X/KaniSub/releases)

### ไฟล์ครบหรือไม่

วาง `KaniSub-0.2.0-SHA256SUMS.txt` ไว้ในโฟลเดอร์เดียวกับไฟล์ที่โหลดมา

- **Linux**: `sha256sum --ignore-missing -c KaniSub-0.2.0-SHA256SUMS.txt` ต้องขึ้นว่า `OK`
- **Windows** ใน PowerShell: `Get-FileHash .\KaniSub-0.2.0-windows-x64-setup.exe` ต้องได้ค่าเดียวกับในไฟล์ข้อความ

### มาจากโครงการนี้จริงหรือไม่

ทุกไฟล์มีลายเซ็นชื่อเดียวกันที่ลงท้ายด้วย `.sig` ตรวจด้วย GnuPG ซึ่ง Linux ส่วนใหญ่มีอยู่แล้ว ส่วน Windows ใช้ [Gpg4win](https://www.gpg4win.org)

1. โหลดไฟล์ที่จะตรวจ ไฟล์ `.sig` ของมัน และ[กุญแจสาธารณะ](kanisub-release-key.asc) (ปุ่ม **Download raw file**)
2. นำเข้ากุญแจ ทำครั้งเดียว: `gpg --import kanisub-release-key.asc`
3. ตรวจไฟล์:

```
gpg --verify KaniSub-0.2.0-windows-x64-setup.exe.sig KaniSub-0.2.0-windows-x64-setup.exe
```

ต้องขึ้นว่า **Good signature from "KaniSub releases"** และแสดงลายนิ้วมือของกุญแจตรงกับนี้:

```
06D3 CD1F D809 9A06 3F60  7F95 01ED 079B FE28 641A
```

คำเตือนว่ากุญแจยังไม่ได้รับรอง (not certified) เป็นเรื่องปกติ แปลว่าคุณยังไม่ได้บอก GnuPG ว่าเชื่อกุญแจนี้ ถ้าขึ้นว่า **BAD signature** หรือลายนิ้วมือไม่ตรง อย่าเปิดไฟล์นั้น

**Windows ยังเตือนเหมือนเดิม** ตอนเปิด KaniSub ลายเซ็นนี้ไว้ให้คนตรวจ ส่วน Windows ใช้อีกแบบ ซึ่ง KaniSub ยังไม่มี ([เรื่องคำเตือน](windows-warning.md#ไทย))
