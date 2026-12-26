; The Thai of the installer and the uninstaller, in our own words: setup.iss reads
; this after the Thai of Inno Setup, which is left for pages KaniSub does not have
; (passwords, components, disks). Short, in the words the program uses, and never a
; sentence turned word for word from English. A dot at the end of a message is Inno
; Setup's own.

[Messages]
; Titles
SetupAppTitle=ตัวติดตั้ง
SetupWindowTitle=ติดตั้ง %1
UninstallAppTitle=ถอนการติดตั้ง
UninstallAppFullTitle=ถอนการติดตั้ง %1
InformationTitle=แจ้งให้ทราบ
ConfirmTitle=ยืนยัน
ErrorTitle=เกิดข้อผิดพลาด

; Before the first page
SetupLdrStartupMessage=จะติดตั้ง %1 ติดตั้งต่อหรือไม่
LdrCannotCreateTemp=สร้างไฟล์ชั่วคราวไม่ได้ จึงติดตั้งไม่ได้ ดูว่าไดรฟ์ของ Windows เต็มหรือไม่
LdrCannotExecTemp=เปิดไฟล์ในโฟลเดอร์ชั่วคราวไม่ได้ จึงติดตั้งไม่ได้
LastErrorMessage=%1%n%nข้อผิดพลาด %2: %3
SetupFileMissing=ไม่พบไฟล์ %1 ดาวน์โหลดตัวติดตั้งใหม่แล้วลองอีกครั้ง
SetupFileCorrupt=ตัวติดตั้งเสียหรือดาวน์โหลดมาไม่ครบ ดาวน์โหลดใหม่แล้วลองอีกครั้ง
SetupFileCorruptOrWrongVer=ตัวติดตั้งเสียหรือดาวน์โหลดมาไม่ครบ ดาวน์โหลดใหม่แล้วลองอีกครั้ง
InvalidParameter=มีตัวเลือกในบรรทัดคำสั่งที่ใช้ไม่ได้:%n%n%1
SetupAlreadyRunning=ตัวติดตั้งเปิดอยู่แล้ว
WindowsVersionNotSupported=โปรแกรมนี้ใช้กับ Windows รุ่นนี้ไม่ได้
WindowsServicePackRequired=ต้องใช้ %1 Service Pack %2 ขึ้นไป
NotOnThisPlatform=โปรแกรมนี้ใช้กับ %1 ไม่ได้
OnlyOnThisPlatform=โปรแกรมนี้ใช้ได้กับ %1 เท่านั้น
OnlyOnTheseArchitectures=โปรแกรมนี้ใช้ได้กับ Windows สำหรับหน่วยประมวลผลเหล่านี้เท่านั้น:%n%n%1
WinVersionTooLowError=ต้องใช้ %1 รุ่น %2 ขึ้นไป
WinVersionTooHighError=โปรแกรมนี้ใช้กับ %1 รุ่น %2 ขึ้นไปไม่ได้
SetupAppRunningError=%1 เปิดอยู่%n%nบันทึกงานแล้วปิดโปรแกรม จากนั้นกดตกลงเพื่อติดตั้งต่อ หรือกดยกเลิกเพื่อออก
UninstallAppRunningError=%1 เปิดอยู่%n%nบันทึกงานแล้วปิดโปรแกรม จากนั้นกดตกลงเพื่อถอนต่อ หรือกดยกเลิกเพื่อออก

; Leaving, and what this is
ExitSetupTitle=ออกจากตัวติดตั้ง
ExitSetupMessage=ยังติดตั้งไม่เสร็จ ถ้าออกตอนนี้จะยังไม่มีโปรแกรมในเครื่อง%n%nเปิดตัวติดตั้งนี้ใหม่เมื่อไรก็ได้%n%nออกจากตัวติดตั้งหรือไม่
AboutSetupMenuItem=&เกี่ยวกับตัวติดตั้ง...
AboutSetupTitle=เกี่ยวกับตัวติดตั้ง
AboutSetupMessage=%1 รุ่น %2%n%3%n%nเว็บไซต์ของ %1:%n%4

; Buttons
ButtonBack=&กลับ
ButtonNext=&ถัดไป
ButtonInstall=&ติดตั้ง
ButtonOK=ตกลง
ButtonCancel=ยกเลิก
ButtonYes=&ใช่
ButtonYesToAll=ใช่&ทั้งหมด
ButtonNo=ไ&ม่
ButtonNoToAll=ไม่ทั้ง&หมด
ButtonFinish=&เสร็จ
ButtonBrowse=เ&ลือก...
ButtonWizardBrowse=เ&ลือก...
ButtonNewFolder=&สร้างโฟลเดอร์ใหม่

; Language
SelectLanguageTitle=ภาษาของตัวติดตั้ง
SelectLanguageLabel=เลือกภาษาที่จะใช้ระหว่างติดตั้ง

; On more than one page
ClickNext=กดถัดไปเพื่อไปต่อ หรือกดยกเลิกเพื่อออก
BrowseDialogTitle=เลือกโฟลเดอร์
BrowseDialogLabel=เลือกโฟลเดอร์จากรายการ แล้วกดตกลง
NewFolderName=โฟลเดอร์ใหม่
WelcomeLabel1=ติดตั้ง [name]
WelcomeLabel2=จะติดตั้ง [name/ver] ในเครื่องนี้

; Licence
WizardLicense=สัญญาอนุญาต
LicenseLabel=อ่านสัญญาก่อนติดตั้ง
LicenseLabel3=ต้องยอมรับสัญญานี้ก่อน จึงจะติดตั้งต่อได้
LicenseAccepted=&ยอมรับ
LicenseNotAccepted=ไ&ม่ยอมรับ

; Folder
WizardSelectDir=เลือกโฟลเดอร์
SelectDirDesc=จะติดตั้ง [name] ไว้ที่ไหน
SelectDirLabel3=[name] จะอยู่ในโฟลเดอร์นี้
SelectDirBrowseLabel=กดถัดไปเพื่อไปต่อ ถ้าอยากใช้โฟลเดอร์อื่นให้กดเลือก
DiskSpaceGBLabel=ต้องมีที่ว่างอย่างน้อย [gb] GB
DiskSpaceMBLabel=ต้องมีที่ว่างอย่างน้อย [mb] MB
CannotInstallToNetworkDrive=ติดตั้งในไดรฟ์เครือข่ายไม่ได้
CannotInstallToUNCPath=ติดตั้งในโฟลเดอร์บนเครือข่ายไม่ได้
InvalidPath=พิมพ์ที่อยู่โฟลเดอร์ให้ครบ รวมชื่อไดรฟ์ด้วย เช่น%n%nC:\APP
InvalidDrive=ไม่พบไดรฟ์นี้หรือเปิดไม่ได้ เลือกไดรฟ์อื่น
DiskSpaceWarningTitle=ที่ว่างไม่พอ
DiskSpaceWarning=ต้องมีที่ว่างอย่างน้อย %1 KB แต่ไดรฟ์นี้เหลือ %2 KB%n%nติดตั้งต่อหรือไม่
DirNameTooLong=ชื่อหรือที่อยู่ของโฟลเดอร์ยาวเกินไป
InvalidDirName=ชื่อโฟลเดอร์นี้ใช้ไม่ได้
BadDirName32=ชื่อโฟลเดอร์มีตัวอักษรเหล่านี้ไม่ได้:%n%n%1
DirExistsTitle=มีโฟลเดอร์นี้อยู่แล้ว
DirExists=มีโฟลเดอร์นี้อยู่แล้ว:%n%n%1%n%nติดตั้งในโฟลเดอร์นี้หรือไม่
DirDoesntExistTitle=ยังไม่มีโฟลเดอร์นี้
DirDoesntExist=ยังไม่มีโฟลเดอร์นี้:%n%n%1%n%nสร้างโฟลเดอร์นี้หรือไม่
ErrorCreatingDir=สร้างโฟลเดอร์ “%1” ไม่ได้
ErrorTooManyFilesInDir=สร้างไฟล์ใน “%1” ไม่ได้ เพราะในโฟลเดอร์มีไฟล์มากเกินไป

; Choices
WizardSelectTasks=ตัวเลือกเพิ่มเติม
SelectTasksDesc=เลือกสิ่งที่ต้องการเพิ่ม
SelectTasksLabel2=ไม่เลือกก็ได้ กดถัดไปเพื่อไปต่อ

; Ready
WizardReady=พร้อมติดตั้ง
ReadyLabel1=พร้อมติดตั้ง [name] แล้ว
ReadyLabel2a=กดติดตั้งเพื่อเริ่ม หรือกดกลับเพื่อแก้ตัวเลือก
ReadyLabel2b=กดติดตั้งเพื่อเริ่ม
ReadyMemoDir=ติดตั้งที่:
ReadyMemoTasks=เพิ่มเติม:

; Preparing. The reason comes from setup.iss.
WizardPreparing=เตรียมติดตั้ง
PreparingDesc=กำลังเตรียมติดตั้ง [name]
PreviousInstallNotCompleted=มีโปรแกรมอื่นที่ติดตั้งหรือถอนค้างอยู่ ต้องเปิดเครื่องใหม่ก่อน%n%nจากนั้นเปิดตัวติดตั้งนี้อีกครั้งเพื่อติดตั้ง [name]
CannotContinue=ติดตั้งต่อไม่ได้ กดยกเลิกเพื่อออก
PrepareToInstallNeedsRestart=ต้องเปิดเครื่องใหม่ก่อน จากนั้นเปิดตัวติดตั้งนี้อีกครั้งเพื่อติดตั้ง [name]%n%nเปิดเครื่องใหม่ตอนนี้หรือไม่

; At work
WizardInstalling=กำลังติดตั้ง
InstallingLabel=กำลังติดตั้ง [name] รอสักครู่
StatusCreateDirs=กำลังสร้างโฟลเดอร์...
StatusExtractFiles=กำลังวางไฟล์...
StatusCreateIcons=กำลังสร้างทางลัด...
StatusCreateRegistryEntries=กำลังตั้งค่าใน Windows...
StatusSavingUninstall=กำลังเตรียมตัวถอนการติดตั้ง...
StatusRunProgram=ใกล้เสร็จแล้ว...
StatusRollback=กำลังย้อนกลับให้เหมือนเดิม...

; Done
FinishedHeadingLabel=ติดตั้ง [name] เสร็จแล้ว
FinishedLabelNoIcons=[name] อยู่ในเครื่องนี้แล้ว
FinishedLabel=เปิด [name] ได้จากเมนูเริ่ม
ClickFinish=กดเสร็จเพื่อปิดตัวติดตั้ง
FinishedRestartLabel=ต้องเปิดเครื่องใหม่ การติดตั้ง [name] จึงจะครบ เปิดเครื่องใหม่ตอนนี้หรือไม่
FinishedRestartMessage=ต้องเปิดเครื่องใหม่ การติดตั้ง [name] จึงจะครบ%n%nเปิดเครื่องใหม่ตอนนี้หรือไม่
YesRadio=&เปิดเครื่องใหม่ตอนนี้
NoRadio=ไ&ว้ทีหลัง
ErrorRestartingComputer=สั่งให้เปิดเครื่องใหม่ไม่ได้ เปิดใหม่เองจากเมนูเริ่ม

; When something fails
SetupAborted=ติดตั้งไม่สำเร็จ%n%nแก้ปัญหาที่แจ้งไว้ แล้วเปิดตัวติดตั้งอีกครั้ง
AbortRetryIgnoreSelectAction=จะทำอย่างไรต่อ
AbortRetryIgnoreRetry=&ลองอีกครั้ง
AbortRetryIgnoreIgnore=&ข้ามปัญหานี้แล้วทำต่อ
AbortRetryIgnoreCancel=เลิกติดตั้ง
RetryCancelSelectAction=จะทำอย่างไรต่อ
RetryCancelRetry=&ลองอีกครั้ง
RetryCancelCancel=ยกเลิก
ErrorInternal2=ตัวติดตั้งมีปัญหาภายใน: %1
ErrorFunctionFailedNoCode=%1 ทำงานไม่สำเร็จ
ErrorFunctionFailed=%1 ทำงานไม่สำเร็จ รหัส %2
ErrorFunctionFailedWithMessage=%1 ทำงานไม่สำเร็จ รหัส %2%n%3
ErrorExecutingProgram=เปิดไฟล์นี้ไม่ได้:%n%1
ErrorRegOpenKey=เปิดค่าใน registry ไม่ได้:%n%1\%2
ErrorRegCreateKey=สร้างค่าใน registry ไม่ได้:%n%1\%2
ErrorRegWriteKey=เขียนค่าใน registry ไม่ได้:%n%1\%2
FileAbortRetryIgnoreSkipNotRecommended=&ข้ามไฟล์นี้ (โปรแกรมอาจใช้ไม่ได้)
FileAbortRetryIgnoreIgnoreNotRecommended=&ข้ามปัญหานี้แล้วทำต่อ (โปรแกรมอาจใช้ไม่ได้)
SourceIsCorrupted=ไฟล์ในตัวติดตั้งเสีย
SourceDoesntExist=ไม่พบไฟล์ “%1” ในตัวติดตั้ง
SourceVerificationFailed=ไฟล์ในตัวติดตั้งไม่ตรงกับที่ควรเป็น: %1
VerificationFileHashIncorrect=ค่า hash ไม่ตรง
ExistingFileReadOnly2=เขียนทับไฟล์เดิมไม่ได้ เพราะตั้งให้อ่านได้อย่างเดียว
ExistingFileReadOnlyRetry=เ&ลิกอ่านอย่างเดียวแล้วลองอีกครั้ง
ExistingFileReadOnlyKeepExisting=เ&ก็บไฟล์เดิมไว้
ErrorReadingExistingDest=อ่านไฟล์เดิมไม่ได้:
FileExistsSelectAction=จะทำอย่างไรต่อ
FileExists2=มีไฟล์นี้อยู่แล้ว
FileExistsOverwriteExisting=เ&ขียนทับไฟล์เดิม
FileExistsKeepExisting=เ&ก็บไฟล์เดิมไว้
FileExistsOverwriteOrKeepAll=&ทำแบบนี้กับไฟล์ต่อไปด้วย
ExistingFileNewerSelectAction=จะทำอย่างไรต่อ
ExistingFileNewer2=ไฟล์ในเครื่องใหม่กว่าไฟล์ที่จะติดตั้ง
ExistingFileNewerOverwriteExisting=เ&ขียนทับไฟล์เดิม
ExistingFileNewerKeepExisting=เ&ก็บไฟล์เดิมไว้ (แนะนำ)
ExistingFileNewerOverwriteOrKeepAll=&ทำแบบนี้กับไฟล์ต่อไปด้วย
ErrorChangingAttr=แก้คุณสมบัติของไฟล์เดิมไม่ได้:
ErrorCreatingTemp=สร้างไฟล์ในโฟลเดอร์ที่จะติดตั้งไม่ได้:
ErrorReadingSource=อ่านไฟล์ในตัวติดตั้งไม่ได้:
ErrorCopying=วางไฟล์ไม่ได้:
ErrorReplacingExistingFile=เขียนทับไฟล์เดิมไม่ได้:
ErrorRestartReplace=เปลี่ยนไฟล์หลังเปิดเครื่องใหม่ไม่ได้:
ErrorRenamingTemp=เปลี่ยนชื่อไฟล์ในโฟลเดอร์ที่จะติดตั้งไม่ได้:

; Windows' list of programs
UninstallDisplayNameMark32Bit=32 บิต
UninstallDisplayNameMark64Bit=64 บิต
UninstallDisplayNameMarkAllUsers=ผู้ใช้ทุกคน
UninstallDisplayNameMarkCurrentUser=ผู้ใช้นี้

; Uninstalling. %APPDATA% is meant as it is written: File Explorer knows it.
UninstallNotFound=ไม่พบไฟล์ “%1” จึงถอนไม่ได้
UninstallOpenError=เปิดไฟล์ “%1” ไม่ได้ จึงถอนไม่ได้
UninstallUnsupportedVer=ตัวถอนรุ่นนี้อ่านไฟล์ “%1” ไม่ได้ จึงถอนไม่ได้ ติดตั้งรุ่นล่าสุดทับก่อน แล้วถอนอีกครั้ง
UninstallUnknownEntry=พบรายการที่ไม่รู้จักในบันทึกการติดตั้ง (%1)
UninstallDataCorrupted=ไฟล์ “%1” เสีย จึงถอนไม่ได้ ติดตั้งทับก่อน แล้วถอนอีกครั้ง
UninstallOnlyOnWin64=ถอนได้บน Windows แบบ 64 บิตเท่านั้น
OnlyAdminCanUninstall=ต้องใช้บัญชีผู้ดูแลจึงจะถอนได้
ConfirmUninstall=ถอนการติดตั้ง %1 หรือไม่%n%nการตั้งค่า คำที่คุณเพิ่มในพจนานุกรม และสำเนากู้คืนของงานที่ยังไม่ได้บันทึกจะยังอยู่ ไฟล์ซับและวิดีโอของคุณก็เช่นกัน
UninstallStatusLabel=กำลังถอนการติดตั้ง %1 รอสักครู่
WizardUninstalling=กำลังถอนการติดตั้ง
StatusUninstalling=กำลังถอนการติดตั้ง %1...
UninstalledAll=ถอนการติดตั้ง %1 แล้ว%n%nการตั้งค่า คำที่คุณเพิ่ม และสำเนากู้คืนยังอยู่ใน%n%APPDATA%\io.github.steper158x.KaniSub%n%nถ้าไม่ต้องการแล้ว ลบโฟลเดอร์นั้นได้เลย
UninstalledMost=ถอนการติดตั้ง %1 แล้ว แต่ลบบางไฟล์ไม่ได้ ลบเองได้เลย
UninstalledAndNeedsRestart=ต้องเปิดเครื่องใหม่ การถอน %1 จึงจะครบ%n%nเปิดเครื่องใหม่ตอนนี้หรือไม่
ShutdownBlockReasonInstallingApp=กำลังติดตั้ง %1
ShutdownBlockReasonUninstallingApp=กำลังถอนการติดตั้ง %1

[CustomMessages]
AdditionalIcons=ทางลัด:
CreateDesktopIcon=วางทางลัดบน&เดสก์ท็อป
LaunchProgram=เปิด %1
