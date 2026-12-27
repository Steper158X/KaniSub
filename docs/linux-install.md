# Installing KaniSub on Linux

**English** · [ไทย](#ไทย)

For Ubuntu 24.04, Debian 13, Fedora 40 and later, on 64-bit PCs (x86-64). It was tried on Ubuntu 24.04 and Fedora 45. The files are on the [releases page](https://github.com/Steper158X/KaniSub/releases). Open a terminal in the folder you downloaded to.

| | Install | Remove |
|---|---|---|
| Ubuntu, Debian | `sudo apt install ./kanisub_0.2.0_amd64.deb` | `sudo apt remove kanisub` |
| Fedora | `sudo dnf install ./kanisub-0.2.0-1.x86_64.rpm` | `sudo dnf remove kanisub` |

**AppImage**, without installing: type `chmod +x KaniSub-0.2.0-x86_64.AppImage`, then open the file. The system needs GTK 4.14 or later. If it is missing, KaniSub says how to install it. To carry its settings along, make a folder beside it with its name and `.home` at the end (`KaniSub-0.2.0-x86_64.AppImage.home`): that folder is then the home folder for KaniSub.

**Portable**, without installing and with its settings beside it: `tar xf KaniSub-0.2.0-linux-x64-portable.tar.gz`, then open `KaniSub.sh` in the folder `KaniSub-0.2.0`. It needs GTK 4.14 too. To update, unpack the new version and copy the folder `data` from the old one into it.

## Flatpak

For any distribution with [Flatpak](https://flatpak.org/setup/). GTK need not be in the system: it comes with the GNOME runtime, which is fetched from Flathub the first time (about 2.5 GB on the disk, shared with other apps).

```
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./KaniSub-0.2.0-x86_64.flatpak
flatpak run io.github.steper158x.KaniSub
```

It is in the menu after you sign in again. To update, install the newer file the same way. To remove it: `flatpak uninstall --user io.github.steper158x.KaniSub`

It can read and write your home folder and the drives you plug in, because a script names its video and fonts by where they are. It has no access to the network. For a file in another place, allow that folder: `flatpak override --user --filesystem=/data io.github.steper158x.KaniSub`

## Good to know

**If Thai shows as boxes**, the system has no Thai font: `sudo apt install fonts-noto-core` or `sudo dnf install google-noto-sans-thai-fonts`.

Removing KaniSub keeps your settings, words and recovery copies. They are in `~/.local/share/io.github.steper158x.KaniSub`, for the Flatpak in `~/.var/app/io.github.steper158x.KaniSub`, and for the portable one in its folder `data`.

**To check that a file comes from here** (optional): [how to check a download](verify-downloads.md).

---

## ไทย

**ติดตั้ง KaniSub บน Linux**

ใช้ได้กับ Ubuntu 24.04, Debian 13, Fedora 40 และรุ่นที่ใหม่กว่า บนเครื่อง 64 บิต (x86-64) ลองจริงแล้วบน Ubuntu 24.04 และ Fedora 45 ไฟล์อยู่ที่[หน้าดาวน์โหลด](https://github.com/Steper158X/KaniSub/releases) โหลดแล้วเปิดเทอร์มินัลในโฟลเดอร์นั้น

| | ติดตั้ง | ถอน |
|---|---|---|
| Ubuntu, Debian | `sudo apt install ./kanisub_0.2.0_amd64.deb` | `sudo apt remove kanisub` |
| Fedora | `sudo dnf install ./kanisub-0.2.0-1.x86_64.rpm` | `sudo dnf remove kanisub` |

**AppImage** ไม่ต้องติดตั้ง: พิมพ์ `chmod +x KaniSub-0.2.0-x86_64.AppImage` แล้วเปิดไฟล์นั้น ในเครื่องต้องมี GTK 4.14 ขึ้นไป ถ้าไม่มี KaniSub จะบอกวิธีติดตั้ง ถ้าอยากพกการตั้งค่าไปด้วย สร้างโฟลเดอร์ไว้ข้างกัน ตั้งชื่อเหมือนไฟล์แล้วเติม `.home` ต่อท้าย (`KaniSub-0.2.0-x86_64.AppImage.home`) KaniSub จะใช้โฟลเดอร์นั้นเป็นโฟลเดอร์บ้าน

**แบบพกพา** ไม่ต้องติดตั้ง การตั้งค่าอยู่ข้างโปรแกรม: `tar xf KaniSub-0.2.0-linux-x64-portable.tar.gz` แล้วเปิด `KaniSub.sh` ในโฟลเดอร์ `KaniSub-0.2.0` ในเครื่องต้องมี GTK 4.14 เหมือนกัน เวลาอัปเดต แตกไฟล์รุ่นใหม่ แล้วคัดลอกโฟลเดอร์ `data` จากของเก่าไปใส่

**Flatpak** ใช้ได้ทุกระบบที่มี [Flatpak](https://flatpak.org/setup/) ไม่ต้องมี GTK ในเครื่อง เพราะมากับ GNOME runtime ซึ่งโหลดจาก Flathub ในครั้งแรก (ใช้ที่ราว 2.5 GB ใช้ร่วมกับโปรแกรมอื่นได้)

```
flatpak remote-add --user --if-not-exists flathub https://dl.flathub.org/repo/flathub.flatpakrepo
flatpak install --user ./KaniSub-0.2.0-x86_64.flatpak
flatpak run io.github.steper158x.KaniSub
```

ออกจากระบบแล้วเข้าใหม่ KaniSub จะอยู่ในเมนู เวลาอัปเดตให้ติดตั้งไฟล์ใหม่ด้วยวิธีเดิม ถ้าจะถอน: `flatpak uninstall --user io.github.steper158x.KaniSub`

แบบ Flatpak อ่านและเขียนได้ในโฟลเดอร์บ้านและไดรฟ์ที่เสียบเพิ่ม เพราะไฟล์ซับอ้างถึงวิดีโอและฟอนต์ตามที่อยู่ และไม่มีสิทธิ์ใช้เน็ต ถ้าไฟล์อยู่ที่อื่น ให้อนุญาตโฟลเดอร์นั้น: `flatpak override --user --filesystem=/data io.github.steper158x.KaniSub`

**ถ้าภาษาไทยเป็นกล่องสี่เหลี่ยม** เครื่องนั้นไม่มีฟอนต์ไทย: `sudo apt install fonts-noto-core` หรือ `sudo dnf install google-noto-sans-thai-fonts`

ถอนโปรแกรมแล้ว การตั้งค่า คำที่เพิ่ม และสำเนากู้คืนยังอยู่ใน `~/.local/share/io.github.steper158x.KaniSub` ถ้าเป็น Flatpak อยู่ใน `~/.var/app/io.github.steper158x.KaniSub` ถ้าเป็นแบบพกพาอยู่ในโฟลเดอร์ `data` ของมัน

**ตรวจว่าไฟล์มาจากที่นี่จริง** (ไม่บังคับ): [วิธีตรวจไฟล์ที่ดาวน์โหลด](verify-downloads.md#ไทย)
