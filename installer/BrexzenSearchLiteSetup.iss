#ifndef MyAppVersion
#define MyAppVersion "1.0.45"
#endif
#define MyAppName "Brexzen Search Lite"
#define MyAppPublisher "Brexzen Search Contributors"
#define MyAppExeName "BrexzenSearchLite.exe"
#define MyAppProgId "BrexzenSearchLiteHTML"

[Setup]
AppId={{91F2C53A-1D0B-4B99-8C2E-6E40A19F8801}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL=https://github.com/BrextherFx/brexzen-search
AppSupportURL=https://github.com/BrextherFx/brexzen-search/releases
VersionInfoVersion={#MyAppVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} Lightweight WebView2 Browser Setup
VersionInfoTextVersion={#MyAppVersion}
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppVersion}
VersionInfoCopyright=Copyright (c) 2026 Brexzen Search Contributors
VersionInfoOriginalFileName=BrexzenSearchLiteSetup-{#MyAppVersion}-win-x64.exe
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
UsePreviousPrivileges=no
CloseApplications=yes
CloseApplicationsFilter=*.exe
RestartApplications=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=BrexzenSearchLiteSetup-{#MyAppVersion}-win-x64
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

[Messages]
WelcomeLabel1=Welcome to Brexzen Search Lite
WelcomeLabel2=This wizard installs Brexzen Search Lite {#MyAppVersion} — ultra-compact (~4 MB) spatial browsing powered by Microsoft Edge WebView2.%n%nClick Next to install cleanly in seconds.
FinishedHeadingLabel=Brexzen Search Lite is Ready
FinishedLabelNoIcons=Brexzen Search Lite {#MyAppVersion} has been installed on your computer.
FinishedLabel=Brexzen Search Lite {#MyAppVersion} has been installed cleanly. Launch now to mint your 3D Member ID Pass.
BeveledLabel=Brexzen Search Lite v{#MyAppVersion} · WebView2 Edition

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Dirs]
Name: "{app}"; Permissions: users-readexec

[Files]
Source: "..\publish\win-x64-lite\*"; DestDir: "{app}"; Flags: ignoreversion recursesubdirs createallsubdirs

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"
Name: "{group}\Uninstall {#MyAppName}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; IconFilename: "{app}\{#MyAppExeName}"; Tasks: desktopicon

[Run]
Filename: "icacls.exe"; Parameters: """{app}"" /grant ""*S-1-15-2-1:(OI)(CI)(RX)"" /grant ""*S-1-15-2-2:(OI)(CI)(RX)"" /grant ""*S-1-5-32-545:(OI)(CI)(RX)"" /T /Q"; Flags: runhidden waituntilterminated
Filename: "{app}\{#MyAppExeName}"; Description: "{cm:LaunchProgram,{#StringChange(MyAppName, '&', '&&')}}"; Flags: nowait postinstall skipifsilent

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
