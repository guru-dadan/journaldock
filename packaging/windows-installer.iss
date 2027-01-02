; Puts the same files as the ZIP in one folder, without administrator rights.
; Built by packaging/archive.mjs, which passes Version, Source, and Output.

#define Name "JournalDock"
#define Id "{9B3B5C0E-6B0B-4C55-9B0E-5F6E3C0B7D21}"

[Setup]
AppId={{#Id}
AppName={#Name}
AppVersion={#Version}
AppPublisher={#Name}
AppPublisherURL=https://github.com/guru-dadan/journaldock
AppSupportURL=https://github.com/guru-dadan/journaldock/issues
DefaultDirName={sd}\{#Name}
DisableDirPage=no
DisableProgramGroupPage=yes
UsePreviousAppDir=no
DirExistsWarning=no
PrivilegesRequired=lowest
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\assets\icon.ico
WizardImageFile=..\assets\installer-side.bmp
WizardSmallImageFile=..\assets\installer-corner.bmp
UninstallDisplayIcon={app}\JournalDock.exe
OutputDir={#Output}
OutputBaseFilename={#Name}-{#Version}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
CloseApplications=no

[Messages]
SelectDirLabel3=The program, its database, and all data will be kept together in the following folder.

[Tasks]
Name: "desktop"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "{#Source}\*"; DestDir: "{app}"; Flags: recursesubdirs createallsubdirs ignoreversion

[Icons]
Name: "{userprograms}\{#Name}"; Filename: "{app}\JournalDock.exe"
Name: "{userdesktop}\{#Name}"; Filename: "{app}\JournalDock.exe"; Tasks: desktop

[Run]
Filename: "{app}\JournalDock.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: postinstall nowait skipifsilent

[UninstallDelete]
; Downloaded again when needed. The data is in another folder, and only removed after asking.
Type: filesandordirs; Name: "{app}\mysql"
Type: filesandordirs; Name: "{app}\app"
; An update can bring files that the installer did not know.
Type: filesandordirs; Name: "{app}\docs"
Type: filesandordirs; Name: "{app}\licenses"
Type: filesandordirs; Name: "{app}\update"

[Code]
// A line must not start with #13, because Inno Setup would read it as one of its own directives.
var
  RemoveData: Boolean;

// Why this folder can't be used, or nothing when it can. Data that an uninstall left behind is fine.
function Problem(Folder: String): String;
var
  Found: TFindRec;
  Other: String;
begin
  Result := '';

  if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#Id}_is1', 'InstallLocation', Other)
    and FileExists(AddBackslash(Other) + 'JournalDock.exe') then
  begin
    Result := 'JournalDock is already installed in ' + RemoveBackslash(Other) + '.' + #13#10#13#10 +
      'To install this version, back up your data in JournalDock and uninstall it first.';
    Exit;
  end;

  if FindFirst(AddBackslash(Folder) + '*', Found) then
  try
    repeat
      if (Found.Name <> '.') and (Found.Name <> '..') and (CompareText(Found.Name, 'data') <> 0) then
        Result := 'The folder ' + Folder + ' is not empty. Choose a new or empty folder.';
    until (Result <> '') or not FindNext(Found);
  finally
    FindClose(Found);
  end;
end;

function NextButtonClick(Page: Integer): Boolean;
var
  Text: String;
begin
  Result := True;
  if Page = wpSelectDir then
  begin
    Text := Problem(WizardDirValue);
    Result := Text = '';
    if not Result then
      SuppressibleMsgBox(Text, mbError, MB_OK, IDOK);
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := Problem(WizardDirValue);
end;

// Other users of this computer can usually read new folders on C:, but this one will hold passwords.
procedure Protect(Folder: String);
var
  Code: Integer;
  Rights: String;
begin
  Rights := '"' + Folder + '" /inheritance:r /grant:r "*S-1-5-32-544:(OI)(CI)F" "*S-1-5-18:(OI)(CI)F" "' +
    GetEnv('USERDOMAIN') + '\' + GetEnv('USERNAME') + ':(OI)(CI)F"';
  if not Exec(ExpandConstant('{sys}\icacls.exe'), Rights, '', SW_HIDE, ewWaitUntilTerminated, Code) or (Code <> 0) then
    SuppressibleMsgBox('Other users of this computer may be able to read this folder, because its access rights ' +
      'cannot be changed: ' + Folder, mbInformation, MB_OK, IDOK);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssInstall then
  begin
    if not ForceDirectories(ExpandConstant('{app}')) then
      RaiseException('The folder cannot be created.');
    Protect(ExpandConstant('{app}'));
  end;
end;

function InitializeUninstall(): Boolean;
var
  Code: Integer;
  Command: String;
begin
  Result := True;
  Command := ExpandConstant('{app}\journaldock-cli.exe');
  if FileExists(Command) then
    Result := Exec(Command, '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code) and (Code = 0);

  if not Result then
  begin
    SuppressibleMsgBox('JournalDock could not be stopped. Close it and try again.', mbError, MB_OK, IDOK);
    Exit;
  end;

  if DirExists(ExpandConstant('{app}\data')) then
    RemoveData := SuppressibleMsgBox('Also delete all journals, manuscripts, settings, and the backups in this folder?' + #13#10#13#10 +
      ExpandConstant('{app}\data') + #13#10#13#10 + 'This cannot be undone. Choose No to keep them.',
      mbConfirmation, MB_YESNO or MB_DEFBUTTON2, IDNO) = IDYES;
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if (Step = usPostUninstall) and RemoveData then
  begin
    DelTree(ExpandConstant('{app}\data'), True, True, True);
    RemoveDir(ExpandConstant('{app}'));
  end;
end;
