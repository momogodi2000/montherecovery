; Monthe Recovery · Windows installer. Built by scripts/build_installer.py.
#ifndef AppVersion
  #error Build with scripts/build_installer.py
#endif
#define AppName "Monthe Recovery"
#define AppExe "monthe-recovery.exe"
#define Root "..\..\"
#define App Root + "apps\desktop\src-tauri\target\release\"
; The security page says so when this build is not signed.
#ifdef Sign
  #define UnsignedFr ""
  #define UnsignedEn ""
#else
  #define UnsignedFr " et l'installateur n'est pas signé"
  #define UnsignedEn " and the installer is not signed"
#endif
#define WebView2 "{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}"

[Setup]
AppId={{8C7B1D3E-5A2F-4E8B-9C31-6D0A4F2B7E19}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=ETS MONTHE NETWORK
AppPublisherURL=https://monthenetwork.com
AppSupportURL=https://monthenetwork.com
AppUpdatesURL=https://monthenetwork.com/fr/applications/montherecovery
VersionInfoCompany=ETS MONTHE NETWORK
VersionInfoProductName={#AppName}
VersionInfoCopyright=© ING. MOMO GODI YVAN
AppCopyright=© ING. MOMO GODI YVAN
AppContact=yvangodimomo@gmail.com
VersionInfoVersion={#AppVersion}
; The elevated read assistant only accepts this protected folder, so it cannot be changed.
DefaultDirName={commonpf64}\{#AppName}
DisableDirPage=yes
UsePreviousAppDir=no
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableWelcomePage=no
; Capture builds only open the wizard for documentation screenshots and are never distributed.
#ifdef Capture
PrivilegesRequired=lowest
#else
PrivilegesRequired=admin
#endif
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
; An upgrade closes the running application; its assistants end with it.
CloseApplications=yes
RestartApplications=no
#ifdef Sign
SignTool=monthesign
SignedUninstaller=yes
#endif
LicenseFile={#Root}LICENSE
SetupIconFile={#Root}apps\desktop\src-tauri\icons\Monthe.ico
UninstallDisplayIcon={app}\{#AppExe}
WizardStyle=modern
WizardImageFile={#Images}\wizard.bmp,{#Images}\wizard@3x.bmp
WizardSmallImageFile={#Images}\small.bmp,{#Images}\small@3x.bmp
OutputDir={#Root}dist-release
OutputBaseFilename=Monthe-Recovery-{#AppVersion}-windows-x64-setup
Compression=lzma2/max
SolidCompression=yes
; The application warns about this itself: its data is per user, the program per machine.
UsedUserAreasWarning=no

[Languages]
Name: "fr"; MessagesFile: "compiler:Languages\French.isl"; InfoBeforeFile: "privacy.fr.txt"
Name: "en"; MessagesFile: "compiler:Default.isl"; InfoBeforeFile: "privacy.en.txt"

[CustomMessages]
fr.SecurityTitle=Avis de sécurité
en.SecurityTitle=Security notice
fr.SecurityDescription=À lire avant d'installer
en.SecurityDescription=Read before installing
fr.SecurityText=• La lecture d'un disque physique peut demander une élévation de droits (UAC).%n%n• Identifiez soigneusement vos supports.%n%n• N'écrivez pas sur le support à récupérer : exportez vers un autre disque physique.%n%n• Un fichier récupéré peut être malveillant.%n%n• Le formatage et l'effacement détruisent les données. L'effacement réel est désactivé (simulations seulement). Le formatage est réel pour les supports amovibles (USB, carte SD) : leurs fichiers sont perdus. Il n'a pas encore été validé sur du matériel réel.%n%n• Ce logiciel n'a pas fait l'objet d'un audit de sécurité indépendant{#UnsignedFr}.
en.SecurityText=• Reading a physical disk may require elevated rights (UAC).%n%n• Identify your drives carefully.%n%n• Do not write to the media you want to recover: export to another physical disk.%n%n• A recovered file may be malicious.%n%n• Formatting and erasure destroy data. Real erasure is disabled (simulations only). Formatting is real for removable media (USB, SD card): their files are lost. It has not yet been validated on real hardware.%n%n• This software has not had an independent security review{#UnsignedEn}.
fr.TypeFull=Installation standard
en.TypeFull=Typical installation
fr.TypeCustom=Installation personnalisée
en.TypeCustom=Custom installation
fr.CompApp=Application (obligatoire)
en.CompApp=Application (required)
fr.CompCli=Outil en ligne de commande monthe
en.CompCli=monthe command-line tool
fr.CompGuides=Guides d'utilisation
en.CompGuides=User guides
fr.Guide=Guide d'utilisation
en.Guide=User guide
fr.OpenGuide=Ouvrir le guide d'utilisation
en.OpenGuide=Open the user guide
fr.OpenNotes=Voir les notes de version
en.OpenNotes=View the release notes
fr.NeedWebView=Le composant Microsoft Edge WebView2 est absent. Installez « WebView2 Runtime » depuis le site de Microsoft, puis relancez cet installateur.
en.NeedWebView=The Microsoft Edge WebView2 component is missing. Install "WebView2 Runtime" from Microsoft's website, then run this installer again.
fr.OldPerUser=Une ancienne installation de Monthe Recovery existe pour votre compte. Désinstallez-la depuis les Paramètres Windows pour éviter deux copies. Vos données sont conservées.
en.OldPerUser=An older Monthe Recovery installation exists for your account. Uninstall it from Windows Settings to avoid two copies. Your data is kept.
fr.RemoveData=Supprimer aussi l'historique, les réglages et les journaux de Monthe Recovery pour ce compte ?%n%n%1%n%nLes fichiers que vous avez récupérés ou exportés ne sont pas touchés.
en.RemoveData=Also remove Monthe Recovery history, settings and logs for this account?%n%n%1%n%nFiles you recovered or exported are not touched.

fr.Newer=Une version plus récente de Monthe Recovery (%1) est déjà installée. Désinstallez-la d'abord pour revenir en arrière.
en.Newer=A newer version of Monthe Recovery (%1) is already installed. Uninstall it first to go back.
fr.FixedFolder=Monthe Recovery ne peut être installé que dans %1, un dossier protégé requis par l'assistant de lecture.
en.FixedFolder=Monthe Recovery can only be installed in %1, a protected folder required by the read assistant.

[Types]
Name: "full"; Description: "{cm:TypeFull}"
Name: "custom"; Description: "{cm:TypeCustom}"; Flags: iscustom

[Components]
Name: "app"; Description: "{cm:CompApp}"; Types: full custom; Flags: fixed
Name: "guides"; Description: "{cm:CompGuides}"; Types: full
Name: "cli"; Description: "{cm:CompCli}"; Types: full

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#App}{#AppExe}"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "{#App}monthe-reader.exe"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "{#App}monthe-formatter.exe"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "{#App}monthe-preview.exe"; DestDir: "{app}"; Components: app; Flags: ignoreversion
Source: "{#Root}target\release\monthe.exe"; DestDir: "{app}"; Components: cli; Flags: ignoreversion
Source: "{#Root}LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Components: app
Source: "{#Root}SECURITY.md"; DestDir: "{app}\docs"; Components: app
Source: "{#Root}docs\RELEASE_NOTES.md"; DestDir: "{app}\docs"; Components: app
Source: "{#Root}docs\legal\*.md"; DestDir: "{app}\docs\legal"; Components: app
Source: "{#Root}docs\USER_GUIDE.fr.md"; DestDir: "{app}\docs"; Components: guides
Source: "{#Root}docs\USER_GUIDE.en.md"; DestDir: "{app}\docs"; Components: guides

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExe}"
Name: "{group}\{cm:Guide}"; Filename: "{sys}\notepad.exe"; Parameters: """{app}\docs\USER_GUIDE.{language}.md"""; Components: guides
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{commondesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon

[Registry]
Root: HKLM; Subkey: "Software\{#AppName}"; ValueType: string; ValueName: "LicenseAccepted"; ValueData: "GPL-3.0-or-later"; Flags: uninsdeletekey
Root: HKLM; Subkey: "Software\{#AppName}"; ValueType: string; ValueName: "Version"; ValueData: "{#AppVersion}"
Root: HKLM; Subkey: "Software\{#AppName}"; ValueType: string; ValueName: "InstalledOn"; ValueData: "{code:Today}"

[Run]
; The application refuses to run elevated: every entry starts as the original user.
Filename: "{app}\{#AppExe}"; Description: "{cm:LaunchProgram,{#AppName}}"; Flags: postinstall unchecked nowait skipifsilent runasoriginaluser
Filename: "{sys}\notepad.exe"; Parameters: """{app}\docs\USER_GUIDE.{language}.md"""; Description: "{cm:OpenGuide}"; Components: guides; Flags: postinstall unchecked nowait skipifsilent runasoriginaluser
Filename: "{sys}\notepad.exe"; Parameters: """{app}\docs\RELEASE_NOTES.md"""; Description: "{cm:OpenNotes}"; Flags: postinstall unchecked nowait skipifsilent runasoriginaluser

[Code]
function Today(Param: String): String;
begin
  Result := GetDateTimeString('yyyy-mm-dd', '-', ':');
end;

function WebView2Present: Boolean;
var
  Version: String;
begin
  Result := (RegQueryStringValue(HKLM32, 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{#WebView2}', 'pv', Version)
    or RegQueryStringValue(HKCU, 'Software\Microsoft\EdgeUpdate\Clients\{#WebView2}', 'pv', Version))
    and (Version <> '') and (Version <> '0.0.0.0');
end;

// The installed version when it is newer than this one, otherwise nothing.
function NewerInstalled: String;
var
  Installed: String;
  Found, Offered: Int64;
begin
  Result := '';
  if RegQueryStringValue(HKLM64, 'Software\{#AppName}', 'Version', Installed)
    and StrToVersion(Installed, Found) and StrToVersion('{#AppVersion}', Offered)
    and (ComparePackedVersion(Found, Offered) > 0) then
    Result := Installed;
end;

function InitializeSetup: Boolean;
begin
  if NewerInstalled <> '' then
  begin
    SuppressibleMsgBox(FmtMessage(CustomMessage('Newer'), [NewerInstalled]), mbCriticalError, MB_OK, IDOK);
    Result := False;
    exit;
  end;
  // A silent installation shows no licence page, so it must be accepted on the command line.
  if WizardSilent and (ExpandConstant('{param:ACCEPTEULA|0}') <> '1') then
  begin
    Log('Refused: silent installation requires /ACCEPTEULA=1');
    Result := False;
    exit;
  end;
  Result := WebView2Present;
  if not Result then
    SuppressibleMsgBox(CustomMessage('NeedWebView'), mbCriticalError, MB_OK, IDOK);
end;

procedure InitializeWizard;
begin
  CreateOutputMsgMemoPage(wpInfoBefore, CustomMessage('SecurityTitle'),
    CustomMessage('SecurityDescription'), '', CustomMessage('SecurityText'));
  if RegKeyExists(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Uninstall\{#AppName}') then
    SuppressibleMsgBox(CustomMessage('OldPerUser'), mbInformation, MB_OK, IDOK);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  // /DIR on the command line would otherwise bypass the protected folder.
  Result := '';
  if CompareText(RemoveBackslash(WizardDirValue), ExpandConstant('{commonpf64}\{#AppName}')) <> 0 then
    Result := FmtMessage(CustomMessage('FixedFolder'), [ExpandConstant('{commonpf64}\{#AppName}')]);
end;

procedure RemoveUserData(const Folder: String);
var
  Name: String;
  Find: TFindRec;
begin
  // Only files the application creates are removed; anything else in the folder stays.
  if FindFirst(Folder + '\sessions.*', Find) then
  begin
    repeat
      DeleteFile(Folder + '\' + Find.Name);
    until not FindNext(Find);
    FindClose(Find);
  end;
  Name := Folder + '\config.toml';
  DeleteFile(Name);
  DeleteFile(Folder + '\session.lock');
  DelTree(Folder + '\logs', True, True, True);
  // Update packages that the application downloaded.
  DelTree(Folder + '\updates', True, True, True);
  RemoveDir(Folder);
  DelTree(ExpandConstant('{localappdata}\com.monthenetwork.recovery'), True, True, True);
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
var
  Folder: String;
begin
  if Step <> usPostUninstall then
    exit;
  Folder := ExpandConstant('{localappdata}\MontheRecovery');
  // Silent uninstallation keeps the data: deletion needs an explicit answer.
  if DirExists(Folder) and not UninstallSilent then
    if MsgBox(FmtMessage(CustomMessage('RemoveData'), [Folder]), mbConfirmation,
      MB_YESNO or MB_DEFBUTTON2) = IDYES then
      RemoveUserData(Folder);
end;
