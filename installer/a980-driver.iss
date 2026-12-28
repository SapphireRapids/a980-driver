; A980 驱动中心 — Inno Setup 安装脚本
; 用法（需 Inno Setup 6.5+，含 ChineseSimplified.isl）：
;   ISCC.exe a980-cpui\installer\a980-driver.iss
; 产物：a980-cpui\out\installer\A980-Driver-Setup-1.0.0.exe
;
; 双模式安装：
;   - 默认（PrivilegesRequired=lowest）弹出「为所有用户安装 / 仅为当前用户安装」选择框；
;   - /ALLUSERS 进 Program Files（需管理员），/CURRENTUSER 进 %LOCALAPPDATA%\Programs；
;   - 卸载入口分别写入 HKLM / HKCU 的 Uninstall 键，Windows「设置 → 应用」可见。

#define AppName "A980 驱动中心"
#define AppNameEn "A980 Driver Center"
#define AppVersion "1.0.0"
#define AppPublisher "SapphireRapids"
#define AppExeName "a980-driver.exe"

[Setup]
AppId={{B7E4C3A2-9D1F-4E6A-8B2C-5F0A1D3E7C90}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher={#AppPublisher}
VersionInfoVersion={#AppVersion}.0
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
VersionInfoCompany={#AppPublisher}
DefaultDirName={autopf}\A980 Driver Center
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog commandline
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
SetupIconFile=a980.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
OutputDir=..\out\installer
OutputBaseFilename=A980-Driver-Setup-{#AppVersion}
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
AllowNoIcons=yes

[Languages]
Name: "chinesesimplified"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce

[Files]
Source: "..\target\release\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\{#AppExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; IconFilename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; 卸载时连同用户设置与接口记录一起删除
Type: filesandordirs; Name: "{userappdata}\a980-driver"

[Code]
procedure KillRunningApp();
var
  ResultCode: Integer;
begin
  Exec('cmd.exe', '/c taskkill /f /im {#AppExeName} >nul 2>nul', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Sleep(300);
end;

procedure DeleteAutostartValues();
begin
  // 开机自启统一写在 HKCU 的 Run，管理员模式安装时也清一次 HKLM 同名值
  RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'A980Driver');
  RegDeleteValue(HKLM, 'Software\Microsoft\Windows\CurrentVersion\Run', 'A980Driver');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  KillRunningApp();
  Result := '';
end;

function InitializeUninstall(): Boolean;
begin
  KillRunningApp();
  Result := True;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
  begin
    DeleteAutostartValues();
    // 若设置目录被程序再次创建（例如卸载时还开着），这里再清一次
    DelTree(ExpandConstant('{userappdata}\a980-driver'), True, True, True);
  end;
end;
