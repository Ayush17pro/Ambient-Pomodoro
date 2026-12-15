; Ambient Pomodoro 1.0 — Inno Setup script.
;
; Per-user install, no administrator rights, no services, no startup entry.
; The application embeds its audio, fonts and icon, so the install is one EXE
; plus the licence files. User settings stay in %LOCALAPPDATA%\AmbientPomodoro
; and are never moved or reset by Setup.
;
; Build with installer\build-installer.ps1, or directly:
;   ISCC.exe /DMyAppVersion=1.0 /DMyAppFullVersion=1.0.0 ^
;            /DAppExePath=..\target\x86_64-pc-windows-msvc\release\ambient-pomodoro.exe ^
;            installer\AmbientPomodoro.iss

#ifndef MyAppVersion
  #define MyAppVersion "1.0"
#endif
#ifndef MyAppFullVersion
  #define MyAppFullVersion "1.0.0"
#endif
#ifndef AppExePath
  #define AppExePath "..\target\x86_64-pc-windows-msvc\release\ambient-pomodoro.exe"
#endif

; Stable identity: never change this AppId in future releases.
#define MyAppId "{{5C1F7A3D-9E24-4B6C-8F51-2D7A6B0C93E8}"
#define MyAppName "Ambient Pomodoro"
#define MyAppExeName "ambient-pomodoro.exe"
#define MyAppPublisher "Ambient Pomodoro"
; The mutex the Rust application creates in src/main.rs.
#define MyAppMutex "Local\AmbientPomodoro.SingleInstance"

[Setup]
AppId={#MyAppId}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
VersionInfoVersion={#MyAppFullVersion}.0
VersionInfoCompany={#MyAppPublisher}
VersionInfoDescription={#MyAppName} Setup
VersionInfoProductName={#MyAppName}
VersionInfoProductVersion={#MyAppFullVersion}
VersionInfoCopyright=MIT Licence

; Per-user install in the user's own profile: no elevation, no system folders.
DefaultDirName={localappdata}\Programs\Ambient Pomodoro
DefaultGroupName={#MyAppName}
PrivilegesRequired=lowest
UsePreviousAppDir=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0

; The user closes the app through its own controls; Setup only waits.
AppMutex={#MyAppMutex}
CloseApplications=no
RestartApplications=no

DisableProgramGroupPage=yes
DisableWelcomePage=no
AllowNoIcons=yes
WizardStyle=modern
WizardImageFile=assets\wizard.bmp
WizardSmallImageFile=assets\wizard-small.bmp
SetupIconFile=assets\app-icon.ico
UninstallDisplayIcon={app}\{#MyAppExeName}
UninstallDisplayName={#MyAppName}
LicenseFile=..\LICENSE

OutputDir=..\release\installer
OutputBaseFilename=Ambient-Pomodoro-Setup-{#MyAppFullVersion}-x64
Compression=lzma2/max
SolidCompression=yes
LZMANumBlockThreads=2

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel2=This will install [name/ver] on your computer.%n%nA minimalist Pomodoro timer with an offline ambient sound mixer.%n%nYour settings are stored separately and are not changed by Setup.
SetupAppRunningError=Setup has found that Ambient Pomodoro is running.%n%nClose the app first: right-click its tray icon, then choose Quit. Click OK to try again, or Cancel to stop Setup.

[Files]
Source: "{#AppExePath}"; DestDir: "{app}"; DestName: "{#MyAppExeName}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\ASSET_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
; Start Menu entry, always created. WorkingDir points at the install folder.
Name: "{autoprograms}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\{#MyAppExeName}"; Comment: "A minimalist Pomodoro timer with an offline ambient sound mixer"
; Desktop entry, only if the user ticks the box on the Shortcuts page.
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\{#MyAppExeName}"; WorkingDir: "{app}"; IconFilename: "{app}\{#MyAppExeName}"; Comment: "A minimalist Pomodoro timer with an offline ambient sound mixer"; Check: WantsDesktopShortcut

[Run]
Filename: "{app}\{#MyAppExeName}"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent

[UninstallDelete]
; Remove anything Setup itself did not copy, such as a stray log file.
Type: filesandordirs; Name: "{app}"

[Code]
var
  ShortcutsPage: TInputOptionWizardPage;

procedure InitializeWizard;
begin
  ShortcutsPage := CreateInputOptionPage(wpSelectDir,
    'Shortcuts',
    'Choose the shortcuts Setup will create',
    'Setup always adds Ambient Pomodoro to the Start Menu. You can also put a shortcut on your desktop.',
    True, False);
  ShortcutsPage.Add('Create a desktop shortcut');
  ShortcutsPage.Values[0] := True;
end;

function WantsDesktopShortcut: Boolean;
begin
  Result := ShortcutsPage.Values[0];
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  { On an upgrade, remove a desktop shortcut the user no longer wants. }
  if CurStep = ssInstall then
  begin
    if (ShortcutsPage <> nil) and (not ShortcutsPage.Values[0]) then
      DeleteFile(ExpandConstant('{autodesktop}\Ambient Pomodoro.lnk'));
  end;
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  ConfigDir: String;
begin
  if CurUninstallStep = usPostUninstall then
  begin
    ConfigDir := ExpandConstant('{localappdata}\AmbientPomodoro');
    if DirExists(ConfigDir) then
    begin
      if MsgBox('Also remove my settings and preferences?' + #13#10 + #13#10 +
                'Choose No to keep them for a future installation.' + #13#10 +
                'They are stored in:' + #13#10 + ConfigDir,
                mbConfirmation, MB_YESNO or MB_DEFBUTTON2) = IDYES then
        DelTree(ConfigDir, True, True, True);
    end;
  end;
end;
