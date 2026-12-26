; The installer of KaniSub, made by tools/win/release.ps1, which gives Version,
; Folder (what portable.ps1 made: the only list of files) and To. For this user
; only: nothing here needs an administrator. docs/decisions/release-packages.md
; says why it is as it is.
#ifndef Name
  #define Name "KaniSub"
#endif
#ifndef Id
  #define Id "7F2E5E8D-D55A-4507-9BEC-27D397D3601C"
#endif
; The id of the program (APP_ID), by which Windows groups its windows and which
; names the folder of its data. thai.isl has it too.
#define AppUserModel "io.github.steper158x.KaniSub"
; What Windows knows the program by; another one for a try-out.
#ifndef Program
  #define Program "KaniSub.exe"
#endif
; With NoFiles a try-out stays away from the kinds of files.
#define Classes "Software\Classes"
#define Own "Software\" + Name

[Setup]
; Never another one: by it a newer version finds the older.
AppId={{{#Id}}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name} {#Version}
AppPublisher=KaniSub contributors
AppComments=Subtitle editor, Apache-2.0
AppCopyright=Licensed under the Apache License, Version 2.0 (Apache-2.0)
VersionInfoVersion={#Version}
VersionInfoProductTextVersion={#Version}
VersionInfoDescription={#Name} setup
LicenseFile={#Folder}\licences\KaniSub.txt
SetupIconFile=..\..\crates\kanisub-ui\assets\logo\kanisub.ico
WizardSmallImageFile=..\..\crates\kanisub-ui\assets\logo\192.png
; The logo at 192 pixels, on nothing.
WizardImageFile=setup.png
; Without these a dark Windows shows the box and the disc of Inno Setup.
WizardSmallImageFileDynamicDark=..\..\crates\kanisub-ui\assets\logo\192.png
WizardImageFileDynamicDark=setup.png
WizardStyle=modern dynamic
UninstallDisplayIcon={app}\KaniSub.exe
UninstallDisplayName={#Name}
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\{#Name}
DisableProgramGroupPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
#ifndef NoFiles
ChangesAssociations=yes
#endif
; It asks by itself, below: Windows would end KaniSub with its unsaved work.
CloseApplications=no
ShowLanguageDialog=yes
LanguageDetectionMethod=uilanguage
UsePreviousLanguage=yes
Compression=lzma2/max
SolidCompression=yes
LZMAUseSeparateProcess=yes
OutputDir={#To}
OutputBaseFilename={#Name}-{#Version}-windows-x64-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "th"; MessagesFile: "compiler:Languages\Thai.isl,thai.isl"

[Messages]
en.ConfirmUninstall=Remove %1?%n%nYour settings, your own words of the spell checker and the recovery copies of unsaved work are kept. So are your subtitles and videos.

en.UninstalledAll=%1 was removed.%n%nYour settings, words and recovery copies are kept in%n%APPDATA%\{#AppUserModel}%n%nDelete that folder too if you do not want them any more.

[CustomMessages]
en.AssTask=Open .ass files with {#Name}, in place of the program that opens them now
th.AssTask=เปิดไฟล์ .ass ด้วย {#Name} แทนโปรแกรมที่ใช้เปิดอยู่ตอนนี้
en.AssGroup=Subtitle files ({#Name} is in "Open with" either way):
th.AssGroup=ไฟล์ซับ (ไม่เลือกก็ยังมี {#Name} ในเมนู “เปิดด้วย”):
en.AssKept=Windows keeps the program you chose earlier for .ass files.%n%nTo change it: right-click an .ass file, choose Open with > Choose another app, then {#Name} and Always.
th.AssKept=ไฟล์ .ass ยังเปิดด้วยโปรแกรมที่คุณเคยเลือกไว้ใน Windows%n%nถ้าต้องการเปลี่ยน: คลิกขวาที่ไฟล์ .ass เลือก เปิดด้วย > เลือกแอปอื่น แล้วเลือก {#Name} และ เสมอ
en.Open={#Name} is open
en.OpenHow=Save your work, close it, and choose Try again. Nothing was changed yet.%n%nIf you see no window of {#Name}, an AI program such as Claude may be using it. Close that program too.
en.Again=&Try again
th.Open={#Name} เปิดอยู่
th.OpenHow=บันทึกงานแล้วปิดโปรแกรม จากนั้นกดลองอีกครั้ง ยังไม่มีอะไรเปลี่ยน%n%nถ้าไม่เห็นหน้าต่าง {#Name} อาจมีโปรแกรม AI เช่น Claude ใช้อยู่ ให้ปิดโปรแกรมนั้นด้วย
th.Again=ลองอีกครั้ง
en.StillOpen={#Name} is open, or an AI program such as Claude is using it. Close it, then run this setup again.
th.StillOpen={#Name} เปิดอยู่ หรือมีโปรแกรม AI เช่น Claude ใช้อยู่ ปิดโปรแกรมแล้วเปิดตัวติดตั้งนี้อีกครั้ง
en.About=Subtitle editor
th.About=โปรแกรมแก้ไขซับ

[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked
#ifndef NoFiles
Name: "ass"; Description: "{cm:AssTask}"; GroupDescription: "{cm:AssGroup}"; Flags: unchecked
#endif

[InstallDelete]
; What an older version had and this one may not.
Type: filesandordirs; Name: "{app}\licences"
Type: files; Name: "{app}\ffmpeg\*.dll"
Type: files; Name: "{app}\libass\*.dll"
Type: files; Name: "{app}\*.txt"

[Files]
Source: "{#Folder}\*"; DestDir: "{app}"; Flags: recursesubdirs ignoreversion

[Icons]
; With the name nsh gives its windows, so that the taskbar takes them together.
Name: "{userprograms}\{#Name}"; Filename: "{app}\KaniSub.exe"; Comment: "{cm:About}"; AppUserModelID: "{#AppUserModel}"
Name: "{userdesktop}\{#Name}"; Filename: "{app}\KaniSub.exe"; Comment: "{cm:About}"; AppUserModelID: "{#AppUserModel}"; Tasks: desktop

[UninstallDelete]
; NVIDIA's driver leaves these beside every program that draws.
Type: files; Name: "{app}\NVIDIA Corporation\umdlogs\*"
Type: dirifempty; Name: "{app}\NVIDIA Corporation\umdlogs"
Type: dirifempty; Name: "{app}\NVIDIA Corporation"

#ifndef NoFiles
[Registry]
; In "Open with", and among the default apps in Windows' settings.
#dim Endings[3] {".ass", ".ssa", ".srt"}
#dim Kinds[3] {"Advanced SubStation Alpha subtitles", "SubStation Alpha subtitles", "SubRip subtitles"}
#define At
#sub Type
Root: HKCU; Subkey: "{#Classes}\{#Name}{#Endings[At]}"; ValueType: string; ValueData: "{#Kinds[At]}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Classes}\{#Name}{#Endings[At]}\DefaultIcon"; ValueType: string; ValueData: "{app}\KaniSub.exe,0"
Root: HKCU; Subkey: "{#Classes}\{#Name}{#Endings[At]}\shell\open"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#Name}"
Root: HKCU; Subkey: "{#Classes}\{#Name}{#Endings[At]}\shell\open\command"; ValueType: string; ValueData: """{app}\KaniSub.exe"" ""%1"""
Root: HKCU; Subkey: "{#Classes}\{#Endings[At]}"; Flags: uninsdeletekeyifempty
Root: HKCU; Subkey: "{#Classes}\{#Endings[At]}\OpenWithProgids"; ValueType: string; ValueName: "{#Name}{#Endings[At]}"; ValueData: ""; Flags: uninsdeletevalue uninsdeletekeyifempty
Root: HKCU; Subkey: "{#Own}\Capabilities\FileAssociations"; ValueType: string; ValueName: "{#Endings[At]}"; ValueData: "{#Name}{#Endings[At]}"
Root: HKCU; Subkey: "{#Classes}\Applications\{#Program}\SupportedTypes"; ValueType: string; ValueName: "{#Endings[At]}"; ValueData: ""
#endsub
#for {At = 0; At < 3; At++} Type
Root: HKCU; Subkey: "{#Classes}\Applications\{#Program}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#Name}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Classes}\Applications\{#Program}\shell\open\command"; ValueType: string; ValueData: """{app}\KaniSub.exe"" ""%1"""
; Plain text too, but only for who looks for it: "Open with" of every .txt is no place for a subtitle editor.
Root: HKCU; Subkey: "{#Classes}\Applications\{#Program}\SupportedTypes"; ValueType: string; ValueName: ".txt"; ValueData: ""
Root: HKCU; Subkey: "{#Own}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "{#Own}\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#Name}"
Root: HKCU; Subkey: "{#Own}\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:About}"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#Name}"; ValueData: "{#Own}\Capabilities"; Flags: uninsdeletevalue
#endif

[Run]
Filename: "{app}\KaniSub.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[Code]
const
  AssKey = '{#Classes}\.ass';
  Before = 'AssBefore';

{ The buttons of a plain box have the words of Windows, also where the box itself
  is in the language chosen here. So each gets ours when it comes up. }
function SetWindowsHookEx(Kind: Integer; Hook, Module, Thread: Longword): Longword;
  external 'SetWindowsHookExW@user32.dll stdcall';
function CallNextHookEx(Hook: Longword; Code: Integer; A, B: Longword): Longword;
  external 'CallNextHookEx@user32.dll stdcall';
function UnhookWindowsHookEx(Hook: Longword): Boolean;
  external 'UnhookWindowsHookEx@user32.dll stdcall';
function GetCurrentThreadId(): Longword;
  external 'GetCurrentThreadId@kernel32.dll stdcall';
function GetDlgItem(Box: Longword; Id: Integer): Longword;
  external 'GetDlgItem@user32.dll stdcall';
function SetWindowText(Window: Longword; Text: String): Boolean;
  external 'SetWindowTextW@user32.dll stdcall';

var
  Boxes: Longword;

procedure Name(Box: Longword; Id: Integer; Words: TSetupMessageID);
var
  Button: Longword;
begin
  Button := GetDlgItem(Box, Id);
  if Button <> 0 then SetWindowText(Button, SetupMessage(Words));
end;

function BoxOpens(Code: Integer; Box, More: Longword): Longword;
begin
  { HCBT_ACTIVATE, and by their numbers the buttons of a box. }
  if Code = 5 then begin
    { One OK alone has the number of Cancel. }
    if GetDlgItem(Box, 1) = 0 then Name(Box, 2, msgButtonOK) else Name(Box, 2, msgButtonCancel);
    Name(Box, 1, msgButtonOK);
    Name(Box, 4, msgAbortRetryIgnoreRetry);
    Name(Box, 6, msgButtonYes);
    Name(Box, 7, msgButtonNo);
  end;
  Result := CallNextHookEx(Boxes, Code, Box, More);
end;

procedure NameButtons();
begin
  Boxes := SetWindowsHookEx(5, CreateCallback(@BoxOpens), 0, GetCurrentThreadId());
end;

function InitializeSetup(): Boolean;
begin
  NameButtons();
  Result := True;
end;

procedure DeinitializeSetup();
begin
  if Boxes <> 0 then UnhookWindowsHookEx(Boxes);
end;

procedure DeinitializeUninstall();
begin
  if Boxes <> 0 then UnhookWindowsHookEx(Boxes);
end;

{ --- Whether KaniSub runs --- }

function OpenEvent(Rights: Longword; Inherits: Boolean; Name: String): Longword;
  external 'OpenEventW@kernel32.dll stdcall';
function SetEvent(Event: Longword): Boolean;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandle(Handle: Longword): Boolean;
  external 'CloseHandle@kernel32.dll stdcall';

{ What AI programs start of KaniSub shows no window, has nothing to save and
  waits for this: see crates/kanisub/src/windows/programs.rs. True if one was
  there. }
function EndsForAI(Exe: String): Boolean;
var
  Event: Longword;
  At: Integer;
begin
  StringChangeEx(Exe, '\', '/', True);
  { Lowercase has its own ways with letters that are not English, and those do
    not reach Windows as they are either. }
  for At := 1 to Length(Exe) do
    if (Ord(Exe[At]) >= 65) and (Ord(Exe[At]) <= 90) then
      Exe[At] := Chr(Ord(Exe[At]) + 32)
    else if Ord(Exe[At]) > 126 then
      Exe[At] := '_';
  { EVENT_MODIFY_STATE }
  Event := OpenEvent(2, False, 'Local\KaniSub-mcp-ends-' + Copy(Exe, Length(Exe) - 199, 200));
  Result := Event <> 0;
  if Result then begin
    SetEvent(Event);
    CloseHandle(Event);
  end;
end;

{ A program that runs cannot be opened for writing. }
function IsInUse(Exe: String): Boolean;
begin
  Result := False;
  if FileExists(Exe) then
    try
      TFileStream.Create(Exe, fmOpenReadWrite or fmShareExclusive).Free;
    except
      Result := True;
    end;
end;

function IsOpen(Exe: String): Boolean;
var
  Tries: Integer;
begin
  Result := IsInUse(Exe);
  if Result and EndsForAI(Exe) then
    for Tries := 1 to 20 do begin
      Sleep(100);
      Result := IsInUse(Exe);
      if not Result then Exit;
    end;
end;

{ --- }

{ Asks until KaniSub is closed; never closes it. }
function IsClosed(): Boolean;
begin
  while IsOpen(ExpandConstant('{app}\KaniSub.exe')) do
    { With its own words on the buttons: a plain box has those of Windows. }
    if SuppressibleTaskDialogMsgBox(CustomMessage('Open'), CustomMessage('OpenHow'), mbInformation,
      MB_RETRYCANCEL, [CustomMessage('Again'), SetupMessage(msgButtonCancel)], 0, IDCANCEL) = IDCANCEL then begin
      Result := False;
      Exit;
    end;
  Result := True;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  if IsClosed() then Result := '' else Result := CustomMessage('StillOpen');
end;

function InitializeUninstall(): Boolean;
begin
  NameButtons();
  Result := IsClosed();
end;

{ What opened .ass before is kept, and comes back. }
procedure TakeAss();
var
  Now: String;
begin
  Now := '';
  RegQueryStringValue(HKCU, AssKey, '', Now);
  if Now <> '{#Name}.ass' then begin
    RegWriteStringValue(HKCU, '{#Own}', Before, Now);
    RegWriteStringValue(HKCU, AssKey, '', '{#Name}.ass');
  end;
end;

procedure GiveAssBack();
var
  Now, Old: String;
begin
  if RegQueryStringValue(HKCU, AssKey, '', Now) and (Now = '{#Name}.ass') then begin
    if RegQueryStringValue(HKCU, '{#Own}', Before, Old) and (Old <> '') then
      RegWriteStringValue(HKCU, AssKey, '', Old)
    else
      RegDeleteValue(HKCU, AssKey, '');
  end;
  RegDeleteValue(HKCU, '{#Own}', Before);
end;

#ifndef NoFiles
procedure CurStepChanged(CurStep: TSetupStep);
var
  Chosen: String;
begin
  if CurStep <> ssPostInstall then Exit;
  if not WizardIsTaskSelected('ass') then
    GiveAssBack()
  else begin
    TakeAss();
    { Only the person can change this one, in Windows itself. }
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Explorer\FileExts\.ass\UserChoice', 'ProgId', Chosen)
      and (Chosen <> '{#Name}.ass') then
      SuppressibleMsgBox(CustomMessage('AssKept'), mbInformation, MB_OK, IDOK);
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then GiveAssBack();
end;
#endif
