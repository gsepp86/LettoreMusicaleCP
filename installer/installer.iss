; Inno Setup 6 - https://jrsoftware.org/isinfo.php
#define AppName "Lettore Musicale CP"
#define AppVer "2.1.3"
#define Exe "LettoreMusicaleCP.exe"
#define ProgIdAudio "LettoreMusicaleCP.audio"
#define ProgIdPlaylist "LettoreMusicaleCP.playlist"
#define CapabilitiesKey "Software\PeppeCP\LettoreMusicaleCP\Capabilities"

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
ChangesAssociations=yes

[Languages]
Name: "italian"; MessagesFile: "compiler:Languages\Italian.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
italian.DesktopIcon=Crea un'icona sul Desktop
english.DesktopIcon=Create a desktop icon
italian.LaunchApp=Avvia {#AppName}
english.LaunchApp=Launch {#AppName}
italian.AudioFile=File audio
english.AudioFile=Audio file
italian.PlaylistFile=Playlist musicale
english.PlaylistFile=Music playlist
italian.AppDescription=Lettore musicale leggero: MP3, FLAC, WAV, OGG, Opus, M4A/AAC/ALAC, WMA, AIFF e playlist M3U8
english.AppDescription=Lightweight music player: MP3, FLAC, WAV, OGG, Opus, M4A/AAC/ALAC, WMA, AIFF and M3U8 playlists

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\lettore-musicale.exe"; DestDir: "{app}"; DestName: "{#Exe}"; Flags: ignoreversion
; Icona dei file audio/playlist: foglio con disco, distinta dall'icona dell'app.
; Generata da build.rs in target\ durante cargo build (copia in assets\file-audio.ico).
Source: "..\target\file-audio.ico"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#Exe}"; AppUserModelID: "PeppeCP.LettoreMusicaleCP"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#Exe}"; AppUserModelID: "PeppeCP.LettoreMusicaleCP"; Tasks: desktopicon

[Registry]
; ---------------------------------------------------------------------------
; Registrazione completa per Windows 10/11 (App predefinite + Apri con).
; Avviene SEMPRE con l'installazione: prima era un task facoltativo non
; selezionato e mancavano Capabilities/RegisteredApplications, quindi il
; programma non compariva in Impostazioni > App > App predefinite.
; Non cambia il programma predefinito: su Windows 11 lo sceglie l'utente.
; HKA = HKCU per installazione utente, HKLM per installazione amministratore.
; ---------------------------------------------------------------------------

; ProgId file audio: descrizione, icona foglio+disco, comando di apertura.
Root: HKA; Subkey: "Software\Classes\{#ProgIdAudio}"; ValueType: string; ValueData: "{cm:AudioFile}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#ProgIdAudio}"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "{cm:AudioFile}"
Root: HKA; Subkey: "Software\Classes\{#ProgIdAudio}\DefaultIcon"; ValueType: string; ValueData: "{app}\file-audio.ico,0"
Root: HKA; Subkey: "Software\Classes\{#ProgIdAudio}\shell"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"
Root: HKA; Subkey: "Software\Classes\{#ProgIdAudio}\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""

; ProgId playlist M3U/M3U8: stessa icona file.
Root: HKA; Subkey: "Software\Classes\{#ProgIdPlaylist}"; ValueType: string; ValueData: "{cm:PlaylistFile}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\{#ProgIdPlaylist}"; ValueType: string; ValueName: "FriendlyTypeName"; ValueData: "{cm:PlaylistFile}"
Root: HKA; Subkey: "Software\Classes\{#ProgIdPlaylist}\DefaultIcon"; ValueType: string; ValueData: "{app}\file-audio.ico,0"
Root: HKA; Subkey: "Software\Classes\{#ProgIdPlaylist}\shell"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"
Root: HKA; Subkey: "Software\Classes\{#ProgIdPlaylist}\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""

; Capabilities: cio che Windows 11 legge per elencare l'app in App predefinite.
Root: HKA; Subkey: "{#CapabilitiesKey}"; ValueType: string; ValueName: "ApplicationName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "{#CapabilitiesKey}"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "{cm:AppDescription}"
Root: HKA; Subkey: "{#CapabilitiesKey}"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\{#Exe},0"

Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".mp3"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".mp2"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".flac"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".wav"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".wave"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".ogg"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".oga"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".opus"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".m4a"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".aac"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".alac"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".wma"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".aif"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".aiff"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".caf"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".mka"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".webm"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".mp4"; ValueData: "{#ProgIdAudio}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".m3u8"; ValueData: "{#ProgIdPlaylist}"
Root: HKA; Subkey: "{#CapabilitiesKey}\FileAssociations"; ValueType: string; ValueName: ".m3u"; ValueData: "{#ProgIdPlaylist}"

; RegisteredApplications: il puntatore che fa comparire l'app nell'elenco.
Root: HKA; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "{#AppName}"; ValueData: "{#CapabilitiesKey}"; Flags: uninsdeletevalue

; Applications\<exe>: tipi supportati per il menu "Apri con".
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "{#AppName}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\DefaultIcon"; ValueType: string; ValueData: "{app}\{#Exe},0"
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\shell\open\command"; ValueType: string; ValueData: """{app}\{#Exe}"" ""%1"""

Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".mp3"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".mp2"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".flac"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".wav"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".wave"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".ogg"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".oga"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".opus"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".m4a"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".aac"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".alac"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".wma"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".aif"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".aiff"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".caf"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".mka"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".webm"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".mp4"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".m3u8"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\{#Exe}\SupportedTypes"; ValueType: string; ValueName: ".m3u"; ValueData: ""

; OpenWithProgids per estensione: voce nel menu "Apri con".
Root: HKA; Subkey: "Software\Classes\.mp3\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.mp2\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.flac\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.wav\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.wave\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.ogg\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.oga\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.opus\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.m4a\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.aac\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.alac\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.wma\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.aif\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.aiff\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.caf\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.mka\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.webm\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.mp4\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdAudio}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.m3u8\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdPlaylist}"; ValueData: ""; Flags: uninsdeletevalue
Root: HKA; Subkey: "Software\Classes\.m3u\OpenWithProgids"; ValueType: string; ValueName: "{#ProgIdPlaylist}"; ValueData: ""; Flags: uninsdeletevalue

; App Paths: avvio per nome e riconoscimento dell'eseguibile.
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#Exe}"; ValueType: string; ValueData: "{app}\{#Exe}"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#Exe}"; ValueType: string; ValueName: "Path"; ValueData: "{app}"

[Run]
Filename: "{app}\{#Exe}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent
