# ออกรุ่นใหม่

ทำตามลำดับ ทุกแพ็กเกจต้องมาจาก commit เดียวกัน สคริปต์ในหน้านี้ไม่เผยแพร่อะไรเอง ตัวอย่างใช้รุ่น 0.1.0

## 1. ข้อความและเลขรุ่น

- เลขรุ่นอยู่ใน `Cargo.toml` และ `crates/kanisub-ui/nsh.json` ชื่อไฟล์ที่มีเลขรุ่นอยู่ใน `README.md`, `README.th.md`, `docs/linux-install.md`, `docs/windows-warning.md` และ `.github/ISSUE_TEMPLATE/problem.yml`
- เขียน `CHANGELOG.md` ทั้งสองภาษา ใส่ว่ายังไม่เผยแพร่ไว้ก่อน และเขียน `docs/release/<รุ่น>.md`

## 2. ตรวจ

commit ให้ครบ แล้วรันกับ commit นั้น ต้องผ่านทั้งคู่ ถ้าแก้อะไรหลังจากนี้ ให้เริ่มข้อนี้ใหม่

```
powershell -ExecutionPolicy Bypass -File tools\check.ps1
xvfb-run -a tools/check.sh
```

## 3. ทำแพ็กเกจ

บน Windows และบน Ubuntu 24.04 ใน clone ที่ commit เดียวกัน ([เครื่องต้องมีอะไร](building.md#the-packages)):

```
powershell -ExecutionPolicy Bypass -File tools\win\release.ps1
tools/linux/release.sh
python tools/lgpl_sources.py
```

รวมทุกไฟล์ไว้ใน `dist\release` ที่เดียว ต้องได้เก้าไฟล์: ตัวติดตั้ง, zip, AppImage, deb, rpm, `lgpl-sources.tar` และ `SHA256SUMS.txt` สามไฟล์ จด commit ไว้ใช้ในข้อ 7

## 4. ดูไฟล์ที่ได้

- ผลรวมตรงทุกไฟล์ และบรรทัดแรกของ `Read me.txt` ใน zip มีรุ่นกับ commit ที่ถูก
- ขนาดตรงกับตารางใน `docs/release/<รุ่น>.md` ทั้งสองภาษา ถ้าไม่ตรง แก้ใน commit ถัดไป ไม่ต้องทำแพ็กเกจใหม่
- แพ็กเกจใหม่ต้องมี `lgpl-sources.tar` ที่ทำจาก commit เดียวกันอยู่ข้างกันเสมอ ([เหตุผล](licensing.md#เงื่อนไข-lgpl))

## 5. ลอง

- **ตัวติดตั้งและ zip**: ใน Windows Sandbox อย่าลองตัวติดตั้งจริงบนเครื่องที่ใช้งาน ([วิธี](decisions/release-packages.md#ทดลองแล้ว))
- **deb** บน Ubuntu, **rpm** บน Fedora, **AppImage** บนทั้งสอง: `tools/linux/try_package.py`

## 6. ใส่วันที่

ใส่วันที่ใน `CHANGELOG.md` ทั้งสองภาษาแทนคำว่ายังไม่เผยแพร่ ถ้าเป็นรุ่นทดลองให้บอกไว้ด้วย แก้ได้เฉพาะข้อความ แล้วรัน `tools\check.ps1` อีกครั้งก่อน commit นี้เข้า `main`

## 7. ทำเองบน GitHub

1. push เฉพาะ `main` และ tag อย่าใช้ `--all` หรือ `--mirror`: `git push origin main` แล้วตั้ง tag ที่ commit ของแพ็กเกจ ไม่ใช่ commit ล่าสุด: `git tag v0.1.0 <commit>` และ `git push origin v0.1.0`
2. Releases > Draft a new release เลือก tag นั้น วางข้อความจาก `docs/release/<รุ่น>.md` และแนบทั้งเก้าไฟล์จากข้อ 3
3. **รุ่นทดลอง**: ติ๊ก **Set as a pre-release**
4. ตรวจในร่างว่าไฟล์ครบ แล้วกด Publish release
5. เปิดทุกลิงก์ในหน้านั้นจากหน้าต่างส่วนตัวที่ไม่ได้เข้าสู่ระบบ โหลดหนึ่งไฟล์กลับมาเทียบผลรวม

**ลิงก์ไปหน้าดาวน์โหลด** ใช้ `https://github.com/Steper158X/KaniSub/releases` เท่านั้น อย่าใช้ที่อยู่ "latest release" ของ GitHub (`/releases/latest`) เพราะไม่พาไปรุ่นที่ติ๊ก pre-release

ไฟล์ที่เผยแพร่แล้วห้ามแก้หรือสลับ ถ้าผิด ให้ออกเลขรุ่นใหม่
