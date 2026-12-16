#ifndef MyAppVersion
#define MyAppVersion "1.0.49"
#endif
#define MyAppName "Brexzen Search"
#define MyAppPublisher "Brexzen Search Contributors"
#define MyAppExeName "BrexzenSearch.exe"
#define MyAppProgId "BrexzenSearchHTML"
#define MyAppSetupSubtitle "Fast, private browser for focus."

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
DisableDirPage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
WizardImageFile=
WizardSmallImageFile=
WizardBackImageFile=assets\wizard-bg-light.png
WizardBackImageFileDynamicDark=assets\wizard-bg-dark.png
WizardBackColor=#FFFFFF
WizardBackColorDynamicDark=#101219
WizardImageBackColor=#FFFFFF
WizardImageBackColorDynamicDark=#101219
WizardBackImageOpacity=255
WizardImageStretch=yes
WizardSizePercent=100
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
WelcomeLabel1=Brexzen Search
WelcomeLabel2=Fast, private browser built for calm focus.
FinishedHeadingLabel=You're all set!
FinishedLabelNoIcons=Brexzen Search has been installed.
FinishedLabel=Brexzen Search is ready to browse.
BeveledLabel=

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Dirs]
Name: "{app}"; Permissions: users-readexec

[Files]
Source: "..\publish\win-x64\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs
Source: "assets\wizard-logo-light.bmp"; Flags: dontcopy
Source: "assets\wizard-logo-dark.bmp"; Flags: dontcopy

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"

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
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".doc"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".docx"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".odt"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".rtf"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xls"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xlsx"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xlsm"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xlsb"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ods"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".csv"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".tsv"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".ppt"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".pptx"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".odp"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".epub"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".md"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".txt"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".json"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities\FileAssociations"; ValueType: string; ValueName: ".xml"; ValueData: "{#MyAppProgId}"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "Brexzen Search"; ValueData: "Software\Clients\StartMenuInternet\BrexzenSearch\Capabilities"; Flags: uninsdeletevalue

[Run]
Filename: "icacls.exe"; Parameters: """{app}"" /grant ""*S-1-15-2-1:(OI)(CI)(RX)"" /grant ""*S-1-15-2-2:(OI)(CI)(RX)"" /grant ""*S-1-5-32-545:(OI)(CI)(RX)"" /T /Q"; Flags: runhidden waituntilterminated
Filename: "{app}\{#MyAppExeName}"; Flags: nowait skipifsilent
Filename: "{app}\{#MyAppExeName}"; Check: ShouldRelaunchAfterSilent; Flags: nowait runasoriginaluser

#include "shared-setup-ui.iss"

function ShouldRelaunchAfterSilent: Boolean;
begin
  Result := (ExpandConstant('{param:RELAUNCH|0}') = '1');
end;
