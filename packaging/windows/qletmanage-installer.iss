#ifndef MyAppVersion
  #define MyAppVersion "0.1.0"
#endif

[Setup]
AppId={{8D7B2B14-6A49-4F0F-9D6E-QLETMANAGE01}}
AppName=QletManage
AppVersion={#MyAppVersion}
AppPublisher=QletManage Contributors
DefaultDirName={autopf}\QletManage
DefaultGroupName=QletManage
OutputBaseFilename=QletManage-{#MyAppVersion}-Setup
SetupIconFile=..\..\assets\icons\qletmanage.ico
Compression=lzma2
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a &Desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\..\target\release\qletmanage.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\QletManage"; Filename: "{app}\qletmanage.exe"
Name: "{autodesktop}\QletManage"; Filename: "{app}\qletmanage.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\qletmanage.exe"; Description: "Launch QletManage"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  DataDir: string;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    DataDir := ExpandConstant('{localappdata}\QletManage');
    if DirExists(DataDir) then
    begin
      if MsgBox('Do you also want to remove QletManage application data and logs in ' + DataDir + '? (Choose No to preserve your settings and history.)', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      begin
        DelTree(DataDir, True, True, True);
      end;
    end;
  end;
end;
