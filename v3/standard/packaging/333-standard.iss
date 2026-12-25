; The Windows installer. Runs for one person with no administrator prompt: the
; programs go to the person's own program folder, the node's home to their
; profile, and the node starts at login from a startup entry of theirs
; (333-nano start, which the window runs). An update stops the node while it
; replaces the files and starts it again. The uninstaller stops every node of the
; app and removes their entries first, and leaves the home (identities, settings)
; alone: `333-nano uninstall data`, which the window runs, empties it before it
; starts the uninstaller.
; Compiled by `n333-pack windows`, which gives the paths and version in the environment.
#define Version GetEnv("N333_VERSION")
#define Source GetEnv("N333_SOURCE")
#define Icon GetEnv("N333_ICON")
#define Output GetEnv("N333_OUTPUT")

[Setup]
AppId={{3B33A3D3-5E1C-4F3A-9C33-0D3E5A3B3333}
AppName=333 Standard
AppVersion={#Version}
AppPublisher=333
AppPublisherURL=https://github.com/needmoretruth/333
PrivilegesRequired=lowest
DefaultDirName={autopf}\333 Standard
DisableProgramGroupPage=yes
DisableDirPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir={#Output}
OutputBaseFilename=333-Standard-windows-x86_64-setup
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\333-standard.ico
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ShowLanguageDialog=no
CloseApplications=yes

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ko"; MessagesFile: "compiler:Languages\Korean.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"
Name: "es"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"
Name: "ja"; MessagesFile: "compiler:Languages\Japanese.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"
; These three lie beside this script (languages/). Windows of another Chinese region
; takes the first of the two, so the one Hong Kong and Macau read is first.
Name: "zhHant"; MessagesFile: "ChineseTraditional.isl"
Name: "zhHans"; MessagesFile: "ChineseSimplified.isl"
Name: "eo"; MessagesFile: "Esperanto.isl"

; The modules of the version before, whose names carry its number, and its plugins.
[InstallDelete]
Type: files; Name: "{app}\modules\*"
Type: files; Name: "{app}\plugins\*"

[Files]
Source: "{#Source}\333-standard.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\333-nano.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\333-install.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\333-plugin.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Source}\esp32\*"; DestDir: "{app}\esp32"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Source}\modules\*"; DestDir: "{app}\modules"; Flags: ignoreversion
Source: "{#Source}\plugins\*"; DestDir: "{app}\plugins"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Source}\lyrebird.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Source}\snowflake-client.exe"; DestDir: "{app}"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Source}\licenses\*"; DestDir: "{app}\licenses"; Flags: ignoreversion skipifsourcedoesntexist
Source: "{#Icon}"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\333 Standard"; Filename: "{app}\333-standard.exe"; IconFilename: "{app}\333-standard.ico"; AppUserModelID: "dev.the333.standard"
Name: "{autodesktop}\333 Standard"; Filename: "{app}\333-standard.exe"; IconFilename: "{app}\333-standard.ico"

[Run]
Filename: "{app}\333-nano.exe"; Parameters: "start"; Flags: runhidden; Check: NodeWasOn
Filename: "{app}\333-standard.exe"; Description: "{cm:LaunchProgram,333 Standard}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\333-nano.exe"; Parameters: "stop all"; Flags: runhidden; RunOnceId: "StopNode"

[CustomMessages]
en.CloseFirst=333 Standard is open. Close its window, then press OK.
ko.CloseFirst=333 스탠다드가 열려 있습니다. 창을 닫은 뒤 확인을 누르십시오.

[Code]
// A running node holds 333-nano.exe and the bridge programs it started, and
// Windows refuses to replace a file in use. So an update stops the node first
// (which also removes its startup entry) and starts it again afterwards when it
// was set to start at login.
var
  WasOn: Boolean;

// Whether a program of the app runs: Windows opens none that does for writing.
function InUse(const Name: String): Boolean;
var
  F: TFileStream;
begin
  Result := False;
  if not FileExists(ExpandConstant('{app}\') + Name) then
    Exit;
  try
    F := TFileStream.Create(ExpandConstant('{app}\') + Name, fmOpenReadWrite or fmShareDenyNone);
    F.Free;
  except
    Result := True;
  end;
end;

// An update nobody saw goes on for some seconds after its installer: the new version
// (333-standard --settle) stops the node and starts it again. Another one that begins
// meanwhile, with no user to close anything, waits until that has ended.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code, Tries: Integer;
begin
  if WizardSilent then
    for Tries := 1 to 100 do begin
      if not InUse('333-standard.exe') then
        Break;
      Sleep(200);
    end;
  WasOn := RegValueExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', '333-nano');
  if FileExists(ExpandConstant('{app}\333-nano.exe')) then
    Exec(ExpandConstant('{app}\333-nano.exe'), 'stop', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;

function NodeWasOn: Boolean;
begin
  Result := WasOn;
end;

// Started by the window (333-nano uninstall), both end on their own in a moment.
// Started by its user, the window may be open, and its file would stay.
function InitializeUninstall: Boolean;
var
  Tries: Integer;
begin
  Result := True;
  if UninstallSilent then begin
    for Tries := 1 to 150 do begin
      if not (InUse('333-standard.exe') or InUse('333-nano.exe')) then
        Break;
      Sleep(200);
    end;
  end else
    while Result and InUse('333-standard.exe') do
      Result := MsgBox(CustomMessage('CloseFirst'), mbConfirmation, MB_OKCANCEL) = IDOK;
end;
