# Installing KaniSub on Linux

**English** · [ไทย](#ไทย)

For Ubuntu 24.04, Debian 13, Fedora 40 and later, on 64-bit PCs (x86-64). It was tried on Ubuntu 24.04 and Fedora 45. The files are on the [releases page](https://github.com/Steper158X/KaniSub/releases). Open a terminal in the folder you downloaded to.

| | Install | Remove |
|---|---|---|
| Ubuntu, Debian | `sudo apt install ./kanisub_0.1.0_amd64.deb` | `sudo apt remove kanisub` |
| Fedora | `sudo dnf install ./kanisub-0.1.0-1.x86_64.rpm` | `sudo dnf remove kanisub` |

**AppImage**, without installing: type `chmod +x KaniSub-0.1.0-x86_64.AppImage`, then open the file. The system needs GTK 4.14 or later. If it is missing, KaniSub says how to install it.

**If Thai shows as boxes**, the system has no Thai font: `sudo apt install fonts-noto-core` or `sudo dnf install google-noto-sans-thai-fonts`.

Removing KaniSub keeps your settings, words and recovery copies. They are in `~/.local/share/io.github.steper158x.KaniSub`.

**To check the file** (optional), with the sums in the same folder:

```
sha256sum --ignore-missing -c KaniSub-0.1.0-linux-x64-SHA256SUMS.txt
```

---

## ไทย

**ติดตั้ง KaniSub บน Linux**

ใช้ได้กับ Ubuntu 24.04, Debian 13, Fedora 40 และรุ่นที่ใหม่กว่า บนเครื่อง 64 บิต (x86-64) ลองจริงแล้วบน Ubuntu 24.04 และ Fedora 45 ไฟล์อยู่ที่[หน้าดาวน์โหลด](https://github.com/Steper158X/KaniSub/releases) โหลดแล้วเปิดเทอร์มินัลในโฟลเดอร์นั้น

| | ติดตั้ง | ถอน |
|---|---|---|
| Ubuntu, Debian | `sudo apt install ./kanisub_0.1.0_amd64.deb` | `sudo apt remove kanisub` |
| Fedora | `sudo dnf install ./kanisub-0.1.0-1.x86_64.rpm` | `sudo dnf remove kanisub` |

**AppImage** ไม่ต้องติดตั้ง: พิมพ์ `chmod +x KaniSub-0.1.0-x86_64.AppImage` แล้วเปิดไฟล์นั้น ในเครื่องต้องมี GTK 4.14 ขึ้นไป ถ้าไม่มี KaniSub จะบอกวิธีติดตั้ง

**ถ้าภาษาไทยเป็นกล่องสี่เหลี่ยม** เครื่องนั้นไม่มีฟอนต์ไทย: `sudo apt install fonts-noto-core` หรือ `sudo dnf install google-noto-sans-thai-fonts`

ถอนโปรแกรมแล้ว การตั้งค่า คำที่เพิ่ม และสำเนากู้คืนยังอยู่ใน `~/.local/share/io.github.steper158x.KaniSub`

**ตรวจว่าไฟล์ครบและไม่ถูกแก้** (ไม่บังคับ): วางไฟล์ผลรวมไว้ในโฟลเดอร์เดียวกัน แล้วพิมพ์

```
sha256sum --ignore-missing -c KaniSub-0.1.0-linux-x64-SHA256SUMS.txt
```
