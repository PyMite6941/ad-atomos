; Inno Setup script for the Windows installer. Built by .github/workflows/release.yml
; (APP_VERSION comes from the git tag). Per-user install: no administrator rights needed.

#define AppVersion GetEnv("APP_VERSION")

[Setup]
AppId={{6E0B8F52-3C0D-4B7B-9E55-7A41D2C9F0A6}
AppName=Ad Atomos
AppVersion={#AppVersion}
AppPublisher=PyMite6941
AppPublisherURL=https://ad-atomos.vercel.app
AppSupportURL=https://ad-atomos.vercel.app
AppCopyright=Copyright (C) 2026 PyMite6941
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Ad Atomos
AppVerName=Ad Atomos {#AppVersion}
DefaultDirName={localappdata}\Programs\Ad Atomos
DefaultGroupName=Ad Atomos
SetupIconFile=ad-atomos.ico
UninstallDisplayIcon={app}\ad-atomos.exe
OutputDir=..\..\dist
OutputBaseFilename=Ad-Atomos-Setup
LicenseFile=..\..\LICENSE
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
DisableProgramGroupPage=yes
WizardStyle=modern

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\..\dist\Ad-Atomos\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
; The Start menu shortcut is what you right-click to "Pin to taskbar" / "Pin to Start".
Name: "{autoprograms}\Ad Atomos"; Filename: "{app}\ad-atomos.exe"; WorkingDir: "{app}"; Comment: "Seven microscopic worlds to set up and watch"
Name: "{autodesktop}\Ad Atomos"; Filename: "{app}\ad-atomos.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\ad-atomos.exe"; Description: "Start Ad Atomos"; Flags: nowait postinstall skipifsilent

; User data (environments, settings) lives in %LOCALAPPDATA%\Ad Atomos,
; outside {app}, so updating or uninstalling never deletes it.
