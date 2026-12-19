#define AppName "BuildFlow Capture"
#define AppVersion "0.2.0"
[Setup]
AppId=BuildFlowCapture
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\BuildFlow Capture
DefaultGroupName=BuildFlow Capture
PrivilegesRequired=lowest
DisableProgramGroupPage=yes
OutputDir=..\..\desktop-package
OutputBaseFilename=BuildFlow-Capture-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
[Files]
Source: "..\..\desktop-package\BuildFlow-Capture.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\desktop-package\LICENSE.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\desktop-package\THIRD_PARTY_NOTICES.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\desktop-package\TRADEMARKS.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\desktop-package\README.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{autoprograms}\BuildFlow Capture"; Filename: "{app}\BuildFlow-Capture.exe"
[Run]
Filename: "{app}\BuildFlow-Capture.exe"; Description: "Launch BuildFlow Capture"; Flags: nowait postinstall skipifsilent
