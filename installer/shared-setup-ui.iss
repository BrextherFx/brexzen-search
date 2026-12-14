[Code]
var
  LogoImg: TBitmapImage;
  HeroTitleLbl: TLabel;
  HeroSubLbl: TLabel;
  ProgressTrack: TPanel;
  ProgressFill: TPanel;
  AutoStarted: Boolean;

function PostMessageW(hWnd: HWND; Msg: Cardinal; wParam, lParam: Longint): Boolean;
  external 'PostMessageW@user32.dll stdcall';

function IsDarkTheme: Boolean;
var
  Val: Cardinal;
begin
  Result := False;
  if RegQueryDWordValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Themes\Personalize', 'AppsUseLightTheme', Val) then
    Result := (Val = 0);
end;

procedure InitializeWizard();
var
  OldW, OldH, W, H: Integer;
  Dark: Boolean;
  TextColor, MutedColor, TrackColor, FillColor, BgColor: TColor;
  LogoFile: String;
begin
  AutoStarted := False;
  Dark := IsDarkTheme;
  if Dark then begin
    BgColor := $00191210;
    TextColor := $00FAF8F5;
    MutedColor := $00B8A89A;
    TrackColor := $00382B27;
    FillColor := $00F88C81;
    LogoFile := 'wizard-logo-dark.bmp';
  end else begin
    BgColor := $00FFFFFF;
    TextColor := $001B140F;
    MutedColor := $006E6359;
    TrackColor := $00EAE5E1;
    FillColor := $00241A16;
    LogoFile := 'wizard-logo-light.bmp';
  end;

  ExtractTemporaryFile(LogoFile);

  OldW := WizardForm.ClientWidth;
  OldH := WizardForm.ClientHeight;
  W := ScaleX(380);
  H := ScaleY(430);
  WizardForm.ClientWidth := W;
  WizardForm.ClientHeight := H;
  WizardForm.Left := WizardForm.Left + ((OldW - W) div 2);
  WizardForm.Top := WizardForm.Top + ((OldH - H) div 2);
  WizardForm.BorderStyle := bsSingle;
  WizardForm.BorderIcons := [biSystemMenu, biMinimize];
  WizardForm.Caption := '{#MyAppName} Setup';
  WizardForm.Color := BgColor;
  WizardForm.Font.Name := 'Segoe UI';

  WizardForm.OuterNotebook.SetBounds(-4000, -4000, 10, 10);
  WizardForm.NextButton.SetBounds(-2000, -2000, 80, 28);
  WizardForm.BackButton.SetBounds(-2000, -2000, 80, 28);
  WizardForm.CancelButton.SetBounds(-2000, -2000, 80, 28);
  WizardForm.Bevel.Visible := False;
  WizardForm.Bevel1.Visible := False;
  WizardForm.BeveledLabel.Visible := False;

  LogoImg := TBitmapImage.Create(WizardForm);
  LogoImg.Parent := WizardForm;
  LogoImg.Stretch := True;
  LogoImg.SetBounds((W - ScaleX(116)) div 2, ScaleY(74), ScaleX(116), ScaleY(116));
  LogoImg.Bitmap.LoadFromFile(ExpandConstant('{tmp}\') + LogoFile);

  HeroTitleLbl := TLabel.Create(WizardForm);
  HeroTitleLbl.Parent := WizardForm;
  HeroTitleLbl.Transparent := True;
  HeroTitleLbl.AutoSize := False;
  HeroTitleLbl.Alignment := taCenter;
  HeroTitleLbl.WordWrap := True;
  HeroTitleLbl.Font.Name := 'Segoe UI';
  HeroTitleLbl.Font.Size := 19;
  HeroTitleLbl.Font.Style := [fsBold];
  HeroTitleLbl.Font.Color := TextColor;
  HeroTitleLbl.Caption := 'Installing...';
  HeroTitleLbl.SetBounds(ScaleX(24), ScaleY(216), W - ScaleX(48), ScaleY(36));

  HeroSubLbl := TLabel.Create(WizardForm);
  HeroSubLbl.Parent := WizardForm;
  HeroSubLbl.Transparent := True;
  HeroSubLbl.AutoSize := False;
  HeroSubLbl.Alignment := taCenter;
  HeroSubLbl.WordWrap := True;
  HeroSubLbl.Font.Name := 'Segoe UI';
  HeroSubLbl.Font.Size := 10;
  HeroSubLbl.Font.Color := MutedColor;
  HeroSubLbl.Caption := 'Preparing your new browser!';
  HeroSubLbl.SetBounds(ScaleX(32), ScaleY(256), W - ScaleX(64), ScaleY(32));

  ProgressTrack := TPanel.Create(WizardForm);
  ProgressTrack.Parent := WizardForm;
  ProgressTrack.ParentBackground := False;
  ProgressTrack.BevelOuter := bvNone;
  ProgressTrack.Color := TrackColor;
  ProgressTrack.SetBounds((W - ScaleX(236)) div 2, ScaleY(316), ScaleX(236), ScaleY(3));

  ProgressFill := TPanel.Create(ProgressTrack);
  ProgressFill.Parent := ProgressTrack;
  ProgressFill.ParentBackground := False;
  ProgressFill.BevelOuter := bvNone;
  ProgressFill.Color := FillColor;
  ProgressFill.SetBounds(0, 0, ScaleX(28), ProgressTrack.Height);
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) or (PageID = wpSelectComponents) or
            (PageID = wpSelectProgramGroup) or (PageID = wpSelectTasks) or
            (PageID = wpReady) or (PageID = wpPreparing);
end;

procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpWelcome) and (not AutoStarted) then begin
    AutoStarted := True;
    HeroTitleLbl.Caption := 'Installing...';
    HeroSubLbl.Caption := 'Preparing your new browser!';
    PostMessageW(WizardForm.NextButton.Handle, $00F5, 0, 0);
  end else if CurPageID = wpInstalling then begin
    HeroTitleLbl.Caption := 'Installing...';
    HeroSubLbl.Caption := 'Preparing your new browser!';
  end;
end;

procedure CurInstallProgressChanged(CurProgress, MaxProgress: Integer);
var
  FillW: Integer;
begin
  if MaxProgress > 0 then begin
    FillW := (ProgressTrack.Width * CurProgress) div MaxProgress;
    if (FillW < ScaleX(28)) and (CurProgress > 0) then FillW := ScaleX(28);
    if FillW > ProgressTrack.Width then FillW := ProgressTrack.Width;
    ProgressFill.Width := FillW;
  end;
end;
