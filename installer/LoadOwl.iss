; LoadOwl per-user installer. The test build has its own files, shortcuts and registry.
#define Repository "https://github.com/loadowl/LoadOwl"
#ifndef TestName
  #define Product "LoadOwl"
  #define RunKey "Software\Microsoft\Windows\CurrentVersion\Run"
#else
  #define Product TestName
  #define RunKey "Software\" + Product + "\Run"
#endif

[Setup]
AppId={#Product}
AppName={#Product}
AppVersion={#Version}
AppPublisher=Azad Shaikh
AppPublisherURL={#Repository}
AppSupportURL={#Repository}/issues
AppUpdatesURL={#Repository}/releases/latest
VersionInfoVersion={#NumericVersion}
VersionInfoProductVersion={#NumericVersion}
VersionInfoProductTextVersion={#Version}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
DefaultDirName={localappdata}\Programs\{#Product}
UsePreviousAppDir=no
UsePreviousTasks=no
DisableDirPage=yes
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableReadyPage=yes
DisableFinishedPage=yes
DisableStartupPrompt=yes
UninstallDisplayIcon={app}\loadowl.exe
SetupIconFile=..\assets\brand\loadowl.ico
WizardStyle=modern dynamic
WizardSizePercent=110,100
WizardSmallImageFile=..\assets\brand\icons\64.png
Compression=lzma2
SolidCompression=yes
OutputBaseFilename=LoadOwl-Setup
AppMutex=Local\{#Product}.SingleInstance
CloseApplications=no
RestartApplications=no

[Messages]
ButtonNext=&Install
WizardSelectTasks=Install LoadOwl
SelectTasksDesc=Your PC's vitals, right on the taskbar.
SelectTasksLabel2=Track CPU, GPU and RAM usage, temperatures and network speeds.%nClick the widget for live graphs. Your readings stay on this PC.
SetupAppRunningError=Please choose Exit LoadOwl from the widget menu and confirm, then click OK to continue.

[Tasks]
Name: "startup"; GroupDescription: "Installation options"; Description: "Start with Windows"; Check: StartByDefault
Name: "startup"; GroupDescription: "Installation options"; Description: "Start with Windows"; Flags: unchecked; Check: not StartByDefault
Name: "desktop"; GroupDescription: "Installation options"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "{#Payload}\loadowl.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\loadowl.exe.sha256"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Payload}\THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\{#Product}"; Filename: "{app}\loadowl.exe"; WorkingDir: "{app}"
Name: "{userdesktop}\{#Product}"; Filename: "{app}\loadowl.exe"; WorkingDir: "{app}"; Tasks: desktop

[Registry]
; Prevent the portable first-run logic from re-enabling an unchecked option.
Root: HKCU; Subkey: "Software\{#Product}"; ValueType: dword; ValueName: "StartupInitialized"; ValueData: "1"
Root: HKCU; Subkey: "{#RunKey}"; ValueType: string; ValueName: "LoadOwl"; ValueData: """{app}\loadowl.exe"""; Tasks: startup

#ifndef TestName
[Run]
Filename: "{app}\loadowl.exe"; WorkingDir: "{app}"; Flags: nowait skipifsilent
#endif

[Code]
procedure OpenRepository(Sender: TObject; const Link: string; LinkType: TSysLinkType);
var
  ErrorCode: Integer;
begin
  if (LinkType = sltURL) and (Link = '{#Repository}') then
    if not ShellExecAsOriginalUser('open', Link, '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode) then
      MsgBox('Open {#Repository} in your browser.', mbInformation, MB_OK);
end;

procedure InitializeWizard;
var
  Credit: TNewLinkLabel;
  Margin, IconSize: Integer;
begin
  { Keep the owl inside the header with equal vertical padding at any DPI. }
  WizardForm.ClientHeight := WizardForm.ClientHeight - ScaleY(52);
  Margin := WizardForm.PageDescriptionLabel.Left;
  IconSize := WizardForm.MainPanel.ClientHeight - 2 * ScaleY(12);
  with WizardForm.WizardSmallBitmapImage do
  begin
    Width := IconSize;
    Height := IconSize;
    Top := ScaleY(12);
    Left := WizardForm.MainPanel.ClientWidth - Margin - Width;
  end;

  with WizardForm.PageNameLabel do
  begin
    Left := Margin;
    Width := WizardForm.WizardSmallBitmapImage.Left - Left - ScaleX(12);
    Font.Size := Font.Size + 3;
    AdjustHeight;
  end;
  WizardForm.PageDescriptionLabel.Width := WizardForm.PageNameLabel.Width;
  WizardForm.PageDescriptionLabel.Top :=
    WizardForm.PageNameLabel.Top + WizardForm.PageNameLabel.Height + ScaleY(2);

  Credit := TNewLinkLabel.Create(WizardForm);
  Credit.AutoSize := False;
  Credit.Parent := WizardForm.SelectTasksPage;
  Credit.UseVisualStyle := HighContrastActive;
  Credit.Caption := 'Created by Azad Shaikh    |    <a href="{#Repository}">Explore LoadOwl on GitHub</a>';
  Credit.OnLinkClick := @OpenRepository;
  Credit.TabStop := True;
  Credit.Left := WizardForm.SelectTasksLabel.Left;
  Credit.Width := WizardForm.SelectTasksLabel.Width;
  Credit.AdjustHeight;
  Credit.Top := WizardForm.SelectTasksPage.ClientHeight - Credit.Height - ScaleY(6);
  WizardForm.TasksList.Height := Credit.Top - WizardForm.TasksList.Top - ScaleY(10);
end;

function StartByDefault: Boolean;
begin
  Result := RegValueExists(HKCU, '{#RunKey}', 'LoadOwl') or
    not RegValueExists(HKCU, 'Software\{#Product}', 'StartupInitialized');
end;

procedure RemoveOwnedStartup;
var
  Command: String;
begin
  if RegQueryStringValue(HKCU, '{#RunKey}', 'LoadOwl', Command) and
     (CompareText(RemoveQuotes(Trim(Command)), ExpandConstant('{app}\loadowl.exe')) = 0) then
    RegDeleteValue(HKCU, '{#RunKey}', 'LoadOwl');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and not WizardIsTaskSelected('startup') then
    RemoveOwnedStartup;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
    RemoveOwnedStartup;
end;
