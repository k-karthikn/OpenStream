#ifndef AppVersion
  #error AppVersion must be provided
#endif
#ifndef BundleDir
  #error BundleDir must be provided
#endif
#ifndef OutputDir
  #error OutputDir must be provided
#endif

[Setup]
AppId={{7C2D6816-474E-4C50-94E5-85B16D863E1A}
AppName=OpenStream
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\OpenStream
DefaultGroupName=OpenStream
PrivilegesRequired=lowest
OutputDir={#OutputDir}
OutputBaseFilename=openstream-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
UninstallDisplayIcon={app}\openstream.exe

[Files]
Source: "{#BundleDir}\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\OpenStream"; Filename: "{app}\openstream.exe"

[Run]
Filename: "{app}\openstream.exe"; Description: "Launch OpenStream"; Flags: nowait postinstall skipifsilent
