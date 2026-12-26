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

รวมทุกไฟล์ไว้ใน `dist\release` ที่เดียว ต้องได้เก้าไฟล์: ตัวติดตั้ง, zip, AppImage, deb, rpm, `lgpl-sources.tar` และ `SHA256SUMS.txt` สามไฟล์ จด commit ไว้ใช้ในข้อ 6

## 4. ดูไฟล์ที่ได้

- ผลรวมตรงทุกไฟล์ และบรรทัดแรกของ `Read me.txt` ใน zip มีรุ่นกับ commit ที่ถูก
- ขนาดตรงกับตารางใน `docs/release/<รุ่น>.md` ทั้งสองภาษา ถ้าไม่ตรง แก้ใน commit ถัดไป ไม่ต้องทำแพ็กเกจใหม่
- แพ็กเกจใหม่ต้องมี `lgpl-sources.tar` ที่ทำจาก commit เดียวกันอยู่ข้างกันเสมอ ([เหตุผล](licensing.md#เงื่อนไข-lgpl))

## 5. ลอง

- **ตัวติดตั้งและ zip**: ใน Windows Sandbox อย่าลองตัวติดตั้งจริงบนเครื่องที่ใช้งาน ([วิธี](decisions/release-packages.md#ทดลองแล้ว))
- **deb** บน Ubuntu, **rpm** บน Fedora, **AppImage** บนทั้งสอง: `tools/linux/try_package.py`

## 6. ทำเองบน GitHub

**ครั้งแรกครั้งเดียว** ก่อนเปิดเป็นสาธารณะ:

1. **แทน main เก่า**: main บน GitHub เป็น commit แรกก่อนแก้ประวัติ ซึ่งมีอีเมลส่วนตัว และ push ธรรมดาจะไม่ผ่าน ถ้า repository นั้นยังไม่มี issue หรืออย่างอื่นที่ต้องเก็บ วิธีที่สะอาดคือลบแล้วสร้างใหม่ด้วยชื่อเดิมแบบว่างเปล่า จากนั้น `git push -u origin main` การ push ทับ (`git push --force-with-lease origin main`) ก็ได้ แต่ GitHub อาจยังให้เปิด commit เก่าด้วยรหัสของมันได้
   จนกว่าจะแทนแล้ว **อย่ากด Pull** ทั้งใน GitHub Desktop และด้วย `git pull` เพราะจะดึง commit เก่ากลับเข้ามา
2. **push เฉพาะ `main` และ tag** อย่าใช้ `--all` หรือ `--mirror` และอย่าอัปโหลดไฟล์สำรองของประวัติเก่า
3. **เปิด repository เป็นสาธารณะ**: Settings > General > Danger Zone > Change visibility ก่อนหน้านี้ลิงก์และภาพในข้อความทั้งหมดยังเปิดไม่ได้สำหรับคนอื่น
4. **เปิดรับแจ้งช่องโหว่**: Settings > Advanced Security (หรือ Code security) > Private vulnerability reporting > Enable ใช้ได้เมื่อเป็นสาธารณะแล้ว ถ้าไม่เปิด ลิงก์ใน `SECURITY.md`, หน้า issue และข้อความของรุ่นจะใช้ไม่ได้

**ทุกรุ่น**:

1. push `main` แล้วตั้ง tag ที่ commit ของแพ็กเกจ ไม่ใช่ commit ล่าสุด: `git tag v0.1.0 <commit>` และ `git push origin v0.1.0`
2. Releases > Draft a new release เลือก tag นั้น วางข้อความจาก `docs/release/<รุ่น>.md` และแนบทั้งเก้าไฟล์จากข้อ 3
3. ตรวจในร่างว่าไฟล์ครบ แล้วกด Publish release
4. เปิดทุกลิงก์ในหน้านั้นจากหน้าต่างส่วนตัวที่ไม่ได้เข้าสู่ระบบ โหลดหนึ่งไฟล์กลับมาเทียบผลรวม
5. ใส่วันที่ใน `CHANGELOG.md` ทั้งสองภาษา แล้ว push

ไฟล์ที่เผยแพร่แล้วห้ามแก้หรือสลับ ถ้าผิด ให้ออกเลขรุ่นใหม่
