#ifndef MyAppVersion
  #error Build with scripts/build-windows.ps1, it passes the version
#endif

#ifndef PublishDir
  #define PublishDir "..\..\..\build\SelfRemote-Admin"
#endif

#ifndef OutputDir
  #define OutputDir "..\..\..\build"
#endif

#ifndef OutputBaseFilename
  #define OutputBaseFilename "SelfRemote-Admin-Setup"
#endif

#define MyAppName "SelfRemote"
#define MyAppFolder "SelfRemote-Admin"
#define MyAppPublisher "SelfCoder"
#define MyAppExeName "SelfRemote-Admin.exe"

[Setup]
AppId={{3C0E5E0B-6E0B-4C59-9A3E-0C7C6B2D51F4}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} v{#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppFolder}
DisableProgramGroupPage=yes
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#OutputDir}
OutputBaseFilename={#OutputBaseFilename}
SetupIconFile=..\Admin\Resources\AppIcon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
Compression=lzma2/fast
SolidCompression=yes
WizardStyle=modern
CloseApplications=yes
RestartApplications=no
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} Setup
VersionInfoProductName={#MyAppName}

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
german.ServiceGroup=Dauerzugriff:
german.InstallServiceTask=Dieser Rechner soll immer erreichbar sein (Windows-Dienst, auch am Sperrbildschirm)
english.ServiceGroup=Permanent access:
english.InstallServiceTask=Keep this computer reachable at all times (Windows service, also on the lock screen)

[Tasks]
Name: "installservice"; Description: "{cm:InstallServiceTask}"; GroupDescription: "{cm:ServiceGroup}"; Flags: unchecked
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#PublishDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--install-service --migrate-from ""{userappdata}\SelfRemote-Admin"""; Tasks: installservice; Flags: runhidden waituntilterminated
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent shellexec

[UninstallRun]
Filename: "{app}\{#MyAppExeName}"; Parameters: "--uninstall-service"; RunOnceId: "UninstallSelfRemoteService"; Flags: runhidden waituntilterminated

[Code]
const
  EVENT_MODIFY_STATE = $0002;

function OpenEventW(dwDesiredAccess: Cardinal; bInheritHandle: BOOL; lpName: string): THandle;
  external 'OpenEventW@kernel32.dll stdcall';
function SetEvent(hEvent: THandle): BOOL;
  external 'SetEvent@kernel32.dll stdcall';
function CloseHandle(hObject: THandle): BOOL;
  external 'CloseHandle@kernel32.dll stdcall';

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  EvHandle: THandle;
  ResultCode: Integer;
begin
  Result := '';
  // Stop the service (if installed) so the program and native DLLs are unlocked before overwriting.
  Exec(ExpandConstant('{sys}\sc.exe'), 'stop SelfRemoteAdminService', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);

  EvHandle := OpenEventW(EVENT_MODIFY_STATE, False, 'Global\SelfRemote.ServiceHost.Stop.v1');
  if EvHandle <> 0 then
  begin
    SetEvent(EvHandle);
    CloseHandle(EvHandle);
  end;

  EvHandle := OpenEventW(EVENT_MODIFY_STATE, False, 'Local\SelfRemote.TakeoverExit.v1');
  if EvHandle <> 0 then
  begin
    SetEvent(EvHandle);
    CloseHandle(EvHandle);
  end;

  Sleep(1200);
end;
