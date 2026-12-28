#ifndef Version
  #define Version "0.1.0"
#endif

[Setup]
AppId={{8F2B6C1E-4A7D-4E9B-9C3A-5D1F7B2E8A44}
AppName=Vexil
AppVersion={#Version}
AppPublisher=Vexil
DefaultDirName={localappdata}\Programs\Vexil
PrivilegesRequired=lowest
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..
OutputBaseFilename=Vexil-Setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
SetupIconFile=..\launcher\assets\vexil.ico
UninstallDisplayIcon={app}\Vexil.exe

[Languages]
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\vexil-launcher.exe"; DestDir: "{app}"; DestName: "Vexil.exe"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Vexil deinstallieren"; Filename: "{uninstallexe}"
Name: "{autoprograms}\Vexil"; Filename: "{app}\Vexil.exe"
Name: "{autodesktop}\Vexil"; Filename: "{app}\Vexil.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Vexil.exe"; Flags: nowait; Check: WizardSilent
Filename: "{app}\Vexil.exe"; Description: "{cm:LaunchProgram,Vexil}"; Flags: nowait postinstall skipifsilent

[Code]
procedure CurUninstallStepChanged(Step: TUninstallStep);
var Data: String;
begin
  Data := ExpandConstant('{userappdata}\Vexil');
  if (Step = usPostUninstall) and not UninstallSilent and DirExists(Data) then
    if MsgBox('Auch Mods, Einstellungen und Welten aus Vexil löschen?', mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
      DelTree(Data, True, True, True);
end;
