; Inno Setup skripta za MW-315 instaler (https://jrsoftware.org/isinfo.php).
; Kompajliranje: ISCC.exe /DExe=<putanja do mw315-rs.exe> installer\mw315.iss
; Instalira se samo za trenutnog korisnika (%LOCALAPPDATA%\Programs\MW315), bez administratorskih prava,
; pa program i dalje moze da cuva podesavanja (mw315.json) pored sebe.

#define Naziv "MW-315"
#define Verzija "0.2.0"
#ifndef Exe
  #define Exe "..\target\x86_64-pc-windows-gnullvm\release\mw315-rs.exe"
#endif

[Setup]
AppId={{6F1D3C2A-8B4E-4A57-9C31-3150A1B2C3D4}
AppName={#Naziv}
AppVersion={#Verzija}
AppVerName={#Naziv} {#Verzija}
AppPublisher=jovanm02
AppPublisherURL=https://github.com/jovanm02/ms-whisper-mw315
AppSupportURL=https://github.com/jovanm02/ms-whisper-mw315/issues
AppUpdatesURL=https://github.com/jovanm02/ms-whisper-mw315/releases
DefaultDirName={autopf}\MW315
DefaultGroupName={#Naziv}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
LicenseFile=..\LICENSE
OutputDir=..\dist
OutputBaseFilename=MW315-Setup-{#Verzija}
SetupIconFile=..\assets\ikona\ikona.ico
UninstallDisplayIcon={app}\MW315.exe
UninstallDisplayName={#Naziv}
AppMutex=MW315_Podesavanja_Rust
CloseApplications=yes
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "autostart"; Description: "Start MW-315 with Windows (in the tray)"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#Exe}"; DestDir: "{app}"; DestName: "MW315.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Naziv}"; Filename: "{app}\MW315.exe"
Name: "{autodesktop}\{#Naziv}"; Filename: "{app}\MW315.exe"; Tasks: desktopicon

[Registry]
; ista vrednost koju program upisuje kad se u njemu ukljuci "Pokreni sa Windows-om"
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "MW315"; ValueData: """{app}\MW315.exe"" --tray"; Tasks: autostart; Flags: uninsdeletevalue

[Run]
Filename: "{app}\MW315.exe"; Description: "{cm:LaunchProgram,{#Naziv}}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/f /im MW315.exe"; Flags: runhidden; RunOnceId: "ZatvoriMW315"

[UninstallDelete]
Type: files; Name: "{app}\mw315.json"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  // autostart je mogao da ukljuci i sam program, pa se brise u svakom slucaju
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'MW315');
end;
