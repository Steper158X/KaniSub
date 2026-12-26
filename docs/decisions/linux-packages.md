# แพ็กเกจสำหรับ Linux

- **คำสั่งเดียว**: `tools/linux/release.sh` จาก checkout ที่ commit ครบ ได้ใน `dist/release`: `kanisub_<รุ่น>_amd64.deb`, `kanisub-<รุ่น>-1.x86_64.rpm`, `KaniSub-<รุ่น>-x86_64.AppImage` และ `KaniSub-<รุ่น>-linux-x64-SHA256SUMS.txt` เลขรุ่นมาจาก `Cargo.toml` ที่เดียว ไม่มีอะไรถูกเผยแพร่หรือติดตั้ง
- **ไฟล์ชุดเดียว**: ทั้งสามแบบทำจากโฟลเดอร์เดียวกัน โปรแกรมอยู่ใน `/usr/lib/kanisub` มี `ffmpeg`, `libass` และ `licences` ข้างกันเหมือนบน Windows ส่วน `/usr/bin/kanisub` เป็นลิงก์
- **ทำบน Ubuntu 24.04** เพราะโปรแกรมต้องการ glibc อย่างน้อยเท่าเครื่องที่ build ใช้ได้กับ Ubuntu 24.04, Fedora 40 และใหม่กว่า ซึ่งเป็นรุ่นแรกที่มี GTK 4.14 ตามที่ nsh ต้องการด้วย
- **ไม่ใช้** `nsh package` เพราะไม่รับแอปที่แก้ `nsh-base` และไม่ใช้ `appimagetool` เพราะ AppImage คือ runtime ต่อด้วย squashfs เท่านั้น `mksquashfs` ของระบบทำได้

## อะไรมาในแพ็กเกจ อะไรมาจากระบบ

| ส่วน | มาจาก | เหตุผล |
|---|---|---|
| FFmpeg | แพ็กเกจ ทั้งสามแบบ | ของ distribution เป็น GPL ซึ่ง KaniSub ไม่ยอมใช้ และรุ่นต่างกัน ใช้ของ BtbN แบบ LGPL จาก release เดียวกับ Windows |
| libass | แพ็กเกจ ทั้งสามแบบ | ซับต้องวาดเหมือนกันทุกเครื่อง และรุ่นเดียวกับ Windows |
| FreeType, FriBidi, HarfBuzz, Fontconfig | ระบบ | GTK ใช้ตัวเดียวกันอยู่แล้ว ใส่สองชุดในโปรเซสเดียวจะชนกัน |
| GTK 4 | ระบบ แม้แต่ AppImage | ต้องเข้ากับไดรเวอร์จอ ธีม และตัวพิมพ์ภาษาไทยของเครื่องนั้น ถ้าไม่มี AppImage บอกคำสั่งติดตั้งเป็นไทยและอังกฤษ |

- **deb** ประกาศสิ่งที่ต้องมีด้วย `dpkg-shlibdeps` และ **rpm** ด้วยตัวหาของ rpm เอง จึงตรงกับที่โปรแกรมเรียกจริง ทั้งสองแนะนำ portal และฟอนต์ไทยโดยไม่บังคับ
- **FFmpeg กับ libass ข้างในไม่ถูกประกาศ** ว่าโปรแกรมอื่นใช้ได้

## ตัวตนของโปรแกรม

- **รหัส** คือ `io.github.steper158x.KaniSub` ใช้เป็นชื่อไฟล์ desktop, metainfo, ไอคอน, `StartupWMClass`, app id บน Wayland และชื่อบน D-Bus ที่ GTK จอง ถ้าชื่อใดต่างกัน หน้าต่างจะไม่มีไอคอน จึงมี test เทียบให้ ([app-id.md](app-id.md))
- **ชนิดไฟล์**: ประกาศว่าเปิด `text/x-ssa` และ `application/x-subrip` ได้ จึงอยู่ใน "เปิดด้วย" ไม่ตั้งตัวเองเป็นโปรแกรมหลัก ถ้าเครื่องไม่มีโปรแกรมอื่นที่เปิดได้ desktop อาจใช้ KaniSub
- **metainfo** ผ่าน `appstreamcli validate` ทุกครั้งที่ทำแพ็กเกจ และตามกฎของ Flathub เมื่อ 2026-12-26 **ยกเว้นภาพหน้าจอ** ซึ่ง Flathub บังคับ แต่ต้องเป็นที่อยู่บนเว็บ จึงใส่ได้หลังเผยแพร่ ที่อยู่ของ repo ในไฟล์ต้องเปิดได้ด้วย
- **ไม่ใช้ชื่อ Aegisub** ในคำอธิบาย ตาม [licensing.md](../licensing.md)

## AppImage

- **runtime** คือ `type2-runtime` รุ่น 20251108 ที่ตรวจ SHA-256 ไม่ต้องติดตั้ง `libfuse2` ถ้าเครื่องไม่มี FUSE เลยให้เปิดด้วย `--appimage-extract-and-run`
- **ไม่เพิ่มตัวเองในเมนู** ต้องใช้โปรแกรมอย่าง Gear Lever ถ้าต้องการ

## สัญญา

ข้อความใช้ชุดเดียวกับ Windows ส่วนที่มีเฉพาะ Linux อยู่ใน `tools/linux/licences`: Implib.so, libdrm และหัวไฟล์ของ libX11 ใน FFmpeg กับสิ่งที่อยู่ใน runtime ของ AppImage สคริปต์ `private.py` หาชื่อและโฟลเดอร์ของเครื่องที่ build เหมือนกัน

## ทดลองแล้ว

`tools/linux/try_package.py` ใช้ root file system ที่ Ubuntu และ Fedora เผยแพร่ ซึ่งไม่มีเครื่องมือพัฒนา: ติดตั้ง เปิดสคริปต์ไทยพร้อมวิดีโอ แก้ บันทึก ปิด ถอน แล้วดูว่าการตั้งค่ายังอยู่

| | Ubuntu 24.04 | Fedora 45 |
|---|---|---|
| deb | ผ่าน | - |
| rpm | - | ผ่าน |
| AppImage ผ่าน FUSE และแบบแตกไฟล์ | ผ่าน | ผ่าน |
| AppImage ก่อนมี GTK | บอกว่าขาดอะไรและคำสั่งติดตั้ง | บอกว่าขาดอะไรและคำสั่งติดตั้ง |

- **ระบบเหล่านี้รันเป็น chroot** บน kernel ของ WSL 2 มี X server ที่มองไม่เห็นอยู่ข้างนอก ไม่ใช่ desktop เต็ม จึงยังไม่ได้เห็นไอคอนในเมนูและ "เปิดด้วย" ของ GNOME หรือ KDE
- **glibc รุ่นหลัง**: `libavcodec` ของ BtbN มีส่วนของ glibc ที่เรียกชื่อภายใน (`GLIBC_PRIVATE`) ถ้าให้ `dpkg-shlibdeps` อ่านด้วย deb จะไม่ยอมติดตั้งบน glibc 2.40 ขึ้นไป จึงไม่อ่าน และ `release.sh` หยุดถ้า FFmpeg ต้องการอย่างอื่นนอกจาก glibc กับ libgcc ลองเปิดวิดีโอแล้วทั้งบน glibc ของ Ubuntu 24.04 และ Fedora 45
