#ifndef MyAppVersion
#define MyAppVersion "1.0.45"
#endif
#define MyAppName "Brexzen Search"
#define MyAppPublisher "Brexzen Search Contributors"
#define MyAppExeName "BrexzenSearch.exe"
#define MyAppProgId "BrexzenSearchHTML"

[Setup]
AppId={{8D6E4A29-9F1B-4C7A-B10E-2A7742B8F022}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/BrextherFx/brexzen-search
AppSupportURL=https://github.com/BrextherFx/brexzen-search/releases
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} Chromium Browser Setup
VersionInfoTextVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoCopyright=Copyright (c) 2026 Brexzen Search Contributors
VersionInfoOriginalFileName=BrexzenSearchSetup-{#MyAppVersion}-win-x64.exe
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
UsePreviousPrivileges=no
CloseApplications=yes
CloseApplicationsFilter=*.exe,*.dll
RestartApplications=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=BrexzenSearchSetup-{#MyAppVersion}-win-x64
SetupIconFile=..\assets\icons\Search.ico
UninstallDisplayIcon={app}\{#MyAppExeName},0
DisableWelcomePage=no
WizardImageFile=assets\wizard-light.bmp,assets\wizard-light-200.bmp
WizardImageFileDynamicDark=assets\wizard-dark.bmp,assets\wizard-dark-200.bmp
WizardSmallImageFile=assets\wizard-small.png,assets\wizard-small-200.png
WizardSmallImageFileDynamicDark=assets\wizard-small.png,assets\wizard-small-200.png
WizardBackImageFile=assets\wizard-bg-light.png
WizardBackImageFileDynamicDark=assets\wizard-bg-dark.png
WizardBackColor=#F4F6FB
WizardBackColorDynamicDark=#0B0E18
WizardImageBackColor=#F4F6FB
WizardImageBackColorDynamicDark=#0B0E18
WizardBackImageOpacity=235
WizardImageStretch=yes
Compression=lzma2/ultra64
LZMAUseSeparateProcess=yes
SolidCompression=yes
WizardStyle=modern dynamic polar hidebevels includetitlebar
MinVersion=10.0.17763
#ifdef SignToolCmd
SignedUninstaller=yes
SignTool={#SignToolCmd}
#endif

[Messages]
WelcomeLabel1=Welcome to Brexzen Search
WelcomeLabel2=This wizard installs Brexzen Search {#MyAppVersion} — a fast, private, spatial Chromium browser built with Rust & React.%n%nClick Next to install your Glass Edition workspace.
FinishedHeadingLabel=Brexzen Search is Ready
FinishedLabelNoIcons=Brexzen Search {#MyAppVersion} has been installed on your computer.
FinishedLabel=Brexzen Search {#MyAppVersion} has been installed cleanly. Launch now to mint your 3D Member ID Pass.
BeveledLabel=Brexzen Search v{#MyAppVersion} · Glass Edition

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
Name: "{app}"; Permissions: users-readexec

[Files]
Source: "..\publish\win-x64\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Classes\{#MyAppProgId}"; ValueType: string; ValueName: ""; ValueData: "Brexzen Search Web Document"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\{#MyAppProgId}\DefaultIcon"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"",0"
Root: HKCU; Subkey: "Software\Classes\{#MyAppProgId}\shell\open\command"; ValueType: string; ValueName: ""; ValueData: """{app}\{#MyAppExeName}"" ""%1"""
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch"; ValueType: string; ValueName: ""; ValueData: "Brexzen Search"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "Brexzen Search"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "Fast, private Chromium-powered Space browser built with Rust & React"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: """{app}\{#MyAppExeName}"",0"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\URLAssociations"; ValueType: string; ValueName: "http"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\URLAssociations"; ValueType: string; ValueName: "https"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\URLAssociations"; ValueType: string; ValueName: "mailto"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".html"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".htm"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pdf"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Brexzen Search"; ValueData: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities"; Flags: uninsdeletevalue

[Run]
Filename: "icacls.exe"; Parameters: """{app}"" /grant ""*S-1-15-2-1:(OI)(CI)(RX)"" /grant ""*S-1-15-2-2:(OI)(CI)(RX)"" /grant ""*S-1-5-32-545:(OI)(CI)(RX)"" /T /Q"; Flags: runhidden waituntilterminated
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent
Filename: "{app}\{#MyAppExeName}"; Check: ShouldRelaunchAfterSilent; Flags: nowait runasoriginaluser

[Code]
procedure InitializeWizard();
begin
  WizardForm.Font.Name := 'Segoe UI';
  WizardForm.WelcomeLabel1.Font.Name := 'Segoe UI';
  WizardForm.WelcomeLabel1.Font.Size := 17;
  WizardForm.WelcomeLabel1.Font.Style := [fsBold];
  WizardForm.FinishedHeadingLabel.Font.Name := 'Segoe UI';
  WizardForm.FinishedHeadingLabel.Font.Size := 17;
  WizardForm.FinishedHeadingLabel.Font.Style := [fsBold];
  WizardForm.PageNameLabel.Font.Name := 'Segoe UI';
  WizardForm.PageNameLabel.Font.Size := 11;
  WizardForm.PageNameLabel.Font.Style := [fsBold];
end;

function ShouldRelaunchAfterSilent: Boolean;
begin
  Result := (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;
