; WaveForm: the app, which is its own engine, with ffmpeg and Microsoft's C++ runtime, installed for the
; current user (no administrator rights), so it can update itself silently and write its settings and looks
; beside itself.
#define AppName "WaveForm"
#define ExeName "WaveForm.exe"
#ifndef AppVersion
#define AppVersion "0.0.0.0"
#endif
#ifndef SourceDir
#define SourceDir "..\ui\target\publish\WaveForm"
#endif
#ifndef OutputDir
#define OutputDir "..\artifacts"
#endif

[Setup]
AppId={{CDB32D2B-8009-4F78-81FF-B4CC48F9D486}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=StaticTrapeze
AppPublisherURL=https://github.com/rockenrooster/WaveForm
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
OutputDir={#OutputDir}
OutputBaseFilename=WaveForm-Setup
SetupIconFile=..\ui\assets\WaveForm.ico
UninstallDisplayIcon={app}\{#ExeName}
LicenseFile=..\LICENSE
Compression=lzma2/ultra64
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
; python.exe: the engine of versions up to 0.1.0.74, when one of them is updated.
CloseApplicationsFilter={#ExeName},python.exe,ffmpeg.exe
RestartApplications=no
VersionInfoVersion={#AppVersion}
VersionInfoCompany=StaticTrapeze
VersionInfoDescription={#AppName} Setup
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional icons:"; Flags: checkedonce

[InstallDelete]
; The program's own folders are replaced whole, so a file a new version no longer has (a retired
; scene; the Python engine and its Python, up to 0.1.0.74) cannot linger. user.json, looks.json,
; state.json and output\ are the owner's and are never touched.
Type: filesandordirs; Name: "{app}\stviz"
Type: filesandordirs; Name: "{app}\shaders"
Type: filesandordirs; Name: "{app}\runtime"
Type: files; Name: "{app}\requirements.txt"

[Files]
Source: "{#SourceDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#ExeName}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#ExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#ExeName}"; Description: "Launch {#AppName}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#ExeName}"; Flags: nowait skipifnotsilent

[UninstallDelete]
; What the engine wrote that is not the owner's: the analysis cache.
Type: filesandordirs; Name: "{app}\.cache"
