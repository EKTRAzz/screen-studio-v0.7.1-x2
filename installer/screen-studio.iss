; Optional Inno Setup >= 6.3.0 installer (required for x64compatible). Run scripts/package.ps1 first with default output.
[Setup]
AppId={{9FBC2DA7-B5A4-42DB-8CBE-D0F8312D708A}
AppName=Screen Studio (Experimental)
AppVersion=0.7.1
DefaultDirName={localappdata}\Programs\Screen Studio
DefaultGroupName=Screen Studio
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=Screen-Studio-0.7.1-Setup
Compression=lzma2
SolidCompression=yes
UninstallDisplayIcon={app}\screen-studio.exe
[Files]
Source: "..\dist\Screen-Studio-0.7.1-win-x64\screen-studio.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Screen-Studio-0.7.1-win-x64\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\dist\Screen-Studio-0.7.1-win-x64\phase7.md"; DestDir: "{app}"; Flags: ignoreversion
[Icons]
Name: "{group}\Screen Studio"; Filename: "{app}\screen-studio.exe"
