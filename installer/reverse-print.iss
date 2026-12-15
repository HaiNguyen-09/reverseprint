#define MyAppName "Reverse Print"
#define MyAppVersion "1.0.0"
#define MyAppPublisher "h_nguynn0"
#define MyAppExeName "reverse-print.exe"

[Setup]
AppId={{8F3B9C1A-4E21-4D88-9F12-6C5A7B3E9104}
AppName={#MyAppName}
AppVerName={#MyAppName}
AppVersion={#MyAppVersion}
AppPublisher={#MyAppPublisher}
DefaultDirName={autopf}\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
DisableDirPage=yes
OutputDir=..\dist
OutputBaseFilename=ReversePrintSetup
SetupIconFile=..\assets\reverse-print.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=commandline dialog
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Files]
Source: "..\target\release\{#MyAppExeName}"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\scripts\setup-printer.ps1"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"

[Run]
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\setup-printer.ps1"" -Action Install"; Flags: runhidden waituntilterminated; StatusMsg: "Registering Reverse Print virtual printer..."
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName} in system tray"; Flags: nowait postinstall runasoriginaluser skipifsilent

[UninstallRun]
Filename: "taskkill.exe"; Parameters: "/IM {#MyAppExeName} /F"; Flags: runhidden waituntilterminated; RunOnceId: "KillReversePrint"
Filename: "reg.exe"; Parameters: "delete ""HKCU\Software\Microsoft\Windows\CurrentVersion\Run"" /v ReversePrint /f"; Flags: runhidden waituntilterminated; RunOnceId: "CleanRunReg"
Filename: "powershell.exe"; Parameters: "-NoProfile -ExecutionPolicy Bypass -File ""{app}\setup-printer.ps1"" -Action Uninstall"; Flags: runhidden waituntilterminated; RunOnceId: "RemoveVirtualPrinter"
