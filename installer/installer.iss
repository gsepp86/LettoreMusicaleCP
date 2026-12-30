; Inno Setup 6 - https://jrsoftware.org/isinfo.php
#define AppName "Lettore Musicale CP"
#define AppVer "2.1.1"
#define Exe "LettoreMusicaleCP.exe"

[Setup]
AppId={{FB7FBE45-41B0-4AA3-A1CB-D4764E8BC4CC}
AppName={#AppName}
AppVersion={#AppVer}
AppVerName={#AppName} {#AppVer}
AppPublisher=Peppe CP
AppPublisherURL=https://github.com/gsepp86/LettoreMusicaleCP
AppSupportURL=https://github.com/gsepp86/LettoreMusicaleCP/issues
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
OutputDir=..\dist
OutputBaseFilename=LettoreMusicaleCP_Setup_{#AppVer}
SetupIconFile=..\assets\icon.ico
UninstallDisplayIcon={app}\{#Exe}
UninstallDisplayName={#AppName}
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequiredOverridesAllowed=dialog
CloseApplications=yes

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
italian.DesktopIcon=Crea un'icona sul Desktop
english.DesktopIcon=Create a desktop icon
italian.AudioAssoc=Aggiungi {#AppName} all'elenco "Apri con" dei file audio (non cambia il programma predefinito)
english.AudioAssoc=Add {#AppName} to the "Open with" list for audio files (does not change the default program)
italian.AssocGroup=Associazioni:
english.AssocGroup=File associations:
italian.LaunchApp=Avvia {#AppName}
english.LaunchApp=Launch {#AppName}
italian.AudioFile=File audio
english.AudioFile=Audio file
italian.PlaylistFile=Playlist musicale
english.PlaylistFile=Music playlist

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"
Name: "audioassoc"; Description: "{cm:AudioAssoc}"; GroupDescription: "{cm:AssocGroup}"; Flags: unchecked

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\lettore-musicale.exe"; DestDir: "{app}"; DestName: "{#Exe}"; Flags: ignoreversion
; Icona dei file audio/playlist: foglio con disco, distinta dall'icona dell'app.
; Generata da build.rs in target\ durante cargo build (copia in assets\file-audio.ico).
Source: "..\target\file-audio.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#Exe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#Exe}"; Tasks: desktopicon

[Registry]
; Voce "Apri con" per i formati audio supportati: non cambia il programma predefinito.
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.audio"; ValueType: string; ValueData: "{cm:AudioFile}"; Flags: uninsdeletekey; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.audio\DefaultIcon"; ValueType: string; ValueData: "{app}\file-audio.ico,0"; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.audio\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.mp3\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.flac\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.wav\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.ogg\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.oga\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.m4a\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.aac\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.aif\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.aiff\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.opus\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.wma\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.mp2\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.caf\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.mka\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.audio"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc

; Playlist M3U/M3U8: stessa icona file, voce "Apri con", predefinito invariato.
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.playlist"; ValueType: string; ValueData: "{cm:PlaylistFile}"; Flags: uninsdeletekey; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.playlist\DefaultIcon"; ValueType: string; ValueData: "{app}\file-audio.ico,0"; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\LettoreMusicaleCP.playlist\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.m3u8\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.playlist"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc
Root: HKA; Subkey: "Software\Classes\.m3u\OpenWithProgids"; ValueType: string; ValueName: "LettoreMusicaleCP.playlist"; ValueData: ""; Flags: uninsdeletevalue; Tasks: audioassoc

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent
