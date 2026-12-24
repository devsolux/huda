; The per-user installer. scripts/package_desktop.py compiles it and gives it every value below.
;
; SoluxHub starts it with /S /VERYSILENT /SUPPRESSMSGBOXES /NORESTART /CURRENTUSER, and with
; /UPDATE for an update. Inno Setup ignores the switches it does not know (/S and /UPDATE).
#ifndef AppVersion
  #error "Run scripts/package_desktop.py; do not invent a product version"
#endif
[Setup]
AppId={#AppIdentifier}
AppName=Huda
AppVersion={#AppVersion}
AppPublisher=DevSolux
; The folder is the same for every version, so nobody is asked for one.
DefaultDirName={localappdata}\Programs\Huda
DisableDirPage=yes
DefaultGroupName=Huda
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed={#Architecture}
ArchitecturesInstallIn64BitMode={#Architecture}
OutputDir={#OutputDir}
OutputBaseFilename={#OutputName}
SetupIconFile={#StageDir}\huda.ico
UninstallDisplayIcon={app}\huda-desktop.exe
LicenseFile={#StageDir}\LICENSE
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; A program that still runs is never ended. Its file cannot be replaced, so Setup then fails.
CloseApplications=no
RestartApplications=no
; Only with Authenticode: the folder with the uninstaller that the release has signed.
#ifdef UninstallerDir
SignedUninstaller=yes
SignedUninstallerDir={#UninstallerDir}
#endif

[Files]
Source: "{#StageDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\Huda"; Filename: "{app}\huda-desktop.exe"; AppUserModelID: "{#AppIdentifier}"

; SoluxHub finds the installed app only through this key. Setup writes it after all files.
[Registry]
Root: HKCU; Subkey: "Software\SoluxHub\Apps\{#AppIdentifier}"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\SoluxHub\Apps\{#AppIdentifier}"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"
Root: HKCU; Subkey: "Software\SoluxHub\Apps\{#AppIdentifier}"; ValueType: string; ValueName: "Program"; ValueData: "{app}\huda-desktop.exe"

; Deliberately no Run/startup task, no service, no profile deletion and no auto-launch after install.
[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Value, ExecutablePath: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    ExecutablePath := Lowercase(ExpandConstant('{app}\huda-desktop.exe'));
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', '{#AppIdentifier}', Value) then
    begin
      Value := Lowercase(Value);
      { Remove only this installation's per-user login entry, not an entry pointing elsewhere. }
      if (Pos('"' + ExecutablePath + '"', Value) = 1) or
         (Pos(ExecutablePath + ' ', Value) = 1) or (Value = ExecutablePath) then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', '{#AppIdentifier}');
    end;
  end;
end;
